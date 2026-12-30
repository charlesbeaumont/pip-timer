use std::path::Path;
use std::sync::{Mutex, MutexGuard, PoisonError};
use std::time::Duration;

use rusqlite::{params, Connection, Params, Row, TransactionBehavior};

use crate::{category, Category, Entry, Result};
use jiff::tz::TimeZone;

const COLUMNS: &str = "id, category, started_at, ended_at, time_zone, deleted, updated_at";

/// All entries and categories, on this device. The UI reads and writes only here, so it never
/// waits for the network. `SyncClient` exchanges changes in the background.
pub struct Store {
    db: Mutex<Connection>,
}

impl Store {
    pub fn open(path: impl AsRef<Path>) -> Result<Self> {
        let db = Connection::open(path)?;
        db.busy_timeout(Duration::from_secs(5))?;
        db.execute_batch(
            "PRAGMA journal_mode = WAL;
             PRAGMA synchronous = NORMAL;
             CREATE TABLE IF NOT EXISTS entries (
               id TEXT PRIMARY KEY, category TEXT NOT NULL, started_at INTEGER NOT NULL, ended_at INTEGER,
               time_zone TEXT NOT NULL, deleted INTEGER NOT NULL, updated_at INTEGER NOT NULL, unsynced INTEGER NOT NULL
             );
             CREATE INDEX IF NOT EXISTS entries_started ON entries(started_at);
             CREATE INDEX IF NOT EXISTS entries_running ON entries(started_at) WHERE ended_at IS NULL AND deleted = 0;
             CREATE INDEX IF NOT EXISTS entries_unsynced ON entries(id) WHERE unsynced = 1;
             CREATE TABLE IF NOT EXISTS categories (
               id TEXT PRIMARY KEY, name TEXT NOT NULL, icon TEXT NOT NULL, color TEXT NOT NULL, well_spent INTEGER NOT NULL,
               position INTEGER NOT NULL, removed INTEGER NOT NULL, updated_at INTEGER NOT NULL
             );
             CREATE TABLE IF NOT EXISTS sync (rev INTEGER NOT NULL);
             INSERT INTO sync SELECT 0 WHERE NOT EXISTS (SELECT 1 FROM sync);",
        )?;
        let store = Store { db: Mutex::new(db) };
        store.transaction(|db| {
            if categories(db)?.is_empty() {
                category::defaults().iter().try_for_each(|c| write_category(db, c))?;
            }
            Ok(())
        })?;
        Ok(store)
    }

    /// The running timer.
    pub fn running(&self) -> Result<Option<Entry>> {
        Ok(running(&self.db())?.pop())
    }

    /// Every entry with a part between these two moments.
    pub fn entries(&self, from: i64, to: i64) -> Result<Vec<Entry>> {
        select(
            &self.db(),
            "WHERE deleted = 0 AND started_at < ?1 AND (ended_at IS NULL OR ended_at > ?2) ORDER BY started_at, id",
            params![to, from],
        )
    }

    pub fn entry(&self, id: &str) -> Result<Option<Entry>> {
        Ok(select(&self.db(), "WHERE id = ?1 AND deleted = 0", [id])?.pop())
    }

    /// Also finds a deleted one.
    pub fn any_entry(&self, id: &str) -> Result<Option<Entry>> {
        Ok(select(&self.db(), "WHERE id = ?1", [id])?.pop())
    }

    /// Starts a timer and ends the one that ran.
    pub fn start(&self, category: &str, at: i64, zone: &TimeZone, now: i64) -> Result<Entry> {
        let entry = Entry::new(category, at, None, zone);
        self.transaction(|db| {
            stop(db, at, now)?;
            save(db, &entry, now)
        })?;
        Ok(entry)
    }

    pub fn stop(&self, at: i64, now: i64) -> Result<()> {
        self.transaction(|db| stop(db, at, now))
    }

    /// Adds the entry, or replaces the one with the same id.
    pub fn save(&self, entry: &Entry, now: i64) -> Result<()> {
        self.transaction(|db| save(db, entry, now))
    }

    pub fn delete(&self, entry: &Entry, now: i64) -> Result<()> {
        self.save(&Entry { deleted: true, ..entry.clone() }, now)
    }

    /// Every category in the user's order, removed ones too.
    pub fn categories(&self) -> Result<Vec<Category>> {
        categories(&self.db())
    }

    /// Saves these categories in this order.
    pub fn save_categories(&self, list: Vec<Category>, now: i64) -> Result<()> {
        self.transaction(|db| {
            let before = categories(db)?;
            for (position, category) in (0..).zip(list) {
                let old = before.iter().find(|c| c.id == category.id);
                let updated_at = old.map_or(0, |c| c.updated_at);
                let category = Category { position, updated_at, ..category };
                if old != Some(&category) {
                    write_category(db, &Category { updated_at: now.max(updated_at + 1), ..category })?;
                }
            }
            Ok(())
        })
    }

    pub fn rev(&self) -> Result<i64> {
        Ok(self.db().query_row("SELECT rev FROM sync", [], |row| row.get(0))?)
    }

    pub fn unsynced(&self, limit: usize) -> Result<Vec<Entry>> {
        select(&self.db(), "WHERE unsynced = 1 LIMIT ?1", params![limit as i64])
    }

    /// The cloud always returns what a device just sent, or the newer version
    /// that beat it, so applying the answer is also what clears `unsynced`.
    pub fn apply(&self, entries: &[Entry], categories: &[Category], rev: i64) -> Result<()> {
        self.transaction(|db| {
            for entry in entries {
                write(db, entry, false)?;
            }
            categories.iter().try_for_each(|c| write_category(db, c))?;
            db.execute("UPDATE sync SET rev = ?1", [rev])?;
            Ok(())
        })
    }

    /// The cloud has less history than this device, so send everything again.
    pub fn resend_everything(&self) -> Result<()> {
        self.transaction(|db| {
            db.execute("UPDATE entries SET unsynced = 1", [])?;
            db.execute("UPDATE sync SET rev = 0", [])?;
            Ok(())
        })
    }

    /// Two devices can each start a timer while offline. Keeps the latest and
    /// ends the others where the next one starts. Returns true if it did.
    pub fn end_overlapping_timers(&self, now: i64) -> Result<bool> {
        self.transaction(|db| {
            let running = running(db)?;
            for pair in running.windows(2) {
                save(db, &Entry { ended_at: Some(pair[1].started_at), ..pair[0].clone() }, now)?;
            }
            Ok(running.len() > 1)
        })
    }

    fn db(&self) -> MutexGuard<'_, Connection> {
        // A panic rolls its transaction back, so the connection stays usable.
        self.db.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn transaction<T>(&self, body: impl FnOnce(&Connection) -> Result<T>) -> Result<T> {
        let mut db = self.db();
        let transaction = db.transaction_with_behavior(TransactionBehavior::Immediate)?;
        let result = body(&transaction)?;
        transaction.commit()?;
        Ok(result)
    }
}

fn running(db: &Connection) -> Result<Vec<Entry>> {
    select(db, "WHERE ended_at IS NULL AND deleted = 0 ORDER BY started_at, id", [])
}

fn stop(db: &Connection, at: i64, now: i64) -> Result<()> {
    for entry in running(db)? {
        save(db, &Entry { ended_at: Some(at.max(entry.started_at)), ..entry }, now)?;
    }
    Ok(())
}

fn save(db: &Connection, entry: &Entry, now: i64) -> Result<()> {
    // Always newer than the version it replaces, even when this device's
    // clock runs behind the device that wrote that version.
    let previous = select(db, "WHERE id = ?1", [&entry.id])?.first().map_or(0, |e| e.updated_at);
    write(db, &Entry { updated_at: now.max(previous + 1), ..entry.clone() }, true)
}

fn write(db: &Connection, e: &Entry, unsynced: bool) -> Result<()> {
    db.prepare_cached(
        "INSERT INTO entries VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)
         ON CONFLICT(id) DO UPDATE SET
           category = excluded.category, started_at = excluded.started_at, ended_at = excluded.ended_at,
           time_zone = excluded.time_zone, deleted = excluded.deleted, updated_at = excluded.updated_at,
           unsynced = excluded.unsynced
         WHERE excluded.updated_at >= entries.updated_at",
    )?
    .execute(params![e.id, e.category, e.started_at, e.ended_at, e.time_zone, e.deleted, e.updated_at, unsynced])?;
    Ok(())
}

fn select(db: &Connection, clause: &str, values: impl Params) -> Result<Vec<Entry>> {
    let mut statement = db.prepare_cached(&format!("SELECT {COLUMNS} FROM entries {clause}"))?;
    let entries = statement.query_map(values, read)?.collect::<rusqlite::Result<_>>()?;
    Ok(entries)
}

fn read(row: &Row) -> rusqlite::Result<Entry> {
    Ok(Entry {
        id: row.get(0)?,
        category: row.get(1)?,
        started_at: row.get(2)?,
        ended_at: row.get(3)?,
        time_zone: row.get(4)?,
        deleted: row.get(5)?,
        updated_at: row.get(6)?,
    })
}

fn categories(db: &Connection) -> Result<Vec<Category>> {
    let mut statement = db.prepare_cached("SELECT id, name, icon, color, well_spent, position, removed, updated_at FROM categories ORDER BY position, id")?;
    let read = |row: &Row| {
        Ok(Category {
            id: row.get(0)?,
            name: row.get(1)?,
            icon: row.get(2)?,
            color: row.get(3)?,
            well_spent: row.get(4)?,
            position: row.get(5)?,
            removed: row.get(6)?,
            updated_at: row.get(7)?,
        })
    };
    let list = statement.query_map([], read)?.collect::<rusqlite::Result<_>>()?;
    Ok(list)
}

fn write_category(db: &Connection, c: &Category) -> Result<()> {
    db.prepare_cached(
        "INSERT INTO categories VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)
         ON CONFLICT(id) DO UPDATE SET
           name = excluded.name, icon = excluded.icon, color = excluded.color, well_spent = excluded.well_spent,
           position = excluded.position, removed = excluded.removed, updated_at = excluded.updated_at
         WHERE excluded.updated_at > categories.updated_at",
    )?
    .execute(params![c.id, c.name, c.icon, c.color, c.well_spent, c.position, c.removed, c.updated_at])?;
    Ok(())
}
