import Chau7Core
import CryptoKit
import Foundation
import os

nonisolated struct TerminalCursor: Codable, Equatable, Sendable {
    let stream: UUID
    let offset: UInt64

    func advanced(by count: Int) -> TerminalCursor? {
        let (end, overflow) = offset.addingReportingOverflow(UInt64(count))
        return overflow ? nil : TerminalCursor(stream: stream, offset: end)
    }
}

/// Inside encryption, before the optional OUTPUT timing envelope.
nonisolated struct PositionedTerminalBytes {
    static let flag: UInt8 = 0x04
    let delta: Bool
    let cursor: TerminalCursor
    let bytes: Data

    init?(_ data: Data) {
        guard data.count >= 25, let kind = data.first, kind <= 1 else { return nil }
        delta = kind == 1
        cursor = data.withUnsafeBytes { raw in
            TerminalCursor(
                stream: UUID(uuid: raw.loadUnaligned(fromByteOffset: 1, as: uuid_t.self)),
                offset: UInt64(littleEndian: raw.loadUnaligned(fromByteOffset: 17, as: UInt64.self))
            )
        }
        bytes = Data(data.dropFirst(25))
    }
}

/// Additive JSON fields are ignored by previous Mac releases.
struct TerminalReady: Encodable {
    let sessionID: String
    enum Keys: String, CodingKey { case resume = "terminal_resume" }

    func encode(to encoder: Encoder) throws {
        try RemoteSessionReadyPayload(sessionID: sessionID).encode(to: encoder)
        var fields = encoder.container(keyedBy: Keys.self)
        try fields.encode(true, forKey: .resume)
    }
}

struct TerminalSubscription: Encodable {
    let tab: UInt32
    let viewport: RemoteTerminalViewport?
    let subscribe: Bool
    let resume: TerminalCursor?
    enum Keys: String, CodingKey { case subscribe, resume }

    func encode(to encoder: Encoder) throws {
        if let viewport {
            try viewport.encode(to: encoder)
        } else {
            try RemoteTabSwitchPayload(tabID: tab).encode(to: encoder)
        }
        var fields = encoder.container(keyedBy: Keys.self)
        try fields.encode(subscribe, forKey: .subscribe)
        try fields.encodeIfPresent(resume, forKey: .resume)
    }
}

nonisolated enum TerminalRetention: Int, CaseIterable, Sendable {
    case off = 0
    case hour = 1
    case day = 24
    case week = 168

    static let preference = "terminalHistoryHours"
    var label: String {
        switch self {
        case .off: "Off"
        case .hour: "1 hour"
        case .day: "1 day"
        case .week: "7 days"
        }
    }
}

nonisolated struct TerminalArchive: Codable, Sendable {
    struct Entry: Codable, Sendable {
        let tab: RemoteTabDescriptor
        let transcript: Data
        var text: String { String(decoding: transcript, as: UTF8.self) }
        let grid: Data?
        let partial: Data
        let cursor: TerminalCursor?
        let updated: Date
    }

    static let limit = 8
    static let gridLimit = 800_000
    let entries: [Entry]

    func retained(_ retention: TerminalRetention, now: Date) -> TerminalArchive {
        var seen = Set<UInt32>()
        let valid = entries.filter {
            let age = now.timeIntervalSince($0.updated)
            return age >= 0 && age < Double(retention.rawValue * 3600)
                && $0.tab.tabID != 0 && seen.insert($0.tab.tabID).inserted
                && ($0.grid?.count ?? 0) <= Self.gridLimit
                && $0.partial.count <= 3 && $0.transcript.count <= RemoteOutputTuning.maxRetainedBytes + 3
        }
        return TerminalArchive(entries: Array(valid.prefix(Self.limit)))
    }
}

/// Serialized saves prevent a delayed write from recreating a forgotten Mac's
/// file. A missing, locked or invalid cache never blocks the live connection.
nonisolated struct TerminalHistoryFile: Sendable {
    private static let queue = DispatchQueue(label: "ch7.terminal-history", qos: .utility)
    private static let log = Logger(subsystem: "ch7", category: "TerminalHistory")
    private static let maxBytes = 2_500_000
    let url: URL
    private let key: SymmetricKey

    init(deviceKey: Data, peer: String, url: URL = URL.cachesDirectory.appendingPathComponent("terminal-v1.bin")) {
        self.url = url
        key = HKDF<SHA256>.deriveKey(
            inputKeyMaterial: SymmetricKey(data: deviceKey),
            salt: Data("Chau7/terminal-cache/v1".utf8),
            info: Data(peer.utf8), outputByteCount: 32
        )
    }

    func write(_ archive: TerminalArchive) throws {
        let encoded = try PropertyListEncoder().encode(archive)
        guard encoded.count + 28 <= Self.maxBytes,
              let data = try AES.GCM.seal(encoded, using: key).combined else {
            throw CocoaError(.fileWriteOutOfSpace)
        }
        try data.write(to: url, options: [.atomic, .completeFileProtection])
    }

    func read(_ retention: TerminalRetention, now: Date = Date()) throws -> TerminalArchive {
        let size = try url.resourceValues(forKeys: [.fileSizeKey]).fileSize
        guard let size, size <= Self.maxBytes else { throw CocoaError(.fileReadTooLarge) }
        let box = try AES.GCM.SealedBox(combined: Data(contentsOf: url))
        let clear = try AES.GCM.open(box, using: key)
        return try PropertyListDecoder().decode(TerminalArchive.self, from: clear).retained(retention, now: now)
    }

    private func remove() {
        do { try FileManager.default.removeItem(at: url) }
        catch CocoaError.fileNoSuchFile { return }
        catch { Self.log.error("Could not remove terminal cache") }
    }

    func clear() {
        Self.queue.sync { remove() }
    }

    func save(_ archive: TerminalArchive) {
        Self.queue.async {
            guard !archive.entries.isEmpty else { remove(); return }
            do { try write(archive) }
            catch { Self.log.error("Could not save terminal cache") }
        }
    }

    func load(_ retention: TerminalRetention) -> TerminalArchive? {
        Self.queue.sync {
            do {
                let archive = try read(retention)
                if archive.entries.isEmpty {
                    remove()
                }
                return archive
            } catch CocoaError.fileReadNoSuchFile { return nil }
            catch CocoaError.fileReadNoPermission { return nil }
            catch {
                Self.log.error("Discarding invalid terminal cache")
                remove()
                return nil
            }
        }
    }
}
