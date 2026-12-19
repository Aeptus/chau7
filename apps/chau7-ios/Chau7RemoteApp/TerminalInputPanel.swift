import Chau7Core
import SwiftUI

/// Keep local edits out of the terminal renderer's view updates.
struct TerminalInputPanel: View {
    let client: RemoteClient
    @Binding var inputFocused: Bool
    let onSent: () -> Void

    @AppStorage(AppSettings.holdToSendKey) private var holdToSend = AppSettings.holdToSendDefault
    @AppStorage(AppSettings.showKeyboardBarKey) private var showKeyboardBar = AppSettings.showKeyboardBarDefault
    @AppStorage(AppSettings.logKeystrokesKey) private var logKeystrokes = AppSettings.logKeystrokesDefault
    @State private var drafts = RemoteTerminalDrafts()
    /// The user hid an auto-surfaced key row for the current waiting episode.
    /// Reset when the active tab's need signal rises again, so the row
    /// re-appears for the NEXT menu without permanently re-pinning itself.
    @State private var autoKeysDismissed = false
    @State private var sendCount = 0
    @State private var pendingProtectedSend: ProtectedRemoteSend?

    private var submission: RemoteInputSubmissionState { drafts[client.activeTabID] }
    private var inputText: String { submission.draft }
    private var canSendDraft: Bool { submission.canSubmit && client.canSendInput }

    var body: some View {
        VStack(spacing: 0) {
            if showsPinnedControlKeys { controlKeyRow }
            if let text = submission.uncertainText {
                deliveryWarning(text, tabID: client.activeTabID)
            }
            inputBar
        }
        .background(Color(UIColor.secondarySystemBackground))
        .sensoryFeedback(.impact(flexibility: .solid, intensity: 0.5), trigger: sendCount)
        .onChange(of: client.activeTabNeedsMenuKeys) { _, needed in
            if needed { autoKeysDismissed = false }
        }
        .onChange(of: client.pairingInfo) {
            drafts = RemoteTerminalDrafts()
            pendingProtectedSend = nil
        }
        .alert("Protected Remote Action", isPresented: protectedSendBinding) {
            Button("Cancel", role: .cancel) {
                pendingProtectedSend = nil
            }
            Button("Request Approval", role: .destructive) {
                guard let pendingProtectedSend else { return }
                defer { self.pendingProtectedSend = nil }
                guard client.pairingInfo == pendingProtectedSend.pairing,
                      client.activeTabID == pendingProtectedSend.tabID,
                      let target = client.tabs.first(where: { $0.tabID == pendingProtectedSend.tabID }),
                      target.inputPaneID == pendingProtectedSend.paneID,
                      inputText == pendingProtectedSend.text, canSendDraft else {
                    client.lastError = "The terminal or draft changed. Review it before sending."
                    return
                }
                client.recordProtectedActionSubmission(
                    text: pendingProtectedSend.text,
                    flaggedAction: pendingProtectedSend.flaggedAction
                )
                _ = startInputSubmission(
                    pendingProtectedSend.text,
                    appendNewline: pendingProtectedSend.appendNewline,
                    trigger: "protected_approval"
                )
            }
        } message: {
            Text(pendingProtectedSend?.message ?? "")
        }
    }

    private func deliveryWarning(_ text: String, tabID: UInt32) -> some View {
        HStack {
            VStack(alignment: .leading, spacing: 4) {
                Label("Delivery uncertain. Check the terminal before retrying.", systemImage: "exclamationmark.triangle")
                    .foregroundStyle(.orange)
                ScrollView {
                    Text(verbatim: text)
                        .font(.caption.monospaced())
                        .textSelection(.enabled)
                        .frame(maxWidth: .infinity, alignment: .leading)
                }
                .frame(maxHeight: 64)
            }
            Button("Dismiss") { drafts[tabID].acknowledgeDeliveryUncertainty() }
                .frame(minHeight: 44)
        }
        .font(.caption)
        .padding(.horizontal, 12)
    }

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
        }
        .frame(maxWidth: .infinity)
        .background(Color(UIColor.tertiarySystemBackground))
    }

    // MARK: - Input Bar

    private var inputBar: some View {
        let tabID = client.activeTabID
        return HStack(spacing: 0) {
            Button {
                withAnimation(.easeInOut(duration: 0.15)) { toggleControlKeyRow() }
            } label: {
                Image(systemName: "command")
                    .font(.title3)
                    .frame(width: 44, height: 44)
            }
            .disabled(!client.canSendInput)
            .accessibilityLabel(controlKeyRowRequested ? "Hide terminal shortcut keys" : "Show terminal shortcut keys")

            RemoteTerminalComposer(
                text: Binding(get: { drafts[tabID].draft }, set: { value in
                    if logKeystrokes { logKeystrokeDelta(from: drafts[tabID].draft, to: value) }
                    drafts[tabID].draft = value
                }),
                isFocused: $inputFocused,
                holdToSend: holdToSend,
                onSubmit: {
                    guard tabID == client.activeTabID else { return }
                    submitInput(trigger: "return_key")
                }
            )
            .frame(minHeight: 44)
            .background(Color(UIColor.tertiarySystemFill), in: RoundedRectangle(cornerRadius: 12))
            .overlay(alignment: .leading) {
                if inputText.isEmpty {
                    Text("Command").foregroundStyle(.secondary)
                        .padding(.leading, 8)
                        .allowsHitTesting(false)
                        .accessibilityHidden(true)
                }
            }

            if inputFocused {
                Button { inputFocused = false } label: {
                    Image(systemName: "keyboard.chevron.compact.down")
                        .font(.title3)
                        .frame(width: 44, height: 44)
                }
                .accessibilityLabel("Hide keyboard")
            }

            if submission.isPending {
                ProgressView().frame(width: 44, height: 44).accessibilityLabel("Sending")
            } else {
                sendButton
            }
        }
        .padding(4)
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

    @ViewBuilder
    private var typeTextButton: some View {
        let isEnabled = canSendDraft && RemoteComposerInputPolicy.canTypeWithoutReturn(inputText)
        if holdToSend {
            HoldToSendButton(isEnabled: isEnabled, title: "Type Text") {
                submitInput(trigger: "type_text_button", appendReturn: false)
            }
        } else {
            Button {
                submitInput(trigger: "type_text_button", appendReturn: false)
            } label: {
                Text("Type Text")
                    .keyCap()
            }
            .buttonStyle(.plain)
            .disabled(!isEnabled)
            .accessibilityHint("Type the draft in the terminal without pressing Return.")
        }
    }

    @ViewBuilder
    private var sendButton: some View {
        if holdToSend {
            HoldToSendButton(isEnabled: canSendDraft) {
                submitInput()
            }
        } else {
            Button(action: { submitInput() }) {
                Image(systemName: "arrow.up.circle.fill")
                    .font(.title2)
                    .frame(width: 44, height: 44)
            }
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
                pairing: client.pairingInfo,
                paneID: client.tabs.first(where: { $0.tabID == client.activeTabID })?.inputPaneID,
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
        trigger: String
    ) -> Bool {
        let sendID = UUID()
        let targetTabID = client.activeTabID
        guard drafts[targetTabID].draft == text, drafts[targetTabID].begin(id: sendID) != nil else { return false }
        let submittedPairing = client.pairingInfo

        let completion: @MainActor (RemoteSendOutcome) -> Void = { outcome in
            // `pairingInfo` changes before SwiftUI delivers its `onChange`
            // update. A close triggered by that change can synchronously
            // settle this old send, so fence it here as well as in the view.
            guard self.client.pairingInfo == submittedPairing else { return }
            guard self.drafts[targetTabID].resolve(id: sendID, outcome: outcome) else { return }
            if outcome == .transportCompleted {
                DiagnosticsLog.shared.info(.input, "Input send completed by transport", [
                    "trigger": trigger,
                    "bytes": String(text.utf8.count),
                    "tab_id": String(targetTabID)
                ])
                if self.client.activeTabID == targetTabID {
                    sendCount += 1
                    onSent()
                }
            } else {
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
            drafts[targetTabID].cancel(id: sendID)
        }
        return acceptedByTransport
    }

    private var protectedSendBinding: Binding<Bool> {
        Binding(
            get: { pendingProtectedSend != nil },
            set: { isPresented in
                if !isPresented {
                    pendingProtectedSend = nil
                }
            }
        )
    }
}

private extension View {
    func keyCap() -> some View {
        padding(.horizontal, 8)
            .frame(minWidth: 40, minHeight: 34)
            .background(Color(UIColor.quaternarySystemFill), in: RoundedRectangle(cornerRadius: 7))
            .frame(minWidth: 44, minHeight: 44)
            .contentShape(Rectangle())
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
            .frame(width: 30, height: 30)
            if let title {
                Text(title)
                    .font(.subheadline)
            }
        }
        .frame(minWidth: 44, minHeight: 44)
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
                .keyCap()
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
    let pairing: RemotePairingPayload?
    let paneID: UUID?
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
