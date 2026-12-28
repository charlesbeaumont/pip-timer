import AppKit

let app = NSApplication.shared
do {
    let folder = URL.applicationSupportDirectory.appendingPathComponent("Pip", isDirectory: true)
    try FileManager.default.createDirectory(at: folder, withIntermediateDirectories: true)
    let delegate = AppDelegate(store: try EntryStore(path: folder.appendingPathComponent("pip.sqlite").path))
    app.delegate = delegate
    app.run()
} catch {
    NSAlert(error: error).runModal()
}
