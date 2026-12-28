import AppKit
import ServiceManagement
import UserNotifications

enum RecoveryKind {
    case idle, sleep, crash
}

final class AppDelegate: NSObject, NSApplicationDelegate, NSMenuDelegate, UNUserNotificationCenterDelegate {
    var statusItem: NSStatusItem!
    let standup = TimerController()
    let tracker: TimeTracker
    let sync: BackgroundSync
    let idleWatcher = IdleWatcher()
    var tick: Timer?
    var menu = NSMenu()
    var gapStartTime: Date?
    var promptEntryId: String?
    var idleNotificationVisible = false
    var sleepStartedAt: Date?
    private var menuIsOpen = false
    lazy var addEntryWindow: AddEntryWindow = {
        let w = AddEntryWindow()
        w.onAdd = { [weak self] category, start, end in
            self?.tracker.save(Entry(category: category, startedAt: start, endedAt: end))
        }
        return w
    }()
    lazy var editEntriesWindow = EditEntriesWindow(tracker: tracker)
    lazy var syncWindow = SyncWindow(sync: sync)

    init(store: EntryStore) {
        tracker = TimeTracker(store: store)
        sync = BackgroundSync(store: store)
        super.init()
    }

    func applicationDidFinishLaunching(_ notification: Notification) {
        statusItem = NSStatusBar.system.statusItem(withLength: NSStatusItem.variableLength)
        statusItem.autosaveName = "PipStatusItem"
        statusItem.isVisible = true
        if let button = statusItem.button {
            button.target = self
            button.action = #selector(handleClick(_:))
            button.sendAction(on: [.leftMouseUp, .rightMouseUp])
        }

        menu.delegate = self
        buildMenu()

        tracker.onChange = { [weak self] in self?.trackerChanged() }
        tracker.onEdit = { [weak self] in
            self?.sync.syncNow()
            StateSync.broadcast()
        }
        tracker.onError = { error in
            DispatchQueue.main.async { NSAlert(error: error).runModal() }
        }
        sync.onSynced = { [weak self] in
            self?.tracker.refresh()
            self?.syncWindow.update()
        }
        sync.start()

        NSWorkspace.shared.notificationCenter.addObserver(self, selector: #selector(handleWake), name: NSWorkspace.didWakeNotification, object: nil)
        NSWorkspace.shared.notificationCenter.addObserver(self, selector: #selector(handleSleep), name: NSWorkspace.willSleepNotification, object: nil)

        setupNotifications()
        idleWatcher.onIdleCrossed = { [weak self] idle in self?.presentIdleNotification(idleSeconds: idle) }
        // Intentionally no onIdleCleared handler — when the user comes back, the
        // notification needs to STAY VISIBLE so they can decide what to do about
        // the elapsed idle time. The IdleWatcher resets its own latch internally,
        // and we guard against duplicate notifications via idleNotificationVisible.
        idleWatcher.onBreakCrossed = { [weak self] idle in self?.handleBreakDetected(idleSeconds: idle) }
        idleWatcher.onBreakCleared = { [weak self] idle in self?.handleBreakCleared(idleSeconds: idle) }
        idleWatcher.start()

        tick = Timer(timeInterval: 1.0, repeats: true) { [weak self] _ in self?.updateDisplay() }
        RunLoop.main.add(tick!, forMode: .common)
        updateDisplay()

        // Cross-process state sync: when another Pip instance changes state,
        // refresh our in-memory caches and redraw.
        StateSync.observe { [weak self] in
            guard let self = self else { return }
            self.standup.refreshFromDefaults()
            self.tracker.refresh()
            // Idle watcher's poll interval is derived from thresholdSeconds at
            // start time; if another process changed it, restart so we pick up
            // the new interval. The thresholds themselves are read live so no
            // in-memory cache to refresh.
            self.idleWatcher.stop()
            self.idleWatcher.start()
            self.updateDisplay()
        }

        // Our own timer still running at launch means the previous Pip never got
        // to quit. Ask what to do with the time. Defer slightly so notification authorization
        // has a chance to settle.
        if tracker.lastAliveBeforeCrash != nil {
            DispatchQueue.main.asyncAfter(deadline: .now() + 0.5) { [weak self] in
                self?.presentCrashRecovery()
            }
        }
    }

    func applicationShouldTerminate(_ sender: NSApplication) -> NSApplication.TerminateReply {
        tracker.stopBeforeQuit()
        idleWatcher.stop()
        guard sync.config != nil else { return .terminateNow }
        Task { @MainActor in
            await sync.finish(within: 2)
            sender.reply(toApplicationShouldTerminate: true)
        }
        return .terminateLater
    }

    func trackerChanged() {
        if let promptEntryId, promptEntryId != tracker.active?.id { dismissIdleNotification() }
        updateDisplay()
        editEntriesWindow.reloadIfVisible()
        if menuIsOpen { buildMenu() }
    }

    @objc private func handleClick(_ sender: Any?) {
        statusItem.menu = menu
        statusItem.button?.performClick(nil)
        statusItem.menu = nil
    }

    @objc private func handleWake() {
        NSLog("[Pip.wake] handleWake fired; priorSleep=\(sleepStartedAt?.description ?? "nil")")
        let priorSleep = sleepStartedAt
        sleepStartedAt = nil
        standup.reset()
        if let sleepStart = priorSleep, tracker.startedHere {
            let gap = Date().timeIntervalSince(sleepStart)
            let threshold = TimeInterval(idleWatcher.thresholdSeconds)
            if gap >= threshold {
                presentSleepRecovery(sleepStart: sleepStart)
            }
            // gap < threshold → silently resume; tracker.active was never cleared.
        }
        sync.syncNow()
        updateDisplay()
    }

    @objc private func handleSleep() {
        // Don't stop the tracker here — that's the old behavior that lost time
        // on lid-close. Just record when sleep started; handleWake decides
        // whether to silently resume or prompt the user.
        NSLog("[Pip.sleep] handleSleep fired at \(Date())")
        sleepStartedAt = Date()
        updateDisplay()
    }

    private func handleBreakDetected(idleSeconds: TimeInterval) {
        NSLog("[Pip.break] handleBreakDetected idleSeconds=\(Int(idleSeconds))")
        standup.reset()
        updateDisplay()
    }

    private func handleBreakCleared(idleSeconds: TimeInterval) {
        // User returned after being idle past the break threshold. Reset the
        // standup so the ring reflects the current sitting session, not the
        // moment they walked away. Without this the standup would still read
        // (gap minus break-threshold) when they come back.
        NSLog("[Pip.break] handleBreakCleared (user returned), resetting standup")
        standup.reset()
        updateDisplay()
    }

    func updateDisplay() {
        guard let button = statusItem.button else { return }
        let standupColor = standup.colorState.color
        let categoryColor = tracker.active.map { $0.workCategory?.color ?? .systemGray }
        button.image = StatusItemRenderer.ringOutlineImage(standup: standupColor, category: categoryColor)
        button.imagePosition = .imageLeading
        button.imageHugsTitle = true
        button.setAccessibilityLabel("Pip")
        button.font = NSFont.monospacedDigitSystemFont(ofSize: NSFont.systemFontSize, weight: .regular)
        if let active = tracker.active {
            let elapsed = Date().timeIntervalSince(active.startedAt)
            button.title = " " + TimerController.formatElapsed(elapsed)
            button.toolTip = "Tracking \(active.displayName)"
        } else {
            button.title = " " + TimerController.formatElapsed(standup.elapsed)
            button.toolTip = "Pip — open menu to track or reset"
        }
    }

    func menuWillOpen(_ menu: NSMenu) {
        menuIsOpen = true
        buildMenu()
        sync.syncNow()
    }

    func menuDidClose(_ menu: NSMenu) {
        menuIsOpen = false
    }

    // MARK: - Menu actions

    @objc func menuResetStandup() {
        standup.reset()
        updateDisplay()
    }

    @objc func menuAddEntry() {
        addEntryWindow.presentWithDefaults(lastCategory: tracker.lastCategory)
    }

    @objc func menuEditEntries() {
        editEntriesWindow.present()
    }

    @objc func menuSync() {
        syncWindow.present()
    }

    @objc func menuPickInterval(_ sender: NSMenuItem) {
        standup.intervalSeconds = sender.tag
        updateDisplay()
    }

    @objc func menuPickIdleThreshold(_ sender: NSMenuItem) {
        idleWatcher.setThreshold(sender.tag)
        idleWatcher.stop()
        idleWatcher.start()
    }

    @objc func menuPickBreakThreshold(_ sender: NSMenuItem) {
        idleWatcher.setBreakThreshold(sender.tag)
    }

    @objc func menuStartTracking(_ sender: NSMenuItem) {
        tracker.start(WorkCategory.allCases[sender.tag])
    }

    @objc func menuStartLastCategory() {
        if let category = tracker.lastCategory { tracker.start(category) }
    }

    @objc func menuStopTracking() {
        tracker.stop()
    }

    @objc func menuToggleLaunchAtLogin() {
        let service = SMAppService.mainApp
        do {
            if service.status == .enabled {
                try service.unregister()
            } else {
                try service.register()
            }
        } catch {
            let alert = NSAlert(error: error)
            alert.runModal()
        }
    }

    @objc func menuAbout() {
        let info = Bundle.main.infoDictionary ?? [:]
        let name = info["CFBundleName"] as? String ?? "Pip"
        let version = info["CFBundleShortVersionString"] as? String ?? "1.0"
        let alert = NSAlert()
        alert.messageText = name
        alert.informativeText = "Version \(version)\n\nAmbient standup reminder + simple time tracking across Maker / Manager / Reactive / Learning."
        alert.addButton(withTitle: "OK")
        alert.runModal()
    }

    @objc func menuQuit() {
        NSApp.terminate(nil)
    }
}
