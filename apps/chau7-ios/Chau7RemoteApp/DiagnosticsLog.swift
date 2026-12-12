import Foundation
import Observation
import UIKit
import os

/// In-app verbose diagnostics log shipped to *all* users.
///
/// Captures structured events, performance samples, and (optionally) every
/// keystroke entered in the app into a bounded ring buffer that is also
/// persisted to disk so it survives relaunches. The whole buffer can be
/// exported as a single plain-text file for support and investigation.
///
/// Privacy: everything stays on-device unless the user explicitly exports it
/// or opts to include a bounded excerpt in an issue report. Keystroke capture
/// is gated behind a setting and a clear in-UI disclosure because it records
/// the literal characters typed.
@MainActor
@Observable
final class DiagnosticsLog {
    static let shared = DiagnosticsLog()

    enum Level: Int, Comparable, CustomStringConvertible {
        case trace, debug, info, warn, error

        static func < (lhs: Level, rhs: Level) -> Bool { lhs.rawValue < rhs.rawValue }

        var description: String {
            switch self {
            case .trace: return "TRACE"
            case .debug: return "DEBUG"
            case .info: return "INFO"
            case .warn: return "WARN"
            case .error: return "ERROR"
            }
        }
    }

    enum Category: String, CaseIterable {
        case lifecycle
        case connection
        case input
        case keystroke
        case performance
        case tab
        case approval
        case render
        case ui
        case network
    }

    struct Entry: Identifiable, Codable, Sendable {
        let id: UInt64
        let timestamp: Date
        let level: Int
        let category: String
        let message: String
        let metadata: [String: String]

        var levelValue: Level { Level(rawValue: level) ?? .info }
    }

    // MARK: - Stored state

    /// Newest-last ring buffer of recorded entries. Observed so the in-app
    /// viewer updates live.
    private(set) var entries: [Entry] = []

    /// Total number of entries ever recorded this install (including ones
    /// already evicted from the ring buffer). Useful context in exports.
    private(set) var totalRecorded: UInt64 = 0

    private var nextID: UInt64 = 1
    private var sensitiveEntryCount = 0
    private var saveTask: Task<Void, Never>?
    /// All persistence runs on this serial queue so writes can never reorder:
    /// a debounced autosave and a synchronous background flush are strictly
    /// ordered, and an older snapshot can never overwrite a newer one.
    private let saveQueue = DispatchQueue(label: "ch7.diagnostics.save", qos: .utility)

    private let osLog = Logger(subsystem: "ch7", category: "Diagnostics")

    /// Hard cap on retained entries. Performance + keystroke logging is high
    /// volume, so the cap is generous but bounded to protect memory/disk.
    private static let maxEntries = 8000
    /// Over the cap, trim down to this in one batch (see
    /// `DiagnosticsRetentionPolicy`).
    private static let entryTrimTarget = 7000
    /// Sensitive input capture gets a separate budget so it cannot evict most
    /// connection/lifecycle evidence. Trim below the limit in one batch to
    /// amortize the full JSONL rewrite required by non-prefix eviction.
    private static let maxSensitiveEntries = 2000
    private static let sensitiveTrimTarget = 1500
    /// How many leading entries are already on disk (incremental-append cursor).
    private var persistedEntryCount = 0
    /// Set when the ring trimmed (or state was reloaded/cleared) — the next
    /// save must rewrite the whole file instead of appending.
    private var needsFullRewrite = false
    private static let fileName = "diagnostics.jsonl"

    private var fileURL: URL? {
        let base = try? FileManager.default.url(
            for: .applicationSupportDirectory,
            in: .userDomainMask,
            appropriateFor: nil,
            create: true
        )
        return base?.appendingPathComponent(Self.fileName)
    }

    // MARK: - Init

    private init() {
        load()
        let previousForegroundMarker = UserDefaults.standard.object(
            forKey: AppSettings.diagnosticsForegroundMarkerKey
        ) as? Bool
        // A notification can start the process without any active scene.
        // Consume the old marker once and arm it only for a real foreground.
        UserDefaults.standard.removeObject(forKey: AppSettings.diagnosticsForegroundMarkerKey)
        if UIApplication.shared.applicationState == .active {
            markForegroundActive()
        }
        record(.info, .lifecycle, "Diagnostics log initialized", [
            "retained": String(entries.count),
            "device": UIDevice.current.model,
            "os": UIDevice.current.systemVersion,
            "app_version": RemoteClient.appVersion,
            "previous_foreground_end": previousForegroundMarker == nil
                ? "unknown"
                : (previousForegroundMarker == true ? "unobserved" : "backgrounded")
        ])
        if previousForegroundMarker == true {
            record(.warn, .lifecycle, "Previous launch ended without a background transition")
        }
    }

    // MARK: - Settings

    var isKeystrokeLoggingEnabled: Bool {
        UserDefaults.standard.object(forKey: AppSettings.logKeystrokesKey) as? Bool
            ?? AppSettings.logKeystrokesDefault
    }

    var isVerboseLoggingEnabled: Bool {
        UserDefaults.standard.object(forKey: AppSettings.verboseLoggingKey) as? Bool
            ?? AppSettings.verboseLoggingDefault
    }

    // MARK: - Recording

    /// Core entry point. All convenience helpers funnel through here.
    /// `force` keeps an entry regardless of the verbose-logging gate (used by
    /// keystroke capture, which has its own dedicated toggle).
    func record(
        _ level: Level,
        _ category: Category,
        _ message: String,
        _ metadata: [String: String] = [:],
        force: Bool = false
    ) {
        // Trace/debug noise is dropped unless verbose logging is enabled, but
        // info and above are always retained so the export is useful by default.
        if level < .info, !isVerboseLoggingEnabled, !force { return }

        let entry = Entry(
            id: nextID,
            timestamp: Date(),
            level: level.rawValue,
            category: category.rawValue,
            message: message,
            metadata: metadata
        )
        nextID += 1
        totalRecorded += 1

        entries.append(entry)
        if DiagnosticsRetentionPolicy.sensitiveCategories.contains(entry.category) {
            sensitiveEntryCount += 1
        }
        applyRetentionPolicy()

        mirrorToOSLog(entry)
        scheduleSave()
    }

    func debug(_ category: Category, _ message: String, _ metadata: [String: String] = [:]) {
        record(.debug, category, message, metadata)
    }

    func info(_ category: Category, _ message: String, _ metadata: [String: String] = [:]) {
        record(.info, category, message, metadata)
    }

    func warn(_ category: Category, _ message: String, _ metadata: [String: String] = [:]) {
        record(.warn, category, message, metadata)
    }

    func error(_ category: Category, _ message: String, _ metadata: [String: String] = [:]) {
        record(.error, category, message, metadata)
    }

    /// Record a keystroke. No-op when keystroke logging is disabled. `value`
    /// is the human-readable representation of what was typed (a character,
    /// a control-key label like "^C", or "<return>").
    func keystroke(_ value: String, field: String, extra: [String: String] = [:]) {
        guard isKeystrokeLoggingEnabled else { return }
        var metadata = extra
        metadata["field"] = field
        metadata["chars"] = String(value.count)
        record(.debug, .keystroke, Self.describeKeystroke(value), metadata, force: true)
    }

    func markForegroundActive() {
        UserDefaults.standard.set(true, forKey: AppSettings.diagnosticsForegroundMarkerKey)
    }

    func markBackgroundTransition() {
        UserDefaults.standard.set(false, forKey: AppSettings.diagnosticsForegroundMarkerKey)
    }

    // MARK: - Performance

    /// Record a single performance measurement (in milliseconds).
    func performance(_ name: String, durationMs: Double, _ metadata: [String: String] = [:]) {
        var meta = metadata
        meta["duration_ms"] = String(format: "%.2f", durationMs)
        if let footprint = Self.memoryFootprintBytes() {
            meta["mem_mb"] = String(format: "%.1f", Double(footprint) / 1_048_576)
        }
        record(.info, .performance, name, meta)
    }

    /// Capture a point-in-time performance snapshot (memory, thermal, uptime).
    func capturePerformanceSnapshot(reason: String) {
        var meta: [String: String] = ["reason": reason]
        if let footprint = Self.memoryFootprintBytes() {
            meta["mem_mb"] = String(format: "%.1f", Double(footprint) / 1_048_576)
        }
        meta["physical_mem_mb"] = String(ProcessInfo.processInfo.physicalMemory / 1_048_576)
        meta["thermal"] = Self.thermalStateDescription(ProcessInfo.processInfo.thermalState)
        meta["uptime_s"] = String(format: "%.0f", ProcessInfo.processInfo.systemUptime)
        meta["low_power"] = ProcessInfo.processInfo.isLowPowerModeEnabled ? "true" : "false"
        record(.info, .performance, "perf_snapshot", meta)
    }

    // MARK: - Export

    private static let exportFormatter: ISO8601DateFormatter = {
        let formatter = ISO8601DateFormatter()
        formatter.formatOptions = [.withInternetDateTime, .withFractionalSeconds]
        return formatter
    }()

    private static func exportLine(_ entry: Entry) -> String {
        let time = exportFormatter.string(from: entry.timestamp)
        let line = "\(time) [\(entry.levelValue)] \(entry.category): \(entry.message)"
        guard !entry.metadata.isEmpty else { return line }
        let metadata = entry.metadata
            .sorted { $0.key < $1.key }
            .map { "\($0.key)=\($0.value)" }
            .joined(separator: " ")
        return line + "  {\(metadata)}"
    }

    /// Format the retained log as a single plain-text document.
    func exportText() -> String {
        var lines: [String] = []
        lines.append("Chau7 Remote — Diagnostics Export")
        lines.append("Generated: \(Self.exportFormatter.string(from: Date()))")
        lines.append("App version: \(RemoteClient.appVersion)")
        lines.append("Device: \(UIDevice.current.model) — iOS \(UIDevice.current.systemVersion)")
        lines.append("Entries retained: \(entries.count) (total recorded: \(totalRecorded))")
        lines.append("Keystroke logging: \(isKeystrokeLoggingEnabled ? "on" : "off"), verbose: \(isVerboseLoggingEnabled ? "on" : "off")")
        lines.append(String(repeating: "─", count: 48))

        for entry in entries {
            lines.append(Self.exportLine(entry))
        }
        return lines.joined(separator: "\n").appending("\n")
    }

    /// A bounded, human-readable tail for an issue report. Keeping this much
    /// smaller than the full 8,000-entry export avoids oversized submissions.
    func reportExcerpt(maxEntries: Int = 500) -> String {
        entries.suffix(max(0, maxEntries)).map { Self.exportLine($0) }.joined(separator: "\n")
    }

    /// Write the export to a temporary file and return its URL (for ShareLink).
    func exportFile() -> URL? {
        do {
            return try DiagnosticsExportFile.write(exportText(), prefix: "chau7-diagnostics", fileExtension: "txt")
        } catch {
            osLog.error("Diagnostics export failed: \(error.localizedDescription)")
            return nil
        }
    }

    /// Drop all retained entries (and the on-disk copy).
    func clear() {
        saveTask?.cancel()
        saveTask = nil
        entries.removeAll()
        sensitiveEntryCount = 0
        persistedEntryCount = 0
        needsFullRewrite = true
        if let fileURL {
            // Order deletion after previous appends and before the next save.
            saveQueue.async { [osLog] in
                do {
                    try FileManager.default.removeItem(at: fileURL)
                } catch CocoaError.fileNoSuchFile {
                    return
                } catch {
                    osLog.error("Could not clear diagnostics: \(error.localizedDescription, privacy: .private)")
                }
            }
        }
        record(.info, .lifecycle, "Diagnostics log cleared")
    }

    // MARK: - Persistence

    private func scheduleSave() {
        saveTask?.cancel()
        saveTask = Task { @MainActor [weak self] in
            try? await Task.sleep(for: .seconds(2))
            guard !Task.isCancelled, let self, self.fileURL != nil else { return }
            // Debounced autosave: encode on the main actor (Entry's Codable
            // conformance is main-isolated), then hand the finished bytes to the
            // serial queue so the 2-second tick never hitches the UI.
            // Incremental: only new entries are encoded and appended; a full
            // rewrite happens only after the ring trims (the old code
            // re-encoded all ≤8000 entries every tick).
            self.persist(synchronously: false)
        }
    }

    /// Encode the un-persisted tail (or the whole buffer after a trim) and
    /// hand it to the serial write queue. Cursor updates happen here on the
    /// main actor; the queue is FIFO so writes land in order.
    private func persist(synchronously: Bool) {
        guard let fileURL else { return }
        let rewrite = needsFullRewrite || persistedEntryCount > entries.count
        let pending = rewrite ? entries : Array(entries.dropFirst(persistedEntryCount))
        guard rewrite || !pending.isEmpty else { return }
        let data: Data
        do {
            data = try Self.encodeEntries(pending)
        } catch {
            osLog.error("Diagnostics encoding failed: \(error.localizedDescription, privacy: .private)")
            needsFullRewrite = true
            return
        }
        let work: @Sendable () -> Void = { [weak self, osLog] in
            do {
                if rewrite {
                    try Self.writeData(data, to: fileURL)
                } else {
                    try Self.appendData(data, to: fileURL)
                }
            } catch {
                osLog.error("Diagnostics save failed: \(error.localizedDescription, privacy: .private)")
                // The next save must include any bytes skipped by this write.
                Task { @MainActor [weak self] in self?.needsFullRewrite = true }
            }
        }
        needsFullRewrite = false
        persistedEntryCount = entries.count
        if synchronously {
            saveQueue.sync(execute: work)
        } else {
            saveQueue.async(execute: work)
        }
    }

    /// Flush immediately and *synchronously* (e.g. on backgrounding) so nothing
    /// is lost if iOS suspends or kills the app right after this returns.
    /// Running on the serial queue with `sync` both drains any in-flight
    /// debounced write and guarantees this newer snapshot lands last.
    func flush() {
        saveTask?.cancel()
        saveTask = nil
        persist(synchronously: true)
    }

    /// Serialize entries to newline-delimited JSON. Runs on the main actor
    /// because `Entry`'s `Codable` conformance is main-actor-isolated; both
    /// callers already hold the actor.
    private static func encodeEntries(_ entries: [Entry]) throws -> Data {
        let encoder = JSONEncoder()
        var data = Data()
        for entry in entries {
            let line = try encoder.encode(entry)
            data.append(line)
            data.append(0x0A)
        }
        return data
    }

    /// Write pre-encoded bytes atomically. Pure and non-isolated so both the
    /// debounced (off-main) and synchronous flush paths can share it off the
    /// main actor; `Data` is `Sendable`, so nothing actor-isolated crosses.
    private nonisolated static func writeData(_ data: Data, to fileURL: URL) throws {
        try data.write(to: fileURL, options: .atomic)
        excludeFromBackup(fileURL)
    }

    /// The log can hold typed terminal input, so it must not travel into
    /// device or iCloud backups. An atomic write replaces the file and its
    /// attributes, so this is reapplied after each full write.
    private nonisolated static func excludeFromBackup(_ fileURL: URL) {
        var url = fileURL
        var values = URLResourceValues()
        values.isExcludedFromBackup = true
        try? url.setResourceValues(values)
    }

    /// Append pre-encoded JSONL bytes; falls back to a plain write when the
    /// file doesn't exist yet.
    private nonisolated static func appendData(_ data: Data, to fileURL: URL) throws {
        let handle: FileHandle
        do {
            handle = try FileHandle(forWritingTo: fileURL)
        } catch CocoaError.fileNoSuchFile, CocoaError.fileReadNoSuchFile {
            try writeData(data, to: fileURL)
            return
        }
        do {
            try handle.seekToEnd()
            try handle.write(contentsOf: data)
        } catch {
            try? handle.close()
            throw error
        }
        try handle.close()
    }

    private func load() {
        guard let fileURL,
              let data = try? Data(contentsOf: fileURL),
              let text = String(data: data, encoding: .utf8) else {
            return
        }
        let decoder = JSONDecoder()
        var loaded: [Entry] = []
        var lineCount = 0
        for line in text.split(separator: "\n") {
            lineCount += 1
            guard let lineData = line.data(using: .utf8),
                  let entry = try? decoder.decode(Entry.self, from: lineData) else {
                continue
            }
            loaded.append(entry)
        }
        let removals = DiagnosticsRetentionPolicy.removalIndexes(
            categories: loaded.map(\.category),
            maxEntries: Self.maxEntries,
            entryTarget: Self.entryTrimTarget,
            sensitiveLimit: Self.maxSensitiveEntries,
            sensitiveTarget: Self.sensitiveTrimTarget
        )
        entries = Self.removing(removals, from: loaded)
        sensitiveEntryCount = entries.lazy.filter {
            DiagnosticsRetentionPolicy.sensitiveCategories.contains($0.category)
        }.count
        persistedEntryCount = entries.count
        // When the file held more lines than the buffer keeps (trimmed on
        // load), the file and cursor disagree — rewrite once on the next save.
        needsFullRewrite = lineCount != entries.count
        nextID = (loaded.last?.id ?? 0) + 1
        totalRecorded = UInt64(loaded.count)
    }

    // MARK: - Helpers

    private func applyRetentionPolicy() {
        guard entries.count > Self.maxEntries
            || sensitiveEntryCount > Self.maxSensitiveEntries else { return }
        let removals = DiagnosticsRetentionPolicy.removalIndexes(
            categories: entries.map(\.category),
            maxEntries: Self.maxEntries,
            entryTarget: Self.entryTrimTarget,
            sensitiveLimit: Self.maxSensitiveEntries,
            sensitiveTarget: Self.sensitiveTrimTarget
        )
        guard !removals.isEmpty else { return }
        sensitiveEntryCount -= removals.lazy.filter {
            DiagnosticsRetentionPolicy.sensitiveCategories.contains(self.entries[$0].category)
        }.count
        entries = Self.removing(removals, from: entries)
        needsFullRewrite = true
        persistedEntryCount = 0
    }

    /// One pass instead of an O(n) `remove(at:)` per removed entry.
    private static func removing(_ removals: IndexSet, from entries: [Entry]) -> [Entry] {
        guard !removals.isEmpty else { return entries }
        var kept: [Entry] = []
        kept.reserveCapacity(entries.count - removals.count)
        for (index, entry) in entries.enumerated() where !removals.contains(index) {
            kept.append(entry)
        }
        return kept
    }

    private func mirrorToOSLog(_ entry: Entry) {
        // Keystroke entries carry literal typed text (potentially secrets).
        // They live only in the bounded, clearable, export-only in-app buffer
        // and must never be copied into the system unified log.
        if entry.category == Category.keystroke.rawValue { return }
        let text = "\(entry.category): \(entry.message)"
        switch entry.levelValue {
        case .trace, .debug:
            osLog.debug("\(text, privacy: .public)")
        case .info:
            osLog.info("\(text, privacy: .public)")
        case .warn:
            osLog.warning("\(text, privacy: .public)")
        case .error:
            osLog.error("\(text, privacy: .public)")
        }
    }

    private static func describeKeystroke(_ value: String) -> String {
        switch value {
        case "\u{1B}": return "<esc>"
        case "\t": return "<tab>"
        case "\n", "\r": return "<return>"
        case " ": return "<space>"
        case "\u{7F}", "\u{08}": return "<delete>"
        default:
            return value
        }
    }

    private static func thermalStateDescription(_ state: ProcessInfo.ThermalState) -> String {
        switch state {
        case .nominal: return "nominal"
        case .fair: return "fair"
        case .serious: return "serious"
        case .critical: return "critical"
        @unknown default: return "unknown"
        }
    }

    /// Resident memory footprint of this process, in bytes, or nil if the
    /// Mach query fails.
    private static func memoryFootprintBytes() -> UInt64? {
        var info = task_vm_info_data_t()
        var count = mach_msg_type_number_t(MemoryLayout<task_vm_info_data_t>.size) / 4
        let result = withUnsafeMutablePointer(to: &info) { pointer in
            pointer.withMemoryRebound(to: integer_t.self, capacity: Int(count)) { reboundPointer in
                task_info(mach_task_self_, task_flavor_t(TASK_VM_INFO), reboundPointer, &count)
            }
        }
        guard result == KERN_SUCCESS else { return nil }
        return info.phys_footprint
    }
}

/// Shareable copies of the diagnostics log and issue reports. They live in one
/// temporary folder that is emptied before each export, so a report holding
/// typed input does not linger after it has been shared.
enum DiagnosticsExportFile {
    private static let formatter: DateFormatter = {
        let formatter = DateFormatter()
        formatter.locale = Locale(identifier: "en_US_POSIX")
        formatter.calendar = Calendar(identifier: .gregorian)
        formatter.dateFormat = "yyyyMMdd-HHmmss"
        return formatter
    }()

    static func write(_ text: String, prefix: String, fileExtension: String) throws -> URL {
        let fileManager = FileManager.default
        let directory = fileManager.temporaryDirectory.appendingPathComponent("DiagnosticsExports", isDirectory: true)
        try? fileManager.removeItem(at: directory)
        try fileManager.createDirectory(at: directory, withIntermediateDirectories: true)
        let url = directory.appendingPathComponent("\(prefix)-\(formatter.string(from: Date())).\(fileExtension)")
        try Data(text.utf8).write(to: url, options: [.atomic, .completeFileProtection])
        return url
    }
}
