import AppKit

/// Connects this Mac with a code copied from another one. Pip has no Edit menu,
/// so ⌘V would not work in a text field; the button reads the clipboard instead.
final class SyncWindow: NSWindowController {
    private let sync: BackgroundSync
    private let statusLabel = NSTextField(wrappingLabelWithString: "")
    private let mainButton = NSButton()
    private let disconnectButton = NSButton()

    init(sync: BackgroundSync) {
        self.sync = sync
        let window = NSWindow(
            contentRect: NSRect(x: 0, y: 0, width: 360, height: 130),
            styleMask: [.titled, .closable],
            backing: .buffered,
            defer: false
        )
        window.title = "Sync"
        window.isReleasedWhenClosed = false
        super.init(window: window)
        setupUI()
    }

    required init?(coder: NSCoder) { fatalError("init(coder:) is not supported") }

    func present() {
        update()
        NSApp.activate(ignoringOtherApps: true)
        window?.center()
        showWindow(nil)
    }

    func update() {
        if let config = sync.config {
            let time = sync.lastSyncedAt.map { "Last synced at \(TimeTracker.timeString($0))." } ?? "Not synced yet."
            show(sync.problem ?? "Connected to \(config.url.host ?? config.url.absoluteString). \(time)")
            mainButton.title = "Copy Code for Another Mac"
        } else {
            show("Not connected. Choose Copy Code on a Mac that is connected, then paste it here.")
            mainButton.title = "Paste Code"
        }
        disconnectButton.isHidden = sync.config == nil
    }

    private func show(_ text: String) { statusLabel.stringValue = text }

    @objc private func mainTapped() {
        if let config = sync.config { copy(config) } else { paste() }
    }

    private func copy(_ config: SyncConfig) {
        let item = NSPasteboardItem()
        item.setString(config.code, forType: .string)
        // Asks clipboard managers not to keep it.
        item.setString("", forType: NSPasteboard.PasteboardType("org.nspasteboard.ConcealedType"))
        NSPasteboard.general.clearContents()
        NSPasteboard.general.writeObjects([item])
        show("Copied. The code gives access to all your entries, so treat it like a password.")
    }

    private func paste() {
        guard let config = NSPasteboard.general.string(forType: .string).flatMap(SyncConfig.init(code:)) else {
            show("The clipboard has no Pip code. Copy it on a connected Mac first.")
            return
        }
        mainButton.isEnabled = false
        show("Connecting…")
        Task {
            defer { mainButton.isEnabled = true }
            do {
                try await sync.connect(config)
                update()
            } catch {
                show("Could not connect: \(error.localizedDescription)")
            }
        }
    }

    @objc private func disconnectTapped() {
        sync.disconnect()
        update()
    }

    private func setupUI() {
        mainButton.bezelStyle = .rounded
        mainButton.keyEquivalent = "\r"
        mainButton.target = self
        mainButton.action = #selector(mainTapped)
        disconnectButton.title = "Disconnect"
        disconnectButton.bezelStyle = .rounded
        disconnectButton.target = self
        disconnectButton.action = #selector(disconnectTapped)

        let buttons = NSStackView()
        buttons.addView(disconnectButton, in: .trailing)
        buttons.addView(mainButton, in: .trailing)
        let main = NSStackView(views: [statusLabel, buttons])
        main.orientation = .vertical
        main.alignment = .leading
        main.spacing = 16
        main.edgeInsets = NSEdgeInsets(top: 20, left: 24, bottom: 20, right: 24)
        main.translatesAutoresizingMaskIntoConstraints = false
        let host = NSView()
        host.addSubview(main)
        NSLayoutConstraint.activate([
            main.topAnchor.constraint(equalTo: host.topAnchor),
            main.leadingAnchor.constraint(equalTo: host.leadingAnchor),
            main.trailingAnchor.constraint(equalTo: host.trailingAnchor),
            main.bottomAnchor.constraint(equalTo: host.bottomAnchor),
            main.widthAnchor.constraint(equalToConstant: 360),
            statusLabel.widthAnchor.constraint(equalToConstant: 312),
            statusLabel.heightAnchor.constraint(greaterThanOrEqualToConstant: 34),
            buttons.trailingAnchor.constraint(equalTo: main.trailingAnchor, constant: -24),
        ])
        window?.contentView = host
    }
}
