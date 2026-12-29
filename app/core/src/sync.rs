use std::sync::mpsc::{channel, Receiver, RecvTimeoutError, Sender};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::{Duration, Instant};

use serde::{Deserialize, Serialize};

use crate::{now_ms, Category, Entry, Error, Result, Store};

const BATCH_SIZE: usize = 200;
const TIMEOUT: Duration = Duration::from_secs(15);
const POLL: Duration = Duration::from_secs(60);

/// Where the entries sync to. Kept in the Keychain as JSON.
#[derive(Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SyncConfig {
    pub url: String,
    pub token: String,
}

impl SyncConfig {
    /// One line that connects another device: the address, `#`, the token.
    pub fn code(&self) -> String {
        format!("{}#{}", self.url, self.token)
    }

    pub fn from_code(code: &str) -> Option<Self> {
        let (url, token) = code.trim().split_once('#')?;
        let uri: ureq::http::Uri = url.parse().ok()?;
        let valid = uri.scheme_str() == Some("https") && uri.host().is_some_and(|h| !h.is_empty()) && !token.is_empty();
        valid.then(|| SyncConfig { url: url.into(), token: token.into() })
    }
}

/// Sends local edits to the Worker in cloud/sync-worker and takes in remote
/// ones, in one request. Safe to interrupt and repeat at any point.
#[derive(Clone)]
pub struct SyncClient {
    config: SyncConfig,
    agent: ureq::Agent,
}

#[derive(Serialize)]
struct Request {
    since: i64,
    entries: Vec<Entry>,
    /// Always all of them. There are few, and this way they need no bookkeeping.
    categories: Vec<Category>,
}

#[derive(Deserialize)]
struct Response {
    rev: i64,
    entries: Vec<Entry>,
    /// Missing when the Worker is older than categories.
    #[serde(default)]
    categories: Vec<Category>,
}

impl SyncClient {
    pub fn new(config: SyncConfig) -> Self {
        let agent = ureq::Agent::config_builder().timeout_global(Some(TIMEOUT)).http_status_as_error(false).build().into();
        SyncClient { config, agent }
    }

    pub fn sync(&self, store: &Store) -> Result<()> {
        loop {
            let since = store.rev()?;
            let mine = store.unsynced(BATCH_SIZE)?;
            let sent_all = mine.len() < BATCH_SIZE;
            let answer = self.send(&Request { since, entries: mine, categories: store.categories()? })?;
            if answer.rev < since {
                store.resend_everything()?;
                continue;
            }
            store.apply(&answer.entries, &answer.categories, answer.rev)?;
            let ended_timers = store.end_overlapping_timers(now_ms())?;
            if sent_all && !ended_timers {
                return Ok(());
            }
        }
    }

    fn send(&self, body: &Request) -> Result<Response> {
        let offline = |e: ureq::Error| Error::Offline(e.to_string());
        let mut response = self
            .agent
            .post(format!("{}/sync", self.config.url.trim_end_matches('/')))
            .header("Authorization", format!("Bearer {}", self.config.token))
            .send_json(body)
            .map_err(offline)?;
        if !response.status().is_success() {
            return Err(Error::Http(response.status().as_u16()));
        }
        // Everything comes back on the first sync, which can be many years.
        let text = response.body_mut().with_config().limit(200 * 1024 * 1024).read_to_string().map_err(offline)?;
        serde_json::from_str(&text).map_err(|e| Error::Answer(e.to_string()))
    }
}

/// Keeps the sync address and token safe between launches.
pub trait Vault: Send {
    fn load(&self) -> Option<SyncConfig>;
    fn save(&self, config: &SyncConfig) -> Result<()>;
    fn remove(&self);
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SyncStatus {
    pub connected: bool,
    pub last_synced_at: Option<i64>,
    /// Only what the user can do something about. Being offline is not a problem.
    pub problem: Option<String>,
}

enum Job {
    Sync,
    Connect(SyncConfig, Sender<Result<()>>),
    Disconnect,
    Finish(Sender<()>),
}

#[derive(Default)]
struct Shared {
    status: SyncStatus,
    client: Option<SyncClient>,
}

/// Decides when to sync, on a thread of its own. Nothing in the UI waits for it.
pub struct BackgroundSync {
    jobs: Sender<Job>,
    shared: Arc<Mutex<Shared>>,
}

impl BackgroundSync {
    /// `on_synced` is called on the sync thread after every attempt.
    pub fn start(store: Arc<Store>, vault: Box<dyn Vault>, on_synced: impl Fn() + Send + 'static) -> Self {
        let (jobs, queue) = channel();
        let shared = Arc::new(Mutex::new(Shared::default()));
        let worker = Worker { store, vault, shared: shared.clone(), on_synced: Box::new(on_synced) };
        thread::Builder::new().name("sync".into()).spawn(move || worker.run(queue)).expect("could not start the sync thread");
        BackgroundSync { jobs, shared }
    }

    pub fn sync_now(&self) {
        self.add(Job::Sync);
    }

    /// Returns once the sync is done, however it went.
    pub fn sync_and_wait(&self) {
        let (done, finished) = channel();
        self.add(Job::Finish(done));
        let _ = finished.recv();
    }

    /// Checks the code by syncing everything with it before it is saved. Waits for the network.
    pub fn connect(&self, config: SyncConfig) -> Result<()> {
        let (done, result) = channel();
        self.add(Job::Connect(config, done));
        result.recv().unwrap_or_else(|_| Err(Error::Offline("sync stopped".into())))
    }

    pub fn disconnect(&self) {
        // Right away, so a sync that is still under way cannot report back as connected.
        *self.shared.lock().unwrap() = Shared::default();
        self.add(Job::Disconnect);
    }

    /// Gives the last change a moment to leave this device. Returns at once when not connected.
    pub fn finish(&self, within: Duration) {
        if !self.status().connected {
            return;
        }
        let (done, finished) = channel();
        self.add(Job::Finish(done));
        let _ = finished.recv_timeout(within);
    }

    pub fn status(&self) -> SyncStatus {
        self.shared.lock().unwrap().status.clone()
    }

    pub fn config(&self) -> Option<SyncConfig> {
        self.shared.lock().unwrap().client.as_ref().map(|c| c.config.clone())
    }

    fn add(&self, job: Job) {
        let _ = self.jobs.send(job);
    }
}

struct Worker {
    store: Arc<Store>,
    vault: Box<dyn Vault>,
    shared: Arc<Mutex<Shared>>,
    on_synced: Box<dyn Fn() + Send>,
}

impl Worker {
    fn run(self, queue: Receiver<Job>) {
        // Reading the Keychain can wait for the user, which is why it happens here.
        if let Some(config) = self.vault.load() {
            self.use_client(SyncClient::new(config), None);
            self.sync();
        }
        let mut next_poll = Instant::now() + POLL;
        loop {
            let first = match queue.recv_timeout(next_poll.saturating_duration_since(Instant::now())) {
                Ok(job) => job,
                Err(RecvTimeoutError::Timeout) => Job::Sync,
                Err(RecvTimeoutError::Disconnected) => return,
            };
            // Several edits in a row need one sync, not one each.
            let mut wants_sync = false;
            let mut finished = Vec::new();
            for job in std::iter::once(first).chain(queue.try_iter()) {
                match job {
                    Job::Sync => wants_sync = true,
                    Job::Finish(done) => {
                        wants_sync = true;
                        finished.push(done);
                    }
                    Job::Connect(config, done) => {
                        let _ = done.send(self.connect(config));
                    }
                    Job::Disconnect => self.vault.remove(),
                }
            }
            if wants_sync {
                self.sync();
                next_poll = Instant::now() + POLL;
            }
            for done in finished {
                let _ = done.send(());
            }
        }
    }

    fn connect(&self, config: SyncConfig) -> Result<()> {
        let client = SyncClient::new(config);
        self.store.resend_everything()?;
        client.sync(&self.store)?;
        self.vault.save(&client.config)?;
        self.use_client(client, Some(now_ms()));
        (self.on_synced)();
        Ok(())
    }

    fn use_client(&self, client: SyncClient, last_synced_at: Option<i64>) {
        let status = SyncStatus { connected: true, last_synced_at, problem: None };
        *self.shared.lock().unwrap() = Shared { status, client: Some(client) };
    }

    fn sync(&self) {
        let Some(client) = self.shared.lock().unwrap().client.clone() else { return };
        let result = client.sync(&self.store);
        let mut shared = self.shared.lock().unwrap();
        if shared.client.is_some() {
            match result {
                Ok(()) => {
                    shared.status.last_synced_at = Some(now_ms());
                    shared.status.problem = None;
                }
                Err(Error::Offline(_)) => shared.status.problem = None,
                Err(e) => shared.status.problem = Some(e.to_string()),
            }
        }
        drop(shared);
        (self.on_synced)();
    }
}
