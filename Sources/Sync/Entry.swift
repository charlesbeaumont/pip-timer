import Foundation

/// One tracked stretch of time. Without `endedAt` its timer is still running.
struct Entry: Codable, Equatable {
    let id: String
    var category: String
    var startedAt: Date
    var endedAt: Date?
    var timeZone: String
    var deleted = false
    var updatedAt: Date

    init(category: WorkCategory, startedAt: Date, endedAt: Date? = nil) {
        id = UUID().uuidString.lowercased()
        self.category = category.rawValue
        self.startedAt = Date(unixMs: startedAt.unixMs)
        self.endedAt = endedAt.map { Date(unixMs: $0.unixMs) }
        timeZone = TimeZone.current.identifier
        updatedAt = Date(unixMs: 0)
    }

    init(id: String, category: String, startedAt: Date, endedAt: Date?, timeZone: String, deleted: Bool, updatedAt: Date) {
        self.id = id
        self.category = category
        self.startedAt = startedAt
        self.endedAt = endedAt
        self.timeZone = timeZone
        self.deleted = deleted
        self.updatedAt = updatedAt
    }
}

extension Date {
    var unixMs: Int64 { Int64((timeIntervalSince1970 * 1000).rounded()) }
    init(unixMs: Int64) { self.init(timeIntervalSince1970: TimeInterval(unixMs) / 1000) }
}
