import Chau7Core
import SwiftUI

/// Main terminal tab: connection status bar, tab selector, output display,
/// keyboard shortcut bar (esc, tab, ^C, ^D, arrows), and text input field.
/// Supports two rendering modes: rich grid renderer (default) and plain text.
struct TerminalView: View {
    var client: RemoteClient
    @Binding var isPairingPresented: Bool
    /// Opens the connection settings tab; invoked on a long-press of the
    /// connection status symbol in the tabs bar.
    var onOpenConnectionSettings: () -> Void = {}

    @AppStorage(AppSettings.renderANSIKey) private var renderANSI = AppSettings.renderANSIDefault
    @AppStorage(AppSettings.experimentalTerminalRendererKey)
    private var experimentalTerminalRenderer = AppSettings.experimentalTerminalRendererDefault
    @AppStorage(AppSettings.terminalFontSizeKey) private var terminalFontSize = AppSettings.terminalFontSizeDefault

    @State private var terminalSelection: RemoteTerminalSelectionSnapshot?
    @State private var showsTabPicker = false
    @State private var textAwayFromBottom = false
    @State private var scrollToBottomToken = 0
    @State private var isErrorExpanded = false
    /// Whether the composer should hold the keyboard. See `RemoteTerminalComposer.isFocused`.
    @State private var inputFocused = false

    var body: some View {
        NavigationStack {
            Group {
                if client.pairingInfo == nil {
                    UnpairedTerminalView(isPairingPresented: $isPairingPresented)
                } else {
                    pairedContent
                }
            }
            .navigationBarTitleDisplayMode(.inline)
        }
        .sheet(isPresented: $showsTabPicker) {
            RemoteTabPickerView(
                snapshot: RemoteTabPickerSnapshot(orderedTabs: RemoteTabOrdering.alphabetically(client.tabs)),
                activeTabID: client.activeTabID,
                inventoryState: client.tabInventoryState,
                isConnected: client.isConnected && client.hasLiveMacInventory
            ) { tabID in
                // Selecting the already-open tab only closes the picker; it
                // must not restart the terminal stream or reset scrollback.
                if tabID != client.activeTabID {
                    DiagnosticsLog.shared.info(.tab, "Selected remote tab", ["tab_id": String(tabID)])
                    client.switchTab(tabID)
                }
                showsTabPicker = false
            }
            .equatable()
            .presentationDetents([.large])
            .presentationDragIndicator(.visible)
        }
        .onChange(of: client.pairingInfo) {
            inputFocused = false
            terminalSelection = nil
        }
    }

    private var pairedContent: some View {
        VStack(spacing: 0) {
            statusBar
            tabsBar
            if client.showingTerminalPreview {
                Label("Last known output · Read-only", systemImage: "clock")
                    .font(.caption)
                    .foregroundStyle(.secondary)
                    .padding(.vertical, 4)
            }
            outputView
            TerminalInputPanel(client: client, inputFocused: $inputFocused) {
                scrollToBottomToken += 1
            }
        }
    }

    // MARK: - Status

    /// Compact, tappable connection indicator that sits at the start of the
    /// tabs bar. Tap toggles connect/disconnect; long-press opens connection
    /// settings. Replaces the old full-width status header + connect button.
    private var connectionStatusSymbol: some View {
        ConnectionStatusSymbol(phase: client.connectionPhase)
            .frame(width: 34, height: 34)
            .frame(width: 44, height: 44)
            .contentShape(Rectangle())
            .onTapGesture { toggleConnection() }
            .onLongPressGesture { onOpenConnectionSettings() }
            .disabled(!canToggleConnection)
            .accessibilityLabel(connectionAccessibilityLabel)
            .accessibilityHint("Touch and hold to open connection settings.")
            .accessibilityAddTraits(.isButton)
    }

    /// Whether the symbol tap can do anything right now. Mirrors the old
    /// connect button guard: never attempt connect without pairing info.
    private var canToggleConnection: Bool {
        switch client.connectionPhase {
        case .connected, .connecting:
            return true
        case .disconnected, .warning:
            return client.pairingInfo != nil
        }
    }

    private func toggleConnection() {
        switch client.connectionPhase {
        case .connected, .connecting:
            // User-initiated: drop the session and any undelivered decision.
            client.disconnectAndDiscardPendingDecisions()
        case .disconnected, .warning:
            guard client.pairingInfo != nil else { return }
            client.connect()
        }
    }

    private var connectionAccessibilityLabel: String {
        switch client.connectionPhase {
        case .connected:
            return "Connected. Double-tap to disconnect."
        case .connecting:
            return "Connecting. Double-tap to stop."
        case .warning, .disconnected:
            return "Disconnected. Double-tap to connect."
        }
    }

    /// Only surfaces when there's a connection error to report — the live status
    /// itself now lives in the navigation bar, so this stays out of the way
    /// until something is actually wrong.
    @ViewBuilder
    private var statusBar: some View {
        if let error = client.lastError, !error.isEmpty {
            let primaryAction = RemoteErrorBannerAction.primary(
                for: client.lastErrorRecovery,
                isConnected: client.isConnected
            )
            let secondaryActions = RemoteErrorBannerAction.secondary(
                for: client.lastErrorRecovery,
                isConnected: client.isConnected,
                status: client.status
            )
            VStack(spacing: 0) {
                HStack(alignment: .center, spacing: 8) {
                    Button {
                        withAnimation(.easeInOut(duration: 0.2)) { isErrorExpanded.toggle() }
                    } label: {
                        HStack(alignment: .top, spacing: 6) {
                            Image(systemName: "exclamationmark.triangle.fill")
                                .foregroundStyle(.red)
                            VStack(alignment: .leading, spacing: 2) {
                                Text("Connection issue")
                                    .font(.caption.weight(.semibold))
                                    .foregroundStyle(.red)
                                Text(error)
                                    .font(.caption2)
                                    .foregroundStyle(.secondary)
                                    .lineLimit(isErrorExpanded ? nil : 2)
                                    .truncationMode(.tail)
                                    .fixedSize(horizontal: false, vertical: true)
                            }
                            Spacer(minLength: 0)
                            Image(systemName: isErrorExpanded ? "chevron.up" : "chevron.down")
                                .font(.caption2)
                                .foregroundStyle(.secondary)
                        }
                        .frame(maxWidth: .infinity, minHeight: 44, alignment: .leading)
                        .contentShape(Rectangle())
                    }
                    .buttonStyle(.plain)
                    .accessibilityLabel("Connection issue: \(error)")
                    .accessibilityHint("Tap to show connection details.")

                    switch primaryAction {
                    case .repair:
                        repairButton
                    case .retry:
                        retryButton
                    case .none:
                        EmptyView()
                    }
                }
                .padding(.horizontal)
                .padding(.vertical, 6)

                if isErrorExpanded {
                    HStack(spacing: 10) {
                        ForEach(secondaryActions, id: \.self) { action in
                            switch action {
                            case .repair:
                                repairButton
                            case .retry:
                                retryButton
                            case .none:
                                EmptyView()
                            }
                        }
                        Button("Dismiss") {
                            client.lastError = nil
                            isErrorExpanded = false
                        }
                        .buttonStyle(RemoteActionStyle(prominent: false))
                        Spacer()
                    }
                    .padding(.horizontal)
                    .padding(.bottom, 8)
                }
            }
            .background(Color(UIColor.secondarySystemBackground))
        }
    }

    private var repairButton: some View {
        Button {
            isPairingPresented = true
            isErrorExpanded = false
        } label: {
            Label("Re-pair", systemImage: "qrcode.viewfinder")
        }
        .buttonStyle(RemoteActionStyle(prominent: false))
        .accessibilityHint("Scan a fresh pairing QR code from your Mac.")
    }

    private var retryButton: some View {
        Button {
            client.lastError = nil
            isErrorExpanded = false
            client.connect()
        } label: {
            Label("Retry", systemImage: "arrow.clockwise")
        }
        .buttonStyle(RemoteActionStyle(prominent: false))
        .accessibilityHint("Reconnect to your Mac with the current pairing.")
    }

    // MARK: - Tabs

    private var tabsBar: some View {
        HStack(spacing: 4) {
            connectionStatusSymbol

            Button {
                inputFocused = false
                showsTabPicker = true
            } label: {
                HStack(spacing: 8) {
                    if let color = activeTabStatusColor {
                        Circle()
                            .fill(color)
                            .frame(width: 7, height: 7)
                            .accessibilityHidden(true)
                    }
                    Text(activeTabMenuLabel)
                        .font(.system(.subheadline, design: .rounded).weight(.semibold))
                        .lineLimit(1)
                        .truncationMode(.middle)
                    Image(systemName: "chevron.down")
                        .font(.caption.weight(.semibold))
                        .foregroundStyle(.secondary)
                }
                .padding(.horizontal, 8)
                .frame(minHeight: 34)
                .background(Color(UIColor.secondarySystemBackground))
                .clipShape(RoundedRectangle(cornerRadius: 10, style: .continuous))
                .frame(minHeight: 44)
                .contentShape(Rectangle())
            }
            .buttonStyle(.plain)
            .accessibilityLabel("Active session: \(activeTabMenuLabel)\(activeTabStatusDescription.map { ", \($0)" } ?? "")")
            .accessibilityHint("Opens the session list at the current session.")
            .accessibilityIdentifier("terminal.sessionPicker")
            .layoutPriority(1)

            ScrollView(.horizontal, showsIndicators: false) {
                HStack(spacing: 8) {
                    if let projectName = activeProjectName {
                        metadataChip(projectName, systemImage: "shippingbox")
                    }
                    if let branchName = activeBranchName {
                        metadataChip(branchName, systemImage: "arrow.triangle.branch")
                    }
                    if let toolName = activeToolName {
                        metadataChip(toolName, systemImage: "sparkles")
                    }
                    if activeTabIsMCPControlled {
                        metadataChip("MCP", systemImage: "face.dashed.fill")
                    }
                }
            }

            Button(action: captureTerminalSelection) {
                Image(systemName: "text.cursor")
                    .font(.body.weight(.semibold))
                    .frame(width: 44, height: 44)
                    .contentShape(Rectangle())
            }
            .accessibilityLabel("Select terminal text to copy")
        }
        .padding(.horizontal, 4)
        .background(Color(UIColor.systemBackground))
    }

    // MARK: - Output

    private var outputView: some View {
        Group {
            if experimentalTerminalRenderer {
                RemoteTerminalRendererView(client: client)
                    .contextMenu {
                        Button("Select Text", systemImage: "text.cursor", action: captureTerminalSelection)
                    }
            } else {
                RemoteTerminalTextView(
                    text: renderANSI ? client.outputText : client.strippedOutputText,
                    fontSize: CGFloat(terminalFontSize),
                    colorScheme: client.terminalRenderer.colorScheme,
                    isAwayFromBottom: $textAwayFromBottom,
                    scrollToBottomToken: scrollToBottomToken
                )
            }
        }
        .sheet(item: $terminalSelection) { snapshot in
            RemoteTerminalSelectionView(text: snapshot.text, fontSize: CGFloat(terminalFontSize))
        }
        .overlay(alignment: .bottomTrailing) {
            if !experimentalTerminalRenderer, textAwayFromBottom {
                JumpToLatestButton { scrollToBottomToken += 1 }
                    .padding(6)
                    .transition(.scale.combined(with: .opacity))
            }
        }
        .animation(.easeInOut(duration: 0.2), value: textAwayFromBottom)
    }

    private func captureTerminalSelection() {
        let text: String
        if experimentalTerminalRenderer, let grid = client.terminalRenderer.renderState {
            text = grid.selectableText
        } else {
            text = client.strippedOutputText
        }
        terminalSelection = RemoteTerminalSelectionSnapshot(text: text)
    }

    private var activeTabMenuLabel: String {
        guard let activeTab else {
            return client.tabInventoryState == .syncing ? "Syncing tabs…" : "No remote tabs"
        }
        return activeTab.title
    }

    private var activeTab: RemoteTab? {
        client.tabs.first(where: { $0.tabID == client.activeTabID })
    }

    private var activeTabIsMCPControlled: Bool {
        activeTab?.isMCPControlled ?? false
    }

    private var activeToolName: String? {
        guard client.liveActivityState?.tabID == client.activeTabID else { return nil }
        return client.liveActivityState?.toolName
    }

    private var activeProjectName: String? {
        let activityProject = client.liveActivityState?.tabID == client.activeTabID ? client.liveActivityState?.projectName : nil
        return activityProject ?? activeTab?.projectName
    }

    private var activeBranchName: String? {
        activeTab?.branchName
    }

    private var activeTabStatusColor: Color? {
        guard let activity = client.liveActivityState, activity.tabID == client.activeTabID else { return nil }
        return statusColor(for: activity.status)
    }

    private var activeTabStatusDescription: String? {
        guard let activity = client.liveActivityState, activity.tabID == client.activeTabID else { return nil }
        return statusWord(for: activity.status)
    }

    private func statusColor(for status: RemoteActivityStatus) -> Color {
        switch status {
        case .approvalRequired, .waitingInput: return .orange
        case .failed: return .red
        case .completed: return .green
        case .running: return .blue
        case .idle: return .secondary
        }
    }

    private func statusWord(for status: RemoteActivityStatus) -> String? {
        switch status {
        case .approvalRequired: return "needs approval"
        case .waitingInput: return "waiting"
        case .failed: return "failed"
        case .completed: return "done"
        case .running: return "running"
        case .idle: return nil
        }
    }

    @ViewBuilder
    private func metadataChip(_ text: String, systemImage: String) -> some View {
        Label(text, systemImage: systemImage)
            .font(.system(.caption, design: .rounded).weight(.medium))
            .lineLimit(1)
            .padding(.horizontal, 10)
            .padding(.vertical, 6)
            .background(Color(UIColor.tertiarySystemBackground))
            .clipShape(Capsule(style: .continuous))
    }

}

// MARK: - Unpaired empty state

private struct UnpairedTerminalView: View {
    @Binding var isPairingPresented: Bool

    var body: some View {
        ContentUnavailableView {
            Label("Not Connected", systemImage: "macbook.and.iphone")
        } description: {
            Text("Pair this iPhone with Chau7 running on your Mac to view sessions, respond to approvals, and steer your agents.")
        } actions: {
            Button {
                isPairingPresented = true
            } label: {
                Label("Pair with your Mac", systemImage: "qrcode.viewfinder")
            }
            .buttonStyle(RemoteActionStyle())
        }
    }
}

struct JumpToLatestButton: View {
    let action: () -> Void

    var body: some View {
        Button(action: action) {
            Image(systemName: "arrow.down")
                .font(.system(size: 16, weight: .semibold))
                .foregroundStyle(.white)
                .frame(width: 34, height: 34)
                .background(Color.accentColor, in: Circle())
                .shadow(radius: 4, y: 2)
                .frame(width: 44, height: 44)
                .contentShape(Rectangle())
        }
        .accessibilityLabel("Jump to latest output")
    }
}

// MARK: - Connection Status Symbol

/// Compact connection indicator with three visual states driven by
/// `RemoteClient.ConnectionPhase`:
/// - `.connected` → green check
/// - `.connecting` → three orange bouncing dots
/// - `.warning` / `.disconnected` → red cross
private struct ConnectionStatusSymbol: View {
    let phase: RemoteClient.ConnectionPhase

    var body: some View {
        switch phase {
        case .connected:
            Image(systemName: "checkmark.circle.fill")
                .font(.headline)
                .foregroundStyle(.green)
        case .connecting:
            BouncingDots()
        case .warning, .disconnected:
            Image(systemName: "xmark.circle.fill")
                .font(.headline)
                .foregroundStyle(.red)
        }
    }
}

/// Three small orange dots that bounce vertically in sequence, phased by index,
/// to signal an in-progress connection. Sized to fit a toolbar/line height.
private struct BouncingDots: View {
    @State private var animating = false

    private let dotSize: CGFloat = 5
    private let bounce: CGFloat = 4

    var body: some View {
        HStack(spacing: 3) {
            ForEach(0..<3, id: \.self) { index in
                Circle()
                    .fill(.orange)
                    .frame(width: dotSize, height: dotSize)
                    .offset(y: animating ? -bounce : bounce)
                    .animation(
                        .easeInOut(duration: 0.4)
                            .repeatForever(autoreverses: true)
                            .delay(Double(index) * 0.15),
                        value: animating
                    )
            }
        }
        .onAppear { animating = true }
        .accessibilityHidden(true)
    }
}
