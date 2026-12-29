//! Several devices syncing through a real local Worker, and how fast the parts
//! the UI waits for are. Run with scripts/test-sync.sh, which starts the Worker.

use std::net::TcpListener;
use std::process::Command;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::{Duration, Instant};

use jiff::tz::TimeZone;
use pip_core::*;

const NINE: i64 = 1_798_444_800_000;

fn at(minutes: f64) -> i64 {
    NINE + (minutes * 60_000.0) as i64
}

fn env(name: &str) -> String {
    std::env::var(name).unwrap_or_else(|_| panic!("{name} is not set, run scripts/test-sync.sh"))
}

fn config() -> SyncConfig {
    SyncConfig { url: env("PIP_TEST_URL"), token: env("PIP_TEST_TOKEN") }
}

fn ok(what: impl std::fmt::Display) {
    println!("  ok    {what}");
}

struct Device {
    store: Arc<Store>,
    client: SyncClient,
}

impl Device {
    fn new(name: &str) -> Self {
        let store = Store::open(format!("{}/{name}.sqlite", env("PIP_TEST_DIR"))).unwrap();
        Device { store: Arc::new(store), client: SyncClient::new(config()) }
    }
    fn sync(&self) { self.client.sync(&self.store).unwrap() }
    fn all(&self) -> Vec<Entry> { self.store.entries(i64::MIN, i64::MAX).unwrap() }
    fn entry(&self, id: &str) -> Option<Entry> { self.all().into_iter().find(|e| e.id == id) }
    fn running(&self) -> Option<Entry> { self.store.running().unwrap() }
    fn start(&self, category: &str, minute: f64) -> Entry { self.store.start(category, at(minute), &zone(), now_ms()).unwrap() }
    fn stop(&self, minute: f64) { self.store.stop(at(minute), now_ms()).unwrap() }
    fn edit(&self, id: &str, now: i64, change: impl FnOnce(&mut Entry)) {
        let mut entry = self.entry(id).unwrap();
        change(&mut entry);
        self.store.save(&entry, now).unwrap();
    }
}

fn zone() -> TimeZone {
    TimeZone::get("Europe/Amsterdam").unwrap()
}

fn entry(from: f64, to: f64) -> Entry {
    Entry::new("maker", at(from), Some(at(to)), &zone())
}

fn tick() {
    thread::sleep(Duration::from_millis(3));
}

#[test]
#[ignore = "needs the local Worker"]
fn devices() {
    let (a, b) = (Device::new("a"), Device::new("b"));

    println!("A running timer");
    let first = a.start("maker", 0.0);
    a.sync();
    b.sync();
    assert_eq!(b.running().unwrap().id, first.id);
    ok("shows on the other device");
    b.stop(30.0);
    b.sync();
    a.sync();
    assert!(a.running().is_none() && a.entry(&first.id).unwrap().ended_at == Some(at(30.0)));
    ok("can be stopped there");
    let second = a.start("manager", 31.0);
    a.sync();
    b.sync();
    b.start("learning", 45.0);
    b.sync();
    a.sync();
    assert_eq!(a.entry(&second.id).unwrap().ended_at, Some(at(45.0)));
    assert_eq!(a.running().unwrap().category, "learning");
    ok("switching there ends it here");
    a.stop(50.0);
    a.sync();
    b.sync();

    println!("Last edit wins");
    a.edit(&first.id, now_ms(), |e| e.category = "reactive".into());
    tick();
    b.edit(&first.id, now_ms(), |e| e.ended_at = Some(at(25.0)));
    b.sync();
    a.sync();
    b.sync();
    let winner = a.entry(&first.id).unwrap();
    assert_eq!((winner.ended_at, winner.category.as_str()), (Some(at(25.0)), "maker"));
    ok("the later edit replaces the earlier one");
    assert_eq!(a.all(), b.all());
    ok("devices agree");

    println!("An older offline edit that syncs late");
    a.edit(&first.id, now_ms(), |e| e.category = "learning".into());
    tick();
    let other = entry(60.0, 70.0);
    b.store.save(&other, now_ms()).unwrap();
    b.sync();
    a.sync();
    b.sync();
    assert_eq!(b.entry(&first.id).unwrap().category, "learning");
    ok("still reaches a device that synced in between");

    println!("Delete");
    a.store.delete(&other, now_ms()).unwrap();
    a.sync();
    b.sync();
    assert!(b.entry(&other.id).is_none());
    ok("reaches the other device");

    println!("A clock running an hour behind");
    b.edit(&first.id, now_ms() - 3_600_000, |e| e.category = "manager".into());
    b.sync();
    a.sync();
    assert_eq!(a.entry(&first.id).unwrap().category, "manager");
    ok("its edit still counts");

    println!("Two timers started offline");
    let (one, two) = (a.start("maker", 80.0), b.start("reactive", 90.0));
    for device in [&a, &b, &a] {
        device.sync();
    }
    assert_eq!(a.entry(&one.id).unwrap().ended_at, Some(at(90.0)));
    assert_eq!(a.running().unwrap().id, two.id);
    assert_eq!(a.all(), b.all());
    ok("the later one keeps running, the earlier one ends there");
    a.stop(95.0);
    a.sync();
    b.sync();

    println!("Categories");
    let names = |d: &Device| d.store.categories().unwrap().into_iter().filter(|c| !c.removed).map(|c| c.name).collect::<Vec<_>>();
    let change = |d: &Device, now: i64, body: &dyn Fn(&mut Vec<Category>)| {
        let mut list = d.store.categories().unwrap();
        body(&mut list);
        d.store.save_categories(list, now).unwrap();
    };
    change(&a, now_ms(), &|list| {
        list[0].name = "Deep work".into();
        list.push(Category { id: "admin".into(), name: "Admin".into(), updated_at: 0, ..list[3].clone() });
    });
    a.sync();
    b.sync();
    assert_eq!(names(&b), ["Deep work", "Learning", "Manager", "Reactive", "Admin"]);
    assert_eq!(a.store.categories().unwrap(), b.store.categories().unwrap());
    ok("new and renamed ones reach the other device");
    change(&a, now_ms(), &|list| list[1].name = "Earlier".into());
    tick();
    change(&b, now_ms(), &|list| {
        list[1].name = "Later".into();
        list.swap(2, 3);
        list[4].removed = true;
    });
    for device in [&b, &a, &b] {
        device.sync();
    }
    assert_eq!(names(&a), ["Deep work", "Later", "Reactive", "Manager"]);
    assert_eq!(a.store.categories().unwrap(), b.store.categories().unwrap());
    ok("the last edit wins, also for the order and for removing");

    println!("An edit made while a sync is under way");
    a.edit(&first.id, now_ms(), |e| e.ended_at = Some(at(20.0)));
    thread::scope(|s| {
        let running = s.spawn(|| a.sync());
        a.edit(&first.id, now_ms(), |e| e.ended_at = Some(at(21.0)));
        running.join().unwrap();
    });
    a.sync();
    b.sync();
    assert!([&a, &b].iter().all(|d| d.entry(&first.id).unwrap().ended_at == Some(at(21.0))));
    ok("is not lost");

    println!("Two devices writing at once");
    let before = a.all().len();
    thread::scope(|s| {
        for (device, offset) in [(&a, 200.0), (&b, 200.5)] {
            s.spawn(move || {
                for i in 0..20 {
                    let from = offset + f64::from(i);
                    device.store.save(&entry(from, from + 0.2), now_ms()).unwrap();
                    device.sync();
                }
            });
        }
    });
    a.sync();
    b.sync();
    assert_eq!(a.all().len(), before + 40);
    assert_eq!(a.all(), b.all());
    ok("all 40 new entries reach both");

    println!("Wrong token");
    let stranger = SyncClient::new(SyncConfig { token: "wrong".into(), ..config() });
    assert!(matches!(stranger.sync(&Store::open(":memory:").unwrap()), Err(Error::Http(401))));
    ok("is refused");

    println!("An emptied cloud database");
    assert!(Command::new("/bin/sh").args(["-c", &env("PIP_TEST_WIPE")]).output().unwrap().status.success());
    let fresh = Device::new("fresh");
    fresh.sync();
    assert!(fresh.all().is_empty());
    ok("is empty");
    a.sync();
    fresh.sync();
    assert_eq!(fresh.all(), a.all());
    assert_eq!(fresh.store.categories().unwrap(), a.store.categories().unwrap());
    ok("is filled again by any device");

    let mut trips: Vec<f64> = (0..50)
        .map(|i| {
            a.store.save(&entry(f64::from(500 + i), f64::from(501 + i)), now_ms()).unwrap();
            let began = Instant::now();
            a.sync();
            began.elapsed().as_secs_f64() * 1000.0
        })
        .collect();
    trips.sort_by(f64::total_cmp);
    println!("        send one change to a Worker on this Mac: typically {:.1} ms", trips[25]);

    background_sync();
}

#[derive(Clone, Default)]
struct Drawer(Arc<Mutex<Option<SyncConfig>>>);

impl Vault for Drawer {
    fn load(&self) -> Option<SyncConfig> { self.0.lock().unwrap().clone() }
    fn save(&self, config: &SyncConfig) -> Result<()> {
        *self.0.lock().unwrap() = Some(config.clone());
        Ok(())
    }
    fn remove(&self) { *self.0.lock().unwrap() = None }
}

fn wait_until(what: &str, done: impl Fn() -> bool) {
    let began = Instant::now();
    while !done() {
        assert!(began.elapsed() < Duration::from_secs(5), "{what} did not happen");
        thread::sleep(Duration::from_millis(5));
    }
    ok(what);
}

fn background_sync() {
    println!("Syncing in the background");
    let (here, there) = (Device::new("here"), Device::new("there"));
    let drawer = Drawer::default();
    let syncs = Arc::new(AtomicUsize::new(0));
    let count = syncs.clone();
    let sync = BackgroundSync::start(here.store.clone(), Box::new(drawer.clone()), move || {
        count.fetch_add(1, Ordering::SeqCst);
    });
    assert!(!sync.status().connected);

    let wrong = SyncConfig { token: "wrong".into(), ..config() };
    assert!(matches!(sync.connect(wrong), Err(Error::Http(401))));
    assert!(!sync.status().connected && drawer.load().is_none());
    ok("a code that does not work is not saved");

    sync.connect(config()).unwrap();
    assert!(sync.status().connected && sync.status().last_synced_at.is_some() && drawer.load().is_some());
    ok("a code that works is");

    let new = entry(700.0, 710.0);
    here.store.save(&new, now_ms()).unwrap();
    let before = syncs.load(Ordering::SeqCst);
    for _ in 0..50 {
        sync.sync_now();
    }
    sync.finish(Duration::from_secs(2));
    let used = syncs.load(Ordering::SeqCst) - before;
    assert!(used <= 3, "{used} syncs for 50 requests");
    there.sync();
    assert!(there.entry(&new.id).is_some());
    ok(format!("many edits in a row take few syncs ({used} for 50), and quitting waits for the last one"));

    sync.disconnect();
    wait_until("disconnecting forgets the code", || drawer.load().is_none() && !sync.status().connected);

    println!("Without a connection");
    let free = TcpListener::bind("127.0.0.1:0").unwrap().local_addr().unwrap();
    let offline = SyncConfig { url: format!("http://{free}"), token: "x".into() };
    let store = Arc::new(Store::open(":memory:").unwrap());
    let sync = BackgroundSync::start(store, Box::new(Drawer(Arc::new(Mutex::new(Some(offline))))), || {});
    wait_until("a saved code is used at launch", || sync.status().connected);
    sync.finish(Duration::from_secs(2));
    assert_eq!(sync.status().problem, None);
    ok("is not shown as a problem");

    let silent = TcpListener::bind("127.0.0.1:0").unwrap();
    let hangs = SyncConfig { url: format!("http://{}", silent.local_addr().unwrap()), token: "x".into() };
    let store = Arc::new(Store::open(":memory:").unwrap());
    let sync = BackgroundSync::start(store, Box::new(Drawer(Arc::new(Mutex::new(Some(hangs))))), || {});
    while !sync.status().connected {
        tick();
    }
    let began = Instant::now();
    sync.finish(Duration::from_millis(500));
    assert!(began.elapsed() < Duration::from_millis(800));
    ok("quitting does not wait longer than allowed");
}

#[test]
fn codes() {
    let config = SyncConfig::from_code("  https://pip.example.com#abc#d\n").unwrap();
    assert_eq!((config.url.as_str(), config.token.as_str()), ("https://pip.example.com", "abc#d"));
    assert_eq!(config.code(), "https://pip.example.com#abc#d");
    for wrong in ["", "abc", "http://pip.example.com#abc", "https://pip.example.com", "https://pip.example.com#", "https://#abc"] {
        assert!(SyncConfig::from_code(wrong).is_none(), "{wrong}");
    }
}

fn measure(what: &str, limit: f64, mut body: impl FnMut(usize)) {
    let mut times: Vec<f64> = (0..200)
        .map(|i| {
            let began = Instant::now();
            body(i);
            began.elapsed().as_secs_f64() * 1000.0
        })
        .collect();
    times.sort_by(f64::total_cmp);
    ok(format!("{what}: typically {:.2} ms, slowest 5% from {:.2} ms, worst {:.2} ms", times[100], times[190], times[199]));
    assert!(times[190] < limit);
}

#[test]
#[ignore = "run in release, on its own"]
fn speed_with_ten_years_of_entries() {
    println!("Speed with ten years of entries (36,500)");
    let store = Store::open(format!("{}/big.sqlite", env("PIP_TEST_DIR"))).unwrap();
    let now = now_ms();
    let old: Vec<Entry> = (0..36_500)
        .map(|i| {
            let start = now - 3650 * 86_400_000 + i * 8_640_000;
            Entry { id: format!("old-{i}"), updated_at: start, ..Entry::new(["maker", "manager", "reactive", "learning"][i as usize % 4], start, Some(start + 3_600_000), &zone()) }
        })
        .collect();
    store.apply(&old, &[], 0).unwrap();
    measure("click a category, saved and read back", 16.0, |i| {
        store.start(["maker", "manager", "reactive", "learning"][i % 4], now_ms(), &zone(), now_ms()).unwrap();
        store.running().unwrap();
    });
    measure("read a month", 16.0, |_| {
        store.entries(now - 30 * 86_400_000, now).unwrap();
    });
}
