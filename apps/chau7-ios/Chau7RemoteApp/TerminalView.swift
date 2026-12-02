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

    @AppStorage(AppSettings.holdToSendKey) private var holdToSend = AppSettings.holdToSendDefault
    @AppStorage(AppSettings.renderANSIKey) private var renderANSI = AppSettings.renderANSIDefault
    @AppStorage(AppSettings.experimentalTerminalRendererKey)
    private var experimentalTerminalRenderer = AppSettings.experimentalTerminalRendererDefault
    @AppStorage(AppSettings.showKeyboardBarKey) private var showKeyboardBar = AppSettings.showKeyboardBarDefault
    @AppStorage(AppSettings.terminalFontSizeKey) private var terminalFontSize = AppSettings.terminalFontSizeDefault

    @State private var drafts = RemoteTerminalDrafts()
    private var inputText: String {
        get { drafts[client.activeTabID] }
        nonmutating set { drafts[client.activeTabID] = newValue }
    }
    @State private var inputSubmission = RemoteInputSubmissionState()
    @State private var inputDeliveryWarning: String?
    @State private var terminalSelection: RemoteTerminalSelectionSnapshot?
    @State private var showsActualTerminalSize = false
    @State private var showsTabPicker = false
    /// The user hid an auto-surfaced key row for the current waiting episode.
    /// Reset when the active tab's need signal rises again, so the row
    /// re-appears for the NEXT menu without permanently re-pinning itself.
    @State private var autoKeysDismissed = false
    @State private var sendCount = 0
    @State private var justSent = false
    @State private var pendingProtectedSend: ProtectedRemoteSend?
    @State private var textAwayFromBottom = false
    @State private var scrollToBottomToken = 0
    @State private var isErrorExpanded = false
    @State private var isKeyboardVisible = false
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
                isConnected: client.isConnected && client.tabInventoryState == .ready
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
        .alert("Protected Remote Action", isPresented: protectedSendBinding) {
            Button("Cancel", role: .cancel) {
                if let pendingProtectedSend {
                    drafts[pendingProtectedSend.tabID] = pendingProtectedSend.text
                }
                pendingProtectedSend = nil
            }
            Button("Request Approval", role: .destructive) {
                guard let pendingProtectedSend else { return }
                // Re-validate the pinned tab: the target may have closed or
                // been replaced while the confirmation was on screen. Refuse
                // rather than silently retargeting the command.
                guard let stillValidTab = client.tabs.first(where: { $0.tabID == pendingProtectedSend.tabID }) else {
                    DiagnosticsLog.shared.warn(.input, "Protected action refused: target tab is gone", [
                        "tab_id": String(pendingProtectedSend.tabID),
                        "action": pendingProtectedSend.flaggedAction
                    ])
                    client.lastError = "That terminal is no longer available, so the command was not sent."
                    drafts[pendingProtectedSend.tabID] = pendingProtectedSend.text
                    self.pendingProtectedSend = nil
                    return
                }
                // Make the pinned tab current so what the user confirmed is what
                // runs, then send explicitly to it.
                if client.activeTabID != pendingProtectedSend.tabID {
                    client.switchTab(pendingProtectedSend.tabID)
                }
                client.recordProtectedActionSubmission(
                    text: pendingProtectedSend.text,
                    flaggedAction: pendingProtectedSend.flaggedAction
                )
                _ = startInputSubmission(
                    pendingProtectedSend.text,
                    appendNewline: pendingProtectedSend.appendNewline,
                    to: stillValidTab.tabID,
                    trigger: "protected_approval"
                )
                self.pendingProtectedSend = nil
            }
        } message: {
            Text(pendingProtectedSend?.message ?? "")
        }
        .onChange(of: client.pairingInfo) { oldPairing, newPairing in
            guard oldPairing != newPairing else { return }
            // Drafts and protected confirmations are scoped to the terminal
            // the user was viewing. Never carry them into a newly paired Mac.
            drafts = RemoteTerminalDrafts()
            inputSubmission = RemoteInputSubmissionState()
            inputDeliveryWarning = nil
            pendingProtectedSend = nil
            inputFocused = false
        }
    }

    private var pairedContent: some View {
        VStack(spacing: 0) {
            statusBar
            tabsBar
            outputView
            // Keep the terminal shortcut row in the flow above the composer.
            if showsPinnedControlKeys {
                controlKeyRow
            }
            if let inputDeliveryWarning {
                HStack(spacing: 6) {
                    Image(systemName: "exclamationmark.triangle.fill")
                    Text(inputDeliveryWarning)
                        .frame(maxWidth: .infinity, alignment: .leading)
                    Button("Dismiss") {
                        self.inputSubmission.acknowledgeDeliveryUncertainty()
                        self.inputDeliveryWarning = nil
                    }
                        .buttonStyle(.plain)
                }
                .font(.caption)
                .foregroundStyle(.orange)
                .padding(.horizontal, 12)
            }
            inputBar
        }
        .animation(.easeInOut(duration: 0.15), value: showsPinnedControlKeys)
        .onReceive(NotificationCenter.default.publisher(for: UIResponder.keyboardWillShowNotification)) { _ in
            isKeyboardVisible = true
        }
        .onReceive(NotificationCenter.default.publisher(for: UIResponder.keyboardWillHideNotification)) { _ in
            isKeyboardVisible = false
        }
        .onChange(of: client.activeTabNeedsMenuKeys) { _, needed in
            if needed { autoKeysDismissed = false }
        }
    }

    // MARK: - Status

    /// Compact, tappable connection indicator that sits at the start of the
    /// tabs bar. Tap toggles connect/disconnect; long-press opens connection
    /// settings. Replaces the old full-width status header + connect button.
    private var connectionStatusSymbol: some View {
        ConnectionStatusSymbol(phase: client.connectionPhase)
            .frame(width: 34, height: 34)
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
                                // Show the whole reason: the actionable sentence
                                // ("Scan a fresh QR code...") is usually last.
                                Text(error)
                                    .font(.caption2)
                                    .foregroundStyle(.secondary)
                                    .lineLimit(4)
                                    .truncationMode(.tail)
                                    .fixedSize(horizontal: false, vertical: true)
                            }
                            Spacer(minLength: 0)
                            Image(systemName: isErrorExpanded ? "chevron.up" : "chevron.down")
                                .font(.caption2)
                                .foregroundStyle(.secondary)
                        }
                        .frame(maxWidth: .infinity, alignment: .leading)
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
                    VStack(alignment: .leading, spacing: 8) {
                        Text(error)
                            .font(.caption)
                            .foregroundStyle(.primary)
                            .fixedSize(horizontal: false, vertical: true)
                            .frame(maxWidth: .infinity, alignment: .leading)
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
                            .buttonStyle(.borderless)
                            .controlSize(.small)
                            Spacer()
                        }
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
        .buttonStyle(.bordered)
        .controlSize(.small)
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
        .buttonStyle(.bordered)
        .controlSize(.small)
        .accessibilityHint("Reconnect to your Mac with the current pairing.")
    }

    // MARK: - Tabs

    private var tabsBar: some View {
        HStack(spacing: 10) {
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
                .frame(minHeight: 44)
                .background(Color(UIColor.secondarySystemBackground))
                .clipShape(RoundedRectangle(cornerRadius: 12, style: .continuous))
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
        }
        .padding(.horizontal)
        .padding(.vertical, 2)
        .background(Color(UIColor.systemBackground))
    }

    // MARK: - Output

    private var outputView: some View {
        Group {
            if experimentalTerminalRenderer {
                RemoteTerminalRendererView(client: client, fitAlternateScreenWidth: !showsActualTerminalSize)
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
        .overlay(alignment: .topTrailing) {
            HStack(spacing: 8) {
                if experimentalTerminalRenderer,
                   client.terminalRenderer.isActiveAlternateScreen,
                   client.terminalRenderer.renderState != nil {
                    Button {
                        showsActualTerminalSize.toggle()
                    } label: {
                        Image(systemName: showsActualTerminalSize
                            ? "arrow.down.right.and.arrow.up.left"
                            : "arrow.up.left.and.arrow.down.right")
                            .font(.system(size: 16, weight: .semibold))
                            .frame(width: 44, height: 44)
                            .background(Color(UIColor.secondarySystemBackground), in: Circle())
                    }
                    .accessibilityLabel(showsActualTerminalSize ? "Fit terminal to width" : "Show terminal at actual size")
                    .accessibilityHint(showsActualTerminalSize ? "Shows the entire terminal width" : "Uses your terminal text size and allows panning")
                }
                Button(action: captureTerminalSelection) {
                    Image(systemName: "text.cursor")
                        .font(.system(size: 16, weight: .semibold))
                        .frame(width: 44, height: 44)
                        .background(Color(UIColor.secondarySystemBackground), in: Circle())
                }
                .accessibilityLabel("Select terminal text to copy")
            }
            .padding(12)
        }
        .onChange(of: client.activeTabID) { _, _ in
            showsActualTerminalSize = false
        }
        .onChange(of: client.terminalRenderer.isActiveAlternateScreen) { _, active in
            if !active { showsActualTerminalSize = false }
        }
        .sheet(item: $terminalSelection) { snapshot in
            RemoteTerminalSelectionView(text: snapshot.text, fontSize: CGFloat(terminalFontSize))
        }
        .overlay(alignment: .bottom) {
            if justSent {
                sentConfirmationToast
                    .padding(.bottom, 12)
                    .transition(.move(edge: .bottom).combined(with: .opacity))
            }
        }
        .overlay(alignment: .bottomTrailing) {
            if !experimentalTerminalRenderer, textAwayFromBottom {
                jumpToLatestButton
                    .padding(.trailing, 14)
                    .padding(.bottom, 14)
                    .transition(.scale.combined(with: .opacity))
            }
        }
        .animation(.easeInOut(duration: 0.2), value: textAwayFromBottom)
        .animation(.easeInOut(duration: 0.2), value: justSent)
    }

    private var jumpToLatestButton: some View {
        Button(action: jumpToLatest) {
            Image(systemName: "arrow.down")
                .font(.system(size: 16, weight: .semibold))
                .foregroundStyle(.white)
                .frame(width: 44, height: 44)
                .background(Color.accentColor, in: Circle())
                .shadow(radius: 4, y: 2)
        }
        .accessibilityLabel("Jump to latest output")
    }

    private var sentConfirmationToast: some View {
        Label("Sent", systemImage: "checkmark.circle.fill")
            .font(.caption.weight(.semibold))
            .foregroundStyle(.white)
            .padding(.horizontal, 12)
            .padding(.vertical, 7)
            .background(.green.opacity(0.92), in: Capsule())
            .accessibilityHidden(true)
    }

    // MARK: - Control Keys

    /// The pinned fixed row shows when the user opted in via the toggle OR the
    /// active tab is waiting on a menu/input (auto-surface — the signal only
    /// ever adds visibility), AND the keyboard is down — otherwise the
    /// accessory bar covers typing.
    /// Visible when pinned by the user OR auto-surfaced because the active
    /// tab waits on a menu (unless the user dismissed it for this episode).
    /// The keyboard button is authoritative: it always toggles this off/on.
    private var showsPinnedControlKeys: Bool {
        controlKeyRowRequested && client.canSendInput
    }

    private var controlKeyRowRequested: Bool {
        showKeyboardBar || (client.activeTabNeedsMenuKeys && !autoKeysDismissed)
    }

    /// Terminal keys stay above the composer while the iOS keyboard is open.
    private var controlKeyRow: some View {
        ScrollView(.horizontal, showsIndicators: false) {
            HStack(spacing: 0) {
                typeTextButton
                Divider().frame(height: 24).padding(.horizontal, 4)
                TermKey("\u{2191}", labelText: "Up arrow", send: "\u{1B}[A", semantic: .init(key: "up"), client: client)
                TermKey("\u{2193}", labelText: "Down arrow", send: "\u{1B}[B", semantic: .init(key: "down"), client: client)
                TermKey("\u{23CE}", labelText: "Return", send: "\r", semantic: .init(key: "enter"), client: client)
                TermKey("esc", labelText: "Escape", send: "\u{1B}", semantic: .init(key: "escape"), client: client)
                TermKey("tab", labelText: "Tab", send: "\t", semantic: .init(key: "tab"), client: client)
                TermKey("\u{232B}", labelText: "Backspace", send: "\u{7F}", semantic: .init(key: "backspace"), client: client)
                TermKey("\u{2190}", labelText: "Left arrow", send: "\u{1B}[D", semantic: .init(key: "left"), client: client)
                TermKey("\u{2192}", labelText: "Right arrow", send: "\u{1B}[C", semantic: .init(key: "right"), client: client)
                TermKey("\u{21E7}\u{21E5}", labelText: "Shift Tab", send: "\u{1B}[Z", semantic: .init(key: "tab", modifiers: ["shift"]), client: client)
                TermKey("^C", labelText: "Control C", send: "\u{03}", semantic: .init(key: "c", modifiers: ["control"]), client: client)
                TermKey("^D", labelText: "Control D", send: "\u{04}", semantic: .init(key: "d", modifiers: ["control"]), client: client)
                TermKey("^Z", labelText: "Control Z", send: "\u{1A}", semantic: .init(key: "z", modifiers: ["control"]), client: client)
                TermKey("^L", labelText: "Control L", send: "\u{0C}", semantic: .init(key: "l", modifiers: ["control"]), client: client)
            }
            .padding(.horizontal, 8)
            .padding(.vertical, 4)
        }
        .frame(maxWidth: .infinity)
        .background(Color(UIColor.tertiarySystemBackground))
    }

    // MARK: - Input Bar

    private func captureTerminalSelection() {
        let text: String
        if experimentalTerminalRenderer, let grid = client.terminalRenderer.renderState {
            text = grid.selectableText
        } else {
            text = client.strippedOutputText
        }
        terminalSelection = RemoteTerminalSelectionSnapshot(text: text)
    }

    private var inputBar: some View {
        let tabID = client.activeTabID
        return HStack(spacing: 8) {
            Button(action: toggleSoftwareKeyboard) {
                Image(systemName: isKeyboardVisible ? "keyboard.chevron.compact.down" : "keyboard")
                    .font(.title3)
                    .frame(width: 44, height: 44)
            }
            .accessibilityLabel(isKeyboardVisible ? "Hide keyboard" : "Show keyboard")
            .accessibilityHint(isKeyboardVisible ? "Dismiss the software keyboard." : "Show the software keyboard.")

            Button {
                withAnimation(.easeInOut(duration: 0.15)) { toggleControlKeyRow() }
            } label: {
                Image(systemName: "command")
                    .font(.title3)
                    .frame(width: 44, height: 44)
            }
            .disabled(!client.canSendInput)
            .accessibilityLabel(controlKeyRowRequested ? "Hide terminal shortcut keys" : "Show terminal shortcut keys")

            RemoteTerminalComposer(text: Binding(get: { drafts[tabID] }, set: { drafts[tabID] = $0 }), isFocused: $inputFocused,
                                   holdToSend: holdToSend, onSubmit: { submitInput(trigger: "return_key") })
                .disabled(inputSubmission.isPending)
                .background(Color(UIColor.tertiarySystemFill), in: RoundedRectangle(cornerRadius: 8))
                .overlay(alignment: .topLeading) {
                    if inputText.isEmpty {
                        Text("Input").foregroundStyle(.secondary)
                            .padding(.horizontal, 8).padding(.vertical, 8)
                            .allowsHitTesting(false)
                    }
                }
                .onChange(of: inputText) { oldValue, newValue in
                    logKeystrokeDelta(from: oldValue, to: newValue)
                }

            PasteButton(payloadType: String.self) { strings in
                inputText += strings.joined(separator: "\n")
                inputFocused = true
            }
            .disabled(inputSubmission.isPending)
            .labelStyle(.iconOnly)
            .accessibilityLabel("Paste into terminal input")
            .accessibilityHint("Review pasted text, then use Send.")

            sendButton
        }
        .padding(.horizontal, 12)
        .padding(.vertical, 8)
        .background(Color(UIColor.secondarySystemBackground))
    }

    private func toggleSoftwareKeyboard() {
        if isKeyboardVisible {
            inputFocused = false
        } else {
            // Clear stale focus first in case iOS dismissed the keyboard while
            // leaving the text field focused (for example, an interactive swipe).
            inputFocused = false
            Task { @MainActor in
                await Task.yield()
                inputFocused = true
            }
        }
    }

    /// Hide always wins over any reason the row is visible: hiding an
    /// auto-surfaced row dismisses it for this waiting episode (it returns
    /// for the next menu); hiding a pinned row unpins it. Showing pins it.
    private func toggleControlKeyRow() {
        if controlKeyRowRequested {
            showKeyboardBar = false
            autoKeysDismissed = true
        } else {
            showKeyboardBar = true
        }
    }

    private var canSendDraft: Bool {
        !inputText.isEmpty && client.canSendInput && !inputSubmission.isPending
            && !inputSubmission.requiresRetryAcknowledgement
    }

    @ViewBuilder
    private var typeTextButton: some View {
        let isEnabled = canSendDraft && RemoteComposerInputPolicy.canTypeWithoutReturn(inputText)
        if holdToSend {
            HoldToSendButton(isEnabled: isEnabled, title: "Type Text") {
                submitInput(trigger: "type_text_button", appendReturn: false)
            }
            .sensoryFeedback(.impact(flexibility: .solid, intensity: 0.5), trigger: sendCount)
        } else {
            Button {
                submitInput(trigger: "type_text_button", appendReturn: false)
            } label: {
                Text("Type Text")
                    .font(.subheadline)
                    .padding(.horizontal, 10)
                    .frame(minHeight: 44)
            }
            .buttonStyle(.bordered)
            .disabled(!isEnabled)
            .sensoryFeedback(.impact(flexibility: .solid, intensity: 0.5), trigger: sendCount)
            .accessibilityHint("Type the draft in the terminal without pressing Return.")
        }
    }

    @ViewBuilder
    private var sendButton: some View {
        if holdToSend {
            HoldToSendButton(isEnabled: canSendDraft) {
                submitInput()
            }
            .sensoryFeedback(.impact(flexibility: .solid, intensity: 0.5), trigger: sendCount)
        } else {
            Button(action: { submitInput() }) {
                Image(systemName: "arrow.up.circle.fill")
                    .font(.title2)
                    .frame(width: 44, height: 44)
            }
            .sensoryFeedback(.impact(flexibility: .solid, intensity: 0.5), trigger: sendCount)
            .disabled(!canSendDraft)
            .accessibilityLabel("Send")
        }
    }

    private func logKeystrokeDelta(from oldValue: String, to newValue: String) {
        guard oldValue != newValue else { return }
        let commonPrefix = oldValue.commonPrefix(with: newValue)
        let prefixCount = commonPrefix.count
        if newValue.count > oldValue.count {
            let inserted = String(newValue.dropFirst(prefixCount))
            DiagnosticsLog.shared.keystroke(inserted, field: "terminal_input", extra: ["op": "insert"])
        } else {
            let removedCount = oldValue.count - newValue.count
            DiagnosticsLog.shared.keystroke(
                "<delete \(removedCount)>",
                field: "terminal_input",
                extra: ["op": "delete"]
            )
        }
    }

    private func submitInput(trigger: String = "send_button", appendReturn: Bool = true) {
        let text = inputText
        guard canSendDraft, appendReturn || RemoteComposerInputPolicy.canTypeWithoutReturn(text) else { return }

        DiagnosticsLog.shared.info(.input, "Submit requested", [
            "trigger": trigger,
            "bytes": String(text.utf8.count),
            "tab_id": String(client.activeTabID),
            "can_send": client.canSendInput ? "true" : "false"
        ])

        if let flaggedAction = client.flaggedProtectedAction(for: text) {
            client.recordProtectedActionPrompt(text: text, flaggedAction: flaggedAction)
            DiagnosticsLog.shared.warn(.input, "Submit held for protected action", ["action": flaggedAction])
            pendingProtectedSend = ProtectedRemoteSend(
                text: text,
                flaggedAction: flaggedAction,
                message: "\(flaggedAction) requires a second approval before it is forwarded to your Mac.",
                tabID: client.activeTabID,
                appendNewline: appendReturn
            )
            return
        }

        // A digit answering an on-screen selection menu acts on the keypress
        // itself; the terminator would arrive as a separate delayed Enter and
        // land on whatever the TUI renders next. Drop it for those sends.
        let suppressTerminator = appendReturn && RemoteMenuKeyHeuristics.shouldSuppressSubmitTerminator(
            text: text,
            hasPendingPromptForActiveTab: client.pendingInteractivePrompts
                .contains { $0.tabID == client.activeTabID }
        )
        if suppressTerminator {
            DiagnosticsLog.shared.info(.input, "Submit terminator suppressed for menu digit", [
                "trigger": trigger,
                "tab_id": String(client.activeTabID)
            ])
        }

        guard startInputSubmission(
            text,
            appendNewline: appendReturn && !suppressTerminator,
            trigger: trigger
        ) else {
            DiagnosticsLog.shared.error(.input, "Submit blocked", [
                "trigger": trigger,
                "reason": client.lastError ?? "unknown"
            ])
            return
        }
    }

    @MainActor
    private func startInputSubmission(
        _ text: String,
        appendNewline: Bool,
        to tabID: UInt32? = nil,
        trigger: String
    ) -> Bool {
        let sendID = UUID()
        guard inputSubmission.begin(id: sendID, text: text) else { return false }
        let submittedPairing = client.pairingInfo
        let targetTabID = tabID ?? client.activeTabID
        let targetTabTitle = client.tabs.first(where: { $0.tabID == targetTabID })?.title ?? "terminal"

        let completion: @MainActor (RemoteSendOutcome) -> Void = { outcome in
            // `pairingInfo` changes before SwiftUI delivers its `onChange`
            // update. A close triggered by that change can synchronously
            // settle this old send, so fence it here as well as in the view.
            guard self.client.pairingInfo == submittedPairing else { return }
            guard let resolution = self.inputSubmission.resolve(
                id: sendID,
                outcome: outcome,
                currentDraft: self.drafts[targetTabID]
            ) else { return }

            self.drafts[targetTabID] = resolution.draft
            if resolution.transportCompleted {
                self.inputDeliveryWarning = nil
                DiagnosticsLog.shared.info(.input, "Input send completed by transport", [
                    "trigger": trigger,
                    "bytes": String(text.utf8.count),
                    "tab_id": String(targetTabID)
                ])
                self.markSent()
            } else if resolution.deliveryUncertain {
                let message = "Delivery to \(targetTabTitle) is uncertain. Check it before dismissing and retrying."
                self.inputDeliveryWarning = message
                self.client.lastError = message
                DiagnosticsLog.shared.warn(.input, "Input delivery is uncertain; draft retained", [
                    "trigger": trigger,
                    "bytes": String(text.utf8.count),
                    "tab_id": String(targetTabID)
                ])
            }
        }

        let acceptedByTransport = self.client.sendInput(
            text,
            appendNewline: appendNewline,
            to: targetTabID,
            completion: completion
        )

        if !acceptedByTransport {
            self.inputSubmission.cancel(id: sendID)
        }
        return acceptedByTransport
    }

    private func markSent() {
        sendCount += 1
        scrollToBottomToken += 1
        withAnimation { justSent = true }
        Task {
            try? await Task.sleep(for: .milliseconds(900))
            withAnimation { justSent = false }
        }
    }

    private func jumpToLatest() {
        scrollToBottomToken += 1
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

    private var protectedSendBinding: Binding<Bool> {
        Binding(
            get: { pendingProtectedSend != nil },
            set: { isPresented in
                if !isPresented {
                    // Restore input text when dismissed via swipe (not via Cancel/Submit)
                    if let pending = pendingProtectedSend {
                        drafts[pending.tabID] = pending.text
                    }
                    pendingProtectedSend = nil
                }
            }
        )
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
            .buttonStyle(.borderedProminent)
        }
    }
}

// MARK: - Hold to Send

/// A hold-to-send button that fills a progress ring over the hold duration so
/// users understand they must keep holding, and fires once the threshold is met.
struct HoldToSendButton: View {
    let isEnabled: Bool
    var title: String?
    let onFire: () -> Void

    @State private var progress: CGFloat = 0
    private let duration = 0.4

    var body: some View {
        HStack(spacing: 6) {
            ZStack {
                Circle()
                    .stroke(Color.secondary.opacity(0.25), lineWidth: 3)
                Circle()
                    .trim(from: 0, to: progress)
                    .stroke(Color.accentColor, style: StrokeStyle(lineWidth: 3, lineCap: .round))
                    .rotationEffect(.degrees(-90))
                Image(systemName: "hand.tap.fill")
                    .font(.title3)
                    .foregroundStyle(isEnabled ? Color.accentColor : Color.secondary)
            }
            .frame(width: 44, height: 44)
            if let title {
                Text(title)
                    .font(.subheadline)
            }
        }
        .contentShape(Rectangle())
        .opacity(isEnabled ? 1 : 0.5)
        .onLongPressGesture(minimumDuration: duration) {
            guard isEnabled else { return }
            onFire()
        } onPressingChanged: { pressing in
            guard isEnabled else {
                progress = 0
                return
            }
            if pressing {
                withAnimation(.linear(duration: duration)) { progress = 1 }
            } else {
                withAnimation(.easeOut(duration: 0.15)) { progress = 0 }
            }
        }
        .onChange(of: isEnabled) { _, newValue in
            if !newValue { progress = 0 }
        }
        .accessibilityElement(children: .ignore)
        .accessibilityLabel(title ?? "Hold to send")
        .accessibilityHint(title == nil
            ? "Touch and hold to send. With VoiceOver, double-tap to send."
            : "Touch and hold to type without pressing Return. With VoiceOver, double-tap to type.")
        .accessibilityAddTraits(.isButton)
        .accessibilityValue(isEnabled ? "" : "Unavailable")
        .accessibilityAction { if isEnabled { onFire() } }
    }
}

// MARK: - Subviews

struct TermKey: View {
    let label: String
    let accessibilityName: String
    let sequence: String
    /// Semantic identity of the key (TerminalKeyPress vocabulary). When set
    /// and the Mac advertises key_input, the press goes over the KEY_INPUT
    /// frame so the Mac's encoder resolves application-cursor mode and
    /// control combos; otherwise the raw `sequence` rides .input as before,
    /// which works against every Mac.
    let semanticKey: RemoteKeyInputPayload.Key?
    let client: RemoteClient
    @State private var tapCount = 0

    init(
        _ label: String,
        labelText: String,
        send sequence: String,
        semantic semanticKey: RemoteKeyInputPayload.Key? = nil,
        client: RemoteClient
    ) {
        self.label = label
        self.accessibilityName = labelText
        self.sequence = sequence
        self.semanticKey = semanticKey
        self.client = client
    }

    var body: some View {
        Button {
            tapCount += 1
            DiagnosticsLog.shared.keystroke(label, field: "key_bar", extra: ["op": "control_key"])
            let sent: Bool
            if let semanticKey, client.supportsKeyInput {
                sent = client.sendKeyInput([semanticKey])
            } else {
                sent = client.sendInput(sequence, appendNewline: false)
            }
            if !sent {
                DiagnosticsLog.shared.error(.input, "Control key blocked", [
                    "key": label,
                    "reason": client.lastError ?? "unknown"
                ])
            }
        } label: {
            Text(label)
                .font(.system(size: 13, design: .monospaced))
                .padding(.horizontal, 12)
                .padding(.vertical, 8)
                .frame(minWidth: 44, minHeight: 36)
                .background(Color(UIColor.quaternarySystemFill))
                .cornerRadius(6)
        }
        .sensoryFeedback(.impact(flexibility: .solid, intensity: 0.3), trigger: tapCount)
        .buttonStyle(.plain)
        .disabled(!client.canSendInput)
        .accessibilityLabel(accessibilityName)
    }
}

private struct ProtectedRemoteSend: Identifiable {
    let id = UUID()
    let text: String
    let flaggedAction: String
    let message: String
    /// The remote tab this action was composed against.
    ///
    /// `activeTabID` can change while the confirmation is on screen — the Mac
    /// can close the tab, or a Live Activity / push deep link can switch tabs.
    /// Resolving the target at *send* time would then forward a confirmed
    /// `killall …` to a shell the user never looked at, so the tab is pinned
    /// when the prompt is raised and re-validated before sending.
    let tabID: UInt32
    let appendNewline: Bool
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
