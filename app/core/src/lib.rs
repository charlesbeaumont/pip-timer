//! Everything Pip does that is not macOS or drawing: the entries, the timer,
//! totals and sync. Moments are milliseconds since 1970, as in the database.

mod category;
mod entry;
mod error;
mod standup;
mod store;
mod sync;
mod tracker;

pub use category::{Category, CategoryEdit};
pub use entry::{Entry, EntryEdit};
pub use error::{Error, Result};
pub use standup::{Idle, IdleEvent, Standup, StandupColor, Untracked};
pub use store::Store;
pub use sync::{BackgroundSync, SyncClient, SyncConfig, SyncStatus, Vault};
pub use tracker::{Answer, Block, Day, Place, Prompt, Settings, Totals, Tracker, HEARTBEAT_MS, MINIMUM_SESSION_MS};

pub fn now_ms() -> i64 {
    jiff::Timestamp::now().as_millisecond()
}
