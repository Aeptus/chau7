import CryptoKit
import Foundation

// Shared wire payloads for the remote-control protocol.
//
// These types are the single Swift source of truth for the JSON payloads
// exchanged between the macOS app, the Go agent (`services/chau7-remote`),
// and the iOS companion app. The Go side keeps mirrored structs (different
// language); `services/chau7-remote/docs/PROTOCOL.md` is the normative spec
// and golden fixtures under `services/chau7-remote/docs/fixtures/` are
// round-trip-tested from both Swift and Go to prevent drift.
//
// Everything here is pure `Codable` data — no transport, crypto, or UI
// concerns.

// MARK: - Pairing

/// The pairing payload delivered via QR code or paste string.
public struct RemotePairingPayload: Codable, Equatable, Sendable {
    public let relayURL: String
    public let deviceID: String
    public let macPub: String
    public let pairingCode: String
    public let expiresAt: String
    /// Derived iOS role credential. Legacy payloads decode for migration,
    /// but cannot connect until replaced by a provisioned v3 pairing.
    public var relaySecret: String?
    public var relayKeyID: String?
    /// Base64 secret from the QR that a pair request proves without sending.
    /// Absent in a QR from a Mac older than the pairing proof.
    public var pairingKey: String?
    /// A relay credential that works only until `expiresAt`, used to reach the
    /// Mac for pairing. The Mac then sends this phone a credential of its own.
    /// Absent when the relay has no per-phone credentials.
    public var relayPairID: String?
    public var relayPairSecret: String?

    public init(
        relayURL: String,
        deviceID: String,
        macPub: String,
        pairingCode: String,
        expiresAt: String,
        relaySecret: String? = nil,
        relayKeyID: String? = nil,
        pairingKey: String? = nil,
        relayPairID: String? = nil,
        relayPairSecret: String? = nil
    ) {
        self.relayURL = relayURL
        self.deviceID = deviceID
        self.macPub = macPub
        self.pairingCode = pairingCode
        self.expiresAt = expiresAt
        self.relaySecret = relaySecret
        self.relayKeyID = relayKeyID
        self.pairingKey = pairingKey
        self.relayPairID = relayPairID
        self.relayPairSecret = relayPairSecret
    }

    enum CodingKeys: String, CodingKey {
        case relayURL = "relay_url"
        case deviceID = "device_id"
        case macPub = "mac_pub"
        case pairingCode = "pairing_code"
        case expiresAt = "expires_at"
        case relaySecret = "relay_secret"
        case relayKeyID = "relay_key_id"
        case pairingKey = "pairing_key"
        case relayPairID = "relay_pair_id"
        case relayPairSecret = "relay_pair_secret"
    }
}

/// `RELAY_CREDENTIAL` (0x45): the relay credential the Mac made for this phone
/// alone. Removing the phone on the Mac makes the relay refuse it.
public struct RemoteRelayCredentialPayload: Codable, Equatable, Sendable {
    public let phoneID: String
    public let relaySecret: String
    public let relayKeyID: String

    public init(phoneID: String, relaySecret: String, relayKeyID: String) {
        self.phoneID = phoneID
        self.relaySecret = relaySecret
        self.relayKeyID = relayKeyID
    }

    enum CodingKeys: String, CodingKey {
        case phoneID = "phone_id"
        case relaySecret = "relay_secret"
        case relayKeyID = "relay_key_id"
    }

    public var isWellFormed: Bool {
        RelayToken.isValidIdentifier(phoneID, maximum: 32)
            && RelayToken.isValidIdentifier(relayKeyID, maximum: 32)
            && RelayToken.isStrongCredential(relaySecret)
    }
}

/// A phone's own relay credential as kept in the Keychain, tied to the Mac
/// that issued it.
public struct RemotePhoneRelayCredential: Codable, Equatable, Sendable {
    public let deviceID: String
    public let credential: RemoteRelayCredentialPayload

    public init(deviceID: String, credential: RemoteRelayCredentialPayload) {
        self.deviceID = deviceID
        self.credential = credential
    }
}

// MARK: - Handshake

public struct RemoteHelloPayload: Codable, Equatable, Sendable {
    public let deviceID: String
    public let role: String
    public let nonce: String
    public let pubKeyFP: String
    public let appVersion: String

    public init(deviceID: String, role: String, nonce: String, pubKeyFP: String, appVersion: String) {
        self.deviceID = deviceID
        self.role = role
        self.nonce = nonce
        self.pubKeyFP = pubKeyFP
        self.appVersion = appVersion
    }

    enum CodingKeys: String, CodingKey {
        case deviceID = "device_id"
        case role, nonce
        case pubKeyFP = "pub_key_fp"
        case appVersion = "app_version"
    }
}

public struct RemotePairRequestPayload: Codable, Equatable, Sendable {
    public let deviceID: String
    /// Sent only to a Mac older than the pairing proof. This frame crosses
    /// the relay in cleartext, so a current Mac is never sent the code.
    public let pairingCode: String?
    /// Proof that this phone scanned the QR; see `proof(...)`.
    public let pairingProof: String?
    public let iosPub: String
    public let iosName: String

    public init(
        deviceID: String, pairingCode: String?, pairingProof: String? = nil, iosPub: String, iosName: String
    ) {
        self.deviceID = deviceID
        self.pairingCode = pairingCode
        self.pairingProof = pairingProof
        self.iosPub = iosPub
        self.iosName = iosName
    }

    /// The request for a scanned pairing: a proof when the QR carried a
    /// pairing key, otherwise the legacy code for an older Mac.
    public init(pairing: RemotePairingPayload, iosPub: String, iosName: String) {
        let proof = Self.proof(pairing: pairing, iosPub: iosPub)
        self.init(
            deviceID: pairing.deviceID,
            pairingCode: proof == nil ? pairing.pairingCode : nil,
            pairingProof: proof,
            iosPub: iosPub,
            iosName: iosName
        )
    }

    /// base64(HMAC-SHA256(pairing_key, "chau7-pair-v2" 0x00 device_id 0x00
    /// ios_pub 0x00 pairing_code)). It covers the iOS key, so whoever forwards
    /// the request cannot substitute its own. `nil` without a 32-byte key.
    public static func proof(pairing: RemotePairingPayload, iosPub: String) -> String? {
        guard let encoded = pairing.pairingKey, let key = Data(base64Encoded: encoded), key.count == 32 else {
            return nil
        }
        let message = ["chau7-pair-v2", pairing.deviceID, iosPub, pairing.pairingCode].joined(separator: "\u{0}")
        let code = HMAC<SHA256>.authenticationCode(for: Data(message.utf8), using: SymmetricKey(data: key))
        return Data(code).base64EncodedString()
    }

    enum CodingKeys: String, CodingKey {
        case deviceID = "device_id"
        case pairingCode = "pairing_code"
        case pairingProof = "pairing_proof"
        case iosPub = "ios_pub"
        case iosName = "ios_name"
    }
}

public struct RemotePairAcceptPayload: Codable, Equatable, Sendable {
    public let deviceID: String
    public let macPub: String
    public let macName: String

    public init(deviceID: String, macPub: String, macName: String) {
        self.deviceID = deviceID
        self.macPub = macPub
        self.macName = macName
    }

    enum CodingKeys: String, CodingKey {
        case deviceID = "device_id"
        case macPub = "mac_pub"
        case macName = "mac_name"
    }
}

public struct RemotePairRejectPayload: Codable, Equatable, Sendable {
    public let reason: String

    public init(reason: String) {
        self.reason = reason
    }
}

public struct RemoteSessionReadyPayload: Codable, Equatable, Sendable {
    public let sessionID: String

    public init(sessionID: String) {
        self.sessionID = sessionID
    }

    enum CodingKeys: String, CodingKey {
        case sessionID = "session_id"
    }
}

// MARK: - Client state

public enum RemoteClientAppState: String, Codable, Equatable, Sendable {
    case foreground
    case background
}

public enum RemoteClientStreamMode: String, Codable, Equatable, Sendable {
    case full
    case approvalsOnly = "approvals_only"
}

/// The terminal representation the remote client wants the Mac to stream.
///
/// Optional on the wire for rolling compatibility: a Mac receiving client
/// state from an older iOS build treats a missing value as the legacy behavior
/// (text output plus server-rendered grid snapshots).
public enum RemoteTerminalPresentation: String, Codable, Equatable, Sendable {
    /// Plain text/ANSI output consumed directly by the client.
    case text
    /// Plain text/ANSI output replayed through the client's terminal emulator.
    case replay
    /// Server-rendered terminal grids. Only the newest grid matters.
    case grid
}

public enum RemotePushEnvironment: String, Codable, Equatable, Sendable {
    case development
    case production
}

public struct RemoteTerminalViewport: Codable, Equatable, Sendable {
    public let cols: Int
    public let rows: Int

    public init(cols: Int, rows: Int) {
        self.cols = min(max(cols, 20), 240)
        self.rows = min(max(rows, 4), 160)
    }
}

public struct RemoteClientStatePayload: Codable, Equatable, Sendable {
    public let appState: RemoteClientAppState
    public let streamMode: RemoteClientStreamMode
    public let terminalPresentation: RemoteTerminalPresentation?
    public let supportsOutputTiming: Bool?
    public let pushToken: String?
    public let pushTopic: String?
    public let pushEnvironment: RemotePushEnvironment?
    public let notificationsAuthorized: Bool

    public init(
        appState: RemoteClientAppState,
        streamMode: RemoteClientStreamMode,
        terminalPresentation: RemoteTerminalPresentation? = nil,
        supportsOutputTiming: Bool? = nil,
        pushToken: String? = nil,
        pushTopic: String? = nil,
        pushEnvironment: RemotePushEnvironment? = nil,
        notificationsAuthorized: Bool
    ) {
        self.appState = appState
        self.streamMode = streamMode
        self.terminalPresentation = terminalPresentation
        self.supportsOutputTiming = supportsOutputTiming
        self.pushToken = pushToken
        self.pushTopic = pushTopic
        self.pushEnvironment = pushEnvironment
        self.notificationsAuthorized = notificationsAuthorized
    }

    enum CodingKeys: String, CodingKey {
        case appState = "app_state"
        case streamMode = "stream_mode"
        case terminalPresentation = "terminal_presentation"
        case supportsOutputTiming = "supports_output_timing"
        case pushToken = "push_token"
        case pushTopic = "push_topic"
        case pushEnvironment = "push_environment"
        case notificationsAuthorized = "notifications_authorized"
    }
}

// MARK: - Tabs

public struct RemoteTabDescriptor: Codable, Equatable, Identifiable, Sendable {
    public let tabID: UInt32
    public let title: String
    public let projectName: String?
    public let branchName: String?
    public let aiProvider: String?
    public let isActive: Bool
    public let isMCPControlled: Bool
    public let inputPaneID: UUID?

    public var id: UInt32 {
        tabID
    }

    public init(
        tabID: UInt32,
        title: String,
        projectName: String? = nil,
        branchName: String? = nil,
        aiProvider: String? = nil,
        isActive: Bool,
        isMCPControlled: Bool,
        inputPaneID: UUID? = nil
    ) {
        self.tabID = tabID
        self.title = title
        self.projectName = projectName
        self.branchName = branchName
        self.aiProvider = aiProvider
        self.isActive = isActive
        self.isMCPControlled = isMCPControlled
        self.inputPaneID = inputPaneID
    }

    enum CodingKeys: String, CodingKey {
        case tabID = "tab_id"
        case title
        case projectName = "project_name"
        case branchName = "branch_name"
        case aiProvider = "ai_provider"
        case isActive = "is_active"
        case isMCPControlled = "is_mcp_controlled"
        case inputPaneID = "input_pane_id"
    }

    public init(from decoder: Decoder) throws {
        let container = try decoder.container(keyedBy: CodingKeys.self)
        self.tabID = try container.decode(UInt32.self, forKey: .tabID)
        self.title = try container.decode(String.self, forKey: .title)
        self.projectName = try container.decodeIfPresent(String.self, forKey: .projectName)
        self.branchName = try container.decodeIfPresent(String.self, forKey: .branchName)
        self.aiProvider = try container.decodeIfPresent(String.self, forKey: .aiProvider)
        self.isActive = try container.decode(Bool.self, forKey: .isActive)
        // Lenient: older senders omit is_mcp_controlled.
        self.isMCPControlled = try container.decodeIfPresent(Bool.self, forKey: .isMCPControlled) ?? false
        self.inputPaneID = try container.decodeIfPresent(UUID.self, forKey: .inputPaneID)
        // `terminal_cols`/`terminal_rows` used to ride here and are deliberately
        // no longer decoded. They now arrive on the tab-scoped TERMINAL_SIZE
        // frame, which a window resize can push without a tab change. Keeping
        // the old keys here would invite reading a stale value.
    }
}

/// Live PTY dimensions of a tab's terminal.
/// A client sizes its own terminal emulator to the *source* width so full-screen
/// TUIs are ingested without being hard-wrapped at the client's narrower
/// viewport, which scrambles the layout. The Mac's view is unaffected: this is
/// a read-only announcement about a dimension it already has.
///
/// Sent as its own tab-scoped frame rather than on the tab inventory, because
/// it is a rendering concern and because it changes on window resize — an
/// event that otherwise produces no inventory update at all.
public struct RemoteTerminalSizePayload: Codable, Equatable, Sendable {
    /// Sentinel `tab_id` meaning "not scoped to a specific tab". A size frame
    /// carrying it is meaningless and must be ignored.
    public static let unscopedTabID: UInt32 = 0

    public let cols: Int
    public let rows: Int
    /// Whether the terminal is currently displaying a full-screen alternate
    /// screen (for example, an interactive TUI). Optional for older peers.
    public let alternateScreenActive: Bool?

    public init(cols: Int, rows: Int, alternateScreenActive: Bool? = nil) {
        self.cols = cols
        self.rows = rows
        self.alternateScreenActive = alternateScreenActive
    }

    enum CodingKeys: String, CodingKey {
        case cols, rows
        case alternateScreenActive = "alternate_screen_active"
    }
}

public struct RemoteTabListPayload: Codable, Equatable, Sendable {
    /// Advertised when the Mac can decode KEY_INPUT (0x24) frames. Clients
    /// without the capability keep sending escape text over INPUT.
    public static let keyInputCapability = "key_input"
    public static let checkpointRequestCapability = "checkpoint_request"
    public static let scopedPromptResponseCapability = "scoped_prompt_response"
    public static let approvalResultCapability = "approval_result"
    public static let codexQuestionReplyCapability = "codex_question_reply"
    public static let paneInputCapability = "pane_input"
    public static let terminalViewportCapability = "terminal_viewport"

    public let tabs: [RemoteTabDescriptor]
    /// Mac feature advertisement. Additive/optional: older Macs omit it and
    /// older clients ignore it. Normalized so an empty list is never encoded.
    public let capabilities: [String]?
    /// The Mac terminal palette used for the remote stream. Additive/optional
    /// so older peers continue to decode the inventory while newer iOS peers
    /// can render ANSI colors exactly like the source terminal.
    public let terminalColorScheme: TerminalColorScheme?

    public init(
        tabs: [RemoteTabDescriptor],
        capabilities: [String]? = nil,
        terminalColorScheme: TerminalColorScheme? = nil
    ) {
        self.tabs = tabs
        self.capabilities = capabilities?.isEmpty == true ? nil : capabilities
        self.terminalColorScheme = terminalColorScheme
    }

    enum CodingKeys: String, CodingKey {
        case tabs
        case capabilities
        case terminalColorScheme = "terminal_color_scheme"
    }
}

// MARK: - Key Input

/// Semantic key presses from the remote client (frame 0x24). Key names and
/// modifiers use the `TerminalKeyPress` vocabulary ("enter", "escape", "up",
/// "down", single characters with "control"/"shift"/"option"), so the Mac
/// encodes DECCKM application-cursor mode and control combos exactly like
/// locally-typed keys — which raw escape text over INPUT cannot. Receivers
/// cap processing at `maxKeys`.
public struct RemoteKeyInputPayload: Codable, Equatable, Sendable {
    public struct Key: Codable, Equatable, Sendable {
        public let key: String
        public let modifiers: [String]?

        public init(key: String, modifiers: [String]? = nil) {
            self.key = key
            self.modifiers = modifiers?.isEmpty == true ? nil : modifiers
        }

        enum CodingKeys: String, CodingKey {
            case key
            case modifiers
        }

        public init(from decoder: Decoder) throws {
            let container = try decoder.container(keyedBy: CodingKeys.self)
            self.key = try container.decode(String.self, forKey: .key)
            // Lenient + omitempty parity: absent and [] both mean unmodified.
            let decoded = try container.decodeIfPresent([String].self, forKey: .modifiers)
            self.modifiers = decoded?.isEmpty == true ? nil : decoded
        }

        public func encode(to encoder: Encoder) throws {
            var container = encoder.container(keyedBy: CodingKeys.self)
            try container.encode(key, forKey: .key)
            if let modifiers, !modifiers.isEmpty {
                try container.encode(modifiers, forKey: .modifiers)
            }
        }
    }

    /// Runaway bound: no legitimate menu interaction needs more presses.
    public static let maxKeys = 32

    public let keys: [Key]

    public init(keys: [Key]) {
        self.keys = keys
    }
}

public struct RemoteTabSwitchPayload: Codable, Equatable, Sendable {
    public let tabID: UInt32

    public init(tabID: UInt32) {
        self.tabID = tabID
    }

    enum CodingKeys: String, CodingKey {
        case tabID = "tab_id"
    }
}

// MARK: - Approvals

public struct ApprovalRequestPayload: Codable, Equatable, Sendable {
    public let requestID: String
    public let command: String
    public let flaggedCommand: String
    public let timestamp: String
    public let tabTitle: String?
    public let toolName: String?
    public let projectName: String?
    public let branchName: String?
    public let currentDirectory: String?
    public let recentCommand: String?
    public let contextNote: String?
    public let sessionID: String?
    /// Pre-formatted push text, composed on the Mac by the shared
    /// NotificationContentFormatter so every surface renders identical
    /// words. Optional/additive: relays and old peers ignore it; consumers
    /// fall back to local formatting when absent.
    public let pushTitle: String?
    public let pushSubtitle: String?
    public let pushBody: String?
    /// Event-spine high-water seq on the Mac at emit time. Optional/additive:
    /// when present, the agent stamps `state_version` from it (monotonic
    /// across Mac app restarts thanks to the durable spine journal) instead
    /// of its own epoch-scoped counter. Old Macs omit it; the agent falls
    /// back to the internal counter.
    public let spineSeq: UInt64?
    /// Authoritative risk tier (`ApprovalSeverity` raw value) classified on the
    /// Mac at emit time. Optional/additive: old Macs omit it and consumers fall
    /// back to `ApprovalSeverity.classify(...)`; stored raw so an unknown future
    /// tier degrades to the fallback instead of failing decode.
    public let severity: String?
    public let responseConfirmation: Bool?

    public init(
        requestID: String,
        command: String,
        flaggedCommand: String,
        timestamp: String,
        tabTitle: String? = nil,
        toolName: String? = nil,
        projectName: String? = nil,
        branchName: String? = nil,
        currentDirectory: String? = nil,
        recentCommand: String? = nil,
        contextNote: String? = nil,
        sessionID: String? = nil,
        pushTitle: String? = nil,
        pushSubtitle: String? = nil,
        pushBody: String? = nil,
        spineSeq: UInt64? = nil,
        severity: String? = nil,
        responseConfirmation: Bool? = nil
    ) {
        self.requestID = requestID
        self.command = command
        self.flaggedCommand = flaggedCommand
        self.timestamp = timestamp
        self.tabTitle = tabTitle
        self.toolName = toolName
        self.projectName = projectName
        self.branchName = branchName
        self.currentDirectory = currentDirectory
        self.recentCommand = recentCommand
        self.contextNote = contextNote
        self.sessionID = sessionID
        self.pushTitle = pushTitle
        self.pushSubtitle = pushSubtitle
        self.pushBody = pushBody
        self.spineSeq = spineSeq
        self.severity = severity
        self.responseConfirmation = responseConfirmation
    }

    enum CodingKeys: String, CodingKey {
        case requestID = "request_id"
        case command
        case flaggedCommand = "flagged_command"
        case timestamp
        case tabTitle = "tab_title"
        case toolName = "tool_name"
        case projectName = "project_name"
        case branchName = "branch_name"
        case currentDirectory = "current_directory"
        case recentCommand = "recent_command"
        case contextNote = "context_note"
        case sessionID = "session_id"
        case pushTitle = "push_title"
        case pushSubtitle = "push_subtitle"
        case pushBody = "push_body"
        case spineSeq = "spine_seq"
        case severity
        case responseConfirmation = "response_confirmation"
    }

    public init(from decoder: Decoder) throws {
        let container = try decoder.container(keyedBy: CodingKeys.self)
        self.requestID = try container.decode(String.self, forKey: .requestID)
        self.command = try container.decode(String.self, forKey: .command)
        self.flaggedCommand = try container.decode(String.self, forKey: .flaggedCommand)
        // Lenient: the Go agent's /pending re-encode historically omitted the
        // timestamp; consumers fall back to receipt time for an empty value.
        self.timestamp = try container.decodeIfPresent(String.self, forKey: .timestamp) ?? ""
        self.tabTitle = try container.decodeIfPresent(String.self, forKey: .tabTitle)
        self.toolName = try container.decodeIfPresent(String.self, forKey: .toolName)
        self.projectName = try container.decodeIfPresent(String.self, forKey: .projectName)
        self.branchName = try container.decodeIfPresent(String.self, forKey: .branchName)
        self.currentDirectory = try container.decodeIfPresent(String.self, forKey: .currentDirectory)
        self.recentCommand = try container.decodeIfPresent(String.self, forKey: .recentCommand)
        self.contextNote = try container.decodeIfPresent(String.self, forKey: .contextNote)
        self.sessionID = try container.decodeIfPresent(String.self, forKey: .sessionID)
        self.pushTitle = try container.decodeIfPresent(String.self, forKey: .pushTitle)
        self.pushSubtitle = try container.decodeIfPresent(String.self, forKey: .pushSubtitle)
        self.pushBody = try container.decodeIfPresent(String.self, forKey: .pushBody)
        self.spineSeq = try container.decodeIfPresent(UInt64.self, forKey: .spineSeq)
        self.severity = try container.decodeIfPresent(String.self, forKey: .severity)
        self.responseConfirmation = try container.decodeIfPresent(Bool.self, forKey: .responseConfirmation)
    }
}

// MARK: - Notification events (frame 0x52)

/// A user-facing notification composed on the Mac (kind + pre-formatted
/// text), relayed by the agent as a push when the client can't be reached
/// over the live socket. This is what lets non-approval kinds (task
/// finished/failed) reach the phone: the agent relays, it does not decide
/// or format.
public struct RemoteNotificationEventPayload: Codable, Equatable, Sendable {
    /// NotificationSemanticKind raw value.
    public let kind: String
    /// Stable dedup key (NotificationIdentity scoped key) — the agent must
    /// deliver at most one push per identity key.
    public let identityKey: String
    public let title: String
    public let subtitle: String?
    public let body: String
    /// Lock-screen thread grouping (tab title).
    public let threadID: String?

    public init(
        kind: String,
        identityKey: String,
        title: String,
        subtitle: String? = nil,
        body: String,
        threadID: String? = nil
    ) {
        self.kind = kind
        self.identityKey = identityKey
        self.title = title
        self.subtitle = subtitle
        self.body = body
        self.threadID = threadID
    }

    enum CodingKeys: String, CodingKey {
        case kind
        case identityKey = "identity_key"
        case title
        case subtitle
        case body
        case threadID = "thread_id"
    }
}

public struct ApprovalResponsePayload: Codable, Equatable, Sendable {
    public let requestID: String
    public let approved: Bool
    public let expectsResult: Bool?

    public init(requestID: String, approved: Bool, expectsResult: Bool? = nil) {
        self.requestID = requestID
        self.approved = approved
        self.expectsResult = expectsResult
    }

    enum CodingKeys: String, CodingKey {
        case requestID = "request_id"
        case approved
        case expectsResult = "expects_result"
    }
}

public struct ApprovalResultPayload: Codable, Equatable, Sendable {
    public let requestID: String
    public let approved: Bool
    public let accepted: Bool
    public let message: String?

    enum CodingKeys: String, CodingKey {
        case requestID = "request_id"
        case approved
        case accepted
        case message
    }
}

// MARK: - Pending state (REST /pending channel)

public struct RemotePendingStatePayload: Codable, Equatable, Sendable {
    public let approvals: [ApprovalRequestPayload]
    public let interactivePrompts: [RemoteInteractivePrompt]
    public let updatedAt: String?
    /// Snapshot arbitration (phase B): the agent's session generation and a
    /// monotonic version within it. Within one epoch, only a strictly newer
    /// version may be applied; a changed epoch resets arbitration state.
    /// Absent from older agents — the reconciler's delta-journal invariants
    /// remain the fallback.
    public let sessionEpoch: String?
    public let stateVersion: UInt64?

    public init(
        approvals: [ApprovalRequestPayload],
        interactivePrompts: [RemoteInteractivePrompt],
        updatedAt: String? = nil,
        sessionEpoch: String? = nil,
        stateVersion: UInt64? = nil
    ) {
        self.approvals = approvals
        self.interactivePrompts = interactivePrompts
        self.updatedAt = updatedAt
        self.sessionEpoch = sessionEpoch
        self.stateVersion = stateVersion
    }

    enum CodingKeys: String, CodingKey {
        case approvals
        case interactivePrompts = "interactive_prompts"
        case updatedAt = "updated_at"
        case sessionEpoch = "session_epoch"
        case stateVersion = "state_version"
    }
}

// MARK: - Errors

public struct RemoteErrorPayload: Codable, Equatable, Sendable {
    public let code: String
    public let message: String
    public let promptID: String?

    public init(code: String, message: String, promptID: String? = nil) {
        self.code = code
        self.message = message
        self.promptID = promptID
    }

    enum CodingKeys: String, CodingKey {
        case code
        case message
        case promptID = "prompt_id"
    }
}
