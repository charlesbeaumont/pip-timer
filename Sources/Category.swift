import AppKit

enum WorkCategory: String, CaseIterable, Codable {
    case maker, manager, reactive, learning

    var displayName: String {
        switch self {
        case .maker:    return "Maker"
        case .manager:  return "Manager"
        case .reactive: return "Reactive"
        case .learning: return "Learning"
        }
    }

    var color: NSColor {
        switch self {
        case .maker:    return .chigusa
        case .manager:  return .fujinezumi
        case .reactive: return .cyohsyun
        case .learning: return .sabiseiji
        }
    }

    var symbolName: String {
        switch self {
        case .maker:    return "hammer.fill"
        case .manager:  return "person.2.fill"
        case .reactive: return "tray.fill"
        case .learning: return "book.fill"
        }
    }
}
