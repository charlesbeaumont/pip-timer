import AppKit

final class EditEntriesWindow: NSWindowController, NSTableViewDataSource, NSTableViewDelegate {
    private let tracker: TimeTracker

    private let prevButton = NSButton()
    private let nextButton = NSButton()
    private let dateButton = NSButton()
    private let datePopover = NSPopover()
    private let calendarPicker = NSDatePicker()
    private var selectedDate = Date()

    private let tableView = NSTableView()
    private let trackingLabel = NSTextField(labelWithString: "")
    private let categorySegmented: NSSegmentedControl
    private let startPicker = NSDatePicker()
    private let endPicker = NSDatePicker()
    private let durationField = NSTextField(string: "")
    private let statusLabel = NSTextField(labelWithString: "")
    private let deleteButton = NSButton()
    private let addButton = NSButton()

    private var entries: [Entry] = []
    private var editing: Entry?
    private var applyTimer: Timer?
    private var isApplyingEdit = false
    private var isReloading = false

    init(tracker: TimeTracker) {
        self.tracker = tracker
        categorySegmented = NSSegmentedControl(
            labels: WorkCategory.allCases.map { $0.displayName },
            trackingMode: .selectOne,
            target: nil,
            action: nil
        )
        let window = NSWindow(
            contentRect: NSRect(x: 0, y: 0, width: 470, height: 400),
            styleMask: [.titled, .closable],
            backing: .buffered,
            defer: false
        )
        window.title = "Edit entries"
        window.isReleasedWhenClosed = false
        super.init(window: window)
        setupUI()
    }

    required init?(coder: NSCoder) { fatalError("init(coder:) is not supported") }

    func present() {
        selectedDate = Date()
        dayChanged()
        NSApp.activate(ignoringOtherApps: true)
        window?.center()
        showWindow(nil)
    }

    func reloadIfVisible() {
        guard window?.isVisible == true else { return }
        reload()
    }

    private func reload() {
        let hadPendingEdit = applyTimer?.isValid == true
        let before = editing
        isReloading = true
        entries = tracker.entries(on: selectedDate)
        tableView.reloadData()
        if let i = entries.firstIndex(where: { $0.id == before?.id }) {
            tableView.selectRowIndexes(IndexSet(integer: i), byExtendingSelection: false)
            editing = entries[i]
        } else {
            tableView.deselectAll(nil)
            editing = nil
            applyTimer?.invalidate()
        }
        isReloading = false
        updateTrackingLabel()
        // Reloading the pickers while the user types would throw away their input.
        if let editing, editing != before, !isApplyingEdit, !hadPendingEdit { loadForm(editing) } else { updateFormState() }
    }

    private func select(_ entry: Entry) {
        editing = entry
        reload()
        if let editing { loadForm(editing) }
    }

    // MARK: - Day navigation

    private func dayChanged() {
        flushPendingEdit()
        dateButton.title = AddEntryWindow.dayLabel(for: selectedDate)
        nextButton.isEnabled = !Calendar.current.isDateInToday(selectedDate)
        editing = nil
        reload()
    }

    @objc private func prevDay() { step(-1) }
    @objc private func nextDay() { step(1) }

    private func step(_ delta: Int) {
        selectedDate = Calendar.current.date(byAdding: .day, value: delta, to: selectedDate) ?? selectedDate
        dayChanged()
    }

    @objc private func showDatePopover() {
        calendarPicker.dateValue = selectedDate
        datePopover.show(relativeTo: dateButton.bounds, of: dateButton, preferredEdge: .maxY)
    }

    @objc private func calendarPickerChanged() {
        selectedDate = calendarPicker.dateValue
        dayChanged()
    }

    // MARK: - Live editing

    @objc private func formChanged() {
        updateDerived()
        guard editing != nil else { return }
        applyTimer?.invalidate()
        applyTimer = Timer.scheduledTimer(withTimeInterval: 0.35, repeats: false) { [weak self] _ in
            self?.applyEdit()
        }
    }

    @objc private func durationEdited() {
        guard let minutes = parsedDurationMinutes(), minutes > 0 else {
            updateDerived()
            return
        }
        setPicker(endPicker, minutes: minute(from: startPicker) + minutes)
        formChanged()
    }

    private func applyEdit() {
        applyTimer?.invalidate()
        guard let updated = formEntry(), updated != editing else { return }
        isApplyingEdit = true
        tracker.save(updated)
        isApplyingEdit = false
    }

    private func flushPendingEdit() {
        if applyTimer?.isValid == true { applyEdit() }
    }

    @objc private func addTapped() {
        flushPendingEdit()
        let day = Calendar.current.startOfDay(for: selectedDate)
        let start = min(entries.compactMap(\.endedAt).max() ?? day.addingTimeInterval(9 * 3600), day.addingTimeInterval(23.5 * 3600))
        let entry = Entry(category: formCategory() ?? tracker.lastCategory ?? .maker, startedAt: start, endedAt: start.addingTimeInterval(1800))
        tracker.save(entry)
        select(entry)
        window?.makeFirstResponder(startPicker)
    }

    @objc private func deleteTapped() {
        applyTimer?.invalidate()
        if let editing { tracker.delete(editing) }
    }

    // MARK: - Form <-> Entry

    private func loadForm(_ e: Entry) {
        categorySegmented.selectedSegment = e.workCategory.flatMap(WorkCategory.allCases.firstIndex(of:)) ?? -1
        setPicker(startPicker, minutes: e.minuteOfDay(e.startedAt))
        setPicker(endPicker, minutes: e.minuteOfDay(e.endedAt ?? e.startedAt))
        updateFormState()
    }

    private func formCategory() -> WorkCategory? {
        let segment = categorySegmented.selectedSegment
        return WorkCategory.allCases.indices.contains(segment) ? WorkCategory.allCases[segment] : nil
    }

    private func formEntry() -> Entry? {
        guard let editing, let category = formCategory() else { return nil }
        return editing.edited(category: category, startMinute: minute(from: startPicker), endMinute: minute(from: endPicker))
    }

    private func minute(from picker: NSDatePicker) -> Int {
        let c = Calendar.current.dateComponents([.hour, .minute], from: picker.dateValue)
        return (c.hour ?? 0) * 60 + (c.minute ?? 0)
    }

    private func setPicker(_ picker: NSDatePicker, minutes: Int) {
        let cal = Calendar.current
        let base = cal.startOfDay(for: Date())
        let m = minutes % (24 * 60)
        picker.dateValue = cal.date(bySettingHour: m / 60, minute: m % 60, second: 0, of: base) ?? base
    }

    private func parsedDurationMinutes() -> Int? {
        let s = durationField.stringValue.trimmingCharacters(in: .whitespaces)
        if s.contains(":") {
            let parts = s.split(separator: ":")
            guard parts.count == 2, let h = Int(parts[0]), let m = Int(parts[1]), h >= 0, (0...59).contains(m) else { return nil }
            return h * 60 + m
        }
        return Int(s)
    }

    private func updateFormState() {
        for control in [categorySegmented, startPicker, endPicker, durationField] as [NSControl] {
            control.isEnabled = editing != nil
        }
        deleteButton.isEnabled = editing != nil
        updateDerived()
    }

    private func updateDerived() {
        let result = formEntry()
        if durationField.currentEditor() == nil {
            durationField.stringValue = result.map(Self.durationText) ?? ""
        }
        if editing == nil {
            statusLabel.stringValue = entries.isEmpty
                ? "No entries — press + to add one"
                : "Select an entry to edit it, changes save as you type"
            statusLabel.textColor = .tertiaryLabelColor
        } else if result == nil {
            statusLabel.stringValue = "End must be after start — not saved"
            statusLabel.textColor = .systemRed
        } else if hasOverlap() {
            statusLabel.stringValue = "Entries overlap"
            statusLabel.textColor = .systemOrange
        } else {
            statusLabel.stringValue = ""
        }
    }

    private func hasOverlap() -> Bool {
        zip(entries, entries.dropFirst()).contains { $0.endedAt! > $1.startedAt }
    }

    private func updateTrackingLabel() {
        if Calendar.current.isDateInToday(selectedDate), let active = tracker.active {
            trackingLabel.stringValue = "Tracking \(active.displayName) since \(TimeTracker.timeString(active.startedAt)) — stop the tracker to edit it"
            trackingLabel.isHidden = false
        } else {
            trackingLabel.isHidden = true
        }
    }

    private static func durationText(_ e: Entry) -> String {
        // Between the minutes shown, so 09:00–09:30 never reads as 0:29.
        func minute(_ date: Date) -> Double { (date.timeIntervalSince1970 / 60).rounded(.down) }
        return TimeTracker.durationString((minute(e.endedAt!) - minute(e.startedAt)) * 60)
    }

    private static func rowText(_ e: Entry) -> String {
        func clock(_ date: Date) -> String { String(format: "%02d:%02d", e.minuteOfDay(date) / 60, e.minuteOfDay(date) % 60) }
        return "\(clock(e.startedAt))–\(clock(e.endedAt!)) (\(durationText(e))) \(e.displayName)"
    }

    // MARK: - Table

    func numberOfRows(in tableView: NSTableView) -> Int { entries.count }

    func tableView(_ tableView: NSTableView, viewFor tableColumn: NSTableColumn?, row: Int) -> NSView? {
        let label = NSTextField(labelWithString: Self.rowText(entries[row]))
        label.font = .monospacedDigitSystemFont(ofSize: NSFont.systemFontSize, weight: .regular)
        label.lineBreakMode = .byTruncatingTail
        return label
    }

    func tableViewSelectionDidChange(_ notification: Notification) {
        guard !isReloading else { return }
        let row = tableView.selectedRow
        let chosen = entries.indices.contains(row) ? entries[row] : nil
        flushPendingEdit()
        if let chosen {
            select(entries.first { $0.id == chosen.id } ?? chosen)
        } else {
            editing = nil
            updateFormState()
        }
    }

    // MARK: - UI setup

    private func setupUI() {
        let navButtons: [(NSButton, String, String, Selector)] = [
            (prevButton, "chevron.left", "Previous day", #selector(prevDay)),
            (nextButton, "chevron.right", "Next day", #selector(nextDay)),
        ]
        for (button, symbol, description, action) in navButtons {
            button.image = NSImage(systemSymbolName: symbol, accessibilityDescription: description)
            button.bezelStyle = .rounded
            button.target = self
            button.action = action
        }

        dateButton.bezelStyle = .rounded
        dateButton.target = self
        dateButton.action = #selector(showDatePopover)
        dateButton.setContentHuggingPriority(NSLayoutConstraint.Priority(1), for: .horizontal)

        calendarPicker.datePickerStyle = .clockAndCalendar
        calendarPicker.datePickerElements = [.yearMonthDay]
        calendarPicker.maxDate = Date()
        calendarPicker.target = self
        calendarPicker.action = #selector(calendarPickerChanged)
        let popoverContainer = NSView()
        popoverContainer.addSubview(calendarPicker)
        calendarPicker.translatesAutoresizingMaskIntoConstraints = false
        NSLayoutConstraint.activate([
            calendarPicker.topAnchor.constraint(equalTo: popoverContainer.topAnchor, constant: 12),
            calendarPicker.leadingAnchor.constraint(equalTo: popoverContainer.leadingAnchor, constant: 12),
            calendarPicker.trailingAnchor.constraint(equalTo: popoverContainer.trailingAnchor, constant: -12),
            calendarPicker.bottomAnchor.constraint(equalTo: popoverContainer.bottomAnchor, constant: -12),
        ])
        let popoverVC = NSViewController()
        popoverVC.view = popoverContainer
        datePopover.contentViewController = popoverVC
        datePopover.behavior = .transient

        let navRow = NSStackView(views: [prevButton, dateButton, nextButton])
        navRow.orientation = .horizontal
        navRow.spacing = 8

        let column = NSTableColumn(identifier: NSUserInterfaceItemIdentifier("entry"))
        tableView.addTableColumn(column)
        tableView.headerView = nil
        tableView.rowHeight = 20
        tableView.style = .inset
        tableView.dataSource = self
        tableView.delegate = self
        let scroll = NSScrollView()
        scroll.hasVerticalScroller = true
        scroll.borderType = .bezelBorder
        scroll.documentView = tableView
        scroll.translatesAutoresizingMaskIntoConstraints = false
        scroll.heightAnchor.constraint(greaterThanOrEqualToConstant: 160).isActive = true
        scroll.setContentHuggingPriority(NSLayoutConstraint.Priority(1), for: .vertical)

        trackingLabel.font = .systemFont(ofSize: NSFont.smallSystemFontSize)
        trackingLabel.textColor = .secondaryLabelColor
        trackingLabel.lineBreakMode = .byTruncatingTail

        categorySegmented.segmentStyle = .rounded
        categorySegmented.target = self
        categorySegmented.action = #selector(formChanged)

        for picker in [startPicker, endPicker] {
            picker.datePickerStyle = .textFieldAndStepper
            picker.datePickerElements = [.hourMinute]
            picker.target = self
            picker.action = #selector(formChanged)
        }
        durationField.font = .monospacedDigitSystemFont(ofSize: NSFont.systemFontSize, weight: .regular)
        durationField.alignment = .center
        durationField.placeholderString = "h:mm"
        durationField.target = self
        durationField.action = #selector(durationEdited)
        (durationField.cell as? NSTextFieldCell)?.sendsActionOnEndEditing = true
        durationField.translatesAutoresizingMaskIntoConstraints = false
        durationField.widthAnchor.constraint(equalToConstant: 56).isActive = true

        let toLabel = NSTextField(labelWithString: "–")
        toLabel.textColor = .secondaryLabelColor
        let equalsLabel = NSTextField(labelWithString: "=")
        equalsLabel.textColor = .secondaryLabelColor
        let timeRow = NSStackView(views: [startPicker, toLabel, endPicker, equalsLabel, durationField])
        timeRow.orientation = .horizontal
        timeRow.spacing = 8

        let grid = NSGridView(views: [
            [formLabel("Category"), categorySegmented],
            [formLabel("Time"),     timeRow],
        ])
        grid.column(at: 0).xPlacement = .trailing
        grid.column(at: 0).width = 70
        grid.rowAlignment = .firstBaseline
        grid.columnSpacing = 12
        grid.rowSpacing = 10
        grid.setContentHuggingPriority(.required, for: .vertical)

        statusLabel.font = .systemFont(ofSize: NSFont.smallSystemFontSize)
        statusLabel.lineBreakMode = .byTruncatingTail
        statusLabel.translatesAutoresizingMaskIntoConstraints = false
        statusLabel.heightAnchor.constraint(equalToConstant: 14).isActive = true

        deleteButton.image = NSImage(systemSymbolName: "minus", accessibilityDescription: "Delete entry")
        deleteButton.target = self
        deleteButton.action = #selector(deleteTapped)
        addButton.image = NSImage(systemSymbolName: "plus", accessibilityDescription: "Add entry")
        addButton.target = self
        addButton.action = #selector(addTapped)
        for button in [deleteButton, addButton] {
            button.bezelStyle = .rounded
            button.translatesAutoresizingMaskIntoConstraints = false
            button.widthAnchor.constraint(equalToConstant: 36).isActive = true
        }

        let buttonRow = NSStackView()
        buttonRow.orientation = .horizontal
        buttonRow.spacing = 8
        buttonRow.addView(addButton, in: .leading)
        buttonRow.addView(deleteButton, in: .leading)

        let main = NSStackView(views: [navRow, scroll, trackingLabel, grid, statusLabel, buttonRow])
        main.orientation = .vertical
        main.spacing = 10
        main.alignment = .leading
        main.edgeInsets = NSEdgeInsets(top: 16, left: 24, bottom: 14, right: 24)
        main.translatesAutoresizingMaskIntoConstraints = false

        let host = NSView()
        host.addSubview(main)
        NSLayoutConstraint.activate([
            main.topAnchor.constraint(equalTo: host.topAnchor),
            main.leadingAnchor.constraint(equalTo: host.leadingAnchor),
            main.trailingAnchor.constraint(equalTo: host.trailingAnchor),
            main.bottomAnchor.constraint(equalTo: host.bottomAnchor),
            navRow.leadingAnchor.constraint(equalTo: main.leadingAnchor, constant: 24),
            navRow.trailingAnchor.constraint(equalTo: main.trailingAnchor, constant: -24),
            scroll.leadingAnchor.constraint(equalTo: main.leadingAnchor, constant: 24),
            scroll.trailingAnchor.constraint(equalTo: main.trailingAnchor, constant: -24),
            buttonRow.leadingAnchor.constraint(equalTo: main.leadingAnchor, constant: 24),
        ])
        window?.contentView = host

        let chain: [NSControl] = [prevButton, dateButton, nextButton, categorySegmented, startPicker, endPicker, durationField, addButton, deleteButton]
        chain.forEach { $0.refusesFirstResponder = false }
        for (i, view) in chain.enumerated() {
            view.nextKeyView = chain[(i + 1) % chain.count]
        }
        window?.initialFirstResponder = prevButton
    }

    private func formLabel(_ text: String) -> NSTextField {
        let l = NSTextField(labelWithString: text)
        l.font = NSFont.systemFont(ofSize: NSFont.systemFontSize)
        l.textColor = .secondaryLabelColor
        return l
    }
}
