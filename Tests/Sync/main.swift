import AppKit

// Several devices syncing through a real local Worker, and how fast the parts
// the UI waits for are. Run with scripts/test-sync.sh.

let env = ProcessInfo.processInfo.environment
let config = SyncConfig(url: URL(string: env["PIP_TEST_URL"]!)!, token: env["PIP_TEST_TOKEN"]!)
let dir = env["PIP_TEST_DIR"]!
var failures = 0

func expect(_ ok: Bool, _ what: String) {
    print(ok ? "  ok    \(what)" : "  FAIL  \(what)")
    if !ok { failures += 1 }
}

final class Device {
    let store: EntryStore
    let client: SyncClient
    init(_ name: String, token: String = config.token) throws {
        store = try EntryStore(path: "\(dir)/\(name).sqlite")
        client = SyncClient(config: SyncConfig(url: config.url, token: token), store: store)
    }
    func sync() async throws { try await client.sync() }
    func all() throws -> [Entry] { try store.entries(from: .distantPast, to: .distantFuture) }
    func entry(_ id: String) throws -> Entry? { try all().first { $0.id == id } }
    func edit(_ id: String, now: Date = Date(), _ change: (inout Entry) -> Void) throws {
        var e = try entry(id)!
        change(&e)
        try store.save(e, now: now)
    }
}

let nine = Date(unixMs: 1_798_444_800_000)
func at(_ minutes: Double) -> Date { nine.addingTimeInterval(minutes * 60) }
func tick() async throws { try await Task.sleep(nanoseconds: 3_000_000) }

let a = try Device("a"), b = try Device("b")

print("A running timer")
let first = try a.store.start(.maker, at: at(0))
try await a.sync(); try await b.sync()
expect(try b.store.running()?.id == first.id, "shows on the other device")
try b.store.stop(at: at(30))
try await b.sync(); try await a.sync()
expect(try a.store.running() == nil && a.entry(first.id)?.endedAt == at(30), "can be stopped there")
let second = try a.store.start(.manager, at: at(31))
try await a.sync(); try await b.sync()
try b.store.start(.learning, at: at(45))
try await b.sync(); try await a.sync()
expect(try a.entry(second.id)?.endedAt == at(45) && a.store.running()?.category == "learning", "switching there ends it here")
try a.store.stop(at: at(50))
try await a.sync(); try await b.sync()

print("Last edit wins")
try a.edit(first.id) { $0.category = "reactive" }
try await tick()
try b.edit(first.id) { $0.endedAt = at(25) }
try await b.sync(); try await a.sync(); try await b.sync()
expect(try a.entry(first.id)?.endedAt == at(25) && a.entry(first.id)?.category == "maker", "the later edit replaces the earlier one")
expect(try a.all() == b.all(), "devices agree")

print("An older offline edit that syncs late")
try a.edit(first.id) { $0.category = "learning" }
try await tick()
let other = Entry(category: .maker, startedAt: at(60), endedAt: at(70))
try b.store.save(other)
try await b.sync()
try await a.sync(); try await b.sync()
expect(try b.entry(first.id)?.category == "learning", "still reaches a device that synced in between")

print("Delete")
try a.store.delete(other)
try await a.sync(); try await b.sync()
expect(try b.entry(other.id) == nil, "reaches the other device")

print("A clock running an hour behind")
try b.edit(first.id, now: Date().addingTimeInterval(-3600)) { $0.category = "manager" }
try await b.sync(); try await a.sync()
expect(try a.entry(first.id)?.category == "manager", "its edit still counts")

print("Two timers started offline")
let one = try a.store.start(.maker, at: at(80)), two = try b.store.start(.reactive, at: at(90))
for d in [a, b, a] { try await d.sync() }
expect(try a.entry(one.id)?.endedAt == at(90) && a.store.running()?.id == two.id && a.all() == b.all(), "the later one keeps running, the earlier one ends there")
try a.store.stop(at: at(95))
try await a.sync(); try await b.sync()

print("An edit made while a sync is under way")
try a.edit(first.id) { $0.endedAt = at(20) }
async let running: Void = a.sync()
try a.edit(first.id) { $0.endedAt = at(21) }
try await running
try await a.sync(); try await b.sync()
expect(try a.entry(first.id)?.endedAt == at(21) && b.entry(first.id)?.endedAt == at(21), "is not lost")

print("Two devices writing at once")
let before = try a.all().count
try await withThrowingTaskGroup(of: Void.self) { group in
    for (d, offset) in [(a, 200.0), (b, 200.5)] {
        group.addTask {
            for i in 0..<20 {
                let start = nine.addingTimeInterval((offset + Double(i)) * 60)
                try d.store.save(Entry(category: .maker, startedAt: start, endedAt: start.addingTimeInterval(10)))
                try await d.sync()
            }
        }
    }
    try await group.waitForAll()
}
try await a.sync(); try await b.sync()
expect(try a.all().count == before + 40 && a.all() == b.all(), "all 40 new entries reach both (\(before) before)")

print("Wrong token")
do {
    try await Device("stranger", token: "wrong").sync()
    expect(false, "is refused")
} catch let failure as SyncClient.HTTPFailure {
    expect(failure.status == 401, "is refused")
}

print("An emptied cloud database")
let wipe = Process()
wipe.executableURL = URL(fileURLWithPath: "/bin/sh")
wipe.arguments = ["-c", env["PIP_TEST_WIPE"]!]
wipe.standardOutput = FileHandle.nullDevice
wipe.standardError = FileHandle.nullDevice
try wipe.run()
wipe.waitUntilExit()
let fresh = try Device("fresh")
try await fresh.sync()
expect(try fresh.all().isEmpty, "is empty")
try await a.sync(); try await fresh.sync()
expect(try fresh.all() == a.all(), "is filled again by any device")

// MARK: - Speed

func measure(_ what: String, runs: Int = 200, limit: Double, _ body: () throws -> Void) rethrows {
    var times: [Double] = []
    for _ in 0..<runs {
        let began = DispatchTime.now().uptimeNanoseconds
        try body()
        times.append(Double(DispatchTime.now().uptimeNanoseconds - began) / 1e6)
    }
    times.sort()
    let typical = times[runs / 2], slow = times[runs * 95 / 100]
    expect(slow < limit, String(format: "%@: typically %.2f ms, slowest 5%% from %.2f ms, worst %.2f ms", what, typical, slow, times[runs - 1]))
}

print("Speed with ten years of entries (36,500)")
let big = try Device("big")
let tenYearsAgo = Date().addingTimeInterval(-3650 * 86400)
try big.store.apply((0..<36_500).map { i in
    let start = tenYearsAgo.addingTimeInterval(Double(i) * 8640)
    return Entry(
        id: "old-\(i)", category: WorkCategory.allCases[i % 4].rawValue, startedAt: Date(unixMs: start.unixMs),
        endedAt: Date(unixMs: start.unixMs + 3_600_000), timeZone: "Europe/Amsterdam", deleted: false, updatedAt: Date(unixMs: start.unixMs)
    )
}, rev: 0)
let month = Calendar.current.dateInterval(of: .month, for: Date())!
try measure("click a category, saved and icon redrawn", limit: 16) {
    let category = WorkCategory.allCases.randomElement()!
    try big.store.start(category)
    let running = try big.store.running()
    _ = StatusItemRenderer.ringOutlineImage(standup: .systemGreen, category: WorkCategory(rawValue: running!.category)!.color)
}
try measure("read this month for the totals", limit: 16) { _ = try big.store.entries(from: month.start, to: month.end) }

var trips: [Double] = []
for i in 0..<50 {
    try a.store.save(Entry(category: .maker, startedAt: at(Double(500 + i)), endedAt: at(Double(501 + i))))
    let began = Date()
    try await a.sync()
    trips.append(Date().timeIntervalSince(began) * 1000)
}
print(String(format: "        send one change to a Worker on this Mac: typically %.1f ms", trips.sorted()[25]))

print(failures == 0 ? "\nAll passed" : "\n\(failures) failed")
exit(failures == 0 ? 0 : 1)
