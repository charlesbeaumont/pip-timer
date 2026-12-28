import Foundation

/// Sends local edits to the Worker in cloud/sync-worker and takes in remote
/// ones, in one request. Safe to interrupt and repeat at any point.
struct SyncClient {
    struct HTTPFailure: LocalizedError {
        let status: Int
        var errorDescription: String? { status == 401 ? "The sync token was not accepted" : "Sync failed (HTTP \(status))" }
    }

    private struct Request: Encodable {
        let since: Int64
        let entries: [Entry]
    }

    private struct Response: Decodable {
        let rev: Int64
        let entries: [Entry]
    }

    private static let batchSize = 200

    let config: SyncConfig
    let store: EntryStore

    func sync() async throws {
        while true {
            let since = try store.rev()
            let mine = try store.unsynced(limit: Self.batchSize)
            let answer = try await send(Request(since: since, entries: mine))
            if answer.rev < since {
                try store.resendEverything()
                continue
            }
            try store.apply(answer.entries, rev: answer.rev)
            let endedTimers = try store.endOverlappingTimers()
            if mine.count < Self.batchSize && !endedTimers { return }
        }
    }

    private func send(_ body: Request) async throws -> Response {
        let encoder = JSONEncoder()
        encoder.dateEncodingStrategy = .custom { date, encoder in
            var container = encoder.singleValueContainer()
            try container.encode(date.unixMs)
        }
        var request = URLRequest(url: config.url.appendingPathComponent("sync"), timeoutInterval: 15)
        request.httpMethod = "POST"
        request.httpBody = try encoder.encode(body)
        request.setValue("Bearer \(config.token)", forHTTPHeaderField: "Authorization")
        request.setValue("application/json", forHTTPHeaderField: "Content-Type")
        let (data, response) = try await URLSession.shared.data(for: request)
        let status = (response as? HTTPURLResponse)?.statusCode ?? 0
        guard (200..<300).contains(status) else { throw HTTPFailure(status: status) }
        let decoder = JSONDecoder()
        decoder.dateDecodingStrategy = .custom { Date(unixMs: try $0.singleValueContainer().decode(Int64.self)) }
        return try decoder.decode(Response.self, from: data)
    }
}
