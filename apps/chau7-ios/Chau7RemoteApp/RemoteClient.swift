import Chau7Core
import CryptoKit
import Foundation
import os
import SwiftUI
import UIKit

private let log = Logger(subsystem: "ch7", category: "RemoteClient")
private let perfLog = OSLog(subsystem: "ch7", category: .pointsOfInterest)

private enum RemoteProcessedFrameResult: Sendable {
    case success(RemoteFrame, Data)
    case decodeFailed(Int)
    case decryptFailed(UInt8)
}

private enum RemoteFrameProcessor {
    nonisolated static func process(_ data: Data, crypto: RemoteCryptoSession?) -> RemoteProcessedFrameResult {
        guard let frame = try? RemoteFrame.decode(from: data) else {
            return .decodeFailed(data.count)
        }

        if frame.flags & RemoteFrame.flagEncrypted != 0 {
            guard let crypto, let decrypted = try? crypto.decrypt(frame: frame) else {
                return .decryptFailed(frame.type)
            }
            return .success(frame, decrypted)
        }

        return .success(frame, frame.payload)
    }
}

/// Manages the encrypted WebSocket connection to a macOS Chau7 instance.
@MainActor @Observable
final class RemoteClient {
    static let shared = RemoteClient()

    // MARK: - State

    var outputText = ""
    private(set) var strippedOutputText = ""
    private(set) var tabs: [RemoteTab] = [] {
        didSet {
            guard oldValue.map(\.tabID) != tabs.map(\.tabID) else { return }
            DiagnosticsLog.shared.info(.tab, "Tab list updated", [
                "count": String(tabs.count),
                "active_tab": String(activeTabID)
            ])
        }
    }

    private(set) var tabInventoryState: RemoteTabInventoryState = .unavailable
    private(set) var isConnected = false {
        didSet {
            guard oldValue != isConnected else { return }
            if !isConnected {
                confirmedTerminalID = nil
                hasLiveMacInventory = false
                remoteSubscribedTabID = nil
            }
            DiagnosticsLog.shared.info(.connection, "Connection state changed", [
                "connected": isConnected ? "true" : "false"
            ])
        }
    }

    private(set) var status: RemoteConnectionStatus = .disconnected {
        didSet {
            guard oldValue != status else { return }
            DiagnosticsLog.shared.info(.connection, "Status changed", ["status": status.displayText])
        }
    }

    var activeTabID: UInt32 = 0
    /// User-facing explanation of the latest problem. Any direct assignment
    /// resets `lastErrorRecovery` to `.none`; connection failures go through
    /// `reportConnectionFailure(_:status:)` so the recovery is set alongside.
    var lastError: String? {
        didSet { lastErrorRecovery = .none }
    }

    /// Recovery that drives the error banner's primary action.
    private(set) var lastErrorRecovery: RemoteConnectionRecovery = .none
    private(set) var decisionNotice: DecisionNotice?
    private(set) var promptResponseStates: [String: PromptResponseState] = [:]
    private(set) var pendingPromptReplyID: String?
    @ObservationIgnored private var promptReplyAttempt: UUID?
    var pendingApprovals: [ApprovalRequest] = []
    var pendingInteractivePrompts: [RemoteInteractivePrompt] = []
    var approvalHistory: [ApprovalHistoryEntry] = []
    private(set) var liveActivityState: RemoteActivityState?
    /// Features the connected Mac advertised in its tab list. Empty against
    /// older Macs — senders must fall back (e.g. escape text over .input).
    private(set) var macCapabilities: Set<String> = []
    private(set) var hasLiveMacInventory = false

    // MARK: - Pairing (persisted in Keychain)

    /// Progress of a pairing the user just scanned, for the pairing sheet.
    enum PairingAttempt: Equatable {
        case idle
        case waitingForMac
        case accepted
        case failed(String)
    }

    private(set) var pairingAttempt: PairingAttempt = .idle
    /// True from a scan until the Mac accepts it. Until then the scanned
    /// pairing lives only in memory, so a rejected or unanswered code cannot
    /// replace a working pairing in the Keychain.
    @ObservationIgnored private var isPairingUnconfirmed = false
    @ObservationIgnored private var pairingBeforeScan: PairingInfo?
    /// Set by an explicit Disconnect; only a manual Connect or a new pairing
    /// clears it. Foregrounding, a push or a deep link must not undo the
    /// user's choice.
    @ObservationIgnored private var userDisconnected = UserDefaults.standard.bool(forKey: "remote_user_disconnected") {
        didSet { UserDefaults.standard.set(userDisconnected, forKey: "remote_user_disconnected") }
    }

    /// The relay credential the paired Mac made for this phone alone. Kept
    /// apart from `pairingInfo`: receiving it must not restart the connection.
    @ObservationIgnored private var phoneRelayCredential = RemotePairingStore.loadPhoneRelayCredential()

    /// What signs relay tokens. A freshly scanned QR is tried with its own
    /// credentials: a stored one may be what stopped working.
    private var relayCredentialForTokens: RemotePhoneRelayCredential? {
        isPairingUnconfirmed ? nil : phoneRelayCredential
    }

    private func setPhoneRelayCredential(_ credential: RemotePhoneRelayCredential?) {
        guard credential != phoneRelayCredential else { return }
        phoneRelayCredential = credential
        RemotePairingStore.savePhoneRelayCredential(credential)
    }

    private func handleRelayCredential(_ data: Data) {
        guard let pairing = pairingInfo,
              let payload = try? RemoteJSON.decoder.decode(RemoteRelayCredentialPayload.self, from: data),
              payload.isWellFormed else {
            log.warning("Ignoring a malformed relay credential from the Mac")
            return
        }
        setPhoneRelayCredential(RemotePhoneRelayCredential(deviceID: pairing.deviceID, credential: payload))
    }

    var pairingInfo: PairingInfo? {
        didSet {
            if oldValue != pairingInfo {
                // On an unlock retry the old value is nil. Keep the saved
                // archive until we can authenticate it with the real key.
                if let oldValue {
                    historyFile(for: oldValue).clear()
                }
                // Every connect attempt reassigns the same pairing; only a
                // real change is worth a Keychain write.
                if !isPairingUnconfirmed {
                    RemotePairingStore.savePairing(pairingInfo)
                }
                // Pending approvals and notification decisions belong to a
                // specific paired Mac. Drop them before the new pairing can
                // open a socket or fetch /pending.
                cancelPendingStateFetch()
                lastPendingStateFetchAt = nil
                disconnect(
                    autoReconnect: false,
                    preserveApprovalsAndPrompts: false,
                    trigger: .connectionRestart,
                    discardUserIntent: true
                )
                // Socket close settles its sends synchronously. Drop old-host
                // events after that settlement so none can reach the new Mac.
                approvalHistory.removeAll()
                approvalsNavigation = nil
                telemetryBuffer.removeAll()
                telemetrySendAttempts.removeAll(keepingCapacity: true)
                deferredDecisions.reset()
                pushDeliveredIDs.removeAll(keepingCapacity: true)
                suppressedPromptIDs.removeAll(keepingCapacity: true)
            }
            if RemoteTabInventoryRetention.shouldClear(
                previousPairing: oldValue, nextPairing: pairingInfo, discardingUserIntent: false
            ) {
                tabs = []
                activeTabID = 0
                tabInventoryState = .unavailable
            }
        }
    }

    // MARK: - Private

    /// Socket + generation counter + strictly-ordered receive pump + inbound
    /// rate limiting (C6 extraction from this class).
    @ObservationIgnored private let transport = RemoteTransport()
    /// Crypto-session state machine: key material, handshake nonces, seq
    /// counter, replay guard (C6 extraction from this class).
    @ObservationIgnored private var session: RemoteSessionController
    /// Set when the device key could not be read at launch because the
    /// Keychain was still locked (a push wake before the first unlock). The
    /// client stays unpaired with a throwaway key until it reloads.
    @ObservationIgnored private var keychainReloadPending = false
    /// Approval-response ledger: queued answers, in-flight sends, and send
    /// outcomes (C7 extraction from this class).
    @ObservationIgnored private let approvalCoordinator = ApprovalCoordinator()
    @ObservationIgnored private var notificationDecisionIDs: Set<String> = []
    @ObservationIgnored private var approvalConfirmationTasks: [String: Task<Void, Never>] = [:]
    /// Single merge authority for approvals/prompts across the WS and REST
    /// channels (NF-1 fix: stale snapshots can no longer clobber live state).
    @ObservationIgnored private var pendingReconciler = PendingStateReconciler()
    private var crypto: RemoteCryptoSession? {
        session.crypto
    }

    private let deviceName = UIDevice.current.name
    private var reconnectBackoff = RemoteReconnectBackoff()
    private var reconnectTask: Task<Void, Never>?
    private var handshakeRetryTask: Task<Void, Never>?
    private var handshakeTimeoutTask: Task<Void, Never>?
    private var shouldReconnect = false
    private var outputStore = RemoteTerminalOutputStore()
    @ObservationIgnored private var historySave: Task<Void, Never>?
    private var confirmedTerminalID: UInt32?
    private(set) var retention = TerminalRetention(rawValue:
        UserDefaults.standard.integer(forKey: TerminalRetention.preference)) ?? .off

    private var outputFlushTask: Task<Void, Never>?
    private var strippedOutputRefreshTask: Task<Void, Never>?
    private var remoteSessionID: String?
    /// The tab for which this transport session has explicitly requested a
    /// live stream. Reset on disconnect so every new session re-subscribes.
    private var remoteSubscribedTabID: UInt32?
    private var terminalViewport: RemoteTerminalViewport?
    private var terminalViewportTask: Task<Void, Never>?
    /// Diagnostic correlation for proving that admitted OUTPUT frames target
    /// the same tab the phone is actually presenting.
    private var lastReceivedOutputTabID: UInt32?
    private var telemetryBuffer = RemoteTelemetryBuffer(maxEvents: RemoteClient.maxBufferedTelemetryEvents)
    /// Per-event failed-send attempts (bounded retry for the drain-on-success path).
    private var telemetrySendAttempts: [String: Int] = [:]
    /// The latest tab navigation from a deep link, waiting for a session and
    /// a tab inventory. Only the newest matters, so repeated opens never
    /// accumulate.
    private var pendingURLAction: RemoteActivityURLAction?
    /// A request to show the Approvals tab, optionally on one card. Set by
    /// deep links and notification taps, which can arrive before the root view
    /// exists on a cold launch; ApprovalsView consumes it.
    private(set) var approvalsNavigation: ApprovalsNavigationRequest?
    private var currentAppState: RemoteClientAppState = .foreground
    private var desiredStreamMode: RemoteClientStreamMode = .full
    private var desiredTerminalPresentation: RemoteTerminalPresentation =
        (UserDefaults.standard.object(forKey: AppSettings.experimentalTerminalRendererKey) as? Bool
            ?? AppSettings.experimentalTerminalRendererDefault) ? .replay : .text
    private var pushToken: String?
    private(set) var notificationsAuthorized = false
    private var streamingPerformance = RemoteStreamingPerformanceWindow()
    private let backgroundKeepalive = BackgroundKeepalive(name: "ch7.remote.approvals")
    /// IDs (approval request IDs / prompt IDs) already delivered to the user
    /// as a remote push — local notifications for exactly these are skipped.
    /// Replaces the old 15s wall-clock suppression window, which was
    /// timing-dependent and could mute unrelated notifications.
    private var pushDeliveredIDs: [String] = []
    private static let pushDeliveredIDCap = 128
    /// Interactive prompts the user just answered or dismissed. The Mac keeps
    /// re-pushing a prompt until its terminal actually advances, so without this
    /// the just-handled prompt reappears on the next authoritative list.
    /// Suppression is dropped once the Mac stops listing the prompt — i.e. the
    /// underlying state changed — so a genuinely new occurrence still surfaces.
    private var suppressedPromptIDs: Set<String> = []
    private var pendingStateFetchTask: Task<Void, Never>?
    private var promptReplyTimeout: Task<Void, Never>?
    private var pendingStateFetchFence: PendingStateFetchFence?
    private var lastPendingStateFetchAt: Date?
    /// Approval decisions taken from a notification before the request was
    /// known (cold launch from a lock-screen action). Applied once the
    /// authoritative pending list arrives.
    private let deferredDecisions = DeferredDecisionLedger()
    let terminalRenderer = RemoteTerminalRendererStore()

    private static let maxHistory = 50
    private static let maxReconnectAttempts = RemoteReconnectBackoff.maxAttempts
    private static let maxBufferedTelemetryEvents = 100
    private static let handshakeRetryIntervalSeconds = 1.0
    private static let handshakeTimeoutSeconds = 30.0
    private static let repairFallbackAttempt = 3
    private static let pendingStateFetchMinimumInterval: TimeInterval = 1
    static let appVersion =
        (Bundle.main.object(forInfoDictionaryKey: "CFBundleShortVersionString") as? String) ?? "1.1.0"

    var canSendInput: Bool {
        canSendInput(to: activeTabID)
    }

    /// The active tab is showing a selection menu or waiting for input, so the
    /// terminal view should surface the control keys (arrows/Return/esc)
    /// without requiring the user to have pinned them.
    var activeTabNeedsMenuKeys: Bool {
        RemoteMenuKeyHeuristics.activeTabNeedsMenuKeys(
            prompts: pendingInteractivePrompts,
            activity: liveActivityState,
            activeTabID: activeTabID
        )
    }

    /// SHA-256 fingerprint of this device's public key, for out-of-band
    /// verification against the value shown by the Mac.
    var iosKeyFingerprint: String {
        session.iosKeyFingerprint
    }

    /// SHA-256 fingerprint of the paired Mac's public key (from the pairing
    /// payload), or nil when not paired.
    var macKeyFingerprint: String? {
        guard let macPub = pairingInfo?.macPub,
              let data = Data(base64Encoded: macPub) else { return nil }
        return CryptoUtils.fingerprint(data: data)
    }

    // MARK: - Init

    init() {
        if let iosKey = RemotePairingStore.loadOrCreateIOSKey() {
            self.session = RemoteSessionController(iosKey: iosKey)
            self.pairingInfo = RemotePairingStore.loadPairing()
        } else {
            self.session = RemoteSessionController(iosKey: Curve25519.KeyAgreement.PrivateKey())
            self.keychainReloadPending = true
        }

        restoreHistory()
        backgroundKeepalive.onExpire = { [weak self] in
            self?.handleBackgroundTaskExpiration()
        }

        // The approval-notification-response bridge lives on the root view's
        // `.task` (structured, cancelled with the scene) instead of an
        // unstructured Task cancelled from a deinit that a static singleton
        // never runs.
        transport.onMessage = { [weak self] message, shed in
            await self?.processIncomingMessage(message, shed: shed)
        }
        transport.onFailure = { [weak self] error in
            self?.handleDisconnect(
                reason: error.localizedDescription,
                trigger: .transportFailure
            )
        }
        transport.onOutputRecoveryNeeded = { [weak self] in
            guard let self else { return }
            streamingPerformance.recordOutputRecovery()
            DiagnosticsLog.shared.info(.performance, "Remote output fast-forwarded to checkpoint", [
                "tab_id": String(activeTabID)
            ])
            requestOutputCheckpointIfPossible()
        }
        terminalRenderer.onFramePublished = { [weak self] durationMs in
            self?.streamingPerformance.recordPublish(durationMs: durationMs)
        }
        terminalRenderer.onFramePresented = { [weak self] trace in
            self?.streamingPerformance.recordPresentation(trace)
        }
        terminalRenderer.onAvailabilityChanged = { [weak self] isAvailable in
            guard !isAvailable else { return }
            self?.refreshVisibleOutput(prioritizeStrippedOutput: true)
        }
        _ = DiagnosticsLog.shared
        // Anything left on the lock screen from a previous run is very likely
        // stale: the requests it refers to were resolved while we were not
        // running, and a surviving Allow/Deny card would be inert. Prune once
        // the pending list is known, and again on every foreground.
        Task { @MainActor [weak self] in
            self?.schedulePendingStateFetch(reason: "launch", force: true)
        }
    }

    // MARK: - Offline terminal history

    var showingTerminalPreview: Bool {
        activeTabID != 0 && (!isConnected || !hasLiveMacInventory || confirmedTerminalID != activeTabID)
    }

    private var historyFile: TerminalHistoryFile? {
        guard let pairingInfo, !keychainReloadPending else { return nil }
        return historyFile(for: pairingInfo)
    }

    private func historyFile(for pairingInfo: PairingInfo) -> TerminalHistoryFile {
        TerminalHistoryFile(deviceKey: session.iosKey.rawRepresentation,
                                   peer: pairingInfo.deviceID + "|" + pairingInfo.macPub)
    }

    func setRetention(_ value: TerminalRetention) {
        retention = value
        UserDefaults.standard.set(value.rawValue, forKey: TerminalRetention.preference)
        if value == .off {
            historySave?.cancel()
            historySave = nil
            historyFile?.clear()
        } else {
            saveHistory()
        }
    }

    private func restoreHistory() {
        guard retention != .off, !userDisconnected, tabs.isEmpty,
              let archive = historyFile?.load(retention), let first = archive.entries.first else { return }
        outputStore.restore(archive)
        tabs = archive.entries.map { $0.tab }
        activeTabID = first.tab.tabID
        refreshVisibleOutput(prioritizeStrippedOutput: true)
        terminalRenderer.setActiveTab(activeTabID)
        if desiredTerminalPresentation == .replay {
            for entry in archive.entries {
                let id = entry.tab.tabID
                terminalRenderer.replaceSnapshot(entry.transcript + entry.partial, for: id)
                if let bytes = entry.grid, let grid = RemoteTerminalRenderStateDecoder.decodeGridSnapshot(bytes) {
                    terminalRenderer.setTerminalSize(cols: grid.cols, rows: grid.rows, alternateScreenActive: true, for: id)
                    terminalRenderer.replaceGridSnapshot(grid, for: id)
                }
            }
        }
    }

    private func scheduleHistorySave() {
        guard retention != .off, historySave == nil, !isPairingUnconfirmed else { return }
        historySave = Task { @MainActor [weak self] in
            try? await Task.sleep(for: .seconds(5))
            guard !Task.isCancelled else { return }
            self?.saveHistory()
        }
    }

    private func saveHistory() {
        historySave?.cancel()
        historySave = nil
        guard retention != .off, !isPairingUnconfirmed, !userDisconnected, let historyFile else { return }
        historyFile.save(outputStore.archive(tabs: tabs, active: activeTabID).retained(retention, now: Date()))
    }

    // MARK: - Connection

    /// Tries a freshly scanned pairing. The previous pairing stays stored until
    /// the Mac accepts this one; `pairingAttempt` reports the outcome.
    func beginPairing(_ info: PairingInfo) {
        if !isPairingUnconfirmed {
            pairingBeforeScan = pairingInfo
        }
        isPairingUnconfirmed = true
        pairingAttempt = .waitingForMac
        pairingInfo = info
        connect()
    }

    private func confirmPairingIfUnconfirmed() {
        guard isPairingUnconfirmed else { return }
        isPairingUnconfirmed = false
        pairingBeforeScan = nil
        RemotePairingStore.savePairing(pairingInfo)
        // The Mac sends this phone's credential for the new pairing next.
        setPhoneRelayCredential(nil)
        pairingAttempt = .accepted
    }

    /// Puts the previous pairing back after the Mac refused or ignored a scan.
    /// Returns false when no scan was awaiting an answer.
    private func abandonUnconfirmedPairing(message: String) -> Bool {
        guard isPairingUnconfirmed else { return false }
        isPairingUnconfirmed = false
        let previous = pairingBeforeScan
        pairingBeforeScan = nil
        pairingInfo = previous
        pairingAttempt = .failed(message)
        if previous != nil {
            connectIfNeeded(trigger: .reconnect)
        }
        return true
    }

    /// Forgets the paired Mac: closes the session and removes its pairing,
    /// relay credential and trusted keys from the Keychain.
    func forgetPairedMac() {
        isPairingUnconfirmed = false
        pairingBeforeScan = nil
        pairingAttempt = .idle
        disconnectAndDiscardPendingDecisions()
        pairingInfo = nil
        RemotePairingStore.savePairing(nil)
        setPhoneRelayCredential(nil)
        RemotePairingStore.deleteMacPublicKey()
        userDisconnected = false
    }

    func connect() {
        guard let pairing = pairingInfo else { return }
        userDisconnected = false
        startConnection(
            pairing: pairing,
            trigger: .manual,
            forceRestart: true
        )
    }

    /// Opens a connection only when one is not already up.
    ///
    /// Always preserves queued approval responses, pending prompt answers, and
    /// queued Live Activity actions: this is the path a push wake and a deep
    /// link both take, and they are frequently the reason a decision is
    /// waiting to be delivered. Restarting the socket must not be what loses it.
    func connectIfNeeded(trigger: RemoteConnectionTrigger) {
        guard let pairing = pairingInfo else { return }
        startConnection(
            pairing: pairing,
            preserveApprovalsAndPrompts: true,
            trigger: trigger,
            forceRestart: false
        )
    }

    func setRichTerminalRendererEnabled(_ enabled: Bool) {
        let presentation: RemoteTerminalPresentation = enabled ? .replay : .text
        guard presentation != desiredTerminalPresentation else { return }
        desiredTerminalPresentation = presentation

        if enabled {
            terminalRenderer.setActiveTab(activeTabID)
            for entry in outputStore.archive(tabs: tabs, active: activeTabID).entries {
                terminalRenderer.replaceSnapshot(entry.transcript + entry.partial, for: entry.tab.tabID)
            }
        } else {
            terminalRenderer.reset()
            refreshVisibleOutput(prioritizeStrippedOutput: true)
        }

        DiagnosticsLog.shared.info(.render, "Terminal presentation changed", [
            "presentation": presentation.rawValue
        ])
        sendClientStateIfPossible()
        requestActiveTabRefreshIfPossible()
    }

    private func startConnection(
        pairing: PairingInfo,
        preserveApprovalsAndPrompts: Bool = true,
        preserveReconnectAttempt: Bool = false,
        trigger: RemoteConnectionTrigger,
        forceRestart: Bool
    ) {
        guard RemoteConnectionStartPolicy.allowsStart(
            userDisconnected: userDisconnected, isManual: trigger == .manual
        ) else {
            DiagnosticsLog.shared.info(.connection, "Connection request ignored after user disconnect", [
                "trigger": trigger.rawValue
            ])
            return
        }
        guard RemoteConnectionStartPolicy.shouldStartConnection(
            transportIsOpen: transport.isOpen,
            forceRestart: forceRestart
        ) else {
            DiagnosticsLog.shared.info(.connection, "Connection request coalesced", [
                "trigger": trigger.rawValue,
                "transport_generation": String(transport.generation),
                "status": status.displayText
            ])
            return
        }

        guard let token = RelayToken.make(
            pairing: pairing,
            phoneCredential: relayCredentialForTokens,
            role: "ios",
            scope: "connect"
        ) else {
            disconnect(autoReconnect: false, trigger: .connectionRestart)
            reportConnectionFailure(.staleRelayCredential, status: .error)
            return
        }

        DiagnosticsLog.shared.info(.connection, "Connection requested", [
            "trigger": trigger.rawValue,
            "force_restart": forceRestart ? "true" : "false",
            "transport_generation": String(transport.generation)
        ])
        disconnect(
            autoReconnect: false,
            preserveApprovalsAndPrompts: preserveApprovalsAndPrompts,
            preserveReconnectAttempt: preserveReconnectAttempt,
            trigger: .connectionRestart
        )
        pairingInfo = pairing
        lastError = nil
        shouldReconnect = true
        if !preserveReconnectAttempt {
            reconnectBackoff.reset()
        }
        remoteSessionID = nil

        if let keyData = Data(base64Encoded: pairing.macPub) {
            _ = session.adoptMacPublicKey(keyData)
        }

        var components = URLComponents(string: pairing.relayURL.strippingTrailingSlash)
        guard components?.scheme?.lowercased() == "wss" else {
            reportConnectionFailure(.insecureRelayURL, status: .error)
            return
        }
        components?.path += "/\(pairing.deviceID)"
        components?.queryItems = [URLQueryItem(name: "role", value: "ios")]
        guard let url = components?.url else {
            reportConnectionFailure(.invalidRelayURL, status: .error)
            return
        }

        // Admission always requires the device-derived iOS credential.
        var request = URLRequest(url: url)
        request.setValue("Bearer \(token)", forHTTPHeaderField: "Authorization")
        transport.open(request: request)
        status = .connecting
        emitTelemetry(
            type: .connectRequested,
            status: "connecting",
            metadata: [
                "relay_host": pairing.relayURL,
                "trigger": trigger.rawValue
            ]
        )
        scheduleHandshake(for: transport.generation)
    }

    func handleScenePhase(_ scenePhase: ScenePhase) {
        DiagnosticsLog.shared.info(.lifecycle, "Scene phase changed", ["phase": String(describing: scenePhase)])
        switch scenePhase {
        case .active:
            reloadKeychainStateIfNeeded()
            DiagnosticsLog.shared.markForegroundActive()
            DiagnosticsLog.shared.capturePerformanceSnapshot(reason: "scene_active")
            // Foregrounded: no background delivery is outstanding, so release
            // the keepalive here rather than from `disconnect`, which also runs
            // on the path that is about to open a replacement socket.
            backgroundKeepalive.end()
            // Re-read authorization on every foreground, not only when the
            // Settings view happens to be on screen. The user can revoke
            // notifications in iOS Settings and return to any tab; leaving a
            // stale `true` kept the local-notification fallback switched off
            // while the OS silently dropped every alert.
            refreshNotificationAuthorization()
            currentAppState = .foreground
            desiredStreamMode = .full
            if isConnected, let liveActivityState {
                RemoteLiveActivityManager.shared.resumeIfDeferred(liveActivityState)
            }
            if !transport.isOpen, pairingInfo != nil {
                connectIfNeeded(trigger: .sceneActive)
            } else {
                sendClientStateIfPossible()
                requestActiveTabRefreshIfPossible()
            }
            schedulePendingStateFetch(reason: "scene_active")
        case .background:
            DiagnosticsLog.shared.markBackgroundTransition()
            backgroundKeepalive.begin()
            flushPendingOutput()
            saveHistory()
            confirmedTerminalID = nil
            remoteSubscribedTabID = nil
            currentAppState = .background
            desiredStreamMode = .approvalsOnly
            outputFlushTask?.cancel()
            outputFlushTask = nil
            strippedOutputRefreshTask?.cancel()
            strippedOutputRefreshTask = nil
            sendClientStateIfPossible()
            // Persist diagnostics immediately so nothing is lost if the app
            // is suspended or terminated while backgrounded.
            DiagnosticsLog.shared.flush()
        case .inactive:
            // Transitional (app switcher, incoming call, lock animation):
            // keep the connection and stream mode, but persist diagnostics in
            // case the transition ends in suspension rather than .active.
            DiagnosticsLog.shared.flush()
        @unknown default:
            break
        }
    }

    func updateNotificationAuthorization(isGranted: Bool) {
        notificationsAuthorized = isGranted
        sendClientStateIfPossible()
    }

    /// Re-reads the system notification authorization so Settings reflects changes
    /// the user made in iOS Settings while the app was backgrounded.
    func refreshNotificationAuthorization() {
        UNUserNotificationCenter.current().getNotificationSettings { [weak self] settings in
            let granted = settings.authorizationStatus == .authorized
                || settings.authorizationStatus == .provisional
                || settings.authorizationStatus == .ephemeral
            Task { @MainActor [weak self] in
                guard let self, notificationsAuthorized != granted else { return }
                updateNotificationAuthorization(isGranted: granted)
            }
        }
    }

    func updatePushToken(_ token: String) {
        guard pushToken != token else { return }
        pushToken = token
        sendClientStateIfPossible()
    }

    /// Retries the launch-time Keychain read that failed while the device was
    /// locked, so a push-wake launch does not leave the app unpaired for the
    /// rest of the process.
    private func reloadKeychainStateIfNeeded() {
        guard keychainReloadPending, let iosKey = RemotePairingStore.loadOrCreateIOSKey() else { return }
        session = RemoteSessionController(iosKey: iosKey)
        pairingInfo = RemotePairingStore.loadPairing()
        keychainReloadPending = false
        restoreHistory()
        DiagnosticsLog.shared.info(.lifecycle, "Keychain state reloaded after unlock")
    }

    func handlePushWake(userInfo: [AnyHashable: Any], applicationIsActive: Bool) {
        reloadKeychainStateIfNeeded()
        // The push payload names exactly what it delivered — skip local
        // notifications for those IDs only (deterministic, not time-based).
        if let requestID = userInfo[RemoteNotificationID.UserInfoKey.requestID] as? String {
            recordPushDeliveredID(requestID)
        }
        if let promptID = userInfo[RemoteNotificationID.UserInfoKey.promptID] as? String {
            recordPushDeliveredID(promptID)
        }
        if RemoteConnectionStartPolicy.pushWakeEntersBackground(applicationIsActive: applicationIsActive) {
            backgroundKeepalive.begin()
            currentAppState = .background
            desiredStreamMode = .approvalsOnly
        }
        if !transport.isOpen, pairingInfo != nil {
            connectIfNeeded(trigger: .pushWake)
        } else {
            sendClientStateIfPossible()
        }
        schedulePendingStateFetch(reason: "push_wake", force: true)
        emitTelemetry(
            type: .notificationOpened,
            status: "push_wake",
            // Only the delivery identifiers: the rest of the push payload can
            // carry command or notification text.
            metadata: [
                RemoteNotificationID.UserInfoKey.requestID,
                RemoteNotificationID.UserInfoKey.promptID
            ].reduce(into: [String: String]()) { partial, key in
                if let value = userInfo[key] as? String {
                    partial[key] = value
                }
            }
        )
    }

    /// Tears down the transport and any per-session state.
    ///
    /// User *intent* — queued approval responses, pending prompt answers, and
    /// queued Live Activity URL actions — survives every teardown unless the
    /// caller explicitly asks for it to be discarded. Socket churn, a push
    /// wake, a deep link, and a reconnect all restart the session, and an
    /// earlier version of this method wiped the ledger from inside
    /// `startConnection`, silently dropping an "Allow" the user had just
    /// tapped (and the queued action that the connect was requested *for*).
    ///
    /// - Parameter discardUserIntent: set only for an explicit user-initiated
    ///   Disconnect or an unpair. Never set it from an automatic path.
    func disconnect(
        autoReconnect: Bool = false,
        preserveApprovalsAndPrompts: Bool = true,
        preserveReconnectAttempt: Bool = false,
        trigger: RemoteDisconnectTrigger = .manual,
        discardUserIntent: Bool = false
    ) {
        DiagnosticsLog.shared.info(.connection, "Connection teardown", [
            "trigger": trigger.rawValue,
            "auto_reconnect": autoReconnect ? "true" : "false",
            "discard_user_intent": discardUserIntent ? "true" : "false",
            "was_connected": isConnected ? "true" : "false",
            "transport_open": transport.isOpen ? "true" : "false",
            "transport_generation": String(transport.generation)
        ])
        shouldReconnect = false
        reconnectTask?.cancel()
        reconnectTask = nil
        cancelHandshakeTasks()
        transport.close()
        releaseInFlightApprovals()
        cancelPendingStateFetch()
        isConnected = false
        status = .disconnected
        session.invalidateSession(clearHandshakeMaterial: true)
        remoteSessionID = nil
        if !preserveReconnectAttempt {
            reconnectBackoff.reset()
        }
        let clearIntent = discardUserIntent || !preserveApprovalsAndPrompts
        if RemoteTabInventoryRetention.shouldClear(
            previousPairing: pairingInfo, nextPairing: pairingInfo, discardingUserIntent: clearIntent
        ) {
            tabs = []
            activeTabID = 0
            historySave?.cancel()
            historySave = nil
            if trigger == .manual { historyFile?.clear() }
            outputStore.reset()
            terminalRenderer.reset()
            outputText = ""
            strippedOutputText = ""
        } else {
            flushPendingOutput()
            refreshVisibleOutput(prioritizeStrippedOutput: true)
        }
        confirmedTerminalID = nil
        tabInventoryState = .unavailable
        remoteSubscribedTabID = nil
        lastReceivedOutputTabID = nil
        outputFlushTask?.cancel()
        outputFlushTask = nil
        strippedOutputRefreshTask?.cancel()
        strippedOutputRefreshTask = nil
        // Telemetry buffered before/through the disconnect survives to the
        // next session — connect() calls disconnect() first, so wiping here
        // routinely lost pre-session events on flaky connects (NF-9).
        liveActivityState = nil
        // The next session may be a different (older) Mac: never carry a
        // capability advertisement across connections.
        macCapabilities = []
        hasLiveMacInventory = false
        interruptPromptReply()
        if clearIntent {
            pendingInteractivePrompts = []
            promptResponseStates = [:]
            decisionNotice = nil
            notificationDecisionIDs.removeAll()
            for task in approvalConfirmationTasks.values { task.cancel() }
            approvalConfirmationTasks.removeAll()
            approvalCoordinator.reset()
            pendingReconciler.reset()
        }
        // The background task is ended by the paths that genuinely finish a
        // background session (scene .active, expiration, explicit disconnect,
        // and all approval responses delivered) — not here, because this also
        // runs *before* `startConnection` opens the replacement socket, so
        // ending it here released the task before the work it exists to
        // protect had even started.
        //
        // The Live Activity is deliberately *not* torn down here. `disconnect`
        // also runs from inside `startConnection`, so dismissing on every
        // teardown made the Dynamic Island blink off and on for each reconnect
        // backoff attempt, each cycle requesting a brand-new activity. The
        // activity is ended from the authoritative `.activityCleared` frame,
        // after the reconnect budget is exhausted, and on an explicit
        // Disconnect or pairing change (below).
        if !autoReconnect {
            lastError = nil
            if clearIntent {
                pendingApprovals = []
                pendingURLAction = nil
            }
        }
        // An explicit Disconnect or a pairing change ends this Mac's session
        // for good, so its card must not stay on the lock screen until the
        // 8-hour cap.
        if discardUserIntent {
            RemoteLiveActivityManager.shared.update(with: nil)
        }
    }

    /// Explicit user-initiated teardown: drop the session *and* anything the
    /// user still owes the Mac. Reserved for the Settings "Disconnect" button
    /// and for unpairing.
    func disconnectAndDiscardPendingDecisions() {
        disconnect(
            autoReconnect: false,
            preserveApprovalsAndPrompts: false,
            trigger: .manual,
            discardUserIntent: true
        )
        deferredDecisions.reset()
        backgroundKeepalive.end()
        userDisconnected = true
    }

    // MARK: - Input

    @discardableResult
    func sendInput(
        _ text: String,
        appendNewline: Bool,
        completion: (@MainActor (RemoteSendOutcome) -> Void)? = nil
    ) -> Bool {
        sendInput(text, appendNewline: appendNewline, to: activeTabID, completion: completion)
    }

    /// Sends to an explicit tab rather than whichever tab happens to be active
    /// at send time.
    ///
    /// Required by the protected-action confirmation, which pins the tab the
    /// user actually looked at. Resolving the target at send time meant a tab
    /// switch between composing the command and confirming it could retarget a
    /// confirmed destructive command at a different shell.
    @discardableResult
    func sendInput(
        _ text: String,
        appendNewline: Bool,
        to tabID: UInt32,
        completion: (@MainActor (RemoteSendOutcome) -> Void)? = nil
    ) -> Bool {
        sendInput(text, appendNewline: appendNewline, to: tabID, allowUnlistedTab: false, completion: completion)
    }

    /// Whether keys should go over the semantic KEY_INPUT frame. False
    /// against older Macs (no advertisement) — callers fall back to today's
    /// escape text over .input, which works against every Mac.
    var supportsKeyInput: Bool {
        macCapabilities.contains(RemoteTabListPayload.keyInputCapability)
    }

    /// Send semantic key presses to the active tab over KEY_INPUT. The Mac
    /// encodes them through the terminal view's key encoder, so application
    /// cursor mode and control combos behave like locally-typed keys.
    @discardableResult
    func sendKeyInput(_ keys: [RemoteKeyInputPayload.Key]) -> Bool {
        sendKeyInput(keys, to: activeTabID)
    }

    @discardableResult
    func sendKeyInput(
        _ keys: [RemoteKeyInputPayload.Key],
        to tabID: UInt32,
        allowUnlistedTab: Bool = false
    ) -> Bool {
        guard !keys.isEmpty, supportsKeyInput,
              canSendInput(to: tabID, allowUnlistedTab: allowUnlistedTab)
        else {
            return false
        }
        let paneID = inputPaneID(for: tabID)
        let encoded = paneID.map { try? RemoteJSON.encoder.encode(RemotePaneInput(paneID: $0, keys: keys)) }
            ?? (try? RemoteJSON.encoder.encode(RemoteKeyInputPayload(keys: keys)))
        guard let data = encoded else {
            return false
        }
        guard sendEncrypted(type: paneID == nil ? .keyInput : .paneInput, tabID: tabID, payload: data) else {
            reportBlockedInput(
                "Key input could not be encrypted for the current remote session.",
                reason: "encrypt_failed",
                tabID: tabID
            )
            return false
        }
        if lastError != nil {
            lastError = nil
        }
        DiagnosticsLog.shared.debug(.input, "Key input forwarded to relay", [
            "tab_id": String(tabID),
            "keys": String(keys.count),
        ])
        return true
    }

    func setTerminalViewport(cols: Int, rows: Int) {
        terminalRenderer.setViewport(cols: cols, rows: rows)
        let viewport = RemoteTerminalViewport(cols: cols, rows: rows)
        guard terminalViewport != viewport else { return }
        terminalViewport = viewport
        terminalViewportTask?.cancel()
        terminalViewportTask = Task { [weak self] in
            // Rotation and keyboard animations report several sizes. Let the
            // layout settle before asking the terminal program to redraw.
            try? await Task.sleep(for: .milliseconds(200))
            while !Task.isCancelled {
                guard let self else { return }
                self.sendTerminalViewportIfPossible()
                try? await Task.sleep(for: .seconds(12))
            }
        }
    }

    func clearTerminalViewport() {
        terminalViewportTask?.cancel()
        terminalViewportTask = nil
        terminalViewport = nil
        if usesTerminalViewport {
            remoteSubscribedTabID = nil
            sendEncrypted(type: .terminalViewport, tabID: 0, payload: Data())
        }
    }

    private var usesTerminalViewport: Bool {
        desiredTerminalPresentation == .replay
            && macCapabilities.contains(RemoteTabListPayload.terminalViewportCapability)
    }

    private func subscription(viewport: RemoteTerminalViewport?, subscribe: Bool) -> TerminalSubscription {
        TerminalSubscription(tab: activeTabID, viewport: viewport, subscribe: subscribe,
            resume: macCapabilities.contains("terminal_resume") ? outputStore.positions[activeTabID] : nil)
    }

    @discardableResult
    private func sendTerminalViewportIfPossible(subscribe: Bool = false) -> Bool {
        let subscribe = subscribe || remoteSubscribedTabID != activeTabID
        guard hasLiveMacInventory, usesTerminalViewport, isConnected, currentAppState == .foreground,
              desiredStreamMode == .full, activeTabID != 0, let terminalViewport,
              let data = try? RemoteJSON.encoder.encode(subscription(viewport: terminalViewport, subscribe: subscribe)),
              sendEncrypted(type: .terminalViewport, tabID: activeTabID, payload: data)
        else { return false }
        remoteSubscribedTabID = activeTabID
        return true
    }

    func switchTab(_ tabID: UInt32) {
        guard tabs.contains(where: { $0.tabID == tabID }) else { return }
        confirmedTerminalID = nil
        activeTabID = tabID
        scheduleHistorySave()
        flushPendingOutput(for: tabID)
        terminalRenderer.setActiveTab(tabID)
        refreshVisibleOutput(prioritizeStrippedOutput: true)
        if isConnected && hasLiveMacInventory {
            emitTelemetry(type: .tabSwitched, tabID: tabID, tabTitle: tabTitle(for: tabID))
            requestActiveTabRefreshIfPossible()
        }
    }

    // MARK: - Approvals

    /// Records an approval decision that arrived before the request was known.
    ///
    /// A lock-screen "Allow" can be delivered on a cold launch, before the
    /// WebSocket has connected and before `/pending` has populated
    /// `pendingApprovals`. Dropping the decision in that window left the
    /// request sitting in the Approvals tab as if untouched, with the Mac's
    /// agent still blocked. Decisions are held here and applied as soon as the
    /// authoritative list arrives.
    private func recordPendingUserDecision(requestID: String, approved: Bool) {
        if let evicted = deferredDecisions.record(requestID: requestID, approved: approved) {
            notificationDecisionIDs.remove(evicted)
            DiagnosticsLog.shared.warn(.approval, "Deferred approval decision dropped: ledger full", [
                "evicted_request_id": evicted,
            ])
        }
        DiagnosticsLog.shared.info(.approval, "Approval decision deferred until the request is known", [
            "request_id": requestID,
            "approved": approved ? "true" : "false",
        ])
        if currentAppState != .foreground {
            backgroundKeepalive.begin()
        }
        // Make sure the list that resolves this decision is actually fetched.
        if !transport.isOpen, pairingInfo != nil {
            connectIfNeeded(trigger: .approvalDelivery)
        } else {
            schedulePendingStateFetch(reason: "deferred_decision", force: true)
        }
    }

    /// Applies any deferred decisions whose requests are now present.
    private func drainPendingUserDecisions() {
        guard !deferredDecisions.isEmpty else { return }
        let known = Set(pendingApprovals.map(\.requestID))
        for (requestID, approved) in deferredDecisions.takeReady(knownRequestIDs: known) {
            respondToApproval(requestID: requestID, approved: approved)
        }
    }

    /// Entry point for an Allow/Deny tapped on a notification. Separate from
    /// `respondToApproval` so the notification path is explicit and does not
    /// depend on the root view's `NotificationCenter` subscription, which is
    /// not installed yet on a cold launch.
    func recordApprovalDecisionFromNotification(requestID: String, approved: Bool) {
        notificationDecisionIDs.insert(requestID)
        showApprovals(.approval(requestID: requestID))
        respondToApproval(requestID: requestID, approved: approved)
    }

    func retryApprovalConfirmation(requestID: String) {
        guard let request = approvalRequest(for: requestID),
              case let .unconfirmed(approved) = request.responseState else { return }
        approvalCoordinator.retry(requestID: requestID)
        updateApprovalResponseState(requestID: requestID) { _ in .queued(approved) }
        flushPendingApprovalResponses()
    }

    func dismissDecisionNotice(id: UUID) {
        if decisionNotice?.id == id {
            decisionNotice = nil
        }
    }

    func respondToApproval(requestID: String, approved: Bool) {
        guard let idx = pendingApprovals.firstIndex(where: { $0.requestID == requestID }) else {
            // Unknown request: hold the decision rather than discarding the
            // user's answer. It is applied once the request is known.
            recordPendingUserDecision(requestID: requestID, approved: approved)
            return
        }
        guard !pendingApprovals[idx].responseState.isBusy else { return }

        pendingApprovals[idx].responseState = .queued(approved)
        approvalCoordinator.queue(requestID: requestID, approved: approved)
        // Only ask for background time when we are actually backgrounded. In the
        // foreground the socket is alive anyway, and a task that expires there
        // would tear down a healthy session.
        if currentAppState != .foreground {
            backgroundKeepalive.begin()
        }
        flushPendingApprovalResponses()
    }

    @discardableResult
    func respondToInteractivePrompt(promptID: String, optionID: String) -> Bool {
        guard let promptIndex = pendingInteractivePrompts.firstIndex(where: { $0.id == promptID }) else {
            return false
        }
        let prompt = pendingInteractivePrompts[promptIndex]
        guard prompt.options.contains(where: { $0.id == optionID }) else {
            return false
        }

        return sendScopedPromptAction(prompt, action: .select, optionID: optionID)
    }

    /// Toggle one option of a multi-select prompt: sends the digit (which
    /// toggles the row in the TUI) WITHOUT the submit terminator and without
    /// completing the card — the user submits separately when done.
    @discardableResult
    func toggleInteractivePromptOption(promptID: String, optionID: String) -> Bool {
        guard let prompt = pendingInteractivePrompts.first(where: { $0.id == promptID }),
              prompt.options.contains(where: { $0.id == optionID })
        else {
            return false
        }
        return sendScopedPromptAction(prompt, action: .toggle, optionID: optionID)
    }

    /// Submit a multi-select prompt after toggling: a bare Enter confirms the
    /// current TUI selection, then the card completes.
    @discardableResult
    func submitInteractivePrompt(promptID: String) -> Bool {
        guard let promptIndex = pendingInteractivePrompts.firstIndex(where: { $0.id == promptID }) else {
            return false
        }
        let prompt = pendingInteractivePrompts[promptIndex]
        return sendScopedPromptAction(prompt, action: .submit)
    }

    @discardableResult
    func respondToInteractivePrompt(promptID: String, customText: String) -> Bool {
        guard let promptIndex = pendingInteractivePrompts.firstIndex(where: { $0.id == promptID }) else {
            return false
        }

        let trimmed = customText.trimmingCharacters(in: .whitespacesAndNewlines)
        guard !trimmed.isEmpty else { return false }

        let prompt = pendingInteractivePrompts[promptIndex]
        return sendScopedPromptAction(prompt, action: .custom, customText: trimmed)
    }

    func handle(url: URL) {
        guard let action = RemoteActivityURLAction(url: url) else { return }
        if case let .review(requestID) = action {
            showApprovals(.approval(requestID: requestID))
            return
        }
        if !performURLAction(action) {
            pendingURLAction = action
            if !transport.isOpen, pairingInfo != nil {
                connectIfNeeded(trigger: .urlAction)
            }
        }
    }

    func showApprovals(_ request: ApprovalsNavigationRequest) {
        approvalsNavigation = request
    }

    /// Hands the pending navigation to the view that applies it, once.
    func takeApprovalsNavigation() -> ApprovalsNavigationRequest? {
        defer { approvalsNavigation = nil }
        return approvalsNavigation
    }

    // MARK: - Receive Loop

    /// Decode/decrypt off-main and apply in the transport's
    /// ordered application drain. Socket receives continue independently.
    private func processIncomingMessage(
        _ message: RemoteInboundMessage,
        shed: QueueShedCounts
    ) async {
        let data = message.data
        let generation = message.generation
        let processStartedAt = Date()
        let queueAgeMs = max(0, processStartedAt.timeIntervalSince(message.receivedAt) * 1000)
        let crypto = crypto
        let signpostID = OSSignpostID(log: perfLog)
        os_signpost(
            .begin,
            log: perfLog,
            name: "RemoteFrameProcess",
            signpostID: signpostID,
            "bytes=%{public}d queue_ms=%{public}.2f depth=%{public}d",
            data.count,
            queueAgeMs,
            message.queueDepthAtEnqueue
        )
        let processed = await Task.detached(priority: .userInitiated) {
            RemoteFrameProcessor.process(data, crypto: crypto)
        }.value
        guard transport.generation == generation else { return }
        applyProcessedFrame(
            processed,
            signpostID: signpostID,
            transportGeneration: generation,
            receivedAt: message.receivedAt,
            suppressOutputApplication: message.suppressOutputApplication
        )
        let appliedAt = Date()
        let frameType: RemoteFrameType?
        let admission: RemoteFrameAdmission
        switch processed {
        case let .success(frame, _):
            frameType = RemoteFrameType(rawValue: frame.type)
            admission = .admitted
        case .decodeFailed:
            frameType = nil
            admission = .decodeFailed
        case let .decryptFailed(rawType):
            frameType = RemoteFrameType(rawValue: rawType)
            admission = .decryptFailed
        }
        streamingPerformance.recordFrame(
            type: frameType,
            admission: admission,
            bytes: data.count,
            queueAgeMs: queueAgeMs,
            receiveToApplyMs: max(0, appliedAt.timeIntervalSince(message.receivedAt) * 1000),
            supersededGrids: shed.supersededGrids,
            evictedOutput: shed.evictedOutput
        )
        emitStreamingPerformanceIfDue(now: appliedAt)
    }

    private func handleDisconnect(
        reason: String? = nil,
        trigger: RemoteDisconnectTrigger
    ) {
        let failureClass = RemoteConnectionFailureClassifier.classify(reason)
        if reconnectTask != nil {
            DiagnosticsLog.shared.info(.connection, "Duplicate disconnect coalesced", [
                "trigger": trigger.rawValue,
                "failure_class": failureClass,
                "attempt": String(reconnectBackoff.attempt),
                "transport_generation": String(transport.generation)
            ])
            return
        }

        let wasConnected = isConnected
        cancelHandshakeTasks()
        // A receive or send failure ends this socket generation immediately.
        // Leaving the task open until the backoff fires lets old callbacks
        // mutate approval state and makes ordinary connect-if-needed callers
        // mistake a failed socket for a live one.
        transport.close()
        releaseInFlightApprovals()
        interruptPromptReply()
        cancelPendingStateFetch()
        isConnected = false
        status = .disconnected
        session.invalidateSession(clearHandshakeMaterial: false)

        DiagnosticsLog.shared.info(.connection, "Connection interrupted", [
            "trigger": trigger.rawValue,
            "failure_class": failureClass,
            "was_connected": wasConnected ? "true" : "false",
            "transport_generation": String(transport.generation)
        ])

        if wasConnected || reason != nil {
            emitTelemetry(type: .disconnected, status: "disconnected", message: reason)
        }

        guard RemoteConnectionStartPolicy.shouldScheduleReconnect(
            hasScheduledReconnect: reconnectTask != nil,
            shouldReconnect: shouldReconnect,
            hasRemainingAttempts: reconnectBackoff.hasRemainingAttempts
        ) else {
            if !reconnectBackoff.hasRemainingAttempts {
                if abandonUnconfirmedPairing(
                    message: "Could not reach the relay in the QR code. Check your connection, then scan a fresh QR code."
                ) {
                    return
                }
                reportConnectionFailure(
                    .reconnectLimitReached(attempts: Self.maxReconnectAttempts, waitingForMac: trigger == .handshakeTimeout),
                    status: .connectionFailed
                )
                // The session is over rather than merely restarting, so retire
                // the Live Activity here instead of leaving a stale card whose
                // actions can no longer resolve.
                RemoteLiveActivityManager.shared.update(with: nil)
            }
            return
        }
        guard let delay = reconnectBackoff.nextDelay() else { return }
        status = .reconnecting(attempt: reconnectBackoff.attempt, max: Self.maxReconnectAttempts)
        DiagnosticsLog.shared.info(.connection, "Reconnect scheduled", [
            "trigger": trigger.rawValue,
            "failure_class": failureClass,
            "attempt": String(reconnectBackoff.attempt),
            "delay_seconds": String(format: "%.0f", delay),
            "transport_generation": String(transport.generation)
        ])
        emitTelemetry(
            type: .reconnectScheduled,
            status: "scheduled",
            message: reason,
            metadata: [
                "attempt": String(reconnectBackoff.attempt),
                "delay_seconds": String(format: "%.0f", delay)
            ]
        )

        reconnectTask = Task { @MainActor [weak self] in
            try? await Task.sleep(for: .seconds(delay))
            guard let self else { return }
            guard !Task.isCancelled else { return }
            reconnectTask = nil
            guard let pairing = pairingInfo else { return }
            startConnection(
                pairing: pairing,
                preserveApprovalsAndPrompts: true,
                preserveReconnectAttempt: true,
                trigger: .reconnect,
                forceRestart: true
            )
        }
    }

    private func scheduleHandshake(for generation: UInt64) {
        cancelHandshakeTasks()

        handshakeRetryTask = Task { @MainActor [weak self] in
            var attempt = 0
            while !Task.isCancelled {
                guard let self,
                      transport.generation == generation,
                      transport.isOpen,
                      !self.isConnected else { return }

                if attempt > 0, status == .connecting {
                    status = .waitingForMac
                }

                sendHello()
                if let pairing = pairingInfo,
                   shouldSendPairRequest(for: pairing, attempt: attempt) {
                    sendPairRequest(recordTelemetry: attempt == 0)
                }

                attempt += 1
                try? await Task.sleep(for: .seconds(Self.handshakeRetryIntervalSeconds))
            }
        }

        handshakeTimeoutTask = Task { @MainActor [weak self] in
            try? await Task.sleep(for: .seconds(Self.handshakeTimeoutSeconds))
            guard let self,
                  transport.generation == generation,
                  transport.isOpen,
                  !self.isConnected else { return }

            // Deduped teardown: the transport owns socket + generation, the
            // session controller owns crypto state — no second hand-rolled
            // copy of disconnect's steps.
            cancelHandshakeTasks()
            transport.close()
            isConnected = false
            session.invalidateSession(clearHandshakeMaterial: false)
            if abandonUnconfirmedPairing(
                message: "Your Mac did not answer. Make sure Chau7 is open with Remote enabled, then scan a fresh QR code."
            ) {
                return
            }
            reportConnectionFailure(.handshakeTimedOut)
            emitTelemetry(
                type: .errorReceived,
                status: "timeout",
                message: lastError
            )
            // A handshake timeout is usually a transient relay/Mac delay rather
            // than a permanent failure. Route through the normal disconnect path
            // so the reconnect backoff retries instead of stranding the
            // connection until the user manually reconnects.
            handleDisconnect(
                reason: "handshake_timeout",
                trigger: .handshakeTimeout
            )
        }
    }

    private func cancelHandshakeTasks() {
        handshakeRetryTask?.cancel()
        handshakeRetryTask = nil
        handshakeTimeoutTask?.cancel()
        handshakeTimeoutTask = nil
    }

    // MARK: - Frame Dispatch

    private func applyProcessedFrame(
        _ processed: RemoteProcessedFrameResult,
        signpostID: OSSignpostID,
        transportGeneration: UInt64,
        receivedAt: Date,
        suppressOutputApplication: Bool
    ) {
        switch processed {
        case let .decodeFailed(byteCount):
            os_signpost(
                .end,
                log: perfLog,
                name: "RemoteFrameProcess",
                signpostID: signpostID,
                "decode_failed bytes=%{public}d",
                byteCount
            )
            log.warning("Failed to decode frame (\(byteCount) bytes)")
            emitTelemetry(
                type: .frameDecodeFailed,
                status: "decode_failed",
                metadata: ["frame_bytes": String(byteCount)]
            )
            return
        case let .decryptFailed(frameType):
            os_signpost(
                .end,
                log: perfLog,
                name: "RemoteFrameProcess",
                signpostID: signpostID,
                "decrypt_failed type=%{public}d",
                Int(frameType)
            )
            log.warning("Decryption failed for frame type=\(frameType)")
            emitTelemetry(
                type: .frameDecryptFailed,
                status: "decrypt_failed",
                metadata: ["frame_type": String(frameType)]
            )
            switch session.noteDecryptFailure() {
            case let .resetSession(reason):
                log.warning("Replay guard ordered session reset: \(reason)")
                session.resetForRehandshake()
                beginHandshakeRecovery(reason: "decrypt_failure_threshold")
            case let .escalate(reason):
                // The peer is not converging (or a hostile relay is looping
                // stale ciphertext at us). Stop re-keying in place and let the
                // reconnect backoff take over, which is rate limited.
                log.error("Session recovery abandoned: \(reason)")
                session.resetForRehandshake()
                handleDisconnect(reason: reason, trigger: .handshakeTimeout)
            case .accept, .drop:
                break
            }
            return
        case let .success(frame, payload):
            os_signpost(
                .end,
                log: perfLog,
                name: "RemoteFrameProcess",
                signpostID: signpostID,
                "type=%{public}d payload=%{public}d",
                Int(frame.type),
                payload.count
            )
            handleProcessedFrame(
                frame,
                payload: payload,
                transportGeneration: transportGeneration,
                receivedAt: receivedAt,
                suppressOutputApplication: suppressOutputApplication
            )
        }
    }

    private func handleProcessedFrame(
        _ frame: RemoteFrame,
        payload: Data,
        transportGeneration: UInt64,
        receivedAt: Date,
        suppressOutputApplication: Bool
    ) {
        let frameType = RemoteFrameType(rawValue: frame.type)
        let isEncrypted = frame.flags & RemoteFrame.flagEncrypted != 0

        // Encryption enforcement: only the cleartext handshake frames may arrive
        // unencrypted. Every other known type carries session data and MUST be
        // encrypted once a crypto session exists — otherwise a hostile relay
        // could inject a plaintext .sessionReady / .approvalRequest / .output to
        // bypass both AEAD decryption and the replay counter below. Drop them.
        let cleartextHandshakeTypes: Set<RemoteFrameType> = [.hello, .pairAccept, .pairReject]
        if let frameType, !cleartextHandshakeTypes.contains(frameType) {
            guard isEncrypted, crypto != nil else {
                log.warning("Dropping unencrypted non-handshake frame type=\(frame.type)")
                return
            }
        }

        // Replay protection for encrypted frames: the peer uses a single
        // monotonic sequence counter, and the WebSocket delivers in order, so a
        // non-increasing seq means a duplicate/replayed frame from a hostile
        // relay. Unencrypted handshake frames (hello/pair*) are exempt, matching
        // the macOS relay client (see agent.go maxReceivedSeq).
        if isEncrypted {
            if case let .drop(reason) = session.evaluateEncryptedFrame(seq: frame.seq) {
                log.warning("Dropping frame type=\(frame.type): \(reason)")
                return
            }
            session.noteDecryptSuccess()
        }

        switch frameType {
        case .hello: handleHello(payload)
        case .pairAccept: handlePairAccept(payload)
        case .pairReject: handlePairReject(payload)
        case .sessionReady:
            let wasConnected = isConnected
            // SESSION_READY is the Mac's proof that it derived this epoch.
            // Echo our confirmation even if the optimistic copy sent during
            // local derivation was lost or rejected while the peer re-keyed.
            if let remoteSessionID {
                sendJSON(
                    TerminalReady(sessionID: remoteSessionID),
                    type: .sessionReady,
                    encrypt: true
                )
            }
            isConnected = true
            confirmPairingIfUnconfirmed()
            status = .sessionReady
            if tabInventoryState != .ready {
                tabInventoryState = .syncing
            }
            lastError = nil
            cancelHandshakeTasks()
            if !wasConnected {
                DiagnosticsLog.shared.info(.connection, "Secure session confirmed by Mac", [
                    "transport_generation": String(transport.generation)
                ])
                emitTelemetry(type: .sessionEncrypted, status: "confirmed")
                flushBufferedTelemetryEvents()
                sendClientStateIfPossible()
                flushPendingApprovalResponses()
                requestActiveTabRefreshIfPossible()
            }
            flushPendingURLActions()
            schedulePendingStateFetch(reason: "session_ready", force: true)
        case .tabList: handleTabList(payload)
        case .cachedTabList: handleCachedTabList(payload)
        case .activityState: handleActivityState(payload)
        case .activityCleared: clearActivityState()
        case .interactivePromptList: handleInteractivePromptList(payload)
        case .clientState:
            break
        case .output:
            guard !suppressOutputApplication else { return }
            appendOutput(
                payload,
                flags: frame.flags,
                tabID: frame.tabID,
                sequence: frame.seq,
                transportGeneration: transportGeneration,
                receivedAt: receivedAt
            )
        case .snapshot: storeSnapshot(payload, flags: frame.flags, tabID: frame.tabID)
        case .terminalSize: handleTerminalSize(payload, tabID: frame.tabID)
        case .relayCredential: handleRelayCredential(payload)
        case .terminalGridSnapshot:
            // Grid clients always consume host frames. Replay clients also use
            // them while a host full-screen TUI is active because folding an
            // absolute-positioned screen to phone-width rows scrambles it.
            // Ignore out-of-mode frames before decoding their full cell array.
            guard desiredTerminalPresentation == .grid
                    || terminalRenderer.isAlternateScreenActive(for: frame.tabID) else { return }
            storeGridSnapshot(payload, tabID: frame.tabID)
        case .approvalRequest: handleApprovalRequest(payload)
        case .approvalResult: handleApprovalResult(payload)
        case .ping: sendEncrypted(type: .pong, tabID: frame.tabID, payload: payload)
        case .error: handleError(payload, tabID: frame.tabID)
        default:
            log.warning("Unhandled frame type: 0x\(String(frame.type, radix: 16))")
        }
    }

    // MARK: - Frame Handlers

    private func handleHello(_ data: Data) {
        guard let msg: HelloPayload = decodePayload(data, as: HelloPayload.self, context: "handleHello") else { return }
        // HELLO is cleartext and unauthenticated, so it is the one frame a
        // hostile relay can inject freely. Validate the identity it claims
        // before letting it drive the session epoch: previously only `nonce`
        // was read, so any injected HELLO was enough to force a re-key.
        if let expectedDeviceID = pairingInfo?.deviceID,
           msg.deviceID != expectedDeviceID {
            log.warning("Dropping HELLO for a different device")
            DiagnosticsLog.shared.warn(.connection, "Dropping HELLO with a mismatched device id", [
                "expected_device_id": String(expectedDeviceID.prefix(12))
            ])
            return
        }
        if let expectedFingerprint = macKeyFingerprint,
           msg.pubKeyFP != expectedFingerprint {
            log.warning("Dropping HELLO for a different Mac key")
            DiagnosticsLog.shared.warn(.connection, "Dropping HELLO with a mismatched Mac key fingerprint")
            return
        }
        guard let nonce = Data(base64Encoded: msg.nonce) else {
            log.error("handleHello: invalid nonce base64")
            return
        }
        // A changed mac nonce while a crypto session exists means the agent
        // re-handshook (restart): the old session key and seq space are dead.
        // Reset deliberately and re-handshake instead of silently dropping
        // every future frame as replayed.
        switch session.evaluateHello(macNonce: nonce) {
        case let .resetSession(reason):
            log.warning("Replay guard ordered session reset: \(reason)")
            session.resetForRehandshake()
            beginHandshakeRecovery(reason: "mac_hello_epoch_changed")
        case let .escalate(reason):
            log.error("Session recovery abandoned: \(reason)")
            session.resetForRehandshake()
            handleDisconnect(reason: reason, trigger: .handshakeTimeout)
            return
        case .accept, .drop:
            break
        }
        session.setMacNonce(nonce)
        establishSessionIfPossible()
    }

/// Records the Mac's live PTY grid and alternate-screen state for a tab. The
/// renderer uses the host grid directly for full-screen TUIs and keeps its
/// existing phone-width reflow for ordinary terminal output.
private func handleTerminalSize(_ data: Data, tabID: UInt32) {
    guard tabID != RemoteTerminalSizePayload.unscopedTabID,
          let payload: RemoteTerminalSizePayload = decodePayload(data, as: RemoteTerminalSizePayload.self, context: "handleTerminalSize"),
          payload.cols > 0,
          payload.rows > 0 else { return }
    if payload.alternateScreenActive != true {
        outputStore.setGrid(nil, for: tabID)
    }
    terminalRenderer.setTerminalSize(
        cols: payload.cols,
        rows: payload.rows,
        alternateScreenActive: payload.alternateScreenActive,
        for: tabID
    )
}

private func handlePairAccept(_ data: Data) {
        guard let msg: PairAcceptPayload = decodePayload(data, as: PairAcceptPayload.self, context: "handlePairAccept") else { return }
        guard let keyData = Data(base64Encoded: msg.macPub) else {
            log.error("handlePairAccept: invalid macPub base64")
            return
        }
        guard let expectedMacKey = pairingInfo.flatMap({ Data(base64Encoded: $0.macPub) }),
              expectedMacKey == keyData else {
            log.error("handlePairAccept: Mac public key does not match pairing identity")
            DiagnosticsLog.shared.error(.connection, "Pair accept identity mismatch")
            endHandshakeForBrokenPairing()
            if abandonUnconfirmedPairing(
                message: "The Mac that answered is not the one in the QR code. Scan a fresh QR code from your Mac."
            ) {
                return
            }
            reportConnectionFailure(.macIdentityChanged, status: .error)
            return
        }
        guard session.adoptMacPublicKey(keyData) else {
            log.error("handlePairAccept: invalid public key")
            return
        }
        session.markPairAcceptReceived()
        RemotePairingStore.saveMacPublicKey(keyData)
        persistTrustedIdentity(for: msg)
        // PAIR_ACCEPT authenticates the long-lived identity; HELLO nonces own
        // the crypto epoch. Do not rotate an already-valid nonce here. The Mac
        // sends HELLO alongside PAIR_ACCEPT and a changed HELLO performs the
        // one authoritative re-key. This also makes PAIR_ACCEPT/HELLO robust
        // if transport scheduling delivers them at either side of SESSION_READY.
        DiagnosticsLog.shared.info(.connection, "Pairing identity accepted", [
            "session_established": session.isEstablished ? "true" : "false"
        ])
        establishSessionIfPossible()
        ensureHandshakeRecoveryRunning()
    }

    private func handlePairReject(_ data: Data) {
        let reason = (try? RemoteJSON.decoder.decode(PairRejectPayload.self, from: data))?.reason
        endHandshakeForBrokenPairing()
        let failure = RemoteConnectionFailure.pairingRejected(reason: reason)
        if abandonUnconfirmedPairing(message: failure.message) {
            return
        }
        reportConnectionFailure(failure, status: .pairingRejected)
    }

    /// A rejected pairing or a changed Mac identity cannot be fixed by
    /// retrying. Stop the HELLO/PAIR_REQUEST loop (which would keep sending
    /// the pairing code to that peer) and close the socket, so the handshake
    /// timeout cannot later replace the Re-pair error with a retryable one.
    private func endHandshakeForBrokenPairing() {
        shouldReconnect = false
        reconnectTask?.cancel()
        reconnectTask = nil
        cancelHandshakeTasks()
        transport.close()
        releaseInFlightApprovals()
        isConnected = false
        session.invalidateSession(clearHandshakeMaterial: false)
    }

    /// Records a connection failure's message and recovery together so the
    /// error banner offers Re-pair only when the pairing itself is unusable.
    private func reportConnectionFailure(
        _ failure: RemoteConnectionFailure,
        status newStatus: RemoteConnectionStatus? = nil
    ) {
        lastError = failure.message
        lastErrorRecovery = failure.recovery
        if let newStatus {
            status = newStatus
        }
    }

    private func handleError(_ data: Data, tabID: UInt32) {
        let (errorText, code): (String, String)
        if let msg = try? RemoteJSON.decoder.decode(RemoteErrorPayload.self, from: data) {
            (errorText, code) = ("\(msg.code): \(msg.message)", msg.code)
            if let id = msg.promptID ?? pendingPromptReplyID,
               pendingInteractivePrompts.contains(where: { $0.id == id && $0.tabID == tabID }),
               RemoteConnectionStartPolicy.isInputRefusal(code: code),
               code != "prompt_reply_pending"
            {
                finishPromptReply(id: id, state: .failed(msg.message))
            }
        } else if let text = String(data: data, encoding: .utf8), !text.isEmpty {
            (errorText, code) = (text, "error")
        } else {
            status = .error
            return
        }
        lastError = errorText
        emitTelemetry(type: .errorReceived, status: code, message: errorText)
        // The Mac refusing one input says nothing about the connection, which
        // is still up: show the message and leave the status alone.
        if !RemoteConnectionStartPolicy.isInputRefusal(code: code) {
            status = .error
        }
    }

    private func handleTabList(_ data: Data) {
        guard let msg: TabListPayload = decodePayload(data, as: TabListPayload.self, context: "handleTabList") else { return }
        hasLiveMacInventory = true
        applyTabListPayload(msg, source: "live")
        flushPendingURLActions()
    }

    private func handleCachedTabList(_ data: Data) {
        guard !hasLiveMacInventory, tabs.isEmpty,
              let msg: TabListPayload = decodePayload(data, as: TabListPayload.self, context: "handleCachedTabList")
        else { return }
        applyTabListPayload(msg, source: "cached")
    }

    private func applyTabListPayload(_ msg: TabListPayload, source: String) {
        // The Mac is the source of truth for terminal appearance. Applying the
        // palette from the inventory keeps both the rich replay renderer and
        // the plain-text fallback in lockstep with the terminal that produced
        // the ANSI stream (including custom schemes).
        if let terminalColorScheme = msg.terminalColorScheme {
            terminalRenderer.applyColorScheme(terminalColorScheme)
        }

        let nextActiveTabID = RemoteTabSelectionPolicy.resolvedActiveTabID(
            currentActiveTabID: activeTabID,
            incoming: msg.tabs
        )
        let replacement = RemoteTabInventory.replacementIfChanged(current: tabs, incoming: msg.tabs)
        let inventoryChanged = replacement != nil
        let membershipChanged = replacement.map { next in
            !tabs.elementsEqual(next, by: { $0.tabID == $1.tabID })
        } ?? false
        let activeTabChanged = activeTabID != nextActiveTabID
        let wasAwaitingInventory = tabInventoryState != .ready

        if let replacement {
            tabs = replacement
        }
        let nextCapabilities = Set(msg.capabilities ?? [])
        if macCapabilities != nextCapabilities {
            macCapabilities = nextCapabilities
            remoteSubscribedTabID = nil
        }
        if activeTabChanged {
            confirmedTerminalID = nil
            activeTabID = nextActiveTabID
        }
        if tabInventoryState != .ready {
            tabInventoryState = .ready
        }

        let inventoryMetadata = [
            "source": source,
            "count": String(msg.tabs.count),
            "changed": inventoryChanged ? "true" : "false",
            "membership_changed": membershipChanged ? "true" : "false",
            "active_changed": activeTabChanged ? "true" : "false"
        ]
        if wasAwaitingInventory || membershipChanged {
            DiagnosticsLog.shared.info(.tab, "Remote tab inventory synchronized", inventoryMetadata)
        } else {
            DiagnosticsLog.shared.debug(.tab, "Remote tab inventory received", inventoryMetadata)
        }

        if membershipChanged {
            let visibleTabIDs = Set(tabs.map(\.tabID))
            outputStore.retainVisibleTabs(visibleTabIDs)
            scheduleHistorySave()
            terminalRenderer.retainVisibleTabs(visibleTabIDs)
            pendingInteractivePrompts.removeAll { !visibleTabIDs.contains($0.tabID) }
        }
        if membershipChanged || activeTabChanged {
            terminalRenderer.setActiveTab(activeTabID)
            refreshVisibleOutput(prioritizeStrippedOutput: true)
        }

        // SESSION_READY can arrive before the first live inventory, when
        // activeTabID is still zero. Establish the iPhone's stream selection
        // as soon as that inventory resolves a real tab. This also repairs a
        // reconnect after a cached inventory without coupling to Mac focus.
        if activeTabID == 0 {
            remoteSubscribedTabID = nil
        } else if source == "live", remoteSubscribedTabID != activeTabID {
            requestActiveTabRefreshIfPossible()
        }
    }

    private func handleActivityState(_ data: Data) {
        do {
            let state = try RemoteJSON.decoder.decode(RemoteActivityState.self, from: data)
            liveActivityState = state
            RemoteLiveActivityManager.shared.update(with: state)
        } catch {
            log.error("handleActivityState: decode failed: \(error.localizedDescription)")
        }
    }

    private func clearActivityState() {
        liveActivityState = nil
        RemoteLiveActivityManager.shared.update(with: nil)
    }

    private func handleInteractivePromptList(_ data: Data) {
        guard let payload: RemoteInteractivePromptListPayload = decodePayload(
            data,
            as: RemoteInteractivePromptListPayload.self,
            context: "handleInteractivePromptList"
        ) else {
            return
        }
        syncPrompts(with: pendingReconciler.applyWSPromptList(payload.prompts, now: Date()), fromMac: true)
    }

    /// Only ingest terminal frames when foregrounded and full-streaming is
    /// selected. Single source for the ingest guards below.
    private var isStreamingTerminalOutput: Bool {
        currentAppState == .foreground && desiredStreamMode == .full
    }

    private func appendOutput(
        _ raw: Data,
        flags: UInt8,
        tabID: UInt32,
        sequence: UInt64,
        transportGeneration: UInt64,
        receivedAt: Date
    ) {
        guard isStreamingTerminalOutput else { return }
        let resolvedTabID = resolvedTabID(for: tabID)
        guard confirmedTerminalID == resolvedTabID else { return }
        let positioned = flags & PositionedTerminalBytes.flag != 0
        let packet = positioned ? PositionedTerminalBytes(raw) : nil
        let payload = packet?.bytes ?? raw
        let data: Data
        let macCapturedAtMicroseconds: UInt64?
        let macSentAtMicroseconds: UInt64?
        if flags & RemoteFrame.flagOutputTiming != 0 {
            guard let timedChunk = RemoteTimedOutputChunk.decode(from: payload) else {
                confirmedTerminalID = nil
                requestOutputCheckpointIfPossible()
                return
            }
            data = timedChunk.bytes
            macCapturedAtMicroseconds = timedChunk.firstCapturedAtMicroseconds
            macSentAtMicroseconds = timedChunk.sentAtMicroseconds
            let receivedMicros = UInt64(max(0, receivedAt.timeIntervalSince1970 * 1_000_000))
            streamingPerformance.recordOutputTiming(
                senderBatchMs: Double(
                    timedChunk.sentAtMicroseconds >= timedChunk.firstCapturedAtMicroseconds
                        ? timedChunk.sentAtMicroseconds - timedChunk.firstCapturedAtMicroseconds
                        : 0
                ) / 1000,
                estimatedCaptureToReceiveMs: Double(
                    receivedMicros > timedChunk.firstCapturedAtMicroseconds
                        ? receivedMicros - timedChunk.firstCapturedAtMicroseconds
                        : 0
                ) / 1000
            )
        } else {
            data = payload
            macCapturedAtMicroseconds = nil
            macSentAtMicroseconds = nil
        }
        if positioned {
            guard let packet, packet.delta, data.count <= RemoteOutputTuning.maxIncomingFrameBytes,
                  outputStore.appendDelta(data, at: packet.cursor, to: resolvedTabID) else {
                confirmedTerminalID = nil
                requestOutputCheckpointIfPossible()
                return
            }
        } else if outputStore.positions[resolvedTabID] != nil {
            confirmedTerminalID = nil
            requestOutputCheckpointIfPossible()
            return
        } else {
            outputStore.append(data, to: resolvedTabID)
        }
        scheduleHistorySave()
        let signpostID = OSSignpostID(log: perfLog)
        os_signpost(
            .begin,
            log: perfLog,
            name: "RemoteAppendOutput",
            signpostID: signpostID,
            "bytes=%{public}d",
            data.count
        )
        lastReceivedOutputTabID = resolvedTabID
        if desiredTerminalPresentation == .replay {
            terminalRenderer.appendOutput(
                data,
                for: resolvedTabID,
                trace: RemoteTerminalFrameTrace(
                    transportGeneration: transportGeneration,
                    sequence: sequence,
                    tabID: resolvedTabID,
                    bytes: data.count,
                    macCapturedAtMicroseconds: macCapturedAtMicroseconds,
                    macSentAtMicroseconds: macSentAtMicroseconds,
                    iosReceivedAt: receivedAt,
                    iosAppliedAt: Date()
                )
            )
        }

        // Keep a bounded text checkpoint alongside rich replay. If playback
        // construction fails after the last checkpoint, the text fallback can
        // still show the output that arrived before the renderer reported its
        // failure. The store retains only the configured tail per visible tab.
        if outputStore.pendingByteCount(for: resolvedTabID) >= RemoteOutputTuning.maxPendingBytesPerTab {
            flushPendingOutput(for: resolvedTabID)
        } else {
            scheduleOutputFlush()
        }
        os_signpost(
            .end,
            log: perfLog,
            name: "RemoteAppendOutput",
            signpostID: signpostID,
            "tab=%{public}u pending=%{public}d",
            resolvedTabID,
            outputStore.pendingByteCount(for: resolvedTabID)
        )
    }

    private func storeSnapshot(_ payload: Data, flags: UInt8, tabID: UInt32) {
        guard isStreamingTerminalOutput else { return }
        let id = resolvedTabID(for: tabID)
        guard id != 0, tabs.contains(where: { $0.tabID == id }) else { return }
        let positioned = flags & PositionedTerminalBytes.flag != 0
        let packet = positioned ? PositionedTerminalBytes(payload) : nil
        if positioned && packet == nil {
            confirmedTerminalID = nil
            requestOutputCheckpointIfPossible()
            return
        }
        if let packet, packet.delta {
            guard outputStore.appendDelta(packet.bytes, at: packet.cursor, to: id) else {
                if id == activeTabID {
                    confirmedTerminalID = nil
                    requestOutputCheckpointIfPossible()
                }
                return
            }
            if desiredTerminalPresentation == .replay {
                var rest = packet.bytes[...]
                while !rest.isEmpty {
                    let chunk = rest.prefix(RemoteOutputTuning.maxIncomingFrameBytes)
                    terminalRenderer.appendOutput(Data(chunk), for: id)
                    rest = rest.dropFirst(chunk.count)
                }
            }
            outputStore.flushPendingOutput(for: id)
        } else {
            let bytes = packet?.bytes ?? payload
            outputStore.replaceSnapshot(bytes, for: id, cursor: packet?.cursor)
            if desiredTerminalPresentation == .replay {
                terminalRenderer.replaceSnapshot(bytes, for: id)
            }
        }
        scheduleHistorySave()
        if id == activeTabID {
            confirmedTerminalID = id
            refreshVisibleOutput(prioritizeStrippedOutput: true)
        }
    }

    private func storeGridSnapshot(_ data: Data, tabID: UInt32) {
        guard isStreamingTerminalOutput else { return }
        let resolvedTabID = resolvedTabID(for: tabID)
        let decodeStartedAt = Date()
        guard let renderState = RemoteTerminalRenderStateDecoder.decodeGridSnapshot(data) else {
            return
        }
        streamingPerformance.recordGridDecode(
            durationMs: Date().timeIntervalSince(decodeStartedAt) * 1000
        )
        if terminalRenderer.replaceGridSnapshot(renderState, for: resolvedTabID),
           terminalRenderer.isAlternateScreenActive(for: resolvedTabID) {
            outputStore.setGrid(data, for: resolvedTabID)
            scheduleHistorySave()
        }
    }

    private func handleApprovalRequest(_ data: Data) {
        guard let msg: ApprovalRequestPayload = decodePayload(data, as: ApprovalRequestPayload.self, context: "handleApprovalRequest") else { return }
        syncApprovals(with: pendingReconciler.applyWSApprovalUpsert(msg, now: Date()))
        emitTelemetry(
            type: .approvalReceived,
            status: "pending",
            message: msg.flaggedCommand,
            metadata: ["request_id": msg.requestID]
        )
    }

    // MARK: - Session Establishment

    private func establishSessionIfPossible() {
        switch session.establishIfPossible() {
        case .notReady:
            return
        case let .failed(message):
            lastError = message
            return
        case .established:
            break
        }

        reconnectBackoff.reset()
        if tabInventoryState != .ready {
            tabInventoryState = .syncing
        }
        let sessionID = CryptoUtils.randomBytes(count: 8).base64EncodedString()
        remoteSessionID = sessionID
        sendJSON(TerminalReady(sessionID: sessionID), type: .sessionReady, encrypt: true)
        status = .encrypted
        DiagnosticsLog.shared.info(.connection, "Local crypto established; awaiting Mac confirmation", [
            "transport_generation": String(transport.generation)
        ])
        ensureHandshakeRecoveryRunning()
    }

    /// Invalidate only the crypto epoch while preserving the socket, cached
    /// tabs, approvals, and terminal state. Recovery must keep running until a
    /// peer-authenticated SESSION_READY arrives; local key derivation alone is
    /// not proof that the Mac adopted the same nonce pair.
    private func beginHandshakeRecovery(reason: String) {
        isConnected = false
        remoteSessionID = nil
        if tabInventoryState != .ready {
            tabInventoryState = .syncing
        }
        status = .waitingForMac
        DiagnosticsLog.shared.warn(.connection, "Secure session recovery started", [
            "reason": reason,
            "transport_generation": String(transport.generation)
        ])
        sendHello()
        ensureHandshakeRecoveryRunning()
    }

    private func ensureHandshakeRecoveryRunning() {
        guard transport.isOpen, !isConnected else { return }
        guard handshakeRetryTask == nil || handshakeTimeoutTask == nil else { return }
        scheduleHandshake(for: transport.generation)
    }

    // MARK: - Outgoing

    private func sendHello() {
        guard let pairing = pairingInfo else { return }
        let nonce = session.nonceIOS ?? session.mintIOSNonce()
        sendJSON(HelloPayload(
            deviceID: pairing.deviceID, role: "ios",
            nonce: nonce.base64EncodedString(),
            pubKeyFP: session.iosKeyFingerprint,
            appVersion: Self.appVersion
        ), type: .hello, encrypt: false)
    }

    private func sendPairRequest(recordTelemetry: Bool = true) {
        guard let pairing = pairingInfo else { return }
        sendJSON(PairRequestPayload(
            pairing: pairing,
            iosPub: session.iosKey.publicKey.rawRepresentation.base64EncodedString(),
            iosName: deviceName
        ), type: .pairRequest, encrypt: false)
        if recordTelemetry {
            emitTelemetry(type: .pairRequestSent, status: "pairing")
        }
    }

    private func sendJSON<T: Encodable>(_ payload: T, type: RemoteFrameType, encrypt: Bool = true) {
        guard let data = try? RemoteJSON.encoder.encode(payload) else {
            log.error("Failed to encode \(String(describing: T.self)) for frame type \(type.rawValue)")
            return
        }
        if encrypt {
            _ = sendEncrypted(type: type, tabID: 0, payload: data)
        } else {
            _ = send(RemoteFrame(type: type.rawValue, tabID: 0, seq: session.nextSeq(), payload: data))
        }
    }

    private func sendApprovalResponse(
        requestID: String,
        approved: Bool,
        expectsResult: Bool,
        completion: @escaping @MainActor (Bool) -> Void
    ) {
        let payload = ApprovalResponsePayload(requestID: requestID, approved: approved, expectsResult: expectsResult ? true : nil)
        guard let data = try? RemoteJSON.encoder.encode(payload) else {
            log.error("Failed to encode ApprovalResponsePayload for request \(requestID)")
            completion(false)
            return
        }
        guard sendEncrypted(type: .approvalResponse, tabID: 0, payload: data, completion: completion) else {
            completion(false)
            return
        }
    }

    @discardableResult
    private func sendEncrypted(
        type: RemoteFrameType,
        tabID: UInt32,
        payload: Data,
        completion: (@MainActor (Bool) -> Void)? = nil,
        sendOutcomeCompletion: (@MainActor (RemoteSendOutcome) -> Void)? = nil
    ) -> Bool {
        guard let crypto else { return false }
        let frame = RemoteFrame(type: type.rawValue, tabID: tabID, seq: session.nextSeq(), payload: payload)
        guard let encrypted = try? crypto.encrypt(frame: frame) else {
            log.error("Encryption failed for frame type \(type.rawValue)")
            return false
        }
        return send(encrypted, completion: completion, sendOutcomeCompletion: sendOutcomeCompletion)
    }

    @discardableResult
    private func send(
        _ frame: RemoteFrame,
        completion: (@MainActor (Bool) -> Void)? = nil,
        sendOutcomeCompletion: (@MainActor (RemoteSendOutcome) -> Void)? = nil
    ) -> Bool {
        let sendGeneration = transport.generation
        return transport.send(frame.encode()) { [weak self] outcome in
            guard let self else { return }
            // A completion from a closed socket must not resolve approval or
            // telemetry state for the replacement session. Composer sends
            // still settle as ambiguous so their draft can be retained.
            switch RemoteSendOutcome.fenced(
                outcome,
                sendGeneration: sendGeneration,
                currentGeneration: transport.generation
            ) {
            case .transportCompleted:
                completion?(true)
                sendOutcomeCompletion?(.transportCompleted)
            case let .failed(errorDescription):
                emitTelemetry(type: .sendFailed, status: "send_failed", message: errorDescription)
                handleDisconnect(reason: errorDescription, trigger: .transportFailure)
                completion?(false)
                sendOutcomeCompletion?(.failed(errorDescription))
            case .indeterminate:
                sendOutcomeCompletion?(.indeterminate)
            }
        }
    }

    private func performURLAction(_ action: RemoteActivityURLAction) -> Bool {
        guard crypto != nil, isConnected else { return false }

        switch action {
        case let .open(tabID):
            if let tabID {
                guard tabs.contains(where: { $0.tabID == tabID }) else { return false }
                switchTab(tabID)
            }
            return true
        case let .switchTab(tabID):
            guard tabs.contains(where: { $0.tabID == tabID }) else { return false }
            switchTab(tabID)
            return true
        case .review:
            // Navigation only; handled in `handle(url:)` without a session.
            return true
        }
    }

    private func flushPendingURLActions() {
        guard crypto != nil, isConnected, let action = pendingURLAction else { return }
        if performURLAction(action) {
            pendingURLAction = nil
        }
    }

    private func approvalRequest(for requestID: String) -> ApprovalRequest? {
        pendingApprovals.first(where: { $0.requestID == requestID })
    }

    /// A socket generation ended: answers that were mid-send go back to
    /// "queued", matching what the next session will resend.
    private func releaseInFlightApprovals() {
        for (requestID, approved) in approvalCoordinator.resetInFlight() {
            approvalConfirmationTasks.removeValue(forKey: requestID)?.cancel()
            updateApprovalResponseState(requestID: requestID) { _ in .queued(approved) }
        }
    }

    private func updateApprovalResponseState(
        requestID: String,
        transform: (ApprovalResponseState) -> ApprovalResponseState
    ) {
        guard let idx = pendingApprovals.firstIndex(where: { $0.requestID == requestID }) else { return }
        pendingApprovals[idx].responseState = transform(pendingApprovals[idx].responseState)
    }

    private func flushPendingApprovalResponses() {
        guard approvalCoordinator.hasQueuedResponses else { return }

        guard crypto != nil, isConnected, transport.isOpen else {
            if let pairing = pairingInfo, !transport.isOpen {
                status = .reconnectingToSendApproval
                startConnection(
                    pairing: pairing,
                    preserveApprovalsAndPrompts: true,
                    preserveReconnectAttempt: true,
                    trigger: .approvalDelivery,
                    forceRestart: false
                )
            }
            return
        }

        // The coordinator owns the double-send/requeue/supersede bookkeeping;
        // this method owns the side effects (UI states, reconnects, keepalive).
        let sendable = approvalCoordinator.takeSendable { requestID in
            approvalRequest(for: requestID) != nil
        }
        for (requestID, approved) in sendable {
            let expectsResult = approvalRequest(for: requestID)?.expectsResult == true
                || macCapabilities.contains(RemoteTabListPayload.approvalResultCapability)
            updateApprovalResponseState(requestID: requestID) { _ in .sending(approved) }

            sendApprovalResponse(requestID: requestID, approved: approved, expectsResult: expectsResult) { [weak self] success in
                guard let self else { return }
                switch approvalCoordinator.resolveSend(
                    requestID: requestID, approved: approved, success: success, expectsResult: expectsResult
                ) {
                case .awaitingConfirmation:
                    awaitApprovalConfirmation(requestID: requestID, approved: approved)
                case .completed:
                    completeApprovalResponse(requestID: requestID, result: nil)
                case let .requeue(approved):
                    updateApprovalResponseState(requestID: requestID) { _ in .queued(approved) }
                    lastError = "Approval response was not delivered. Chau7 will retry when the connection is ready."
                    status = .approvalQueued
                    if let pairing = pairingInfo, !self.transport.isOpen {
                        startConnection(
                            pairing: pairing,
                            preserveApprovalsAndPrompts: true,
                            preserveReconnectAttempt: true,
                            trigger: .approvalDelivery,
                            forceRestart: false
                        )
                    }
                case .superseded:
                    break
                }
            }
        }
    }

    private func awaitApprovalConfirmation(requestID: String, approved: Bool) {
        updateApprovalResponseState(requestID: requestID) { _ in .confirming(approved) }
        approvalConfirmationTasks[requestID]?.cancel()
        approvalConfirmationTasks[requestID] = Task { [weak self] in
            try? await Task.sleep(for: .seconds(10))
            guard !Task.isCancelled, let self else { return }
            approvalConfirmationTasks.removeValue(forKey: requestID)
            updateApprovalResponseState(requestID: requestID) { _ in .unconfirmed(approved) }
            if currentAppState != .foreground, notificationDecisionIDs.contains(requestID) {
                RemoteNotificationScheduler.scheduleApprovalFeedback(
                    requestID: requestID,
                    title: "Mac hasn’t confirmed your choice",
                    body: "Open Chau7 to check this decision."
                )
            }
        }
    }

    private func handleApprovalResult(_ data: Data) {
        guard let result = decodePayload(data, as: ApprovalResultPayload.self, context: "handleApprovalResult"),
              approvalCoordinator.queuedResponses[result.requestID] != nil else { return }
        completeApprovalResponse(requestID: result.requestID, result: result)
    }

    private func completeApprovalResponse(requestID: String, result: ApprovalResultPayload?) {
        guard let idx = pendingApprovals.firstIndex(where: { $0.requestID == requestID }) else { return }
        let intended = approvalCoordinator.queuedResponses[requestID]
        approvalCoordinator.forget(requestID: requestID)
        approvalConfirmationTasks.removeValue(forKey: requestID)?.cancel()
        if !approvalCoordinator.hasQueuedResponses, deferredDecisions.isEmpty {
            backgroundKeepalive.end()
        }
        let request = pendingApprovals.remove(at: idx)
        // Journal the resolution so a stale /pending snapshot can't resurrect it.
        _ = pendingReconciler.applyLocalApprovalResolution(requestID: requestID, now: Date())
        clearPushDeliveredID(requestID)
        RemoteNotificationScheduler.removeApprovalNotifications(requestIDs: [requestID])

        let notice = Self.approvalNotice(for: result, intended: intended)
        decisionNotice = notice
        if notificationDecisionIDs.remove(requestID) != nil, currentAppState != .foreground {
            RemoteNotificationScheduler.scheduleApprovalFeedback(
                requestID: requestID,
                title: notice.title,
                body: notice.kind == .confirmed ? "Your decision was confirmed." : "Open Chau7 for details."
            )
        }
        guard let result, result.accepted else { return }
        let approved = result.approved
        approvalHistory.append(ApprovalHistoryEntry(
            command: request.command,
            flaggedCommand: request.flaggedCommand,
            approved: approved,
            timestamp: Date()
        ))
        if approvalHistory.count > Self.maxHistory {
            approvalHistory.removeSubrange(0 ..< (approvalHistory.count - Self.maxHistory))
        }

        emitTelemetry(
            type: .approvalResponded,
            status: approved ? "approved" : "denied",
            message: request.flaggedCommand,
            metadata: ["request_id": requestID]
        )
    }

    private static func approvalNotice(for result: ApprovalResultPayload?, intended: Bool?) -> DecisionNotice {
        guard let result else {
            return DecisionNotice(
                "Choice sent",
                detail: "This version of Chau7 on the Mac can’t confirm the outcome.",
                kind: .information
            )
        }
        guard result.accepted else {
            return DecisionNotice("Choice not confirmed", detail: result.message, kind: .warning)
        }
        let label = result.approved ? "Allowed" : "Denied"
        if intended == result.approved {
            return DecisionNotice("\(label) on Mac", detail: result.message, kind: .confirmed)
        }
        return DecisionNotice("Already \(label.lowercased()) on Mac", detail: result.message, kind: .information)
    }

    // MARK: - Input gating

    private func sendScopedPromptAction(
        _ prompt: RemoteInteractivePrompt, action: RemotePromptResponse.Action,
        optionID: String? = nil, customText: String? = nil
    ) -> Bool {
        guard pendingPromptReplyID == nil else { return false }
        let promptID = prompt.id
        guard canSendInput(to: prompt.tabID, allowUnlistedTab: true) else {
            promptResponseStates[promptID] = .failed("Connect to your Mac to send this reply.")
            connectIfNeeded(trigger: .approvalDelivery)
            return false
        }
        guard macCapabilities.contains(RemoteTabListPayload.scopedPromptResponseCapability),
              let paneID = prompt.paneID
        else {
            promptResponseStates[promptID] = .failed("Open the terminal to answer this prompt.")
            return false
        }
        guard let wireAction = prompt.replyAction(action, capabilities: macCapabilities) else {
            promptResponseStates[promptID] = .failed("Open Codex in the terminal to answer this prompt.")
            return false
        }

        let validation = RemotePromptResponse(
            promptID: promptID, paneID: paneID, action: action, optionID: optionID, customText: customText
        )
        let request = RemotePromptResponse(
            promptID: promptID, paneID: paneID, action: wireAction, optionID: optionID, customText: customText
        )
        guard validation.responseText(for: prompt, tabID: prompt.tabID, availablePaneIDs: [paneID]) != nil,
              let data = try? RemoteJSON.encoder.encode(request)
        else {
            promptResponseStates[promptID] = .failed("This reply is unavailable. Open the terminal to answer.")
            return false
        }
        let completesPrompt = action != .toggle
        let attempt = completesPrompt ? startPromptReply(id: promptID) : nil
        let sent = sendEncrypted(
            type: .interactivePromptResponse, tabID: prompt.tabID, payload: data,
            sendOutcomeCompletion: { [weak self] outcome in
                guard let self else { return }
                if let attempt, promptReplyAttempt != attempt {
                    return
                }
                guard pendingInteractivePrompts.contains(where: { $0.id == promptID }) else { return }
                switch outcome {
                case .transportCompleted:
                    promptResponseStates[promptID] = completesPrompt ? .confirming : nil
                case .failed, .indeterminate:
                    finishPromptReply(id: promptID, state: .unconfirmed("Connection lost. Check the terminal before sending again."))
                }
            }
        )
        if !sent {
            finishPromptReply(id: promptID, state: .failed("Reply couldn’t be sent. Check the connection and try again."))
        }
        return sent
    }

    private func startPromptReply(id: String) -> UUID {
        let attempt = UUID()
        promptReplyAttempt = attempt
        pendingPromptReplyID = id
        promptResponseStates[id] = .sending
        promptReplyTimeout = Task { [weak self] in
            try? await Task.sleep(for: .seconds(10))
            guard !Task.isCancelled, let self, promptReplyAttempt == attempt else { return }
            finishPromptReply(id: id, state: .unconfirmed("The Mac hasn’t confirmed this reply. Check the terminal before trying again."))
        }
        return attempt
    }

    private func finishPromptReply(id: String, state: PromptResponseState? = nil) {
        if pendingPromptReplyID == id {
            promptReplyTimeout?.cancel()
            promptReplyTimeout = nil
            pendingPromptReplyID = nil
            promptReplyAttempt = nil
        }
        promptResponseStates[id] = state
    }

    private func interruptPromptReply() {
        guard let id = pendingPromptReplyID else { return }
        finishPromptReply(id: id, state: .unconfirmed("Connection lost. Check the terminal before sending again."))
    }

    private func inputPaneID(for tabID: UInt32) -> UUID? {
        guard macCapabilities.contains(RemoteTabListPayload.paneInputCapability) else { return nil }
        return tabs.first(where: { $0.tabID == tabID })?.inputPaneID
    }

    private func canSendInput(to tabID: UInt32) -> Bool {
        canSendInput(to: tabID, allowUnlistedTab: false)
    }

    private func canSendInput(to tabID: UInt32, allowUnlistedTab: Bool) -> Bool {
        guard crypto != nil, isConnected, transport.isOpen, tabID != 0 else { return false }
        return allowUnlistedTab || (hasLiveMacInventory && confirmedTerminalID == tabID
            && tabs.contains(where: { $0.tabID == tabID }))
    }

    @discardableResult
    private func sendInput(
        _ text: String,
        appendNewline: Bool,
        to tabID: UInt32,
        allowUnlistedTab: Bool = false,
        completion: (@MainActor (RemoteSendOutcome) -> Void)? = nil
    ) -> Bool {
        guard !text.isEmpty else { return false }
        guard crypto != nil, transport.isOpen else {
            reportBlockedInput(
                "Input not sent because the encrypted session is not ready yet.",
                reason: "session_not_ready",
                tabID: tabID
            )
            return false
        }
        guard canSendInput(to: tabID, allowUnlistedTab: allowUnlistedTab) else {
            reportBlockedInput(
                "Input not sent because the target remote tab is no longer available.",
                reason: "tab_unavailable",
                tabID: tabID
            )
            return false
        }
        var data = Data(text.utf8)
        // Submit with CR (0x0D): that's what the Return key sends on a real
        // terminal. LF (0x0A) makes TUI composers (Claude Code, Codex) insert
        // a line break inside the input field instead of submitting, so the
        // text visibly arrived but never left the field.
        if appendNewline {
            data.append(0x0D)
        }
        var frameType = RemoteFrameType.input
        if let paneID = inputPaneID(for: tabID) {
            guard let scoped = try? RemoteJSON.encoder.encode(RemotePaneInput(paneID: paneID, text: String(decoding: data, as: UTF8.self))) else { return false }
            data = scoped
            frameType = .paneInput
        }
        guard sendEncrypted(
            type: frameType,
            tabID: tabID,
            payload: data,
            sendOutcomeCompletion: completion
        ) else {
            reportBlockedInput(
                "Input could not be encrypted for the current remote session.",
                reason: "encrypt_failed",
                tabID: tabID
            )
            return false
        }
        // A successful send clears any stale block message so the UI banner
        // does not linger after recovery.
        if lastError != nil {
            lastError = nil
        }
        DiagnosticsLog.shared.debug(.input, "Input forwarded to relay", [
            "tab_id": String(tabID),
            "bytes": String(data.count),
            "newline": appendNewline ? "true" : "false"
        ])
        return true
    }

    private func shouldSendPairRequest(for pairing: PairingInfo, attempt: Int) -> Bool {
        guard !session.hasReceivedPairAccept else { return false }
        return RemoteConnectionStartPolicy.shouldSendPairRequest(
            hasStoredTrust: hasStoredTrust(for: pairing),
            isFreshScan: isPairingUnconfirmed,
            attempt: attempt,
            fallbackAttempt: Self.repairFallbackAttempt
        )
    }

    private func hasStoredTrust(for pairing: PairingInfo) -> Bool {
        guard let storedKey = RemotePairingStore.loadMacPublicKey(),
              let trustedIdentity = RemotePairingStore.loadTrustedIdentity()
        else {
            return false
        }
        let currentIOSPub = session.iosKey.publicKey.rawRepresentation.base64EncodedString()
        return storedKey.rawRepresentation.base64EncodedString() == pairing.macPub &&
            trustedIdentity.deviceID == pairing.deviceID &&
            trustedIdentity.macPub == pairing.macPub &&
            trustedIdentity.iosPub == currentIOSPub
    }

    // MARK: - Pairing Persistence

    private func persistTrustedIdentity(for accept: PairAcceptPayload) {
        guard let pairing = pairingInfo else { return }
        RemotePairingStore.saveTrustedIdentity(
            TrustedPairingIdentity(
                deviceID: pairing.deviceID,
                macPub: accept.macPub,
                iosPub: session.iosKey.publicKey.rawRepresentation.base64EncodedString()
            )
        )
    }

    func flaggedProtectedAction(for input: String) -> String? {
        RemoteProtection.flaggedTerminationAction(for: input)
    }

    func recordProtectedActionPrompt(text: String, flaggedAction: String) {
        emitTelemetry(
            type: .protectedActionPrompted,
            status: "prompted",
            message: flaggedAction,
            tabID: activeTabID,
            tabTitle: tabTitle(for: activeTabID),
            metadata: ["input_bytes": String(text.utf8.count)]
        )
    }

    func recordProtectedActionSubmission(text: String, flaggedAction: String) {
        emitTelemetry(
            type: .protectedActionSubmitted,
            status: "submitted",
            message: flaggedAction,
            tabID: activeTabID,
            tabTitle: tabTitle(for: activeTabID),
            metadata: ["input_bytes": String(text.utf8.count)]
        )
    }

    private func resolvedTabID(for tabID: UInt32) -> UInt32 {
        tabID == 0 ? activeTabID : tabID
    }

    private func refreshVisibleOutput(prioritizeStrippedOutput: Bool = false) {
        let plainTextIsVisible = desiredTerminalPresentation == .text
            || !terminalRenderer.isAvailable
            || terminalRenderer.renderState == nil
        guard plainTextIsVisible else { return }
        let visibleOutput = outputStore.visibleOutput(for: activeTabID)
        let outputChanged = visibleOutput != outputText
        if outputChanged { outputText = visibleOutput }
        if prioritizeStrippedOutput || outputChanged {
            scheduleStrippedOutputRefresh(immediate: prioritizeStrippedOutput)
        }
    }

    private func reportBlockedInput(_ message: String, reason: String = "blocked", tabID: UInt32? = nil) {
        lastError = message
        DiagnosticsLog.shared.error(.input, "Input blocked", [
            "reason": reason,
            "tab_id": String(tabID ?? activeTabID),
            "is_connected": isConnected ? "true" : "false",
            "status": status.displayText
        ])
        emitTelemetry(
            type: .sendFailed,
            status: "send_blocked",
            message: message,
            tabID: activeTabID,
            tabTitle: tabTitle(for: activeTabID)
        )
    }

    private var canReceiveRemotePushNotifications: Bool {
        notificationsAuthorized && pushToken != nil && currentPushEnvironment() != nil
    }

    private func schedulePendingStateFetch(reason: String, force: Bool = false) {
        guard let pairing = pairingInfo else { return }
        if !force {
            if pendingStateFetchTask != nil {
                return
            }
            if let lastPendingStateFetchAt,
               Date().timeIntervalSince(lastPendingStateFetchAt) < Self.pendingStateFetchMinimumInterval {
                return
            }
        }

        // Cancel any in-flight fetch before starting a new one so forced
        // refreshes (push wake, scene-active, pair-accept) don't stack
        // concurrent network requests.
        pendingStateFetchTask?.cancel()
        let fence = PendingStateFetchFence(
            id: UUID(),
            pairing: pairing,
            transportGeneration: transport.generation
        )
        pendingStateFetchFence = fence
        pendingStateFetchTask = Task { @MainActor [weak self] in
            defer {
                if let self, self.pendingStateFetchFence == fence {
                    self.pendingStateFetchTask = nil
                    self.pendingStateFetchFence = nil
                    self.lastPendingStateFetchAt = Date()
                }
            }
            await self?.fetchPendingState(reason: reason, fence: fence)
        }
    }

    private func cancelPendingStateFetch() {
        pendingStateFetchTask?.cancel()
        pendingStateFetchTask = nil
        pendingStateFetchFence = nil
    }

    private var shouldScheduleLocalApprovalNotification: Bool {
        guard currentAppState != .foreground else { return false }
        return !canReceiveRemotePushNotifications
    }

    private func recordPushDeliveredID(_ id: String) {
        guard !pushDeliveredIDs.contains(id) else { return }
        pushDeliveredIDs.append(id)
        if pushDeliveredIDs.count > Self.pushDeliveredIDCap {
            pushDeliveredIDs.removeFirst(pushDeliveredIDs.count - Self.pushDeliveredIDCap)
        }
    }

    private func clearPushDeliveredID(_ id: String) {
        pushDeliveredIDs.removeAll { $0 == id }
    }

    private func fetchPendingState(reason: String, fence: PendingStateFetchFence) async {
        guard isCurrentPendingStateFetch(fence),
              let request = pendingStateRequest(for: fence.pairing)
        else { return }
        // Mark the fetch instant: WS deltas arriving at/after this moment
        // outrank whatever the snapshot says (see PendingStateReconciler).
        pendingReconciler.beginSnapshotFetch(now: Date())
        do {
            let (data, response) = try await URLSession.shared.data(for: request)
            // URLSession cancellation is cooperative. Discard a response from
            // an older pairing or session before it reaches the reconciler.
            guard isCurrentPendingStateFetch(fence) else { return }
            guard let httpResponse = response as? HTTPURLResponse else { return }
            guard httpResponse.statusCode == 200 else {
                log.warning("Pending state fetch failed: status \(httpResponse.statusCode)")
                return
            }
            let payload = try RemoteJSON.decoder.decode(RemotePendingStatePayload.self, from: data)
            // Phase-B arbitration: versioned snapshots (newer agents) are
            // ordered by (session_epoch, state_version); a stale one is
            // discarded outright. Unversioned snapshots rely on the
            // reconciler's delta-journal invariants as before.
            guard pendingReconciler.admitSnapshot(
                epoch: payload.sessionEpoch,
                version: payload.stateVersion
            ) else {
                log.info("Pending state snapshot discarded as stale (epoch/version arbitration)")
                return
            }
            let busyIDs = Set(pendingApprovals.filter(\.responseState.isBusy).map(\.requestID))
            syncApprovals(with: pendingReconciler.applySnapshotApprovals(
                payload.approvals,
                busyRequestIDs: busyIDs,
                now: Date()
            ))
            if let promptChanges = pendingReconciler.applySnapshotPrompts(payload.interactivePrompts, now: Date()) {
                syncPrompts(with: promptChanges)
            }
            pruneStaleDeliveredNotifications()
            emitTelemetry(type: .remoteStateFetched, status: reason)
        } catch {
            guard isCurrentPendingStateFetch(fence) else { return }
            log.error("Pending state fetch failed (\(reason)): \(error.localizedDescription)")
        }
    }

    private func isCurrentPendingStateFetch(_ fence: PendingStateFetchFence) -> Bool {
        fence.admits(
            currentFence: pendingStateFetchFence,
            currentPairing: pairingInfo,
            currentTransportGeneration: transport.generation,
            isCancelled: Task.isCancelled
        )
    }

    private func pendingStateRequest(for pairing: PairingInfo) -> URLRequest? {
        guard var components = Self.relayAPIURLComponents(from: pairing.relayURL) else {
            return nil
        }
        components.path += "/pending/\(pairing.deviceID)"
        guard let url = components.url else { return nil }
        var request = URLRequest(url: url)
        request.httpMethod = "GET"
        request.timeoutInterval = 10
        request.cachePolicy = .reloadIgnoringLocalCacheData
        guard let token = RelayToken.make(
            pairing: pairing,
            phoneCredential: relayCredentialForTokens,
            role: "ios",
            scope: "pending"
        ) else { return nil }
        request.setValue("Bearer \(token)", forHTTPHeaderField: "Authorization")
        return request
    }

    private static func relayAPIURLComponents(from relayURL: String) -> URLComponents? {
        var trimmed = relayURL.strippingTrailingSlash
        if trimmed.hasSuffix("/connect") {
            trimmed.removeLast("/connect".count)
        }
        guard var components = URLComponents(string: trimmed) else {
            return nil
        }
        // Only wss is permitted (mirrors the connect-time guard); map it to https
        // for the REST API. Reject ws/http/anything else so a legacy plaintext
        // pairing can't fetch pending approvals (commands + directories) over
        // cleartext http — the REST path was the one place wss wasn't enforced.
        guard components.scheme?.lowercased() == "wss" else {
            return nil
        }
        components.scheme = "https"
        return components
    }

    /// Project the reconciler's authoritative approval list into the UI
    /// models (preserving in-flight response states) and apply the delta's
    /// notification side effects.
    private func syncApprovals(with changes: PendingStateReconciler.ApprovalChanges) {
        let existing = Dictionary(uniqueKeysWithValues: pendingApprovals.map { ($0.requestID, $0) })
        pendingApprovals = changes.approvals.map { payload in
            var request = approvalRequest(from: payload, responseState: existing[payload.requestID]?.responseState ?? .idle)
            // An older relay can omit the receipt capability from its snapshot.
            request.expectsResult = request.expectsResult || existing[payload.requestID]?.expectsResult == true
            return request
        }
        if !changes.removedIDs.isEmpty {
            RemoteNotificationScheduler.removeApprovalNotifications(requestIDs: changes.removedIDs)
        }
        for payload in changes.added {
            scheduleApprovalNotificationIfAllowed(for: payload)
        }
        // Decisions taken from a lock-screen action before we knew the request
        // are applied as soon as it appears in the authoritative list.
        drainPendingUserDecisions()
    }

    /// Drops actionable notifications whose request is no longer pending, so a
    /// resolved approval cannot leave a dead Allow/Deny card on the lock screen.
    private func pruneStaleDeliveredNotifications() {
        RemoteNotificationScheduler.pruneStaleActionableNotifications(
            liveRequestIDs: Set(pendingApprovals.map(\.requestID)),
            livePromptIDs: Set(pendingInteractivePrompts.map(\.id))
        )
    }

    private func scheduleApprovalNotificationIfAllowed(for payload: ApprovalRequestPayload) {
        guard shouldScheduleLocalApprovalNotification else { return }
        // Already on the lock screen via push — don't double-notify.
        guard !pushDeliveredIDs.contains(payload.requestID) else { return }
        RemoteNotificationScheduler.scheduleApproval(
            for: payload,
            redactDetails: AppSettings.hideSensitiveNotifications
        )
    }

    private func approvalRequest(from payload: ApprovalRequestPayload, responseState: ApprovalResponseState) -> ApprovalRequest {
        ApprovalRequest(
            requestID: payload.requestID,
            command: payload.command,
            flaggedCommand: payload.flaggedCommand,
            tabTitle: payload.tabTitle,
            toolName: payload.toolName,
            projectName: payload.projectName,
            branchName: payload.branchName,
            currentDirectory: payload.currentDirectory,
            recentCommand: payload.recentCommand,
            contextNote: payload.contextNote,
            sessionID: payload.sessionID,
            timestamp: Self.parseRemoteTimestamp(payload.timestamp),
            severity: payload.severity.flatMap(ApprovalSeverity.init(rawValue:))
                ?? ApprovalSeverity.classify(
                    command: payload.command,
                    flaggedCommand: payload.flaggedCommand,
                    reason: payload.contextNote
                ),
            responseState: responseState,
            expectsResult: payload.responseConfirmation == true
        )
    }

    /// Project the reconciler's authoritative prompt list into the UI,
    /// applying the answered-prompt suppression overlay on top.
    private func syncPrompts(with changes: PendingStateReconciler.PromptChanges, fromMac: Bool = false) {
        let nextPromptIDs = Set(changes.prompts.map(\.id))

        // Drop suppression once the Mac stops listing the prompt: the terminal
        // advanced, so a later prompt with the same id is a new occurrence and
        // must surface. Deliberately no time-based expiry — the Mac re-pushes an
        // unchanged prompt indefinitely, and some cards are backed by state that
        // never self-clears (a restored tab's unrun resume prefill persists until
        // the line is actually run). Expiring on a timer turned "dismiss" into a
        // recurring nag for exactly those, with nothing new to tell the user.
        suppressedPromptIDs.formIntersection(nextPromptIDs)

        // Hide prompts the user just answered/dismissed; the Mac re-pushes them
        // until its terminal catches up, which is what made them "come back".
        var visiblePrompts = changes.prompts.filter { !suppressedPromptIDs.contains($0.id) }
        if !fromMac {
            let ids = Set(visiblePrompts.map(\.id))
            visiblePrompts += pendingInteractivePrompts.filter {
                !ids.contains($0.id) && promptResponseStates[$0.id]?.awaitsMacUpdate == true
            }
        }

        let previousPromptIDs = Set(pendingInteractivePrompts.map(\.id))
        let visiblePromptIDs = Set(visiblePrompts.map(\.id))

        pendingInteractivePrompts = visiblePrompts

        let removedPromptIDs = previousPromptIDs.subtracting(visiblePromptIDs)
        for id in removedPromptIDs {
            if fromMac, promptResponseStates[id]?.awaitsMacUpdate == true {
                decisionNotice = DecisionNotice("Prompt cleared on Mac", kind: .information)
            }
            finishPromptReply(id: id)
            clearPushDeliveredID(id)
        }
        RemoteNotificationScheduler.removeInteractivePromptNotifications(promptIDs: Array(removedPromptIDs))

        for prompt in visiblePrompts where !previousPromptIDs.contains(prompt.id) {
            if shouldScheduleLocalApprovalNotification, !pushDeliveredIDs.contains(prompt.id) {
                RemoteNotificationScheduler.scheduleInteractivePrompt(
                    for: prompt,
                    redactDetails: AppSettings.hideSensitiveNotifications
                )
            }
        }
    }

    /// Finish a prompt locally: remove it from the pending list, suppress its
    /// re-add until the Mac's list catches up, and tear down any scheduled
    /// notification. The single place that defines what "done with a prompt"
    /// means on the client, shared by the answer and dismiss paths.
    private func completeInteractivePrompt(at index: Int, id: String) {
        pendingInteractivePrompts.remove(at: index)
        finishPromptReply(id: id)
        _ = pendingReconciler.applyLocalPromptCompletion(promptID: id)
        clearPushDeliveredID(id)
        suppressedPromptIDs.insert(id)
        RemoteNotificationScheduler.removeInteractivePromptNotifications(promptIDs: [id])
    }

    /// Dismiss a detected prompt from the phone without sending anything to the
    /// terminal. It stays dismissed for as long as the Mac keeps listing that
    /// same prompt, and resurfaces only if the tab clears and the prompt recurs
    /// — a new occurrence, not the one that was waved off. The tab's own
    /// waiting/approval status still shows the session is blocked.
    func dismissInteractivePrompt(promptID: String) {
        guard let index = pendingInteractivePrompts.firstIndex(where: { $0.id == promptID }) else { return }
        completeInteractivePrompt(at: index, id: promptID)
    }

    private func currentPushEnvironment() -> RemotePushEnvironment? {
        #if DEBUG
        .development
        #else
        .production
        #endif
    }

    private static let iso8601Formatter = ISO8601DateFormatter()

    private static func parseRemoteTimestamp(_ value: String) -> Date {
        iso8601Formatter.date(from: value) ?? Date()
    }

    private func handleBackgroundTaskExpiration() {
        // The background task is gone, so the keepalive must be released here.
        backgroundKeepalive.end()
        // No blanket notification suppression here: the pending-state
        // reconciler already dedupes re-delivered approvals/prompts on
        // reconnect (only genuinely new entries notify), and the old
        // wall-clock window could mute a legitimately new approval that
        // arrived while suspended.
        //
        // Queued decisions are deliberately preserved: the user already
        // answered, and the next foreground session is responsible for
        // delivering them.
        disconnect(
            autoReconnect: false,
            preserveApprovalsAndPrompts: true,
            trigger: .backgroundExpiration
        )
        // Only label the session suspended when we are actually backgrounded.
        // `beginBackgroundTask` can also be reached from the foreground
        // approval path, and claiming "Background suspended" while the user is
        // looking at the app was misleading.
        if currentAppState != .foreground {
            status = .backgroundSuspended
        }
    }

    private func sendClientStateIfPossible() {
        guard crypto != nil, isConnected else { return }
        let payload = RemoteClientStatePayload(
            appState: currentAppState,
            streamMode: desiredStreamMode,
            terminalPresentation: desiredTerminalPresentation,
            supportsOutputTiming: true,
            pushToken: pushToken,
            pushTopic: Bundle.main.bundleIdentifier,
            pushEnvironment: currentPushEnvironment(),
            notificationsAuthorized: notificationsAuthorized
        )
        sendJSON(payload, type: .clientState, encrypt: true)
    }

    private func emitStreamingPerformanceIfDue(now: Date) {
        guard let sample = streamingPerformance.takeSnapshotIfDue(now: now) else { return }
        DiagnosticsLog.shared.info(.performance, "Remote streaming window", [
            "frames": String(sample.frameCount),
            "admitted_frames": String(sample.admittedFrameCount),
            "decode_failures": String(sample.decodeFailureCount),
            "decrypt_failures": String(sample.decryptFailureCount),
            "output_frames": String(sample.outputFrameCount),
            "grid_frames": String(sample.gridFrameCount),
            "hello_frames": String(sample.helloFrameCount),
            "session_ready_frames": String(sample.sessionReadyFrameCount),
            "tab_inventory_frames": String(sample.tabInventoryFrameCount),
            "snapshot_frames": String(sample.snapshotFrameCount),
            "bytes": String(sample.bytes),
            "max_queue_age_ms": String(format: "%.2f", sample.maxQueueAgeMs),
            "max_receive_to_apply_ms": String(format: "%.2f", sample.maxReceiveToApplyMs),
            "avg_grid_decode_ms": String(format: "%.2f", sample.averageGridDecodeMs),
            "avg_publish_ms": String(format: "%.2f", sample.averagePublishMs),
            "superseded_grid_frames": String(sample.supersededGridFrames),
            "evicted_output_frames": String(sample.evictedOutputFrames),
            "output_recoveries": String(sample.outputRecoveryCount),
            "max_sender_batch_ms": String(format: "%.2f", sample.maxSenderBatchMs),
            "max_mac_capture_to_send_ms": String(format: "%.2f", sample.maxSenderBatchMs),
            "max_capture_to_receive_ms": String(format: "%.2f", sample.maxEstimatedCaptureToReceiveMs),
            "presented_frames": String(sample.presentedFrameCount),
            "max_estimated_mac_send_to_ios_receive_ms": String(
                format: "%.2f",
                sample.maxEstimatedMacSendToIOSReceiveMs
            ),
            "max_ios_receive_to_apply_ms": String(format: "%.2f", sample.maxIOSReceiveToApplyMs),
            "max_ios_apply_to_engine_ms": String(format: "%.2f", sample.maxIOSApplyToEngineMs),
            "max_engine_to_publish_ms": String(format: "%.2f", sample.maxEngineToPublishMs),
            "max_publish_to_view_ms": String(format: "%.2f", sample.maxPublishToViewMs),
            "max_view_to_draw_ms": String(format: "%.2f", sample.maxViewToDrawMs),
            "max_draw_to_next_vsync_ms": String(format: "%.2f", sample.maxDrawToNextVSyncMs),
            "max_estimated_mac_capture_to_draw_ms": String(
                format: "%.2f",
                sample.maxEstimatedMacCaptureToDrawMs
            ),
            "max_estimated_mac_capture_to_next_vsync_ms": String(
                format: "%.2f",
                sample.maxEstimatedMacCaptureToNextVSyncMs
            ),
            "last_presented_frame": sample.lastPresentedTraceIdentity?.description ?? "none",
            "last_presented_bytes": String(sample.lastPresentedBytes),
            "active_tab_id": String(activeTabID),
            "subscribed_tab_id": remoteSubscribedTabID.map(String.init) ?? "none",
            "last_output_tab_id": lastReceivedOutputTabID.map(String.init) ?? "none",
            "last_output_matches_active": lastReceivedOutputTabID == activeTabID ? "true" : "false",
            "presentation": desiredTerminalPresentation.rawValue
        ])
    }

    private func scheduleOutputFlush() {
        guard outputFlushTask == nil, outputStore.hasPendingOutput else { return }
        outputFlushTask = Task { @MainActor [weak self] in
            try? await Task.sleep(for: RemoteOutputTuning.plainTextPublishInterval)
            guard let self, !Task.isCancelled else { return }
            flushPendingOutput()
        }
    }

    private func flushPendingOutput(for tabID: UInt32? = nil) {
        guard isStreamingTerminalOutput else {
            if tabID == nil {
                outputFlushTask?.cancel()
                outputFlushTask = nil
            }
            return
        }
        if tabID == nil {
            outputFlushTask?.cancel()
            outputFlushTask = nil
        }

        if let tabID {
            guard outputStore.hasPendingOutput(for: tabID) else { return }
        } else {
            guard outputStore.hasPendingOutput else { return }
        }

        let publishStartedAt = Date()
        let updatedTabIDs = outputStore.flushPendingOutput(for: tabID)

        if tabID == nil, outputStore.hasPendingOutput {
            scheduleOutputFlush()
        }

        if tabID == activeTabID || (tabID == nil && activeTabID == 0) || updatedTabIDs.contains(activeTabID) {
            refreshVisibleOutput()
        }
        streamingPerformance.recordPublish(
            durationMs: Date().timeIntervalSince(publishStartedAt) * 1000
        )
    }

    private func scheduleStrippedOutputRefresh(immediate: Bool) {
        if immediate || outputText.utf8.count <= 4096 {
            strippedOutputRefreshTask?.cancel()
            strippedOutputRefreshTask = nil
        }
        let sourceText = outputText
        guard !sourceText.isEmpty else {
            strippedOutputRefreshTask?.cancel()
            strippedOutputText = ""
            strippedOutputRefreshTask = nil
            return
        }

        if immediate || sourceText.utf8.count <= 4096 {
            let signpostID = OSSignpostID(log: perfLog)
            os_signpost(.begin, log: perfLog, name: "ANSIStrip", signpostID: signpostID)
            strippedOutputText = ANSIStripper.strip(sourceText)
            os_signpost(
                .end,
                log: perfLog,
                name: "ANSIStrip",
                signpostID: signpostID,
                "bytes=%{public}d",
                sourceText.utf8.count
            )
            strippedOutputRefreshTask = nil
            return
        }

        // Coalesce to a bounded cadence without restarting the delay for every
        // chunk. Continuous streams therefore keep publishing instead of
        // waiting forever for a quiet 120 ms tail.
        guard strippedOutputRefreshTask == nil else { return }
        strippedOutputRefreshTask = Task { @MainActor [weak self] in
            try? await Task.sleep(for: RemoteOutputTuning.plainTextPublishInterval)
            guard let self, !Task.isCancelled else { return }
            let latestSourceText = outputText
            let signpostID = OSSignpostID(log: perfLog)
            os_signpost(.begin, log: perfLog, name: "ANSIStrip", signpostID: signpostID)
            let stripped = await Task.detached(priority: .utility) {
                ANSIStripper.strip(latestSourceText)
            }.value
            guard !Task.isCancelled else { return }
            os_signpost(
                .end,
                log: perfLog,
                name: "ANSIStrip",
                signpostID: signpostID,
                "bytes=%{public}d",
                latestSourceText.utf8.count
            )
            strippedOutputRefreshTask = nil
            if outputText == latestSourceText {
                strippedOutputText = stripped
            } else {
                scheduleStrippedOutputRefresh(immediate: false)
            }
        }
    }

    @discardableResult
    private func requestActiveTabRefreshIfPossible() -> Bool {
        // Cached capabilities may predate a Mac upgrade. Wait for live
        // inventory before falling back to the legacy focus-changing request.
        guard hasLiveMacInventory, isStreamingTerminalOutput, crypto != nil, isConnected, activeTabID != 0 else { return false }
        if usesTerminalViewport {
            return sendTerminalViewportIfPossible(subscribe: true)
        }
        guard let payload = try? RemoteJSON.encoder.encode(subscription(viewport: nil, subscribe: true)) else {
            return false
        }
        guard sendEncrypted(type: .tabSwitch, tabID: 0, payload: payload) else {
            return false
        }
        remoteSubscribedTabID = activeTabID
        DiagnosticsLog.shared.debug(.tab, "Remote tab stream requested", [
            "tab_id": String(activeTabID),
            "transport_generation": String(transport.generation)
        ])
        return true
    }

    private func requestOutputCheckpointIfPossible() {
        guard crypto != nil, isConnected, activeTabID != 0 else { return }
        if macCapabilities.contains(RemoteTabListPayload.checkpointRequestCapability) {
            sendEncrypted(type: .checkpointRequest, tabID: activeTabID, payload: Data())
        } else {
            // Older Macs have no side-effect-free checkpoint frame. Their
            // idempotent tab-switch path still returns an authoritative
            // snapshot and keeps recovery compatible across versions.
            requestActiveTabRefreshIfPossible()
        }
    }

    private func decodePayload<T: Decodable>(_ data: Data, as type: T.Type, context: String) -> T? {
        do {
            return try RemoteJSON.decoder.decode(type, from: data)
        } catch {
            log.error("\(context): decode failed: \(error.localizedDescription)")
            return nil
        }
    }

    private func emitTelemetry(
        type: RemoteClientTelemetryEventType,
        status: String? = nil,
        message: String? = nil,
        tabID: UInt32? = nil,
        tabTitle: String? = nil,
        metadata: [String: String] = [:]
    ) {
        var event = RemoteClientTelemetryEvent(
            deviceID: pairingInfo?.deviceID,
            deviceName: deviceName,
            appVersion: Self.appVersion,
            sessionID: remoteSessionID,
            eventType: type,
            status: status,
            tabID: tabID,
            tabTitle: tabTitle,
            message: message,
            metadata: metadata
        )
        enqueueOrSendTelemetryEvent(&event)
    }

    private static let maxTelemetrySendAttempts = 3

    private func enqueueOrSendTelemetryEvent(_ event: inout RemoteClientTelemetryEvent) {
        guard crypto != nil, isConnected else {
            telemetryBuffer.append(event)
            return
        }

        if event.sessionID == nil {
            event.sessionID = remoteSessionID
        }

        guard let data = try? RemoteJSON.encoder.encode(event) else { return }
        // Drain-on-send-success: a failed WS send re-buffers the event for
        // the next flush (bounded per-event attempts), instead of the old
        // fire-and-forget that silently dropped it.
        let rebufferCandidate = event
        let sent = sendEncrypted(
            type: .remoteTelemetry,
            tabID: event.tabID ?? 0,
            payload: data,
            sendOutcomeCompletion: { [weak self] outcome in
                guard let self else { return }
                switch outcome {
                case .transportCompleted:
                    telemetrySendAttempts.removeValue(forKey: rebufferCandidate.id)
                case .failed, .indeterminate:
                    rebufferTelemetryEvent(rebufferCandidate)
                }
            }
        )
        if !sent {
            rebufferTelemetryEvent(rebufferCandidate)
        }
    }

    private func rebufferTelemetryEvent(_ event: RemoteClientTelemetryEvent) {
        let attempts = (telemetrySendAttempts[event.id] ?? 0) + 1
        guard attempts < Self.maxTelemetrySendAttempts else {
            telemetrySendAttempts.removeValue(forKey: event.id)
            log.warning("Dropping telemetry event after \(attempts) failed sends: \(event.eventType.rawValue)")
            return
        }
        telemetrySendAttempts[event.id] = attempts
        telemetryBuffer.append(event)
    }

    private func flushBufferedTelemetryEvents() {
        guard crypto != nil, isConnected, !telemetryBuffer.isEmpty else { return }
        var pendingEvents = telemetryBuffer.drain()
        for index in pendingEvents.indices {
            enqueueOrSendTelemetryEvent(&pendingEvents[index])
        }
    }

    private func tabTitle(for tabID: UInt32) -> String? {
        tabs.first(where: { $0.tabID == tabID })?.title
    }
}

// RelayToken now lives in Chau7Core/Remote/RelayToken.swift, shared and
// vector-tested against the Go agent and relay verifier.
