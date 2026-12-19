import Foundation
import SwiftUI

// `RelayToken` is the shared v2 HMAC contract that lives in Chau7Core; without
// this import `submit()` cannot mint the bearer token and fails to compile.
import Chau7Core

@MainActor
@Observable
final class IssueReportDraft {
    /// Retained rather than snapshotted: `submit()` must read `pairingInfo` at
    /// submit time, not at view-construction time, because the user can open
    /// this sheet before pairing completes and expect it to work once paired.
    /// `RemoteClient` is a `@MainActor @Observable` singleton, so this reference
    /// does not extend any object's lifetime.
    private let client: RemoteClient

    let context: RemoteIssueReportContext
    var userDescription = ""
    var contact: String
    var saveContact: Bool
    var includeDiagnostics = false
    private(set) var submission = IssueSubmission.editing
    var exportError: String?

    init(client: RemoteClient) {
        self.client = client
        context = RemoteIssueReportContext(
            appVersion: RemoteClient.appVersion,
            osVersion: UIDevice.current.systemVersion,
            deviceModel: UIDevice.current.model,
            connectionStatus: client.connectionDisplayLabel,
            tabInventoryStatus: client.remoteTabsDisplayLabel,
            tabCount: client.tabs.count
        )
        contact = UserDefaults.standard.string(forKey: AppSettings.issueReportContactKey) ?? ""
        saveContact = UserDefaults.standard.bool(forKey: AppSettings.issueReportSaveContactKey)
    }

    var canSubmit: Bool {
        !userDescription.trimmingCharacters(in: .whitespacesAndNewlines).isEmpty && submission.canStart
    }

    var markdownReport: String {
        RemoteIssueReportComposer.markdown(
            description: userDescription,
            contact: contact,
            context: context,
            diagnostics: includeDiagnostics ? DiagnosticsLog.shared.reportExcerpt() : nil
        )
    }

    func beginSubmission() {
        guard canSubmit else { return }
        exportError = nil
        submission.begin()
    }

    func cancelSubmission() {
        submission.cancel()
    }

    func submit(id: UUID) async {
        guard !Task.isCancelled, submission.activeID == id else { return }
        do {
            guard let pairing = client.pairingInfo,
                  let token = RelayToken.make(pairing: pairing, role: "ios", scope: "issues")
            else {
                throw IssueReportSubmissionError.authenticationUnavailable
            }
            let number = try await RemoteIssueService.post(
                markdownReport,
                appVersion: context.appVersion,
                deviceID: pairing.deviceID,
                token: token
            )
            guard !Task.isCancelled, submission.activeID == id else { return }
            submission.finish(id, result: .success(number))
            persistContactPreference()
            DiagnosticsLog.shared.info(.network, "Issue report submitted", [
                "issue_number": number.map(String.init) ?? "unknown",
                "diagnostics_included": includeDiagnostics ? "true" : "false",
            ])
        } catch {
            guard !Task.isCancelled, submission.activeID == id else { return }
            submission.finish(id, result: .failure(error))
            DiagnosticsLog.shared.error(.network, "Issue report submission failed", [
                "error": error.localizedDescription,
            ])
        }
    }

    func exportFile() -> URL? {
        exportError = nil
        persistContactPreference()
        do {
            return try DiagnosticsExportFile.write(markdownReport, prefix: "chau7-ios-issue", fileExtension: "md")
        } catch {
            exportError = "Could not prepare the report for sharing: \(error.localizedDescription)"
            return nil
        }
    }

    private func persistContactPreference() {
        UserDefaults.standard.set(saveContact, forKey: AppSettings.issueReportSaveContactKey)
        UserDefaults.standard.set(saveContact ? contact : "", forKey: AppSettings.issueReportContactKey)
    }
}

struct IssueReportView: View {
    @State private var draft: IssueReportDraft
    @State private var isPreviewExpanded = false
    @State private var exportItem: IssueExportItem?

    init(client: RemoteClient) {
        _draft = State(initialValue: IssueReportDraft(client: client))
    }

    var body: some View {
        Form {
            Section {
                TextEditor(text: $draft.userDescription)
                    .disabled(!draft.submission.canStart)
                    .frame(minHeight: 150)
                    .accessibilityLabel("Issue description")
            } header: {
                Text("What happened?")
            } footer: {
                Text("Include what you expected, what happened instead, and whether you can reproduce it.")
            }

            Section("Contact (optional)") {
                TextField("GitHub username or email", text: $draft.contact)
                    .textInputAutocapitalization(.never)
                    .autocorrectionDisabled()
                Toggle("Remember contact", isOn: $draft.saveContact)
            }
            .disabled(!draft.submission.canStart)

            Section {
                Toggle("Include recent diagnostics", isOn: $draft.includeDiagnostics)
                    .disabled(!draft.submission.canStart)
            } header: {
                Text("Diagnostics")
            } footer: {
                Text("Off by default. When enabled, the latest 500 on-device log entries are attached. If keystroke logging is enabled, those entries may contain text typed into terminals.")
            }

            Section {
                DisclosureGroup("Preview report", isExpanded: $isPreviewExpanded) {
                    ScrollView(.horizontal) {
                        Text(draft.markdownReport)
                            .font(.system(.caption, design: .monospaced))
                            .textSelection(.enabled)
                            .padding(.vertical, 8)
                    }
                }
            }

            Section {
                Button {
                    draft.beginSubmission()
                } label: {
                    HStack {
                        Label("Create Issue", systemImage: "paperplane")
                        Spacer()
                        if draft.submission.activeID != nil {
                            ProgressView()
                        }
                    }
                }
                .disabled(!draft.canSubmit)

                Button {
                    if let url = draft.exportFile() {
                        exportItem = IssueExportItem(url: url)
                    }
                } label: {
                    Label("Share Report Instead…", systemImage: "square.and.arrow.up")
                }
            }

            switch draft.submission {
            case .editing, .sending:
                EmptyView()
            case let .submitted(number):
                Section {
                    Label(
                        number.map { "Issue #\($0) was created." } ?? "Issue was created.",
                        systemImage: "checkmark.circle.fill"
                    )
                    .foregroundStyle(.green)
                }
            case let .failed(message):
                Section {
                    Label(message, systemImage: "exclamationmark.triangle.fill")
                        .foregroundStyle(.red)
                } footer: {
                    Text("You can still share the prepared Markdown report.")
                }
            }
            if let error = draft.exportError {
                Label(error, systemImage: "exclamationmark.triangle.fill")
                    .foregroundStyle(.red)
            }
        }
        .disabled(draft.submission.activeID != nil)
        .task(id: draft.submission.activeID) { [id = draft.submission.activeID] in
            if let id { await draft.submit(id: id) }
        }
        .onDisappear { draft.cancelSubmission() }
        .navigationTitle("Report an Issue")
        .navigationBarTitleDisplayMode(.inline)
        .sheet(item: $exportItem) { item in
            ShareSheet(items: [item.url])
        }
    }

    private struct IssueExportItem: Identifiable {
        let url: URL
        var id: String {
            url.absoluteString
        }
    }
}

/// In-app viewer for the verbose diagnostics log, with category/level
/// filtering, search, and a share-based export.
struct DiagnosticsLogView: View {
    @State private var log = DiagnosticsLog.shared
    @State private var searchText = ""
    @State private var minimumLevel: DiagnosticsLog.Level = .trace
    @State private var selectedCategory: DiagnosticsLog.Category?
    @State private var exportItem: ExportItem?
    @State private var showClearConfirmation = false

    /// Identifiable wrapper so the export URL can drive `.sheet(item:)`
    /// without a retroactive `URL: Identifiable` conformance.
    private struct ExportItem: Identifiable {
        let url: URL
        var id: String {
            url.absoluteString
        }
    }

    private var filteredEntries: [DiagnosticsLog.Entry] {
        log.entries.reversed().filter { entry in
            if entry.levelValue < minimumLevel {
                return false
            }
            if let selectedCategory, entry.category != selectedCategory.rawValue {
                return false
            }
            if !searchText.isEmpty {
                let haystack = entry.message + " " + entry.metadata.values.joined(separator: " ")
                if !haystack.localizedCaseInsensitiveContains(searchText) {
                    return false
                }
            }
            return true
        }
    }

    var body: some View {
        VStack(spacing: 0) {
            filterBar
            Divider()
            logList
        }
        .navigationTitle("Diagnostics Log")
        .navigationBarTitleDisplayMode(.inline)
        .searchable(text: $searchText, placement: .navigationBarDrawer(displayMode: .always))
        .toolbar {
            ToolbarItem(placement: .topBarTrailing) {
                Menu {
                    Button {
                        if let url = log.exportFile() {
                            exportItem = ExportItem(url: url)
                        }
                    } label: {
                        Label("Export Log…", systemImage: "square.and.arrow.up")
                    }
                    Button {
                        log.capturePerformanceSnapshot(reason: "manual")
                    } label: {
                        Label("Capture Perf Snapshot", systemImage: "gauge")
                    }
                    Divider()
                    Button(role: .destructive) {
                        showClearConfirmation = true
                    } label: {
                        Label("Clear Log", systemImage: "trash")
                    }
                } label: {
                    Image(systemName: "ellipsis.circle")
                }
            }
        }
        .sheet(item: $exportItem) { item in
            ShareSheet(items: [item.url])
        }
        .confirmationDialog(
            "Clear the diagnostics log? This cannot be undone.",
            isPresented: $showClearConfirmation,
            titleVisibility: .visible
        ) {
            Button("Clear Log", role: .destructive) { log.clear() }
            Button("Cancel", role: .cancel) {}
        }
    }

    private var filterBar: some View {
        ScrollView(.horizontal, showsIndicators: false) {
            HStack(spacing: 8) {
                Picker("Level", selection: $minimumLevel) {
                    Text("All").tag(DiagnosticsLog.Level.trace)
                    Text("Debug+").tag(DiagnosticsLog.Level.debug)
                    Text("Info+").tag(DiagnosticsLog.Level.info)
                    Text("Warn+").tag(DiagnosticsLog.Level.warn)
                    Text("Errors").tag(DiagnosticsLog.Level.error)
                }
                .pickerStyle(.menu)

                filterChip(title: "All", isOn: selectedCategory == nil) {
                    selectedCategory = nil
                }
                ForEach(DiagnosticsLog.Category.allCases, id: \.self) { category in
                    filterChip(title: category.rawValue, isOn: selectedCategory == category) {
                        selectedCategory = selectedCategory == category ? nil : category
                    }
                }
            }
            .padding(.horizontal, 12)
            .padding(.vertical, 2)
        }
        .background(Color(UIColor.secondarySystemBackground))
    }

    private func filterChip(title: String, isOn: Bool, action: @escaping () -> Void) -> some View {
        Button(action: action) {
            Text(title)
                .font(.caption.weight(.medium))
                .padding(.horizontal, 10)
                .padding(.vertical, 5)
                .background(isOn ? Color.accentColor : Color(UIColor.tertiarySystemBackground))
                .foregroundStyle(isOn ? Color.white : Color.primary)
                .clipShape(Capsule())
                .frame(minWidth: 44, minHeight: 44)
                .contentShape(Rectangle())
        }
        .buttonStyle(.plain)
    }

    @ViewBuilder
    private var logList: some View {
        // Filtering walks up to 8000 entries; evaluate it once per body.
        let rows = filteredEntries
        if rows.isEmpty {
            ContentUnavailableView(
                "No Log Entries",
                systemImage: "doc.text.magnifyingglass",
                description: Text("Entries will appear here as you use the app.")
            )
        } else {
            List(rows) { entry in
                DiagnosticsRow(entry: entry)
                    .listRowInsets(EdgeInsets(top: 4, leading: 12, bottom: 4, trailing: 12))
            }
            .listStyle(.plain)
        }
    }
}

private struct DiagnosticsRow: View {
    let entry: DiagnosticsLog.Entry

    private static let timeFormatter: DateFormatter = {
        let formatter = DateFormatter()
        formatter.dateFormat = "HH:mm:ss.SSS"
        return formatter
    }()

    var body: some View {
        VStack(alignment: .leading, spacing: 2) {
            HStack(spacing: 6) {
                Text(Self.timeFormatter.string(from: entry.timestamp))
                    .font(.system(.caption2, design: .monospaced))
                    .foregroundStyle(.secondary)
                Text(entry.levelValue.description)
                    .font(.system(size: 9, weight: .bold))
                    .padding(.horizontal, 5)
                    .padding(.vertical, 1)
                    .background(levelColor.opacity(0.2))
                    .foregroundStyle(levelColor)
                    .clipShape(Capsule())
                Text(entry.category)
                    .font(.system(size: 9, weight: .semibold))
                    .foregroundStyle(.secondary)
            }
            Text(entry.message)
                .font(.system(.footnote, design: .monospaced))
                .foregroundStyle(.primary)
            if !entry.metadata.isEmpty {
                Text(metadataText)
                    .font(.system(.caption2, design: .monospaced))
                    .foregroundStyle(.secondary)
                    .lineLimit(3)
            }
        }
    }

    private var metadataText: String {
        entry.metadata
            .sorted { $0.key < $1.key }
            .map { "\($0.key)=\($0.value)" }
            .joined(separator: "  ")
    }

    private var levelColor: Color {
        switch entry.levelValue {
        case .trace: return .gray
        case .debug: return .blue
        case .info: return .green
        case .warn: return .orange
        case .error: return .red
        }
    }
}

/// Bridges `UIActivityViewController` so the export file can be shared/saved.
struct ShareSheet: UIViewControllerRepresentable {
    let items: [Any]

    func makeUIViewController(context _: Context) -> UIActivityViewController {
        UIActivityViewController(activityItems: items, applicationActivities: nil)
    }

    func updateUIViewController(_: UIActivityViewController, context _: Context) {}
}
