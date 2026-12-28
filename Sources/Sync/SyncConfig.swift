import Foundation
import Security

struct SyncConfig: Codable, Equatable {
    let url: URL
    let token: String

    /// One line that connects another device: the address, `#`, the token.
    var code: String { "\(url.absoluteString)#\(token)" }
}

extension SyncConfig {
    init?(code: String) {
        let parts = code.trimmingCharacters(in: .whitespacesAndNewlines).split(separator: "#", maxSplits: 1)
        guard parts.count == 2, let url = URL(string: String(parts[0])), url.scheme == "https", url.host != nil else { return nil }
        self.init(url: url, token: String(parts[1]))
    }

    private static let item: [String: Any] = [
        kSecClass as String: kSecClassGenericPassword,
        kSecAttrService as String: "com.charlesbeaumont.Pip.sync",
        kSecAttrAccount as String: "sync",
    ]

    /// Can wait for the user to allow Keychain access, so never call it on the main thread.
    static func load() -> SyncConfig? {
        var query = item
        query[kSecReturnData as String] = true
        var result: AnyObject?
        guard SecItemCopyMatching(query as CFDictionary, &result) == errSecSuccess, let data = result as? Data else { return nil }
        return try? JSONDecoder().decode(SyncConfig.self, from: data)
    }

    func save() throws {
        let data = try JSONEncoder().encode(self)
        var status = SecItemUpdate(Self.item as CFDictionary, [kSecValueData as String: data] as CFDictionary)
        if status == errSecItemNotFound {
            var new = Self.item
            new[kSecValueData as String] = data
            new[kSecAttrLabel as String] = "Pip sync"
            status = SecItemAdd(new as CFDictionary, nil)
        }
        guard status == errSecSuccess else { throw NSError(domain: NSOSStatusErrorDomain, code: Int(status)) }
    }

    static func remove() { SecItemDelete(item as CFDictionary) }
}
