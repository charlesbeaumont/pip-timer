import Foundation

final class TimeTracker {
    static let minimumSessionSeconds: TimeInterval = 30
    static let heartbeatIntervalSeconds: TimeInterval = 10

    private let store: EntryStore
    private let defaults = UserDefaults.standard
    private var heartbeat: Timer?

    /// The running timer, wherever it was started.
    private(set) var active: Entry?

    /// Set when Pip died while its own timer ran, until the user says what to
    /// do with the time since. Ending the timer before that ends it here.
    private(set) var lastAliveBeforeCrash: Date?

    var onChange: (() -> Void)?
    var onEdit: (() -> Void)?
    var onError: ((Error) -> Void)?

    init(store: EntryStore) {
        self.store = store
        refresh()
        if startedHere, let active {
            lastAliveBeforeCrash = defaults.object(forKey: Defaults.lastAliveAt) as? Date ?? active.startedAt
        }
    }

    /// Only the device that started a timer asks about idle time, sleep and crashes.
    var startedHere: Bool { active != nil && active?.id == defaults.string(forKey: Defaults.ownTimer) }

    var lastCategory: WorkCategory? {
        defaults.string(forKey: Defaults.lastCategory).flatMap(WorkCategory.init)
    }

    // MARK: - Timer

    func start(_ category: WorkCategory) {
        if active?.category == category.rawValue, lastAliveBeforeCrash == nil { return }
        edit {
            try end(at: lastAliveBeforeCrash ?? Date(), keepShort: lastAliveBeforeCrash != nil)
            let entry = try store.start(category)
            defaults.set(entry.id, forKey: Defaults.ownTimer)
            defaults.set(category.rawValue, forKey: Defaults.lastCategory)
            startHeartbeat()
        }
    }

    func stop() {
        edit { try end(at: lastAliveBeforeCrash ?? Date(), keepShort: lastAliveBeforeCrash != nil) }
    }

    /// Ends the timer at a moment the user picked, so it is kept however short.
    func stop(at time: Date) {
        edit { try end(at: time, keepShort: true) }
    }

    func stopAndResume(at time: Date) {
        let category = active?.workCategory
        stop(at: time)
        if let category { start(category) }
    }

    func keepTracking() {
        guard lastAliveBeforeCrash != nil else { return }
        startHeartbeat()
        onChange?()
    }

    /// A timer from another device keeps running, and an unanswered crash is asked about again.
    func stopBeforeQuit() {
        if startedHere, lastAliveBeforeCrash == nil { stop() }
    }

    private func end(at time: Date, keepShort: Bool) throws {
        guard let active else { return }
        let duration = time.timeIntervalSince(active.startedAt)
        if duration <= 0 || (!keepShort && duration < Self.minimumSessionSeconds) {
            try store.delete(active)
        } else {
            try store.stop(at: time)
        }
    }

    // MARK: - Entries

    /// Finished entries that started on this day, by the clock of the place they were recorded.
    func entries(on day: Date) -> [Entry] {
        let wanted = Calendar.current.dateComponents([.year, .month, .day], from: day)
        let start = Calendar.current.startOfDay(for: day)
        return read(from: start.addingTimeInterval(-86400), to: start.addingTimeInterval(2 * 86400)).filter {
            $0.endedAt != nil && $0.calendar.dateComponents([.year, .month, .day], from: $0.startedAt) == wanted
        }
    }

    func save(_ entry: Entry) { edit { try store.save(entry) } }
    func delete(_ entry: Entry) { edit { try store.delete(entry) } }

    /// Time per category in the current day, week or month, including the running timer.
    func totals(for period: Calendar.Component, now: Date = Date()) -> [WorkCategory: TimeInterval] {
        guard let range = Calendar.current.dateInterval(of: period, for: now) else { return [:] }
        var totals: [WorkCategory: TimeInterval] = [:]
        for entry in read(from: range.start.addingTimeInterval(-86400), to: range.end.addingTimeInterval(86400)) {
            guard let category = entry.workCategory else { continue }
            let from = max(entry.startedAt, range.start.sameClock(in: entry.calendar))
            let to = min(entry.endedAt ?? now, range.end.sameClock(in: entry.calendar))
            if to > from { totals[category, default: 0] += to.timeIntervalSince(from) }
        }
        return totals
    }

    // MARK: - State

    /// Reads the timer again after a change here, on another device, or in another Pip process.
    func refresh() {
        do { active = try store.running() } catch { report(error) }
        if !startedHere { stopHeartbeat() }
        onChange?()
    }

    private func read(from: Date, to: Date) -> [Entry] {
        do { return try store.entries(from: from, to: to) } catch {
            report(error)
            return []
        }
    }

    private func edit(_ change: () throws -> Void) {
        do { try change() } catch { report(error) }
        refresh()
        onEdit?()
    }

    private func report(_ error: Error) {
        NSLog("[Pip] storage error: \(error.localizedDescription)")
        onError?(error)
    }

    private func startHeartbeat() {
        heartbeat?.invalidate()
        lastAliveBeforeCrash = nil
        defaults.set(Date(), forKey: Defaults.lastAliveAt)
        let timer = Timer(timeInterval: Self.heartbeatIntervalSeconds, repeats: true) { [defaults] _ in
            defaults.set(Date(), forKey: Defaults.lastAliveAt)
        }
        RunLoop.main.add(timer, forMode: .common)
        heartbeat = timer
    }

    private func stopHeartbeat() {
        heartbeat?.invalidate()
        heartbeat = nil
        lastAliveBeforeCrash = nil
        defaults.removeObject(forKey: Defaults.ownTimer)
        defaults.removeObject(forKey: Defaults.lastAliveAt)
    }

    // MARK: - Formatting

    private static let timeFormatter: DateFormatter = {
        let f = DateFormatter()
        f.dateFormat = "HH:mm"
        return f
    }()

    static func timeString(_ date: Date) -> String {
        timeFormatter.string(from: date)
    }

    static func durationString(_ seconds: TimeInterval) -> String {
        let total = max(0, Int(seconds))
        return String(format: "%d:%02d", total / 3600, (total % 3600) / 60)
    }
}
