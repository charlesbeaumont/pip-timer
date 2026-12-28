import Foundation

extension Entry {
    /// Longest an end before the start is read as "the next day" instead of a typing mistake.
    private static let longestNight: TimeInterval = 12 * 3600

    var workCategory: WorkCategory? { WorkCategory(rawValue: category) }
    var displayName: String { workCategory?.displayName ?? category.capitalized }

    var calendar: Calendar {
        var calendar = Calendar.current
        calendar.timeZone = TimeZone(identifier: timeZone) ?? .current
        return calendar
    }

    func minuteOfDay(_ date: Date) -> Int {
        let c = calendar.dateComponents([.hour, .minute], from: date)
        return (c.hour ?? 0) * 60 + (c.minute ?? 0)
    }

    /// Applies what the editor shows, in whole minutes. A time the user did not
    /// touch keeps its seconds and its day. Nil when it would end before it starts.
    func edited(category: WorkCategory, startMinute: Int, endMinute: Int) -> Entry? {
        guard let endedAt else { return nil }
        var entry = self
        entry.category = category.rawValue
        if startMinute != minuteOfDay(startedAt) {
            entry.startedAt = time(startMinute, onDayOf: startedAt)
        }
        if endMinute != minuteOfDay(endedAt) {
            var end = time(endMinute, onDayOf: entry.startedAt)
            if end <= entry.startedAt {
                end = calendar.date(byAdding: .day, value: 1, to: end) ?? end
                guard endMinute == 0 || end.timeIntervalSince(entry.startedAt) <= Self.longestNight else { return nil }
            }
            entry.endedAt = end
        }
        return entry.endedAt! > entry.startedAt ? entry : nil
    }

    private func time(_ minute: Int, onDayOf date: Date) -> Date {
        calendar.date(bySettingHour: minute / 60, minute: minute % 60, second: 0, of: date) ?? date
    }
}

extension Date {
    /// The moment another place's clock shows what the clock here shows now.
    func sameClock(in other: Calendar) -> Date {
        other.date(from: Calendar.current.dateComponents([.year, .month, .day, .hour, .minute, .second], from: self)) ?? self
    }
}
