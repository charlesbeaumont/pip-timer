import AppKit
import UserNotifications

// Drives the real menu actions, prompt answers and editor against a throwaway
// database. Run with scripts/test-app.sh, which gives it its own bundle id.

final class FakeResponse: UNNotificationResponse {
    static var action = ""
    override var actionIdentifier: String { Self.action }
}

let defaults = UserDefaults.standard
let bundleId = Bundle.main.bundleIdentifier!
let dir = ProcessInfo.processInfo.environment["PIP_TEST_DIR"]!
var failures = 0
var run = 0

func expect(_ ok: Bool, _ what: String) {
    print(ok ? "  ok    \(what)" : "  FAIL  \(what)")
    if !ok { failures += 1 }
}

let now = Date()
func ago(_ minutes: Double) -> Date { now.addingTimeInterval(-minutes * 60) }
func near(_ a: Date?, _ b: Date) -> Bool { a.map { abs($0.timeIntervalSince(b)) < 3 } ?? false }

func newStore() throws -> EntryStore {
    run += 1
    defaults.removePersistentDomain(forName: bundleId)
    return try EntryStore(path: "\(dir)/app-\(run).sqlite")
}

func launch(_ store: EntryStore) -> AppDelegate {
    let app = AppDelegate(store: store)
    app.statusItem = NSStatusBar.system.statusItem(withLength: 20)
    app.tracker.onChange = { app.trackerChanged() }
    app.tracker.onError = { fatalError("\($0)") }
    return app
}

/// A timer this Mac started a while ago. `crashed` leaves it as a killed Pip would.
func running(_ category: WorkCategory, since: Date, crashedAt: Date? = nil) throws -> (EntryStore, AppDelegate) {
    let store = try newStore()
    let entry = try store.start(category, at: since)
    defaults.set(entry.id, forKey: Defaults.ownTimer)
    if let crashedAt { defaults.set(crashedAt, forKey: Defaults.lastAliveAt) }
    let app = launch(store)
    if crashedAt == nil { app.tracker.keepTracking() }
    return (store, app)
}

func pick(_ app: AppDelegate, _ category: WorkCategory) {
    let item = NSMenuItem()
    item.tag = WorkCategory.allCases.firstIndex(of: category)!
    app.menuStartTracking(item)
}

func prompt(_ app: AppDelegate, gap: Date) {
    app.promptEntryId = app.tracker.active?.id
    app.gapStartTime = gap
    app.idleNotificationVisible = true
}

func answer(_ app: AppDelegate, _ action: String) {
    FakeResponse.action = action
    let response = class_createInstance(FakeResponse.self, 0) as! FakeResponse
    app.userNotificationCenter(UNUserNotificationCenter.current(), didReceive: response, withCompletionHandler: {})
}

func all(_ store: EntryStore) throws -> [Entry] { try store.entries(from: .distantPast, to: .distantFuture) }

_ = NSApplication.shared

print("Tracking")
do {
    let store = try newStore(), app = launch(store)
    pick(app, .maker)
    pick(app, .manager)
    expect(try all(store).map(\.category) == ["manager"], "a switch within 30 seconds leaves no entry")
    app.menuStopTracking()
    expect(try all(store).isEmpty && app.tracker.active == nil, "nor does a quick stop")
}
do {
    let (store, app) = try running(.maker, since: ago(60))
    pick(app, .maker)
    expect(try all(store).count == 1, "picking the running category changes nothing")
    pick(app, .reactive)
    let entries = try all(store)
    expect(near(entries[0].endedAt, now) && entries[1].endedAt == nil && app.tracker.active?.category == "reactive", "a switch ends one and starts the other")
}

print("Prompts")
for action in [AppDelegate.actionStopAtGap, AppDelegate.actionContinue, AppDelegate.actionStopAndResume] {
    let (store, app) = try running(.maker, since: ago(60))
    prompt(app, gap: ago(20))
    answer(app, action)
    let entries = try all(store)
    switch action {
    case AppDelegate.actionStopAtGap: expect(near(entries[0].endedAt, ago(20)) && app.tracker.active == nil, "idle, stop: ends when you left")
    case AppDelegate.actionContinue: expect(entries.count == 1 && app.tracker.active != nil, "idle, continue: keeps running")
    default: expect(near(entries[0].endedAt, ago(20)) && near(app.tracker.active?.startedAt, now), "idle, resume: leaves the gap out")
    }
}
do {
    let (store, app) = try running(.maker, since: ago(60))
    prompt(app, gap: ago(20))
    pick(app, .manager)
    answer(app, AppDelegate.actionStopAtGap)
    expect(try app.tracker.active?.category == "manager" && all(store).count == 2, "an old prompt cannot end a new timer")
}

print("After a crash")
for action in [AppDelegate.actionStopAtGap, AppDelegate.actionContinue, AppDelegate.actionStopAndResume] {
    let (store, app) = try running(.maker, since: ago(60), crashedAt: ago(20))
    prompt(app, gap: app.tracker.lastAliveBeforeCrash!)
    answer(app, action)
    let first = try all(store)[0]
    expect(action == AppDelegate.actionContinue ? first.endedAt == nil : near(first.endedAt, ago(20)), "answer \(action)")
}
do {
    let (store, app) = try running(.maker, since: ago(60), crashedAt: ago(20))
    pick(app, .learning)
    let entries = try all(store)
    expect(near(entries[0].endedAt, ago(20)) && app.tracker.active?.category == "learning", "starting without answering saves the time up to the crash")
}
do {
    let (_, app) = try running(.maker, since: ago(60), crashedAt: ago(20))
    app.tracker.stopBeforeQuit()
    expect(app.tracker.active != nil, "quitting without answering keeps the question for next time")
}

print("A timer from another device")
do {
    let store = try newStore()
    try store.start(.maker, at: ago(60))
    let app = launch(store)
    app.presentIdleNotification(idleSeconds: 600)
    expect(app.tracker.active != nil && !app.tracker.startedHere && app.tracker.lastAliveBeforeCrash == nil, "shows, without being taken for a crash")
    app.tracker.stopBeforeQuit()
    expect(app.tracker.active != nil, "keeps running when Pip quits here")
    app.menuStopTracking()
    expect(try near(all(store)[0].endedAt, now), "can be stopped here")
}
do {
    let (store, app) = try running(.maker, since: ago(60))
    prompt(app, gap: ago(20))
    try store.stop(at: ago(5))
    app.tracker.refresh()
    expect(app.tracker.active == nil && app.promptEntryId == nil && defaults.string(forKey: Defaults.ownTimer) == nil, "stopping it elsewhere clears it and its prompt here")
}

print("Totals")
let cal = Calendar.current
let noon = cal.date(bySettingHour: 12, minute: 0, second: 0, of: now)!
do {
    let store = try newStore(), app = launch(store)
    let midnight = cal.startOfDay(for: now)
    app.tracker.save(Entry(category: .maker, startedAt: midnight.addingTimeInterval(-3600), endedAt: midnight.addingTimeInterval(1800)))
    app.tracker.save(Entry(category: .manager, startedAt: noon.addingTimeInterval(-3600), endedAt: nil))
    let today = app.tracker.totals(for: .day, now: noon)
    expect(today[.maker] == 1800, "an entry across midnight counts for the part in today")
    expect(today[.manager] == 3600, "the running timer counts")
    let yesterday = cal.date(byAdding: .day, value: -1, to: now)!
    expect(app.tracker.entries(on: yesterday).count == 1 && app.tracker.entries(on: now).isEmpty, "the editor shows it on the day it started")

    var abroad = Entry(category: .learning, startedAt: noon, endedAt: noon)
    let other = TimeZone(secondsFromGMT: cal.timeZone.secondsFromGMT() + 9 * 3600)!
    abroad.timeZone = other.identifier
    abroad.startedAt = cal.date(bySettingHour: 1, minute: 0, second: 0, of: now)!.sameClock(in: abroad.calendar)
    abroad.endedAt = abroad.startedAt.addingTimeInterval(3600)
    app.tracker.save(abroad)
    expect(app.tracker.totals(for: .day, now: noon)[.learning] == 3600 && app.tracker.entries(on: now).map(\.id) == [abroad.id], "01:00 abroad stays on its own day")
}

print("Editing")
do {
    let evening = cal.date(bySettingHour: 22, minute: 0, second: 40, of: now)!
    let e = Entry(category: .maker, startedAt: evening, endedAt: evening.addingTimeInterval(3600))
    let c = cal.dateComponents([.hour, .minute, .second], from: e.edited(category: .maker, startMinute: 22 * 60, endMinute: 60)?.endedAt ?? now)
    expect(c.hour == 1 && c.minute == 0, "22:00 to 01:00 runs into the next day")
    expect(e.edited(category: .maker, startMinute: 22 * 60, endMinute: 21 * 60) == nil, "22:00 to 21:00 is refused")
    let recolored = e.edited(category: .learning, startMinute: 22 * 60, endMinute: 23 * 60)
    expect(recolored?.startedAt == e.startedAt && recolored?.endedAt == e.endedAt, "changing the category keeps the exact times")
    let forgotten = Entry(category: .maker, startedAt: evening, endedAt: evening.addingTimeInterval(40 * 3600))
    expect(forgotten.edited(category: .learning, startMinute: 22 * 60, endMinute: 14 * 60)?.endedAt == forgotten.endedAt, "a timer forgotten for days keeps its end too")
    expect(forgotten.edited(category: .maker, startMinute: 22 * 60, endMinute: 23 * 60).map { $0.endedAt!.timeIntervalSince($0.startedAt) < 3600 } == true, "and can be cut back")
}

if let shots = ProcessInfo.processInfo.environment["PIP_TEST_SHOTS"] {
    let store = try newStore(), app = launch(store)
    for (category, start, end) in [(WorkCategory.maker, 9.0, 10.5), (.reactive, 10.5, 11.0), (.manager, 11.0, 12.0)] {
        app.tracker.save(Entry(category: category, startedAt: cal.startOfDay(for: now).addingTimeInterval(start * 3600), endedAt: cal.startOfDay(for: now).addingTimeInterval(end * 3600)))
    }
    func shoot(_ window: NSWindow, _ name: String) {
        let view = window.contentView!
        window.appearance = NSAppearance(named: .aqua)
        window.layoutIfNeeded()
        let rep = view.bitmapImageRepForCachingDisplay(in: view.bounds)!
        view.cacheDisplay(in: view.bounds, to: rep)
        try? rep.representation(using: .png, properties: [:])?.write(to: URL(fileURLWithPath: "\(shots)/\(name).png"))
    }
    app.editEntriesWindow.present()
    let table = app.editEntriesWindow.window!.contentView!.firstTable!
    table.selectRowIndexes([1], byExtendingSelection: false)
    shoot(app.editEntriesWindow.window!, "edit")
    app.syncWindow.present()
    shoot(app.syncWindow.window!, "sync")
    app.buildMenu()
    func titles(_ menu: NSMenu, _ indent: String) {
        for item in menu.items {
            print(indent + (item.isSeparatorItem ? "---" : (item.attributedTitle?.string ?? item.title)))
            if let sub = item.submenu, !sub.title.contains("threshold") { titles(sub, indent + "    ") }
        }
    }
    titles(app.menu, "        ")
}

extension NSView {
    var firstTable: NSTableView? { self as? NSTableView ?? subviews.lazy.compactMap(\.firstTable).first }
}

defaults.removePersistentDomain(forName: bundleId)
print(failures == 0 ? "\nAll passed" : "\n\(failures) failed")
exit(failures == 0 ? 0 : 1)
