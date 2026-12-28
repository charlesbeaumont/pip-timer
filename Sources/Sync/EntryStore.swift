import Foundation
import SQLite3

/// All entries, on this Mac. The UI reads and writes only here, so it never
/// waits for the network; `SyncClient` exchanges changes in the background.
final class EntryStore {
    struct Failure: LocalizedError {
        let errorDescription: String?
    }

    private var db: OpaquePointer?
    private let lock = NSRecursiveLock()
    private static let transient = unsafeBitCast(-1, to: sqlite3_destructor_type.self)
    private static let columns = "id, category, started_at, ended_at, time_zone, deleted, updated_at"

    init(path: String) throws {
        guard sqlite3_open(path, &db) == SQLITE_OK else { throw Failure(errorDescription: "Could not open \(path)") }
        sqlite3_busy_timeout(db, 5000)
        try run("PRAGMA journal_mode = WAL")
        try run("PRAGMA synchronous = NORMAL")
        try run("""
        CREATE TABLE IF NOT EXISTS entries (
          id TEXT PRIMARY KEY, category TEXT NOT NULL, started_at INTEGER NOT NULL, ended_at INTEGER,
          time_zone TEXT NOT NULL, deleted INTEGER NOT NULL, updated_at INTEGER NOT NULL, unsynced INTEGER NOT NULL
        )
        """)
        try run("CREATE INDEX IF NOT EXISTS entries_started ON entries(started_at)")
        try run("CREATE INDEX IF NOT EXISTS entries_running ON entries(started_at) WHERE ended_at IS NULL AND deleted = 0")
        try run("CREATE INDEX IF NOT EXISTS entries_unsynced ON entries(id) WHERE unsynced = 1")
        try run("CREATE TABLE IF NOT EXISTS sync (rev INTEGER NOT NULL)")
        try run("INSERT INTO sync SELECT 0 WHERE NOT EXISTS (SELECT 1 FROM sync)")
    }

    deinit { sqlite3_close(db) }

    // MARK: - Reading

    func running() throws -> Entry? { try runningEntries().last }

    func entries(from: Date, to: Date) throws -> [Entry] {
        try select(
            "WHERE deleted = 0 AND started_at < ? AND (ended_at IS NULL OR ended_at > ?) ORDER BY started_at, id",
            [to.unixMs, from.unixMs]
        )
    }

    // MARK: - Changing

    @discardableResult
    func start(_ category: WorkCategory, at time: Date = Date()) throws -> Entry {
        let entry = Entry(category: category, startedAt: time)
        try transaction {
            try stop(at: time)
            try save(entry)
        }
        return entry
    }

    func stop(at time: Date = Date()) throws {
        try transaction {
            for var entry in try runningEntries() {
                entry.endedAt = max(time, entry.startedAt)
                try save(entry)
            }
        }
    }

    func delete(_ entry: Entry) throws {
        var entry = entry
        entry.deleted = true
        try save(entry)
    }

    /// Adds the entry, or replaces the one with the same id.
    func save(_ entry: Entry, now: Date = Date()) throws {
        try transaction {
            // Always newer than the version it replaces, even when this Mac's
            // clock runs behind the device that wrote that version.
            let previous = try select("WHERE id = ?", [entry.id]).first?.updatedAt.unixMs ?? 0
            var entry = entry
            entry.updatedAt = Date(unixMs: max(now.unixMs, previous + 1))
            try write(entry, unsynced: true)
        }
    }

    // MARK: - Syncing

    func rev() throws -> Int64 {
        var rev: Int64 = 0
        try query("SELECT rev FROM sync") { rev = sqlite3_column_int64($0, 0) }
        return rev
    }

    func unsynced(limit: Int) throws -> [Entry] {
        try select("WHERE unsynced = 1 LIMIT ?", [Int64(limit)])
    }

    /// The cloud always returns what a device just sent, or the newer version
    /// that beat it, so applying the answer is also what clears `unsynced`.
    func apply(_ entries: [Entry], rev: Int64) throws {
        try transaction {
            for entry in entries { try write(entry, unsynced: false) }
            try run("UPDATE sync SET rev = ?", [rev])
        }
    }

    /// The cloud has less history than this Mac, so send everything again.
    func resendEverything() throws {
        try transaction {
            try run("UPDATE entries SET unsynced = 1")
            try run("UPDATE sync SET rev = 0")
        }
    }

    /// Two devices can each start a timer while offline. Keeps the latest and
    /// ends the others where the next one starts. Returns true if it did.
    func endOverlappingTimers() throws -> Bool {
        var changed = false
        try transaction {
            let running = try runningEntries()
            for (var entry, next) in zip(running, running.dropFirst()) {
                entry.endedAt = next.startedAt
                try save(entry)
                changed = true
            }
        }
        return changed
    }

    // MARK: - SQLite

    private var depth = 0

    private func runningEntries() throws -> [Entry] {
        try select("WHERE ended_at IS NULL AND deleted = 0 ORDER BY started_at, id")
    }

    private func write(_ e: Entry, unsynced: Bool) throws {
        try run(
            """
            INSERT INTO entries VALUES (?, ?, ?, ?, ?, ?, ?, ?)
            ON CONFLICT(id) DO UPDATE SET
              category = excluded.category, started_at = excluded.started_at, ended_at = excluded.ended_at,
              time_zone = excluded.time_zone, deleted = excluded.deleted, updated_at = excluded.updated_at,
              unsynced = excluded.unsynced
            WHERE excluded.updated_at >= entries.updated_at
            """,
            [e.id, e.category, e.startedAt.unixMs, e.endedAt?.unixMs, e.timeZone, Int64(e.deleted ? 1 : 0), e.updatedAt.unixMs, Int64(unsynced ? 1 : 0)]
        )
    }

    /// Nested calls join the outer transaction.
    private func transaction(_ body: () throws -> Void) throws {
        lock.lock()
        defer { lock.unlock() }
        if depth > 0 { return try body() }
        try run("BEGIN IMMEDIATE")
        depth += 1
        defer { depth -= 1 }
        do {
            try body()
            try run("COMMIT")
        } catch {
            sqlite3_exec(db, "ROLLBACK", nil, nil, nil)
            throw error
        }
    }

    private func run(_ sql: String, _ values: [Any?] = []) throws { try query(sql, values) { _ in } }

    private func select(_ clause: String, _ values: [Any?] = []) throws -> [Entry] {
        var result: [Entry] = []
        try query("SELECT \(Self.columns) FROM entries \(clause)", values) { row in
            func text(_ i: Int32) -> String { String(cString: sqlite3_column_text(row, i)) }
            func date(_ i: Int32) -> Date { Date(unixMs: sqlite3_column_int64(row, i)) }
            result.append(Entry(
                id: text(0), category: text(1), startedAt: date(2),
                endedAt: sqlite3_column_type(row, 3) == SQLITE_NULL ? nil : date(3),
                timeZone: text(4), deleted: sqlite3_column_int64(row, 5) == 1, updatedAt: date(6)
            ))
        }
        return result
    }

    private func query(_ sql: String, _ values: [Any?] = [], row: (OpaquePointer?) -> Void) throws {
        lock.lock()
        defer { lock.unlock() }
        var stmt: OpaquePointer?
        defer { sqlite3_finalize(stmt) }
        guard sqlite3_prepare_v2(db, sql, -1, &stmt, nil) == SQLITE_OK else { throw lastError() }
        for (i, value) in values.enumerated() {
            if let number = value as? Int64 {
                sqlite3_bind_int64(stmt, Int32(i + 1), number)
            } else if let text = value as? String {
                sqlite3_bind_text(stmt, Int32(i + 1), text, -1, Self.transient)
            }
        }
        while true {
            switch sqlite3_step(stmt) {
            case SQLITE_ROW: row(stmt)
            case SQLITE_DONE: return
            default: throw lastError()
            }
        }
    }

    private func lastError() -> Failure { Failure(errorDescription: String(cString: sqlite3_errmsg(db))) }
}
