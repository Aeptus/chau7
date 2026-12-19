import Chau7Core
import SwiftUI
import UIKit

/// Shared keys and defaults for @AppStorage, preventing drift between views.
enum AppSettings {
    static let holdToSendKey = "hold_to_send"
    // Hold-to-send is the documented default: it guards against accidental sends
    // to a live terminal that may be driving an AI agent.
    static let holdToSendDefault = false
    static let renderANSIKey = "render_ansi"
    static let renderANSIDefault = false
    static let experimentalTerminalRendererKey = "experimental_terminal_renderer"
    // Rich (grid) renderer is the better default — it shows real color and
    // formatting and falls back to the plain text view when unavailable.
    static let experimentalTerminalRendererDefault = true
    static let showKeyboardBarKey = "show_keyboard_bar"
    static let showKeyboardBarDefault = false
    static let terminalFontSizeKey = "terminal_font_size"
    static let terminalFontSizeDefault = 13.0
    static let terminalFontSizeMin = 10.0
    static let terminalFontSizeMax = 22.0
    static let hasCompletedOnboardingKey = "has_completed_onboarding"

    // Terminal color scheme. Mirrors the macOS preset-only customization: the
    // preference stores a preset name, resolved to a shared `TerminalColorScheme`.
    static let colorSchemeNameKey = "terminal.colorSchemeName"
    static let colorSchemeNameDefault = TerminalColorScheme.default.name

    /// Resolves a preset name to its scheme, falling back to the default.
    static func colorScheme(named name: String) -> TerminalColorScheme {
        TerminalColorScheme.allPresets.first { $0.name == name } ?? .default
    }

    /// The scheme for the currently stored `colorSchemeName` preference.
    static var currentColorScheme: TerminalColorScheme {
        colorScheme(named: UserDefaults.standard.string(forKey: colorSchemeNameKey) ?? colorSchemeNameDefault)
    }

    // Diagnostics
    static let verboseLoggingKey = "diagnostics_verbose"
    static let verboseLoggingDefault = true
    // Keystroke capture is privacy-sensitive (it can record secrets typed into
    // the terminal), so it ships OFF and is only enabled after the user accepts
    // the first-run consent prompt — never silently on a fresh install.
    static let logKeystrokesKey = "diagnostics_log_keystrokes"
    static let logKeystrokesDefault = false
    static let keystrokeConsentPromptedKey = "diagnostics_keystroke_consent_prompted"
    static let keystrokeConsentPromptedDefault = false
    static let diagnosticsForegroundMarkerKey = "diagnostics_foreground_session_open"
    static let hideSensitiveNotificationsKey = "hide_sensitive_notifications"
    static let hideSensitiveNotificationsDefault = true
    static let issueReportContactKey = "issue_report_contact"
    static let issueReportSaveContactKey = "issue_report_save_contact"

    /// Reads the toggle honoring its `true` default (UserDefaults.bool returns
    /// false for an unset key, which would silently disable redaction).
    static var hideSensitiveNotifications: Bool {
        UserDefaults.standard.object(forKey: hideSensitiveNotificationsKey) as? Bool
            ?? hideSensitiveNotificationsDefault
    }
}

struct SettingsView: View {
    var client: RemoteClient
    @Binding var isPairingPresented: Bool
    @State private var isForgetConfirmationPresented = false

    @AppStorage(AppSettings.holdToSendKey) private var holdToSend = AppSettings.holdToSendDefault
    @AppStorage(AppSettings.renderANSIKey) private var renderANSI = AppSettings.renderANSIDefault
    @AppStorage(AppSettings.experimentalTerminalRendererKey)
    private var experimentalTerminalRenderer = AppSettings.experimentalTerminalRendererDefault
    @AppStorage(AppSettings.showKeyboardBarKey) private var showKeyboardBar = AppSettings.showKeyboardBarDefault
    @AppStorage(AppSettings.terminalFontSizeKey) private var terminalFontSize = AppSettings.terminalFontSizeDefault
    /// Off by default. Turns on the terminal's in-app diagnostics overlay.
    @AppStorage("terminal_show_render_diagnostics") private var showsRenderDiagnostics = false
    @AppStorage(AppSettings.colorSchemeNameKey) private var colorSchemeName = AppSettings.colorSchemeNameDefault
    @AppStorage(AppSettings.verboseLoggingKey) private var verboseLogging = AppSettings.verboseLoggingDefault
    @AppStorage(AppSettings.logKeystrokesKey) private var logKeystrokes = AppSettings.logKeystrokesDefault
    @AppStorage(AppSettings.hideSensitiveNotificationsKey)
    private var hideSensitiveNotifications = AppSettings.hideSensitiveNotificationsDefault

    @Environment(\.scenePhase) private var scenePhase

    var body: some View {
        NavigationStack {
            Form {
                Section {
                    HStack(spacing: 14) {
                        Chau7LogoImage(size: 56, cornerRadius: 14, fallbackFontSize: 26)

                        VStack(alignment: .leading, spacing: 4) {
                            Text("Chau7 Remote")
                                .font(.headline)
                            Text("Connected access to your Chau7 workspace")
                                .font(.subheadline)
                                .foregroundStyle(.secondary)
                        }
                    }
                    .padding(.vertical, 4)
                    .accessibilityElement(children: .combine)
                }

                Section {
                    Toggle("Hold to Send", isOn: $holdToSend)
                    Toggle("Show Control Keys", isOn: $showKeyboardBar)
                } header: {
                    Text("Input")
                } footer: {
                    Text("Hold to Send is off by default; turn it on to require a long press before input is forwarded, guarding against accidental sends. Control Keys shows the esc / tab / ^C row above the input field. Send always submits; use the control keys for raw key presses.")
                }

                Section {
                    Toggle("Rich Terminal Renderer", isOn: $experimentalTerminalRenderer)
                        .onChange(of: experimentalTerminalRenderer) { _, enabled in
                            client.setRichTerminalRendererEnabled(enabled)
                        }
                    Toggle("Show Raw ANSI Codes", isOn: $renderANSI)
                        .disabled(experimentalTerminalRenderer)

                    Picker("Color Scheme", selection: $colorSchemeName) {
                        ForEach(TerminalColorScheme.allPresets) { scheme in
                            Text(scheme.name).tag(scheme.name)
                        }
                    }
                    .onChange(of: colorSchemeName) { _, newName in
                        client.terminalRenderer.applyColorScheme(AppSettings.colorScheme(named: newName))
                    }

                    VStack(alignment: .leading, spacing: 6) {
                        HStack {
                            Text("Text Size")
                            Spacer()
                            Text("\(Int(terminalFontSize)) pt")
                                .foregroundStyle(.secondary)
                                .monospacedDigit()
                        }
                        Slider(
                            value: $terminalFontSize,
                            in: AppSettings.terminalFontSizeMin ... AppSettings.terminalFontSizeMax,
                            step: 1
                        )
                        .accessibilityLabel("Terminal text size")
                        .accessibilityValue("\(Int(terminalFontSize)) points")
                    }
                    Toggle("Show Render Diagnostics", isOn: $showsRenderDiagnostics)
                        .accessibilityLabel("Show terminal render diagnostics")
                        .accessibilityHint("Overlays the terminal with the source and display grid sizes, where wide output is being folded, and the per-frame cluster decode count.")
                } header: {
                    Text("Display")
                } footer: {
                    Text("The Rich Terminal Renderer draws full color and formatting (recommended). When it is off, the basic text view is used; Show Raw ANSI Codes then keeps the unprocessed color escape sequences instead of stripping them.")
                }

                Section {
                    HStack {
                        Label("Approval Alerts", systemImage: client.notificationsAuthorized ? "bell.badge" : "bell.slash")
                        Spacer()
                        Text(client.notificationsAuthorized ? "On" : "Off")
                            .foregroundStyle(client.notificationsAuthorized ? .green : .secondary)
                    }
                    if !client.notificationsAuthorized {
                        Button("Open iOS Settings") { openSystemSettings() }
                    }
                } header: {
                    Text("Notifications")
                } footer: {
                    if client.notificationsAuthorized {
                        Text("You'll be alerted when an agent needs approval while the app is in the background.")
                    } else {
                        Text("Notifications are off, so approval requests won't alert you when the app is in the background. Turn them on in iOS Settings to be notified.")
                    }
                }

                Section {
                    Toggle("Hide Details on Lock Screen", isOn: $hideSensitiveNotifications)
                } header: {
                    Text("Privacy")
                } footer: {
                    Text("When on, notifications omit the command and directory; open Chau7 to see the full request.")
                }

                Section {
                    Picker("Keep Offline History", selection: Binding(
                        get: { client.retention }, set: { client.setRetention($0) }
                    )) {
                        ForEach(TerminalRetention.allCases, id: \.self) { duration in
                            Text(duration.label).tag(duration)
                        }
                    }
                } header: {
                    Text("Terminal History")
                } footer: {
                    Text("Saves encrypted text from up to eight recently viewed sessions on this iPhone. Output may contain secrets. Turning this off, disconnecting manually or forgetting the Mac deletes the saved copy.")
                }

                Section("Connection") {
                    if let info = client.pairingInfo {
                        LabeledContent("Relay", value: info.relayURL)
                        LabeledContent("Device ID") {
                            Text(String(info.deviceID.prefix(12)) + "...")
                                .font(.system(.body, design: .monospaced))
                                .foregroundStyle(.secondary)
                        }
                        LabeledContent("Status") {
                            HStack(spacing: 6) {
                                Circle()
                                    .fill(client.connectionPhase.color)
                                    .frame(width: 8, height: 8)
                                    .accessibilityHidden(true)
                                Text(client.connectionDisplayLabel)
                            }
                            .accessibilityElement(children: .combine)
                            .accessibilityLabel("Connection status: \(client.connectionDisplayLabel)")
                        }
                        LabeledContent("Remote Tabs", value: client.remoteTabsDisplayLabel)

                        if let macFingerprint = client.macKeyFingerprint {
                            LabeledContent("Mac Key") {
                                Text(macFingerprint)
                                    .font(.system(.caption, design: .monospaced))
                                    .foregroundStyle(.secondary)
                                    .textSelection(.enabled)
                            }
                        }
                        LabeledContent("This Device Key") {
                            Text(client.iosKeyFingerprint)
                                .font(.system(.caption, design: .monospaced))
                                .foregroundStyle(.secondary)
                                .textSelection(.enabled)
                        }

                        if client.isConnected {
                            Button("Disconnect", role: .destructive) {
                                // Explicit user teardown: also drop anything the
                                // user still owes the Mac, so the session does
                                // not quietly resume and resend queued decisions
                                // the user believed they had cancelled.
                                client.disconnectAndDiscardPendingDecisions()
                            }
                        } else {
                            Button("Connect") { client.connect() }
                        }
                        Button("Re-pair") { isPairingPresented = true }
                        Button("Forget this Mac", role: .destructive) { isForgetConfirmationPresented = true }
                            .confirmationDialog(
                                "Forget this Mac?",
                                isPresented: $isForgetConfirmationPresented,
                                titleVisibility: .visible
                            ) {
                                Button("Forget this Mac", role: .destructive) { client.forgetPairedMac() }
                            } message: {
                                Text("This removes the pairing and its keys from this iPhone. Scan the QR code on your Mac to pair again.")
                            }
                    } else {
                        Text("Not paired")
                            .foregroundStyle(.secondary)
                        Button("Pair with your Mac") { isPairingPresented = true }
                    }
                }

                Section {
                    Toggle("Verbose Logging", isOn: $verboseLogging)
                    Toggle("Log Keystrokes", isOn: $logKeystrokes)
                    NavigationLink {
                        DiagnosticsLogView()
                    } label: {
                        Label("Diagnostics Log", systemImage: "doc.text.magnifyingglass")
                    }
                    NavigationLink {
                        IssueReportView(client: client)
                    } label: {
                        Label("Report an Issue", systemImage: "ladybug")
                    }
                } header: {
                    Text("Diagnostics")
                } footer: {
                    Text("Captures a verbose on-device log — including performance data and, when enabled, every keystroke typed in the app — for troubleshooting. Nothing leaves your device unless you export it or explicitly include recent diagnostics in an issue report. Keystroke capture records the literal characters you type.")
                }

                Section("About") {
                    LabeledContent("Version", value: RemoteClient.appVersion)
                }
            }
            .navigationTitle("Settings")
            .onAppear { client.refreshNotificationAuthorization() }
            .onChange(of: scenePhase) { _, newPhase in
                if newPhase == .active {
                    client.refreshNotificationAuthorization()
                }
            }
        }
    }

    private func openSystemSettings() {
        guard let url = URL(string: UIApplication.openSettingsURLString) else { return }
        UIApplication.shared.open(url)
    }
}
