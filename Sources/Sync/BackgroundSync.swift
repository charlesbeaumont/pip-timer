import Foundation

/// Decides when to sync. Nothing in the UI waits for it. Main thread only.
final class BackgroundSync {
    static let pollSeconds: TimeInterval = 60

    private let store: EntryStore
    private var client: SyncClient?
    private var poll: Timer?
    private var current: Task<Void, Never>?
    private var again = false

    private(set) var lastSyncedAt: Date?
    private(set) var problem: String?
    var config: SyncConfig? { client?.config }
    var onSynced: (() -> Void)?

    init(store: EntryStore) {
        self.store = store
    }

    func start() {
        Task { @MainActor in
            guard let saved = await Task.detached(operation: { SyncConfig.load() }).value, client == nil else { return }
            client = SyncClient(config: saved, store: store)
            syncNow()
        }
        let timer = Timer(timeInterval: Self.pollSeconds, repeats: true) { [weak self] _ in
            self?.syncNow()
        }
        timer.tolerance = 5
        RunLoop.main.add(timer, forMode: .common)
        poll = timer
    }

    func syncNow() {
        guard client != nil else { return }
        if current != nil {
            again = true
            return
        }
        current = Task { @MainActor in
            repeat {
                again = false
                await syncOnce()
            } while again
            current = nil
        }
    }

    /// Checks the code by syncing everything with it before it is saved.
    @MainActor func connect(_ config: SyncConfig) async throws {
        await current?.value
        let candidate = SyncClient(config: config, store: store)
        try store.resendEverything()
        try await candidate.sync()
        try await Task.detached { try config.save() }.value
        client = candidate
        lastSyncedAt = Date()
        problem = nil
        onSynced?()
    }

    func disconnect() {
        client = nil
        lastSyncedAt = nil
        problem = nil
        Task.detached { SyncConfig.remove() }
    }

    /// Gives the last change a moment to leave this Mac.
    @MainActor func finish(within seconds: Double) async {
        syncNow()
        guard let current else { return }
        await withTaskGroup(of: Void.self) { group in
            group.addTask { await current.value }
            group.addTask { try? await Task.sleep(nanoseconds: UInt64(seconds * 1e9)) }
            await group.next()
            // The group waits for its children, so the sync itself has to stop too.
            current.cancel()
            group.cancelAll()
        }
    }

    @MainActor private func syncOnce() async {
        guard let client else { return }
        do {
            try await client.sync()
            lastSyncedAt = Date()
            problem = nil
        } catch {
            NSLog("[Pip.sync] \(error.localizedDescription)")
            // Being offline is normal and solves itself.
            problem = error is URLError ? nil : error.localizedDescription
        }
        onSynced?()
    }
}
