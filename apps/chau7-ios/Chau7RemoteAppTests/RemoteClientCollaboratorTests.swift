import ActivityKit
import Chau7Core
import CryptoKit
import XCTest

/// First test bundle for the iOS app code, exercising the collaborators
/// extracted from RemoteClient (C6/C7). The bundle compiles the collaborator
/// sources directly (host-less logic tests — the full app makes a poor test
/// host because it boots the Rust terminal FFI); pure protocol logic lives
/// in Chau7Core and is covered by the macOS package suite.
final class RemoteConnectionStatusTests: XCTestCase {
    func testPairingRecoveryIsOfferedForConnectionFailures() {
        let failures: [RemoteConnectionStatus] = [
            .connectionFailed,
            .connectionTimedOut,
            .pairingRejected,
            .error,
        ]

        for status in failures {
            XCTAssertTrue(status.offersPairingRecovery, "Expected recovery action for \(status)")
        }
    }

    func testPairingRecoveryIsHiddenOutsideConnectionFailures() {
        let nonFailures: [RemoteConnectionStatus] = [
            .disconnected,
            .connecting,
            .waitingForMac,
            .sessionReady,
            .encrypted,
            .reconnecting(attempt: 1, max: 5),
            .reconnectingToSendApproval,
            .approvalQueued,
            .backgroundSuspended,
        ]

        for status in nonFailures {
            XCTAssertFalse(status.offersPairingRecovery, "Unexpected recovery action for \(status)")
        }
    }
}

/// Issue #214: the banner's recovery action follows the failure cause, not the
/// coarse status, so a transient timeout offers Retry and a broken pairing
/// offers Re-pair.
final class RemoteConnectionFailureRecoveryTests: XCTestCase {
    func testStaleRelayCredentialRequiresRepair() {
        let failure = RemoteConnectionFailure.staleRelayCredential
        XCTAssertEqual(failure.recovery, .repairRequired)
        XCTAssertTrue(failure.message.contains("Scan a fresh QR code"))
    }

    func testMacIdentityMismatchRequiresRepair() {
        let failure = RemoteConnectionFailure.macIdentityChanged
        XCTAssertEqual(failure.recovery, .repairRequired)
        XCTAssertTrue(failure.message.contains("Mac identity changed"))
    }

    func testPairingRejectedRequiresRepairAndKeepsReason() {
        let withReason = RemoteConnectionFailure.pairingRejected(reason: "pairing expired")
        XCTAssertEqual(withReason.recovery, .repairRequired)
        XCTAssertTrue(withReason.message.contains("pairing expired"))

        for reason in [nil, ""] as [String?] {
            let failure = RemoteConnectionFailure.pairingRejected(reason: reason)
            XCTAssertEqual(failure.recovery, .repairRequired)
            XCTAssertTrue(failure.message.hasPrefix("Pairing rejected."))
        }
    }

    func testMalformedRelayURLRequiresRepair() {
        XCTAssertEqual(RemoteConnectionFailure.insecureRelayURL.recovery, .repairRequired)
        XCTAssertEqual(RemoteConnectionFailure.invalidRelayURL.recovery, .repairRequired)
    }

    func testHandshakeTimeoutIsRetryable() {
        XCTAssertEqual(RemoteConnectionFailure.handshakeTimedOut.recovery, .retryable)
    }

    func testReconnectLimitIsRetryable() {
        let failure = RemoteConnectionFailure.reconnectLimitReached(attempts: 5)
        XCTAssertEqual(failure.recovery, .retryable)
        XCTAssertTrue(failure.message.contains("5 attempts"))
    }

    func testReconnectLimitExplainsMacHandshakeTimeout() {
        let failure = RemoteConnectionFailure.reconnectLimitReached(attempts: 5, waitingForMac: true)
        XCTAssertEqual(failure.recovery, .retryable)
        XCTAssertTrue(failure.message.contains("Mac did not respond"))
        XCTAssertTrue(failure.message.contains("awake"))
    }

    func testBannerOffersRepairForBrokenPairing() {
        XCTAssertEqual(RemoteErrorBannerAction.primary(for: .repairRequired, isConnected: false), .repair)
        XCTAssertEqual(RemoteErrorBannerAction.primary(for: .repairRequired, isConnected: true), .repair)
    }

    func testBannerOffersRetryInlineForTransientFailure() {
        XCTAssertEqual(RemoteErrorBannerAction.primary(for: .retryable, isConnected: false), .retry)
        // Once connected again there is nothing to retry.
        XCTAssertEqual(RemoteErrorBannerAction.primary(for: .retryable, isConnected: true), .none)
    }

    func testBannerOffersNoRecoveryForUnrelatedErrors() {
        XCTAssertEqual(RemoteErrorBannerAction.primary(for: .none, isConnected: false), .none)
        XCTAssertEqual(RemoteErrorBannerAction.primary(for: .none, isConnected: true), .none)
    }

    func testExpandedDetailsHideRetryForBrokenPairing() {
        XCTAssertEqual(
            RemoteErrorBannerAction.secondary(for: .repairRequired, isConnected: false, status: .error),
            []
        )
    }

    func testExpandedDetailsKeepRepairReachableForTransientFailure() {
        XCTAssertEqual(
            RemoteErrorBannerAction.secondary(for: .retryable, isConnected: false, status: .reconnecting(attempt: 1, max: 5)),
            [.repair]
        )
    }

    func testExpandedDetailsFallBackToStatusForUnclassifiedErrors() {
        XCTAssertEqual(
            RemoteErrorBannerAction.secondary(for: .none, isConnected: false, status: .error),
            [.retry, .repair]
        )
        XCTAssertEqual(
            RemoteErrorBannerAction.secondary(for: .none, isConnected: true, status: .encrypted),
            []
        )
    }

    func testFailureCatalogDrivesBannerChoice() {
        let cases: [(RemoteConnectionFailure, RemoteErrorBannerAction)] = [
            (.staleRelayCredential, .repair),
            (.macIdentityChanged, .repair),
            (.pairingRejected(reason: "revoked"), .repair),
            (.handshakeTimedOut, .retry),
            (.reconnectLimitReached(attempts: 5), .retry)
        ]
        for (failure, expected) in cases {
            XCTAssertEqual(
                RemoteErrorBannerAction.primary(for: failure.recovery, isConnected: false),
                expected,
                "Unexpected banner action for \(failure.message)"
            )
        }
    }
}

@MainActor
final class ApprovalCoordinatorTests: XCTestCase {
    func testQueueAndSendableLifecycle() {
        let coordinator = ApprovalCoordinator()
        coordinator.queue(requestID: "r1", approved: true)
        coordinator.queue(requestID: "r2", approved: false)
        XCTAssertTrue(coordinator.hasQueuedResponses)

        let sendable = coordinator.takeSendable { _ in true }
        XCTAssertEqual(Set(sendable.map(\.requestID)), ["r1", "r2"])

        // In-flight responses are not handed out twice.
        XCTAssertTrue(coordinator.takeSendable { _ in true }.isEmpty)
    }

    func testResolveSendCompletesRequeuesAndSupersedes() {
        let coordinator = ApprovalCoordinator()
        coordinator.queue(requestID: "r1", approved: true)
        _ = coordinator.takeSendable { _ in true }

        // Failure → requeue (answer still current).
        XCTAssertEqual(
            coordinator.resolveSend(requestID: "r1", approved: true, success: false),
            .requeue(approved: true)
        )
        XCTAssertTrue(coordinator.hasQueuedResponses)

        // The user flips the answer while a retry is in flight → the stale
        // outcome is superseded, the new answer stays queued.
        _ = coordinator.takeSendable { _ in true }
        coordinator.queue(requestID: "r1", approved: false)
        XCTAssertEqual(
            coordinator.resolveSend(requestID: "r1", approved: true, success: true),
            .superseded
        )
        XCTAssertTrue(coordinator.hasQueuedResponses)

        // The current answer delivers → completed and cleared.
        _ = coordinator.takeSendable { _ in true }
        XCTAssertEqual(
            coordinator.resolveSend(requestID: "r1", approved: false, success: true),
            .completed(approved: false)
        )
        XCTAssertFalse(coordinator.hasQueuedResponses)
    }

    func testReceiptAwareDecisionSurvivesSocketCompletionAndCanBeCheckedAgain() {
        let coordinator = ApprovalCoordinator()
        coordinator.queue(requestID: "req", approved: true)
        XCTAssertEqual(coordinator.takeSendable { _ in true }.count, 1)
        XCTAssertEqual(
            coordinator.resolveSend(requestID: "req", approved: true, success: true, expectsResult: true),
            .awaitingConfirmation
        )
        XCTAssertTrue(coordinator.takeSendable { _ in true }.isEmpty)

        coordinator.retry(requestID: "req")
        XCTAssertEqual(coordinator.takeSendable { _ in true }.first?.approved, true)
        coordinator.forget(requestID: "req")
        XCTAssertFalse(coordinator.hasQueuedResponses)
        XCTAssertEqual(
            coordinator.resolveSend(requestID: "req", approved: true, success: true, expectsResult: true),
            .superseded
        )
    }

    func testTakeSendableForgetsResolvedElsewhere() {
        let coordinator = ApprovalCoordinator()
        coordinator.queue(requestID: "gone", approved: true)
        let sendable = coordinator.takeSendable { _ in false }
        XCTAssertTrue(sendable.isEmpty)
        XCTAssertFalse(coordinator.hasQueuedResponses, "answers for vanished requests are forgotten")
    }

    func testReconnectReleasesInFlightGateButPreservesQueuedApproval() {
        let coordinator = ApprovalCoordinator()
        coordinator.queue(requestID: "r1", approved: true)
        XCTAssertEqual(coordinator.takeSendable { _ in true }.count, 1)
        XCTAssertTrue(coordinator.takeSendable { _ in true }.isEmpty)

        let released = coordinator.resetInFlight()
        XCTAssertEqual(released.map(\.requestID), ["r1"])
        XCTAssertEqual(released.map(\.approved), [true])

        XCTAssertEqual(
            coordinator.takeSendable { _ in true }.map(\.requestID),
            ["r1"],
            "the replacement session must be able to flush a response whose old socket completion was fenced"
        )
        XCTAssertEqual(coordinator.queuedResponses["r1"], true)
    }

    func testResetInFlightReleasesOnlyAnswersStillQueued() {
        let coordinator = ApprovalCoordinator()
        coordinator.queue(requestID: "sent", approved: false)
        coordinator.queue(requestID: "idle", approved: true)
        _ = coordinator.takeSendable { $0 == "sent" || $0 == "idle" }
        coordinator.forget(requestID: "idle")

        XCTAssertEqual(coordinator.resetInFlight().map(\.requestID), ["sent"])
        XCTAssertTrue(coordinator.resetInFlight().isEmpty, "a second reset has nothing in flight")
    }
}

final class PendingStateFetchFenceTests: XCTestCase {
    func testSnapshotMustMatchPairingGenerationAndCurrentFetchToken() {
        let pairing = RemotePairingPayload(
            relayURL: "wss://relay.example",
            deviceID: "mac-a",
            macPub: "pub-a",
            pairingCode: "1234",
            expiresAt: "later"
        )
        let fence = PendingStateFetchFence(id: UUID(), pairing: pairing, transportGeneration: 7)

        XCTAssertTrue(fence.admits(
            currentFence: fence,
            currentPairing: pairing,
            currentTransportGeneration: 7,
            isCancelled: false
        ))
        XCTAssertFalse(fence.admits(
            currentFence: PendingStateFetchFence(id: UUID(), pairing: pairing, transportGeneration: 7),
            currentPairing: pairing,
            currentTransportGeneration: 7,
            isCancelled: false
        ), "a stale task must not clear or apply over the newer fetch")
        XCTAssertFalse(fence.admits(
            currentFence: fence,
            currentPairing: RemotePairingPayload(
                relayURL: "wss://relay.example",
                deviceID: "mac-b",
                macPub: "pub-b",
                pairingCode: "5678",
                expiresAt: "later"
            ),
            currentTransportGeneration: 7,
            isCancelled: false
        ), "an old Mac's REST response must not enter the new Mac's pending state")
        XCTAssertFalse(fence.admits(
            currentFence: fence,
            currentPairing: pairing,
            currentTransportGeneration: 8,
            isCancelled: false
        ), "a snapshot from an older WebSocket session must not overwrite the new session")
        XCTAssertFalse(fence.admits(
            currentFence: fence,
            currentPairing: pairing,
            currentTransportGeneration: 7,
            isCancelled: true
        ))
    }
}

@MainActor
final class RemoteSessionControllerTests: XCTestCase {
    private func makeControllers() -> (ios: RemoteSessionController, macKey: Curve25519.KeyAgreement.PrivateKey) {
        (RemoteSessionController(iosKey: Curve25519.KeyAgreement.PrivateKey()),
         Curve25519.KeyAgreement.PrivateKey())
    }

    func testEstablishRequiresBothNoncesAndMacKey() {
        let (controller, macKey) = makeControllers()
        XCTAssertEqual(controller.establishIfPossible(), .notReady)

        controller.mintIOSNonce()
        XCTAssertEqual(controller.establishIfPossible(), .notReady, "mac nonce still missing")

        controller.setMacNonce(Data((0 ..< 16).map { UInt8($0) }))
        XCTAssertTrue(controller.adoptMacPublicKey(macKey.publicKey.rawRepresentation))
        XCTAssertEqual(controller.establishIfPossible(), .established)
        XCTAssertTrue(controller.isEstablished)

        // Re-entrancy: an existing session is not re-derived.
        XCTAssertEqual(controller.establishIfPossible(), .notReady)
    }

    func testInvalidateSessionResetsSequencing() {
        let (controller, macKey) = makeControllers()
        controller.mintIOSNonce()
        controller.setMacNonce(Data(repeating: 7, count: 16))
        _ = controller.adoptMacPublicKey(macKey.publicKey.rawRepresentation)
        XCTAssertEqual(controller.establishIfPossible(), .established)

        XCTAssertEqual(controller.nextSeq(), 1)
        XCTAssertEqual(controller.nextSeq(), 2)

        controller.invalidateSession(clearHandshakeMaterial: true)
        XCTAssertFalse(controller.isEstablished)
        XCTAssertNil(controller.nonceIOS)
        XCTAssertNil(controller.nonceMac)
        XCTAssertEqual(controller.nextSeq(), 1, "sequence restarts with the session")
    }

    func testRehandshakeResetKeepsMacKeyMintsFreshNonce() {
        let (controller, macKey) = makeControllers()
        controller.mintIOSNonce()
        let firstNonce = controller.nonceIOS
        controller.setMacNonce(Data(repeating: 1, count: 16))
        _ = controller.adoptMacPublicKey(macKey.publicKey.rawRepresentation)
        XCTAssertEqual(controller.establishIfPossible(), .established)

        controller.resetForRehandshake()
        XCTAssertFalse(controller.isEstablished)
        XCTAssertNotNil(controller.macPublicKey, "mac key survives a re-handshake reset")
        XCTAssertNotEqual(controller.nonceIOS, firstNonce, "fresh iOS nonce minted")
        XCTAssertNil(controller.nonceMac, "a fresh Mac HELLO must acknowledge the new epoch")
    }

    func testHelloEpochResetOrdersRehandshake() {
        let (controller, macKey) = makeControllers()
        controller.mintIOSNonce()
        let nonceA = Data(repeating: 0xA, count: 16)
        controller.setMacNonce(nonceA)
        _ = controller.adoptMacPublicKey(macKey.publicKey.rawRepresentation)
        XCTAssertEqual(controller.evaluateHello(macNonce: nonceA), .accept)
        XCTAssertEqual(controller.establishIfPossible(), .established)

        // Same nonce again: no reset.
        XCTAssertEqual(controller.evaluateHello(macNonce: nonceA), .accept)

        // Changed nonce with a live session: reset ordered.
        let nonceB = Data(repeating: 0xB, count: 16)
        guard case .resetSession = controller.evaluateHello(macNonce: nonceB) else {
            return XCTFail("changed mac nonce with a live session must order a reset")
        }
    }
}

final class RemoteMenuKeyHeuristicsTests: XCTestCase {
    private func prompt(tabID: UInt32) -> RemoteInteractivePrompt {
        RemoteInteractivePrompt(
            id: "tab-\(tabID)-test",
            tabID: tabID,
            tabTitle: "Tab \(tabID)",
            toolName: "Claude",
            prompt: "Which option?",
            options: [
                RemoteInteractivePromptOption(id: "1", label: "Yes", response: "1"),
                RemoteInteractivePromptOption(id: "2", label: "No", response: "2"),
            ],
            detectedAt: Date(timeIntervalSince1970: 0)
        )
    }

    private func activity(tabID: UInt32, status: RemoteActivityStatus) -> RemoteActivityState {
        RemoteActivityState(
            activityID: "a-\(tabID)",
            tabID: tabID,
            tabTitle: "Tab \(tabID)",
            toolName: "Claude",
            status: status,
            headline: "",
            isSelectedTab: true,
            updatedAt: Date(timeIntervalSince1970: 0)
        )
    }

    // MARK: - activeTabNeedsMenuKeys

    func testPromptOnActiveTabNeedsKeys() {
        XCTAssertTrue(RemoteMenuKeyHeuristics.activeTabNeedsMenuKeys(
            prompts: [prompt(tabID: 3)], activity: nil, activeTabID: 3
        ))
    }

    func testPromptOnOtherTabDoesNotNeedKeys() {
        XCTAssertFalse(RemoteMenuKeyHeuristics.activeTabNeedsMenuKeys(
            prompts: [prompt(tabID: 4)], activity: nil, activeTabID: 3
        ))
    }

    func testActivityStatusDrivesKeys() {
        for (status, expected) in [
            (RemoteActivityStatus.waitingInput, true),
            (.approvalRequired, true),
            (.running, false),
            (.idle, false),
            (.completed, false),
            (.failed, false),
        ] {
            XCTAssertEqual(
                RemoteMenuKeyHeuristics.activeTabNeedsMenuKeys(
                    prompts: [], activity: activity(tabID: 3, status: status), activeTabID: 3
                ),
                expected,
                "status \(status)"
            )
        }
    }

    func testActivityForOtherTabIsIgnored() {
        XCTAssertFalse(RemoteMenuKeyHeuristics.activeTabNeedsMenuKeys(
            prompts: [], activity: activity(tabID: 9, status: .waitingInput), activeTabID: 3
        ))
    }

    func testNoSignalsMeansNoKeys() {
        XCTAssertFalse(RemoteMenuKeyHeuristics.activeTabNeedsMenuKeys(
            prompts: [], activity: nil, activeTabID: 3
        ))
    }

    func testUnsetActiveTabNeverNeedsKeys() {
        XCTAssertFalse(RemoteMenuKeyHeuristics.activeTabNeedsMenuKeys(
            prompts: [prompt(tabID: 0)],
            activity: activity(tabID: 0, status: .waitingInput),
            activeTabID: 0
        ))
    }

    // MARK: - semanticKeys(forNavigationResponse:)

    func testNavigationResponsesTranslateToSemanticKeys() {
        XCTAssertEqual(
            RemoteMenuKeyHeuristics.semanticKeys(forNavigationResponse: "\u{1B}[B\u{1B}[B\r")?.map(\.key),
            ["down", "down", "enter"]
        )
        XCTAssertEqual(
            RemoteMenuKeyHeuristics.semanticKeys(forNavigationResponse: "\u{1B}[A\r")?.map(\.key),
            ["up", "enter"]
        )
        XCTAssertEqual(
            RemoteMenuKeyHeuristics.semanticKeys(forNavigationResponse: "\r")?.map(\.key),
            ["enter"],
            "bare Enter (already-selected option) is pure navigation"
        )
    }

    func testNonNavigationResponsesStayOnTextPath() {
        for response in ["1\r", "y\r", "", "text\r", "\u{1B}[B1\r", "\u{1B}"] {
            XCTAssertNil(
                RemoteMenuKeyHeuristics.semanticKeys(forNavigationResponse: response),
                "response \(response.debugDescription) must not translate"
            )
        }
    }

    // MARK: - shouldSuppressSubmitTerminator

    func testSuppressesShortDigitSendsWhilePromptPending() {
        for text in ["1", "12", "123"] {
            XCTAssertTrue(
                RemoteMenuKeyHeuristics.shouldSuppressSubmitTerminator(
                    text: text, hasPendingPromptForActiveTab: true
                ),
                "text \(text)"
            )
        }
    }

    func testKeepsTerminatorWithoutPendingPrompt() {
        XCTAssertFalse(RemoteMenuKeyHeuristics.shouldSuppressSubmitTerminator(
            text: "2", hasPendingPromptForActiveTab: false
        ))
    }

    func testKeepsTerminatorForNonMenuText() {
        // Too long, mixed, empty, and non-ASCII digits: all keep their Enter.
        for text in ["1234", "1a", "", "y", "١٢"] {
            XCTAssertFalse(
                RemoteMenuKeyHeuristics.shouldSuppressSubmitTerminator(
                    text: text, hasPendingPromptForActiveTab: true
                ),
                "text \(text)"
            )
        }
    }
}

final class RemoteTabOrderingTests: XCTestCase {
    func testAlphabeticalOrderIsIndependentOfActivityOrder() {
        let tabs = [
            tab(id: 3, title: "Zulu"),
            tab(id: 1, title: "Alpha 10"),
            tab(id: 2, title: "Alpha 2"),
        ]

        XCTAssertEqual(
            RemoteTabOrdering.alphabetically(tabs).map(\.tabID),
            [2, 1, 3]
        )
        XCTAssertEqual(
            RemoteTabOrdering.alphabetically(Array(tabs.reversed())).map(\.tabID),
            [2, 1, 3]
        )
    }

    func testDuplicateTitlesUseStableTabIDTieBreaker() {
        let tabs = [tab(id: 9, title: "Build"), tab(id: 4, title: " build ")]

        XCTAssertEqual(RemoteTabOrdering.alphabetically(tabs).map(\.tabID), [4, 9])
    }

    private func tab(id: UInt32, title: String) -> RemoteTab {
        RemoteTab(
            tabID: id,
            title: title,
            isActive: false,
            isMCPControlled: false
        )
    }
}

final class RemoteTabInventoryTests: XCTestCase {
    func testRepeatedAndUnsortedInventoryDoNotInvalidateViews() {
        let tabs = [tab(id: 1, title: "Alpha"), tab(id: 2, title: "Beta")]
        XCTAssertNil(RemoteTabInventory.replacementIfChanged(current: tabs, incoming: tabs))
        XCTAssertNil(RemoteTabInventory.replacementIfChanged(current: Array(tabs.reversed()), incoming: tabs))
        XCTAssertEqual(RemoteTabInventory.replacementIfChanged(current: tabs, incoming: []), [])
    }

    func testReorderOnlySnapshotDoesNotPublishReplacement() {
        let current = [tab(id: 1, title: "Alpha"), tab(id: 2, title: "Beta")]
        let incoming = Array(current.reversed())

        XCTAssertNil(RemoteTabInventory.replacementIfChanged(current: current, incoming: incoming))
    }

    func testMetadataChangePublishesCanonicalReplacement() {
        let current = [tab(id: 2, title: "Old"), tab(id: 1, title: "Alpha")]
        let incoming = [tab(id: 2, title: "New"), tab(id: 1, title: "Alpha")]

        let replacement = RemoteTabInventory.replacementIfChanged(current: current, incoming: incoming)
        XCTAssertEqual(replacement?.map(\.tabID), [1, 2])
        XCTAssertEqual(replacement?.last?.title, "New")
    }

    private func tab(id: UInt32, title: String) -> RemoteTab {
        RemoteTab(tabID: id, title: title, isActive: false, isMCPControlled: false)
    }
}

final class RemoteTabSelectionTests: XCTestCase {
    func testKeepsPhoneSelectionWhenMacActiveTabChanges() {
        let tabs = [tab(id: 1, isActive: true), tab(id: 2, isActive: false)]

        XCTAssertEqual(
            RemoteTabSelectionPolicy.resolvedActiveTabID(currentActiveTabID: 2, incoming: tabs),
            2
        )
    }

    func testInitialSelectionUsesMacActiveTab() {
        let tabs = [tab(id: 1, isActive: false), tab(id: 2, isActive: true)]

        XCTAssertEqual(
            RemoteTabSelectionPolicy.resolvedActiveTabID(currentActiveTabID: 0, incoming: tabs),
            2
        )
    }

    func testMissingSelectionFallsBackToMacActiveThenFirstTab() {
        XCTAssertEqual(
            RemoteTabSelectionPolicy.resolvedActiveTabID(
                currentActiveTabID: 9,
                incoming: [tab(id: 3, isActive: false), tab(id: 4, isActive: true)]
            ),
            4
        )
        XCTAssertEqual(
            RemoteTabSelectionPolicy.resolvedActiveTabID(
                currentActiveTabID: 9,
                incoming: [tab(id: 3, isActive: false)]
            ),
            3
        )
        XCTAssertEqual(
            RemoteTabSelectionPolicy.resolvedActiveTabID(currentActiveTabID: 9, incoming: []),
            0
        )
    }

    private func tab(id: UInt32, isActive: Bool) -> RemoteTab {
        RemoteTab(tabID: id, title: "Tab \(id)", isActive: isActive, isMCPControlled: false)
    }
}

final class RemoteTerminalScrollPolicyTests: XCTestCase {
    func testLayoutDrivenScrollCallbacksAreNeverForwarded() {
        XCTAssertFalse(RemoteTerminalScrollPolicy.shouldForwardUserScroll(
            isSynchronizing: false,
            isTracking: false,
            isDragging: false,
            isDecelerating: false
        ))
        XCTAssertFalse(RemoteTerminalScrollPolicy.shouldForwardUserScroll(
            isSynchronizing: true,
            isTracking: true,
            isDragging: true,
            isDecelerating: true
        ))
    }

    func testDirectAndDeceleratingUserScrollsAreForwarded() {
        XCTAssertTrue(RemoteTerminalScrollPolicy.shouldForwardUserScroll(
            isSynchronizing: false,
            isTracking: true,
            isDragging: false,
            isDecelerating: false
        ))
        XCTAssertTrue(RemoteTerminalScrollPolicy.shouldForwardUserScroll(
            isSynchronizing: false,
            isTracking: false,
            isDragging: false,
            isDecelerating: true
        ))
    }

    func testNormalizedOffsetMeasuresHistoryFromLiveBottom() {
        XCTAssertEqual(RemoteTerminalScrollPolicy.normalizedOffset(
            contentHeight: 1000,
            viewportHeight: 400,
            contentOffsetY: 600,
            cellHeight: 20,
            scrollbackRows: 100
        ), 0)
        XCTAssertEqual(RemoteTerminalScrollPolicy.normalizedOffset(
            contentHeight: 1000,
            viewportHeight: 400,
            contentOffsetY: 400,
            cellHeight: 20,
            scrollbackRows: 100
        ), 0.1)
    }
}

final class CodexReplyRoutingTests: XCTestCase {
    func testOldMacCannotReceiveACodexChoiceOrTypedReplyAsKeyboardInput() {
        let prompt = RemoteInteractivePrompt(
            id: "question", tabID: 3, tabTitle: "Build", toolName: "Codex CLI",
            prompt: "Choose a branch", detail: nil, options: [], detectedAt: Date()
        )
        let oldMac = Set([RemoteTabListPayload.scopedPromptResponseCapability])
        XCTAssertNil(prompt.replyAction(.select, capabilities: oldMac))
        XCTAssertNil(prompt.replyAction(.custom, capabilities: oldMac))

        let updatedMac = oldMac.union([RemoteTabListPayload.codexQuestionReplyCapability])
        XCTAssertEqual(prompt.replyAction(.select, capabilities: updatedMac), .codexAnswer)
        XCTAssertEqual(prompt.replyAction(.custom, capabilities: updatedMac), .codexAnswer)
        XCTAssertNil(prompt.replyAction(.submit, capabilities: updatedMac))
        XCTAssertEqual(RemotePromptResponse.Action.codexAnswer.rawValue, "codex_answer")
    }
}

final class RemoteConnectionStartPolicyTests: XCTestCase {
    func testARefusedInputIsNotAConnectionError() {
        for code in [
            "tab_unavailable", "stale_prompt", "input_held", "command_blocked", "approval_stale",
            "codex_question_unavailable", "prompt_reply_pending",
        ] {
            XCTAssertTrue(RemoteConnectionStartPolicy.isInputRefusal(code: code), code)
        }
        for code in ["error", "decrypt_failed", ""] {
            XCTAssertFalse(RemoteConnectionStartPolicy.isInputRefusal(code: code), code)
        }
    }

    func testExplicitDisconnectHoldsUntilAManualConnect() {
        XCTAssertTrue(RemoteConnectionStartPolicy.allowsStart(userDisconnected: false, isManual: false))
        XCTAssertFalse(RemoteConnectionStartPolicy.allowsStart(userDisconnected: true, isManual: false))
        XCTAssertTrue(RemoteConnectionStartPolicy.allowsStart(userDisconnected: true, isManual: true))
    }

    func testFreshScanSendsPairRequestAtOnce() {
        // A trusted phone reconnects with HELLO alone until the fallback attempt.
        XCTAssertFalse(RemoteConnectionStartPolicy.shouldSendPairRequest(
            hasStoredTrust: true, isFreshScan: false, attempt: 0, fallbackAttempt: 3
        ))
        XCTAssertTrue(RemoteConnectionStartPolicy.shouldSendPairRequest(
            hasStoredTrust: true, isFreshScan: false, attempt: 3, fallbackAttempt: 3
        ))
        XCTAssertTrue(RemoteConnectionStartPolicy.shouldSendPairRequest(
            hasStoredTrust: true, isFreshScan: true, attempt: 0, fallbackAttempt: 3
        ))
        XCTAssertTrue(RemoteConnectionStartPolicy.shouldSendPairRequest(
            hasStoredTrust: false, isFreshScan: false, attempt: 0, fallbackAttempt: 3
        ))
    }

    func testPushWakeKeepsForegroundStreamingWhenAppIsActive() {
        XCTAssertFalse(RemoteConnectionStartPolicy.pushWakeEntersBackground(applicationIsActive: true))
        XCTAssertTrue(RemoteConnectionStartPolicy.pushWakeEntersBackground(applicationIsActive: false))
    }

    func testAutomaticConnectionCoalescesBehindOpenTransport() {
        XCTAssertFalse(RemoteConnectionStartPolicy.shouldStartConnection(
            transportIsOpen: true,
            forceRestart: false
        ))
        XCTAssertTrue(RemoteConnectionStartPolicy.shouldStartConnection(
            transportIsOpen: false,
            forceRestart: false
        ))
    }

    func testManualConnectionMayRestartOpenTransport() {
        XCTAssertTrue(RemoteConnectionStartPolicy.shouldStartConnection(
            transportIsOpen: true,
            forceRestart: true
        ))
    }

    func testReconnectSchedulingIsSingleFlight() {
        XCTAssertTrue(RemoteConnectionStartPolicy.shouldScheduleReconnect(
            hasScheduledReconnect: false,
            shouldReconnect: true,
            hasRemainingAttempts: true
        ))
        XCTAssertFalse(RemoteConnectionStartPolicy.shouldScheduleReconnect(
            hasScheduledReconnect: true,
            shouldReconnect: true,
            hasRemainingAttempts: true
        ))
        XCTAssertFalse(RemoteConnectionStartPolicy.shouldScheduleReconnect(
            hasScheduledReconnect: false,
            shouldReconnect: false,
            hasRemainingAttempts: true
        ))
    }

    func testFailureClassifierKeepsLogsBoundedAndNonSensitive() {
        XCTAssertEqual(RemoteConnectionFailureClassifier.classify("handshake_timeout"), "timeout")
        XCTAssertEqual(RemoteConnectionFailureClassifier.classify("The network is offline"), "network_unavailable")
        XCTAssertEqual(RemoteConnectionFailureClassifier.classify("TLS certificate rejected"), "transport_security")
        XCTAssertEqual(RemoteConnectionFailureClassifier.classify("private relay URL details"), "other")
        XCTAssertEqual(RemoteConnectionFailureClassifier.classify(nil), "unknown")
    }
}

final class DiagnosticsRetentionPolicyTests: XCTestCase {
    func testSensitiveOverflowTrimsOnlyOldestSensitiveEntriesToTarget() {
        let categories = [
            "connection", "keystroke", "tab", "input",
            "lifecycle", "keystroke", "input", "keystroke",
        ]

        let removals = DiagnosticsRetentionPolicy.removalIndexes(
            categories: categories,
            maxEntries: 20,
            sensitiveLimit: 4,
            sensitiveTarget: 2
        )

        XCTAssertEqual(Array(removals), [1, 3, 5])
        XCTAssertEqual(
            categories.indices.filter { !removals.contains($0) }.map { categories[$0] },
            ["connection", "tab", "lifecycle", "input", "keystroke"]
        )
    }

    func testGlobalCapRunsAfterSensitiveQuota() {
        let categories = ["connection", "tab", "keystroke", "lifecycle", "ui", "network"]

        let removals = DiagnosticsRetentionPolicy.removalIndexes(
            categories: categories,
            maxEntries: 3,
            sensitiveLimit: 1,
            sensitiveTarget: 1
        )

        XCTAssertEqual(Array(removals), [0, 1, 2])
        XCTAssertEqual(
            categories.indices.filter { !removals.contains($0) }.map { categories[$0] },
            ["lifecycle", "ui", "network"]
        )
    }

    func testGlobalOverflowTrimsInOneBatchDownToTheTarget() {
        let categories = (0 ..< 11).map { "event-\($0)" }

        let removals = DiagnosticsRetentionPolicy.removalIndexes(
            categories: categories,
            maxEntries: 10,
            entryTarget: 7,
            sensitiveLimit: 5,
            sensitiveTarget: 5
        )

        XCTAssertEqual(Array(removals), [0, 1, 2, 3], "oldest entries go, leaving the target")
    }

    func testNoTrimWhileAtOrUnderTheCap() {
        let categories = (0 ..< 10).map { "event-\($0)" }

        XCTAssertTrue(DiagnosticsRetentionPolicy.removalIndexes(
            categories: categories,
            maxEntries: 10,
            entryTarget: 7,
            sensitiveLimit: 5,
            sensitiveTarget: 5
        ).isEmpty)
    }

    func testInvalidLimitsFailClosedWithoutRemovingEntries() {
        XCTAssertTrue(DiagnosticsRetentionPolicy.removalIndexes(
            categories: ["keystroke"],
            maxEntries: 8,
            sensitiveLimit: 1,
            sensitiveTarget: 2
        ).isEmpty)
    }

    func testTargetAboveTheCapFailsClosed() {
        XCTAssertTrue(DiagnosticsRetentionPolicy.removalIndexes(
            categories: ["a", "b", "c"],
            maxEntries: 2,
            entryTarget: 3,
            sensitiveLimit: 1,
            sensitiveTarget: 1
        ).isEmpty)
    }
}

final class RemoteIssueServiceTests: XCTestCase {
    private func receipt(_ json: String, status: Int = 200) throws -> Int? {
        let url = try XCTUnwrap(URL(string: "https://example.test"))
        let response = try XCTUnwrap(HTTPURLResponse(url: url, statusCode: status, httpVersion: nil, headerFields: nil))
        return try RemoteIssueService.receipt(data: Data(json.utf8), response: response)
    }

    func testSubmissionLocksSynchronouslyAndRejectsLateCompletions() throws {
        var state = IssueSubmission.editing
        state.begin()
        let first = try XCTUnwrap(state.activeID)
        XCTAssertFalse(state.canStart)
        state.begin()
        XCTAssertEqual(state.activeID, first)
        state.cancel()
        state.begin()
        let second = try XCTUnwrap(state.activeID)
        state.finish(first, result: .success(1))
        XCTAssertEqual(state, .sending(second))
        state.finish(second, result: .failure(IssueReportSubmissionError.rateLimited))
        XCTAssertTrue(state.canStart)
        state.begin()
        let retry = try XCTUnwrap(state.activeID)
        state.finish(retry, result: .success(2))
        state.begin()
        state.finish(retry, result: .failure(IssueReportSubmissionError.invalidResponse))
        XCTAssertEqual(state, .submitted(2))
    }

    func testWorkerReceipts() throws {
        XCTAssertEqual(try receipt(#"{"ok":true,"issue_number":42}"#, status: 201), 42)
        XCTAssertNil(try receipt(#"{"ok":true,"issue_number":0}"#))
        for value in ["{}", "not JSON", #"{"ok":false,"issue_number":12}"#,
                      #"{"ok":true,"issue_number":true}"#, #"{"ok":true,"issue_number":-1}"#] {
            XCTAssertThrowsError(try receipt(value)) {
                XCTAssertEqual($0 as? IssueReportSubmissionError, .invalidResponse)
            }
        }
        XCTAssertThrowsError(try receipt("{}", status: 429)) {
            XCTAssertEqual($0 as? IssueReportSubmissionError, .rateLimited)
        }
    }

    func testOversizedReportFailsBeforeSending() {
        XCTAssertNoThrow(try RemoteIssueService.validateSize(String(repeating: "a", count: 65_535)))
        XCTAssertThrowsError(try RemoteIssueService.validateSize(String(repeating: "📱", count: 32_768))) {
            XCTAssertEqual($0 as? IssueReportSubmissionError, .tooLong)
        }
    }
}

final class RemoteIssueReportComposerTests: XCTestCase {
    private let context = RemoteIssueReportContext(
        appVersion: "1.2.3 (45)",
        osVersion: "20.0",
        deviceModel: "iPhone",
        connectionStatus: "Connected",
        tabInventoryStatus: "Syncing…",
        tabCount: 0
    )

    func testReportIncludesDescriptionContactAndEnvironment() {
        let report = RemoteIssueReportComposer.markdown(
            description: "  The tab list was empty.  ",
            contact: "  octocat  ",
            context: context,
            diagnostics: nil
        )

        XCTAssertTrue(report.contains("The tab list was empty."))
        XCTAssertTrue(report.contains("octocat"))
        XCTAssertTrue(report.contains("- App version: 1.2.3 (45)"))
        XCTAssertTrue(report.contains("- Remote tabs: Syncing…"))
        XCTAssertTrue(report.contains("- Tab count: 0"))
        XCTAssertFalse(report.contains("Recent diagnostics"))
    }

    func testDiagnosticsAreIncludedOnlyWhenProvided() {
        let report = RemoteIssueReportComposer.markdown(
            description: "Unexpected disconnect",
            contact: "",
            context: context,
            diagnostics: "2026-08-29T06:01:09Z [info] connection: Session ready"
        )

        XCTAssertTrue(report.contains("Not provided"))
        XCTAssertTrue(report.contains("## Recent diagnostics"))
        XCTAssertTrue(report.contains("```text"))
        XCTAssertTrue(report.contains("Session ready"))
    }
}

final class RemoteStreamingPerformanceWindowTests: XCTestCase {
    func testFrameTraceMeasuresEveryRenderingBoundary() {
        let trace = completedFrameTrace()
        let latency = trace.latency

        assertMilliseconds(latency.macCaptureToSendMs, equals: 4)
        assertMilliseconds(latency.estimatedMacSendToIOSReceiveMs, equals: 10)
        assertMilliseconds(latency.iosReceiveToApplyMs, equals: 2)
        assertMilliseconds(latency.iosApplyToEngineMs, equals: 3)
        assertMilliseconds(latency.engineToPublishMs, equals: 5)
        assertMilliseconds(latency.publishToViewMs, equals: 2)
        assertMilliseconds(latency.viewToDrawMs, equals: 4)
        assertMilliseconds(latency.drawToNextVSyncMs, equals: 8)
        assertMilliseconds(latency.estimatedMacCaptureToDrawMs, equals: 30)
        assertMilliseconds(latency.estimatedMacCaptureToNextVSyncMs, equals: 38)
        XCTAssertEqual(trace.identity.description, "7:42")
    }

    func testFrameTraceClampsNegativeCrossDeviceClockDelta() {
        var trace = completedFrameTrace()
        trace.nextVSyncAt = Date(timeIntervalSince1970: 999)

        XCTAssertEqual(trace.latency.estimatedMacCaptureToNextVSyncMs, 0)
    }

    func testWindowAggregatesPipelineAndCoalescingMetrics() {
        let start = Date(timeIntervalSince1970: 1000)
        var window = RemoteStreamingPerformanceWindow(startedAt: start)
        window.recordFrame(
            type: .output,
            admission: .admitted,
            bytes: 100,
            queueAgeMs: 4,
            receiveToApplyMs: 7,
            supersededGrids: 2,
            evictedOutput: 3
        )
        window.recordFrame(
            type: .terminalGridSnapshot,
            admission: .admitted,
            bytes: 300,
            queueAgeMs: 9,
            receiveToApplyMs: 15,
            supersededGrids: 0,
            evictedOutput: 0
        )
        window.recordGridDecode(durationMs: 6)
        window.recordPublish(durationMs: 2)
        window.recordOutputTiming(senderBatchMs: 4, estimatedCaptureToReceiveMs: 35)
        window.recordPresentation(completedFrameTrace())
        window.recordOutputRecovery()

        XCTAssertNil(window.takeSnapshotIfDue(now: start.addingTimeInterval(4)))
        guard let sample = window.takeSnapshotIfDue(now: start.addingTimeInterval(5)) else {
            return XCTFail("Expected a due streaming snapshot")
        }
        XCTAssertEqual(sample.frameCount, 2)
        XCTAssertEqual(sample.admittedFrameCount, 2)
        XCTAssertEqual(sample.decodeFailureCount, 0)
        XCTAssertEqual(sample.decryptFailureCount, 0)
        XCTAssertEqual(sample.outputFrameCount, 1)
        XCTAssertEqual(sample.gridFrameCount, 1)
        XCTAssertEqual(sample.bytes, 400)
        XCTAssertEqual(sample.maxQueueAgeMs, 9)
        XCTAssertEqual(sample.maxReceiveToApplyMs, 15)
        XCTAssertEqual(sample.averageGridDecodeMs, 6)
        XCTAssertEqual(sample.averagePublishMs, 2)
        XCTAssertEqual(sample.supersededGridFrames, 2)
        XCTAssertEqual(sample.evictedOutputFrames, 3)
        XCTAssertEqual(sample.outputRecoveryCount, 1)
        XCTAssertEqual(sample.maxSenderBatchMs, 4)
        XCTAssertEqual(sample.maxEstimatedCaptureToReceiveMs, 35)
        XCTAssertEqual(sample.presentedFrameCount, 1)
        XCTAssertEqual(sample.maxEstimatedMacSendToIOSReceiveMs, 10, accuracy: 0.001)
        XCTAssertEqual(sample.maxIOSReceiveToApplyMs, 2, accuracy: 0.001)
        XCTAssertEqual(sample.maxIOSApplyToEngineMs, 3, accuracy: 0.001)
        XCTAssertEqual(sample.maxEngineToPublishMs, 5, accuracy: 0.001)
        XCTAssertEqual(sample.maxPublishToViewMs, 2, accuracy: 0.001)
        XCTAssertEqual(sample.maxViewToDrawMs, 4, accuracy: 0.001)
        XCTAssertEqual(sample.maxDrawToNextVSyncMs, 8, accuracy: 0.001)
        XCTAssertEqual(sample.maxEstimatedMacCaptureToDrawMs, 30, accuracy: 0.01)
        XCTAssertEqual(sample.maxEstimatedMacCaptureToNextVSyncMs, 38, accuracy: 0.01)
        XCTAssertEqual(sample.lastPresentedTraceIdentity?.description, "7:42")
        XCTAssertEqual(sample.lastPresentedBytes, 128)
    }

    func testWindowSeparatesAdmissionFailuresFromAcceptedFrameTypes() {
        let start = Date(timeIntervalSince1970: 1000)
        var window = RemoteStreamingPerformanceWindow(startedAt: start)
        window.recordFrame(
            type: .output,
            admission: .decryptFailed,
            bytes: 120,
            queueAgeMs: 1,
            receiveToApplyMs: 2,
            supersededGrids: 0,
            evictedOutput: 0
        )
        window.recordFrame(
            type: nil,
            admission: .decodeFailed,
            bytes: 5,
            queueAgeMs: 1,
            receiveToApplyMs: 2,
            supersededGrids: 0,
            evictedOutput: 0
        )
        window.recordFrame(
            type: .tabList,
            admission: .admitted,
            bytes: 80,
            queueAgeMs: 1,
            receiveToApplyMs: 2,
            supersededGrids: 0,
            evictedOutput: 0
        )
        window.recordFrame(
            type: .sessionReady,
            admission: .admitted,
            bytes: 40,
            queueAgeMs: 1,
            receiveToApplyMs: 2,
            supersededGrids: 0,
            evictedOutput: 0
        )

        guard let sample = window.takeSnapshotIfDue(now: start.addingTimeInterval(5)) else {
            return XCTFail("Expected a due streaming snapshot")
        }
        XCTAssertEqual(sample.frameCount, 4)
        XCTAssertEqual(sample.admittedFrameCount, 2)
        XCTAssertEqual(sample.decodeFailureCount, 1)
        XCTAssertEqual(sample.decryptFailureCount, 1)
        XCTAssertEqual(sample.outputFrameCount, 0, "rejected output is not admitted output")
        XCTAssertEqual(sample.tabInventoryFrameCount, 1)
        XCTAssertEqual(sample.sessionReadyFrameCount, 1)
    }

    private func completedFrameTrace() -> RemoteTerminalFrameTrace {
        RemoteTerminalFrameTrace(
            transportGeneration: 7,
            sequence: 42,
            tabID: 3,
            bytes: 128,
            macCapturedAtMicroseconds: 1_000_000_000,
            macSentAtMicroseconds: 1_000_004_000,
            iosReceivedAt: Date(timeIntervalSince1970: 1000.014),
            iosAppliedAt: Date(timeIntervalSince1970: 1000.016),
            engineAppliedAt: Date(timeIntervalSince1970: 1000.019),
            statePublishedAt: Date(timeIntervalSince1970: 1000.024),
            viewUpdatedAt: Date(timeIntervalSince1970: 1000.026),
            canvasDrawnAt: Date(timeIntervalSince1970: 1000.030),
            nextVSyncAt: Date(timeIntervalSince1970: 1000.038)
        )
    }

    private func assertMilliseconds(
        _ actual: Double?,
        equals expected: Double,
        file: StaticString = #filePath,
        line: UInt = #line
    ) {
        guard let actual else {
            return XCTFail("Expected a latency value", file: file, line: line)
        }
        XCTAssertEqual(actual, expected, accuracy: 0.01, file: file, line: line)
    }
}

@MainActor
final class RemoteInputHoldTests: XCTestCase {
    func testHoldCanOnlySubmitOnceToTheSameTerminalWithTheOriginalDraft() {
        let pane = UUID()
        func intent(mac: String = "one", tab: UInt32 = 1, paneID: UUID?, text: String = "pwd") -> RemoteInputIntent {
            let pairing = RemotePairingPayload(
                relayURL: "wss://relay.example", deviceID: mac, macPub: "key", pairingCode: "1234", expiresAt: "later"
            )
            return RemoteInputIntent(pairing: pairing, tabID: tab, paneID: paneID, text: text)
        }

        let original = intent(paneID: pane)
        var hold = RemoteInputHold()
        for changed in [
            intent(mac: "two", paneID: pane),
            intent(tab: 2, paneID: pane),
            intent(paneID: UUID()),
            intent(paneID: nil),
            intent(paneID: pane, text: "whoami"),
        ] {
            hold.begin(original)
            XCTAssertNil(hold.finish(for: changed))
            XCTAssertNil(hold.finish(for: original), "switching back must not resurrect the press")
        }
        hold.begin(intent(paneID: pane, text: "cd café"))
        XCTAssertNil(hold.finish(for: intent(paneID: pane, text: "cd cafe\u{301}")))
        for valid in [original, intent(paneID: nil)] {
            hold.begin(valid)
            XCTAssertEqual(hold.finish(for: valid), valid)
            XCTAssertNil(hold.finish(for: valid))
        }
    }
}

@MainActor
final class RemoteTransportTests: XCTestCase {
    func testComposerSubmissionRetainsDraftOnFailureAndNeverRetriesItAutomatically() {
        var submission = RemoteInputSubmissionState()
        let id = UUID()
        submission.draft = "deploy"
        XCTAssertEqual(submission.begin(id: id), "deploy")
        XCTAssertTrue(submission.resolve(id: id, outcome: .failed("socket closed")))
        XCTAssertEqual(submission.draft, "deploy")
        XCTAssertFalse(submission.isPending)
        XCTAssertNil(submission.begin(id: UUID()))
        XCTAssertFalse(submission.resolve(id: id, outcome: .transportCompleted))
        submission.acknowledgeDeliveryUncertainty()
        XCTAssertEqual(submission.begin(id: UUID()), "deploy")
    }

    func testSlowSendAllowsEditingEvenAnIdenticalNextCommand() {
        var submission = RemoteInputSubmissionState()
        let id = UUID()
        XCTAssertNil(submission.begin(id: id))
        submission.draft = "pwd"
        XCTAssertEqual(submission.begin(id: id), "pwd")
        XCTAssertTrue(submission.draft.isEmpty)
        submission.draft = "pwd"
        XCTAssertNil(submission.begin(id: UUID()))
        XCTAssertTrue(submission.resolve(id: id, outcome: .transportCompleted))
        XCTAssertEqual(submission.draft, "pwd")
        XCTAssertTrue(submission.canSubmit)
    }

    func testIndeterminateSendKeepsBothTextsUntilAcknowledgement() {
        var submission = RemoteInputSubmissionState()
        let id = UUID()
        submission.draft = "deploy"
        XCTAssertEqual(submission.begin(id: id), "deploy")
        submission.draft = "status"
        XCTAssertTrue(submission.resolve(id: id, outcome: .indeterminate))
        XCTAssertEqual(submission.uncertainText, "deploy")
        XCTAssertNil(submission.begin(id: UUID()))
        submission.acknowledgeDeliveryUncertainty()
        XCTAssertNil(submission.uncertainText)
        XCTAssertEqual(submission.begin(id: UUID()), "status")
    }

    func testImmediateRejectionRestoresDraftAndStaleCallbacksCannotSettleRetry() {
        var submission = RemoteInputSubmissionState()
        let id = UUID()
        submission.draft = "pwd"
        XCTAssertEqual(submission.begin(id: id), "pwd")
        submission.cancel(id: id)
        XCTAssertEqual(submission.begin(id: UUID()), "pwd")
        submission.cancel(id: id)
        XCTAssertFalse(submission.resolve(id: id, outcome: .indeterminate))
        XCTAssertTrue(submission.isPending)
    }

    func testOldGenerationSendCompletionIsAmbiguous() {
        XCTAssertEqual(
            RemoteSendOutcome.fenced(.transportCompleted, sendGeneration: 4, currentGeneration: 5),
            .indeterminate
        )
        XCTAssertEqual(
            RemoteSendOutcome.fenced(.failed("closed"), sendGeneration: 5, currentGeneration: 5),
            .failed("closed")
        )
    }

    func testInboundQueueCoalescesGridSnapshotsWithoutReorderingRetainedFrames() {
        var queue = RemoteInboundMessageQueue()
        let output1 = RemoteFrame(type: RemoteFrameType.output.rawValue, tabID: 1, seq: 1, payload: Data([1])).encode()
        let grid1 = RemoteFrame(type: RemoteFrameType.terminalGridSnapshot.rawValue, tabID: 1, seq: 2, payload: Data([2])).encode()
        let output2 = RemoteFrame(type: RemoteFrameType.output.rawValue, tabID: 1, seq: 3, payload: Data([3])).encode()
        let grid2 = RemoteFrame(type: RemoteFrameType.terminalGridSnapshot.rawValue, tabID: 1, seq: 4, payload: Data([4])).encode()

        for data in [output1, grid1, output2, grid2] {
            queue.enqueue(data: data, generation: 7)
        }

        let retained = queue.messages.compactMap { try? RemoteFrame.decode(from: $0.data).seq }
        XCTAssertEqual(retained, [1, 3, 4])
        XCTAssertEqual(queue.takeShedCounts().supersededGrids, 1)
    }

    func testInboundQueueShedsOnlyReplaceableGridStateAtByteLimit() {
        var queue = RemoteInboundMessageQueue(maxBufferedBytes: 64)
        let output = RemoteFrame(type: RemoteFrameType.output.rawValue, tabID: 1, seq: 1, payload: Data(repeating: 1, count: 30)).encode()
        let grid = RemoteFrame(type: RemoteFrameType.terminalGridSnapshot.rawValue, tabID: 1, seq: 2, payload: Data(repeating: 2, count: 30)).encode()

        queue.enqueue(data: output, generation: 1)
        queue.enqueue(data: grid, generation: 1)

        XCTAssertEqual(queue.messages.count, 1)
        XCTAssertFalse(queue.messages[0].isGridSnapshot)
        XCTAssertEqual(queue.takeShedCounts().supersededGrids, 1)
    }

    func testInboundQueueFastForwardsOrderedOutputAndSignalsCheckpointAfterDrain() {
        var queue = RemoteInboundMessageQueue(maxBufferedBytes: 80)
        let output1 = RemoteFrame(
            type: RemoteFrameType.output.rawValue,
            tabID: 1,
            seq: 1,
            payload: Data(repeating: 1, count: 30)
        ).encode()
        let control = RemoteFrame(
            type: RemoteFrameType.activityState.rawValue,
            tabID: 1,
            seq: 2,
            payload: Data([2])
        ).encode()
        let output2 = RemoteFrame(
            type: RemoteFrameType.output.rawValue,
            tabID: 1,
            seq: 3,
            payload: Data(repeating: 3, count: 30)
        ).encode()

        for data in [output1, control, output2] {
            queue.enqueue(data: data, generation: 1)
        }

        // Output is marked for fast-forward *and* dropped: its visual content
        // was already abandoned in favour of a checkpoint, so the bytes are not
        // worth holding. The control frame has no checkpoint equivalent and is
        // kept regardless. Dropping a sequence number is safe because the
        // replay guard only requires strict monotonicity, not contiguity.
        XCTAssertTrue(queue.outputRecoveryPending)
        XCTAssertEqual(queue.messages.count, 2)
        XCTAssertEqual(queue.messages.map(\.suppressOutputApplication), [false, true])
        XCTAssertEqual(queue.evictedOutputFrames, 1)
        XCTAssertFalse(
            queue.messages.contains { message in
                guard message.isOutput else { return false }
                return message.data.count == 50 && message.data[message.data.startIndex + 8] == 1
            },
            "the seq-1 output frame is the one shed"
        )

        XCTAssertFalse(queue.takeOutputRecoverySignalIfDrained())
        while queue.popFirst() != nil {}
        XCTAssertTrue(queue.takeOutputRecoverySignalIfDrained())
        XCTAssertFalse(queue.takeOutputRecoverySignalIfDrained())
    }

    func testSendWithoutSocketReturnsFalse() {
        let transport = RemoteTransport()
        XCTAssertFalse(transport.isOpen)
        XCTAssertFalse(transport.send(Data([1, 2, 3])))
    }

    func testCloseInvalidatesGenerationAndIsIdempotent() {
        let transport = RemoteTransport()
        let g0 = transport.generation
        transport.close()
        let g1 = transport.generation
        XCTAssertGreaterThan(g1, g0, "close must invalidate the generation")
        transport.close()
        XCTAssertGreaterThan(transport.generation, g1)
        XCTAssertFalse(transport.isOpen)
    }
}

/// Regression coverage for the rich terminal renderer's viewport declaration.
///
/// The renderer used to gate its viewport declaration behind
/// `renderState != nil`. The store only publishes a `renderState` after it has
/// been told the viewport, and the viewport can only be learned from a
/// laid-out view — so the renderer could never start. Because `.replay` mode
/// deliberately does not feed the plain-text output store, the text fallback
/// then showed a permanently empty terminal.
///
/// These lock in the arithmetic half of the fix; the wiring itself is covered
/// by the always-mounted declaration in `RemoteTerminalRendererView`, which
/// cannot be host-tested (the rendering stack links the Rust terminal FFI).
final class RemoteTerminalViewportGeometryTests: XCTestCase {
    private let cell = CGSize(width: 8, height: 18)

    func testGridFitsWholeCells() {
        let size = RemoteTerminalViewportGeometry.gridSize(
            available: CGSize(width: 81, height: 37),
            cell: cell
        )
        XCTAssertEqual(size?.cols, 10, "81pt / 8pt is 10 whole columns, not 10.125")
        XCTAssertEqual(size?.rows, 2, "37pt / 18pt is 2 whole rows, not 2.05")
    }

    func testDegenerateAvailableSizeDeclaresNothing() {
        // A zero size means "not laid out yet" and must be distinguishable from
        // a real 1x1 grid, otherwise the first layout pass would pin the store
        // to a 1-column viewport.
        XCTAssertNil(RemoteTerminalViewportGeometry.gridSize(available: .zero, cell: cell))
        XCTAssertNil(
            RemoteTerminalViewportGeometry.gridSize(
                available: CGSize(width: -10, height: 40),
                cell: cell
            )
        )
    }

    func testSubCellViewportStillDeclaresOneColumnAndRow() {
        let size = RemoteTerminalViewportGeometry.gridSize(
            available: CGSize(width: 3, height: 4),
            cell: cell
        )
        XCTAssertEqual(size?.cols, 1)
        XCTAssertEqual(size?.rows, 1)
    }

    func testDegenerateCellSizeDeclaresNothing() {
        XCTAssertNil(
            RemoteTerminalViewportGeometry.gridSize(
                available: CGSize(width: 100, height: 100),
                cell: .zero
            )
        )
    }

    func testLargerViewportYieldsLargerGrid() {
        let small = RemoteTerminalViewportGeometry.gridSize(
            available: CGSize(width: 100, height: 100),
            cell: cell
        )
        let large = RemoteTerminalViewportGeometry.gridSize(
            available: CGSize(width: 200, height: 200),
            cell: cell
        )
        XCTAssertEqual(small?.cols, 12)
        XCTAssertEqual(small?.rows, 5)
        XCTAssertEqual(large?.cols, 25)
        XCTAssertEqual(large?.rows, 11)
    }

    func testWideLegacyAlternateScreenPansAtConfiguredFontSize() {
        let contentSize = RemoteTerminalViewportGeometry.alternateScreenContentSize(
            cols: 120, rows: 80, cell: cell, viewport: CGSize(width: 390, height: 500)
        )
        XCTAssertEqual(contentSize, CGSize(width: 960, height: 1440))
    }

    func testPhoneSizedAlternateScreenFitsWithoutScalingOrPanning() throws {
        let viewport = CGSize(width: 390, height: 500)
        let grid = try XCTUnwrap(RemoteTerminalViewportGeometry.gridSize(available: viewport, cell: cell))
        XCTAssertEqual(grid.cols, 48)
        XCTAssertEqual(grid.rows, 27)
        XCTAssertEqual(RemoteTerminalViewportGeometry.alternateScreenContentSize(
            cols: grid.cols, rows: grid.rows, cell: cell, viewport: viewport
        ), viewport)
    }
}

/// The engine ingests at the Mac's PTY width so wide TUI output is not
/// hard-wrapped (which is what scrambled every logical line), and the canvas
/// re-wraps that source grid down to phone-width rows for display. These lock
/// in both halves of that mapping.
/// The engine returns a flat cell array plus one start offset per folded row. A
/// wrong mapping paints the wrong cells on a row rather than failing visibly, so
/// it is pinned here rather than trusted.
final class RemoteTerminalDisplayRowMapTests: XCTestCase {
    func testRowsMapToContiguousNonOverlappingSlices() {
        let offsets: [UInt32] = [0, 3, 3, 7, 10]
        let cellCount = 10
        XCTAssertEqual(RemoteTerminalDisplayRowMap.range(row: 0, offsets: offsets, cellCount: cellCount), 0 ..< 3)
        // A trimmed blank row is emitted as an empty slice, not skipped.
        XCTAssertEqual(RemoteTerminalDisplayRowMap.range(row: 1, offsets: offsets, cellCount: cellCount), 3 ..< 3)
        XCTAssertEqual(RemoteTerminalDisplayRowMap.range(row: 2, offsets: offsets, cellCount: cellCount), 3 ..< 7)
        XCTAssertEqual(RemoteTerminalDisplayRowMap.range(row: 3, offsets: offsets, cellCount: cellCount), 7 ..< 10)
    }

    func testEveryCellIsCoveredExactlyOnce() {
        let offsets: [UInt32] = [0, 3, 3, 7, 10]
        var covered = Set<Int>()
        for row in 0 ..< offsets.count - 1 {
            guard let range = RemoteTerminalDisplayRowMap.range(row: row, offsets: offsets, cellCount: 10) else {
                return XCTFail("row \(row) did not map")
            }
            covered.formUnion(range)
        }
        XCTAssertEqual(covered.count, 10, "the folded rows must partition the cell buffer")
    }

    func testOutOfRangeRowIsRejected() {
        let offsets: [UInt32] = [0, 3, 6]
        // The final entry is a sentinel, not a row.
        XCTAssertNil(RemoteTerminalDisplayRowMap.range(row: 2, offsets: offsets, cellCount: 6))
        XCTAssertNil(RemoteTerminalDisplayRowMap.range(row: -1, offsets: offsets, cellCount: 6))
        XCTAssertNil(RemoteTerminalDisplayRowMap.range(row: 0, offsets: [], cellCount: 6))
    }

    func testInconsistentOffsetsAreRejectedRatherThanReadOutOfBounds() {
        // Offsets that disagree with the cell count would otherwise index past
        // the end of the array and read whatever follows it in memory.
        XCTAssertNil(RemoteTerminalDisplayRowMap.range(row: 0, offsets: [0, 99], cellCount: 6))
        XCTAssertNil(RemoteTerminalDisplayRowMap.range(row: 0, offsets: [5, 2], cellCount: 6))
    }
}

final class RemoteTerminalWrapGeometryTests: XCTestCase {
    func testEngineIngestsAtSourceWidthNotPhoneWidth() {
        // 120 Mac columns into a 40-column engine is exactly the hard-wrap that
        // fragmented every line; the engine must be at least as wide as the source.
        let size = RemoteTerminalWrapGeometry.engineSize(sourceCols: 120, displayCols: 40, displayRows: 30)
        XCTAssertEqual(size.cols, 120)
        XCTAssertEqual(size.rows, 30, "rows stay phone-driven so screen height and scroll math match the display")
    }

    func testEngineFallsBackToPhoneWidthWhenSourceUnknown() {
        // Older Macs announce nothing; the phone width is then the best guess
        // and must not collapse the grid to zero.
        let size = RemoteTerminalWrapGeometry.engineSize(sourceCols: 0, displayCols: 40, displayRows: 30)
        XCTAssertEqual(size.cols, 40)
        XCTAssertEqual(size.rows, 30)
    }

    func testEngineNeverNarrowerThanEitherSide() {
        let narrow = RemoteTerminalWrapGeometry.engineSize(sourceCols: 20, displayCols: 60, displayRows: 10)
        XCTAssertEqual(narrow.cols, 60, "a wide phone must not be forced to ingest at the narrower source width")
        let degenerate = RemoteTerminalWrapGeometry.engineSize(sourceCols: 0, displayCols: 0, displayRows: 0)
        XCTAssertEqual(degenerate.cols, 1)
        XCTAssertEqual(degenerate.rows, 1)
    }

    func testChunksPerRowRoundsUp() {
        XCTAssertEqual(RemoteTerminalWrapGeometry.chunksPerRow(sourceCols: 120, displayCols: 40), 3)
        XCTAssertEqual(RemoteTerminalWrapGeometry.chunksPerRow(sourceCols: 100, displayCols: 40), 3)
        XCTAssertEqual(RemoteTerminalWrapGeometry.chunksPerRow(sourceCols: 80, displayCols: 40), 2)
        // Exact multiple must not gain a trailing empty chunk.
        XCTAssertEqual(RemoteTerminalWrapGeometry.chunksPerRow(sourceCols: 40, displayCols: 40), 1)
    }

    func testChunksPerRowSurvivesDegenerateInput() {
        XCTAssertEqual(RemoteTerminalWrapGeometry.chunksPerRow(sourceCols: 0, displayCols: 40), 1)
        XCTAssertEqual(RemoteTerminalWrapGeometry.chunksPerRow(sourceCols: 120, displayCols: 0), 1)
    }

    func testDisplayRowsCoverEverySourceColumnExactlyOnce() {
        let sourceCols = 100
        let displayCols = 40
        let chunks = RemoteTerminalWrapGeometry.chunksPerRow(sourceCols: sourceCols, displayCols: displayCols)
        let displayRows = RemoteTerminalWrapGeometry.displayRowCount(sourceRows: 2, chunksPerRow: chunks)

        // No source column may be dropped by the final partial chunk, or the
        // tail of a long line silently disappears on the phone.
        var seen = Set<Int>()
        for displayRow in 0 ..< displayRows {
            let slice = try? XCTUnwrap(
                RemoteTerminalWrapGeometry.sourceSlice(
                    displayRow: displayRow,
                    sourceCols: sourceCols,
                    sourceRows: 2,
                    chunksPerRow: chunks,
                    displayCols: displayCols
                )
            )
            guard let slice else { continue }
            for col in slice.firstCol ..< (slice.firstCol + slice.colCount) {
                seen.insert(col)
            }
        }
        XCTAssertEqual(seen.count, sourceCols, "every source column must be painted on some display row")
        XCTAssertEqual(seen.min(), 0)
        XCTAssertEqual(seen.max(), sourceCols - 1)
    }

    func testSourceSliceMapsChunksInOrderWithinARow() {
        let sourceCols = 100
        let displayCols = 40
        let chunks = RemoteTerminalWrapGeometry.chunksPerRow(sourceCols: sourceCols, displayCols: displayCols)
        let sourceRows = 3

        for row in 0 ..< sourceRows {
            var expectedFirstCol = 0
            for displayRow in row * chunks ..< (row + 1) * chunks {
                let slice = RemoteTerminalWrapGeometry.sourceSlice(
                    displayRow: displayRow,
                    sourceCols: sourceCols,
                    sourceRows: sourceRows,
                    chunksPerRow: chunks,
                    displayCols: displayCols
                )
                XCTAssertEqual(slice?.sourceRow, row)
                XCTAssertEqual(slice?.firstCol, expectedFirstCol)
                expectedFirstCol += slice?.colCount ?? 0
            }
            XCTAssertEqual(expectedFirstCol, sourceCols, "row \(row) must be fully covered across its chunks")
        }
    }

    func testFinalChunkIsClampedToRemainingColumns() {
        // 100 source columns over 3 chunks of 40 leaves a 20-wide tail.
        let slice = RemoteTerminalWrapGeometry.sourceSlice(
            displayRow: 2,
            sourceCols: 100,
            sourceRows: 1,
            chunksPerRow: 3,
            displayCols: 40
        )
        XCTAssertEqual(slice?.firstCol, 80)
        XCTAssertEqual(slice?.colCount, 20, "the tail chunk must not read past the end of the row")
    }

    func testDisplayRowCountIsZeroSafe() {
        XCTAssertEqual(RemoteTerminalWrapGeometry.displayRowCount(sourceRows: 0, chunksPerRow: 3), 0)
        XCTAssertEqual(RemoteTerminalWrapGeometry.displayRowCount(sourceRows: 2, chunksPerRow: 0), 2)
    }

    func testOutOfRangeDisplayRowIsRejected() {
        XCTAssertNil(
            RemoteTerminalWrapGeometry.sourceSlice(
                displayRow: 3,
                sourceCols: 100,
                sourceRows: 1,
                chunksPerRow: 3,
                displayCols: 40
            ),
            "a display row past the last source row must not index into stale cells"
        )
        XCTAssertNil(
            RemoteTerminalWrapGeometry.sourceSlice(
                displayRow: -1,
                sourceCols: 100,
                sourceRows: 4,
                chunksPerRow: 3,
                displayCols: 40
            )
        )
    }
}

/// A lock-screen Allow/Deny can be delivered on a cold launch, before the
/// WebSocket has connected and before `/pending` has populated the approval
/// list. Dropping it there left the request looking untouched with the Mac's
/// agent still blocked, so the decision is deferred until the request is known.
@MainActor
final class DeferredDecisionLedgerTests: XCTestCase {
    func testEmptyLedgerYieldsNothing() {
        let ledger = DeferredDecisionLedger()
        XCTAssertTrue(ledger.isEmpty)
        XCTAssertTrue(ledger.takeReady(knownRequestIDs: ["r1"]).isEmpty)
    }

    func testDecisionForUnknownRequestIsHeld() {
        let ledger = DeferredDecisionLedger()
        ledger.record(requestID: "r1", approved: true)
        XCTAssertFalse(ledger.isEmpty)
        // A list that does not contain the request must not consume it.
        XCTAssertTrue(ledger.takeReady(knownRequestIDs: ["other"]).isEmpty)
        XCTAssertEqual(ledger.count, 1)
    }

    func testDecisionIsReleasedOnceRequestIsKnown() {
        let ledger = DeferredDecisionLedger()
        ledger.record(requestID: "r1", approved: true)
        ledger.record(requestID: "r2", approved: false)

        let ready = ledger.takeReady(knownRequestIDs: ["r1", "unrelated"])
        XCTAssertEqual(ready.count, 1)
        XCTAssertEqual(ready.first?.requestID, "r1")
        XCTAssertEqual(ready.first?.approved, true)
        // r2 is still unknown, so it stays deferred.
        XCTAssertEqual(ledger.count, 1)
    }

    func testNewestDecisionForTheSameRequestWins() {
        let ledger = DeferredDecisionLedger()
        ledger.record(requestID: "r1", approved: true)
        ledger.record(requestID: "r1", approved: false)
        let ready = ledger.takeReady(knownRequestIDs: ["r1"])
        XCTAssertEqual(ready.count, 1)
        XCTAssertEqual(ready.first?.approved, false)
    }

    func testReleasedDecisionsAreNotReturnedTwice() {
        let ledger = DeferredDecisionLedger()
        ledger.record(requestID: "r1", approved: true)
        XCTAssertEqual(ledger.takeReady(knownRequestIDs: ["r1"]).count, 1)
        XCTAssertTrue(ledger.takeReady(knownRequestIDs: ["r1"]).isEmpty)
        XCTAssertTrue(ledger.isEmpty)
    }

    func testLedgerIsBoundedAndEvictsOldestFirst() {
        let ledger = DeferredDecisionLedger(capacity: 3)
        for index in 0 ..< 5 {
            ledger.record(requestID: "r\(index)", approved: true)
        }
        XCTAssertEqual(ledger.count, 3)
        XCTAssertEqual(ledger.requestIDs, ["r2", "r3", "r4"])
        // The two oldest are gone; the newest three are still deliverable.
        let ready = ledger.takeReady(knownRequestIDs: ["r0", "r1", "r2", "r3", "r4"])
        XCTAssertEqual(Set(ready.map(\.requestID)), ["r2", "r3", "r4"])
    }

    func testOverwritingARequestDoesNotConsumeCapacity() {
        let ledger = DeferredDecisionLedger(capacity: 2)
        ledger.record(requestID: "r1", approved: true)
        ledger.record(requestID: "r1", approved: false)
        ledger.record(requestID: "r2", approved: true)
        XCTAssertEqual(ledger.count, 2)
        XCTAssertEqual(ledger.requestIDs, ["r1", "r2"])
    }

    func testResetDiscardsEverything() {
        let ledger = DeferredDecisionLedger()
        ledger.record(requestID: "r1", approved: true)
        ledger.reset()
        XCTAssertTrue(ledger.isEmpty)
        XCTAssertTrue(ledger.takeReady(knownRequestIDs: ["r1"]).isEmpty)
    }
}

/// The receive queue's byte budget used to be advisory only: grids were shed
/// first, but once they were gone nothing was ever removed, so a `cat` of a
/// large file (or a relay replaying captured output) grew `bufferedBytes`
/// without limit until the process was jetsammed.
@MainActor
final class RemoteInboundQueueEvictionTests: XCTestCase {
    private func outputFrame(bytes: Int) -> Data {
        var data = Data([1 /* RemoteFrame version */, RemoteFrameType.output.rawValue, 0, 0])
        data.append(contentsOf: [UInt8](repeating: 0x41, count: bytes))
        return data
    }

    private func controlFrame(bytes: Int) -> Data {
        var data = Data([1 /* RemoteFrame version */, RemoteFrameType.ping.rawValue, 0, 0])
        data.append(contentsOf: [UInt8](repeating: 0x42, count: bytes))
        return data
    }

    func testOutputFramesAreEvictedOnceOverBudget() {
        var queue = RemoteInboundMessageQueue(maxBufferedBytes: 4_096)
        for _ in 0 ..< 40 {
            queue.enqueue(data: outputFrame(bytes: 1_024), generation: 1)
        }
        XCTAssertLessThanOrEqual(
            queue.bufferedBytes, 4_096 + 1_024,
            "output frames must be evicted, not merely marked suppressed"
        )
        XCTAssertGreaterThan(queue.evictedOutputFrames, 0)
    }

    func testControlFramesAreNeverEvicted() {
        var queue = RemoteInboundMessageQueue(maxBufferedBytes: 4_096)
        for _ in 0 ..< 20 {
            queue.enqueue(data: controlFrame(bytes: 1_024), generation: 1)
        }
        // Control frames have no checkpoint equivalent, so they must survive
        // even when that means the budget is exceeded.
        XCTAssertEqual(queue.messages.count, 20)
        XCTAssertEqual(queue.evictedOutputFrames, 0)
    }

    func testEvictionOnlyTargetsAlreadySuppressedOutput() {
        // 1_024 payload bytes + a 4-byte header is 1_028 per frame, so three
        // frames (3_084) stay under the 4_096 budget and nothing is shed.
        var queue = RemoteInboundMessageQueue(maxBufferedBytes: 4_096)
        for _ in 0 ..< 3 {
            queue.enqueue(data: outputFrame(bytes: 1_024), generation: 1)
        }
        XCTAssertEqual(queue.evictedOutputFrames, 0)
        XCTAssertEqual(queue.messages.count, 3)

        // The frame that crosses the budget suppresses every queued output
        // frame and then sheds the oldest until the queue is back under it.
        queue.enqueue(data: outputFrame(bytes: 1_024), generation: 1)
        XCTAssertGreaterThan(queue.evictedOutputFrames, 0)
        XCTAssertLessThanOrEqual(queue.bufferedBytes, 4_096)
        // Only output was shed, and every survivor is a frame the queue is
        // still holding for a reason: an in-flight recovery, or a control event.
        // The newest output frame stays queued but suppressed -- its visual
        // application is what the checkpoint recovers.
        XCTAssertTrue(queue.messages.allSatisfy(\.isOutput))
    }

    func testShedCountsAreSnapshottedAndReset() {
        var queue = RemoteInboundMessageQueue(maxBufferedBytes: 2_048)
        for _ in 0 ..< 20 {
            queue.enqueue(data: outputFrame(bytes: 1_024), generation: 1)
        }
        let first = queue.takeShedCounts()
        XCTAssertGreaterThan(first.evictedOutput, 0)
        XCTAssertEqual(queue.takeShedCounts(), QueueShedCounts.none)
    }

    func testRemoveAllResetsEvictionCounters() {
        var queue = RemoteInboundMessageQueue(maxBufferedBytes: 2_048)
        for _ in 0 ..< 20 {
            queue.enqueue(data: outputFrame(bytes: 1_024), generation: 1)
        }
        queue.removeAll()
        XCTAssertEqual(queue.evictedOutputFrames, 0)
        XCTAssertEqual(queue.bufferedBytes, 0)
        XCTAssertEqual(queue.takeShedCounts(), QueueShedCounts.none)
    }
}

final class RemotePairingStoreDeviceKeyTests: XCTestCase {
    func testStoredKeyIsReused() {
        let stored = Curve25519.KeyAgreement.PrivateKey().rawRepresentation
        XCTAssertEqual(RemotePairingStore.deviceKeyDecision(for: .found(stored)), .use(stored))
    }

    func testMissingOrCorruptKeyIsMinted() {
        XCTAssertEqual(RemotePairingStore.deviceKeyDecision(for: .notFound), .mint)
        XCTAssertEqual(RemotePairingStore.deviceKeyDecision(for: .found(Data([1, 2, 3]))), .mint)
    }

    func testLockedKeychainNeverMintsAReplacementIdentity() {
        XCTAssertEqual(
            RemotePairingStore.deviceKeyDecision(for: .unavailable(errSecInteractionNotAllowed)),
            .retryLater
        )
    }
}

final class DeferredLiveActivityTests: XCTestCase {
    func testOnlyTheCurrentLiveTaskCanResumeBeforeItsStaleDate() {
        let now = Date(timeIntervalSince1970: 1234)
        let pending = DeferredLiveActivity(activityID: "one", staleDate: now.addingTimeInterval(120))
        for status in [RemoteActivityStatus.running, .approvalRequired, .waitingInput] {
            XCTAssertTrue(pending.canResume(id: "one", status: status, now: now))
            XCTAssertFalse(pending.canResume(id: "two", status: status, now: now))
            XCTAssertFalse(pending.canResume(id: "one", status: status, now: pending.staleDate))
        }
        for status in [RemoteActivityStatus.idle, .completed, .failed] {
            XCTAssertFalse(pending.canResume(id: "one", status: status, now: now))
        }
    }
}

final class RemoteLiveActivityPolicyTests: XCTestCase {
    func testStaleActivityIsUpdatedInPlaceInsteadOfDuplicated() {
        XCTAssertTrue(RemoteLiveActivityPolicy.acceptsUpdates(.active))
        XCTAssertTrue(RemoteLiveActivityPolicy.acceptsUpdates(.stale))
        XCTAssertFalse(RemoteLiveActivityPolicy.acceptsUpdates(.ended))
        XCTAssertFalse(RemoteLiveActivityPolicy.acceptsUpdates(.dismissed))
    }
}

final class ApprovalsNavigationRequestTests: XCTestCase {
    func testTargetsMatchTheApprovalsDeckPageIDs() {
        XCTAssertEqual(ApprovalsNavigationRequest.approval(requestID: "r1").decisionID, "approval:r1")
        XCTAssertEqual(ApprovalsNavigationRequest.prompt(promptID: "p1").decisionID, "prompt:p1")
        XCTAssertNil(ApprovalsNavigationRequest.queue().decisionID)
    }

    func testRepeatedRequestsAreDistinctSoEachTapNavigates() {
        XCTAssertNotEqual(
            ApprovalsNavigationRequest.approval(requestID: "r1"),
            ApprovalsNavigationRequest.approval(requestID: "r1")
        )
    }
}

final class PairingPayloadValidatorTests: XCTestCase {
    /// 2026-10-23T12:00:00Z
    private let now = Date(timeIntervalSince1970: 1_792_756_800)

    private func payload(expiresAt: String) -> String {
        let secret = Data(repeating: 7, count: 32).base64EncodedString()
            .replacingOccurrences(of: "+", with: "-")
            .replacingOccurrences(of: "/", with: "_")
            .replacingOccurrences(of: "=", with: "")
        return """
        {"relay_url":"wss://relay.example","device_id":"device-1","mac_pub":"AAAA",\
        "pairing_code":"123456","expires_at":"\(expiresAt)",\
        "relay_secret":"\(secret)","relay_key_id":"key1"}
        """
    }

    func testTypedDecodeRejectsIncompletePairingFields() {
        let valid = payload(expiresAt: "2026-10-23T12:10:00Z")
        for (original, replacement, hint) in [
            (#""device_id":"device-1","#, "", "device ID"),
            (#""device-1""#, "null", "device ID"),
            (#""123456""#, "123456", "pairing code"),
            ("AAAA", "  ", "Mac key"),
            ("wss://relay.example", "wss:///connect", "Relay URL")
        ] {
            let code = valid.replacingOccurrences(of: original, with: replacement)
            guard case let .failure(message) = PairingPayloadValidator.validate(code, now: now) else {
                return XCTFail("Expected failure for \(hint)")
            }
            XCTAssertTrue(message.contains(hint))
        }
    }

    func testFreshPayloadIsAccepted() {
        guard case .success = PairingPayloadValidator.validate(payload(expiresAt: "2026-10-23T12:10:00Z"), now: now) else {
            return XCTFail("a fresh, provisioned payload must validate")
        }
    }

    func testExpiredPayloadIsRejected() {
        guard case let .failure(message) = PairingPayloadValidator.validate(payload(expiresAt: "2026-10-23T11:00:00Z"), now: now) else {
            return XCTFail("an expired payload must not validate")
        }
        XCTAssertTrue(message.contains("expired"))
    }

    func testUnreadableExpiryFailsClosed() {
        guard case let .failure(message) = PairingPayloadValidator.validate(payload(expiresAt: "next tuesday"), now: now) else {
            return XCTFail("an unparseable expiry must not validate")
        }
        XCTAssertTrue(message.contains("expiry couldn't be read"))
    }
}

final class RemoteTerminalDraftsTests: XCTestCase {
    func testDraftsRemainBoundToTheirTerminalWhenAnotherSendCompletes() {
        var drafts = RemoteTerminalDrafts()
        drafts[1].draft = "first"
        drafts[2].draft = "second"
        let id = UUID()
        XCTAssertEqual(drafts[1].begin(id: id), "first")
        XCTAssertTrue(drafts[2].canSubmit)
        XCTAssertTrue(drafts[1].resolve(id: id, outcome: .transportCompleted))
        XCTAssertTrue(drafts[1].isEmpty)
        XCTAssertEqual(drafts[2].draft, "second")
    }
}

final class TelemetryRetryBufferTests: XCTestCase {
    func testEvictionAndPairingResetKeepOnlyCurrentRetries() {
        var queue = TelemetryRetryBuffer(maxEvents: 2)
        func event(_ peer: String) -> RemoteClientTelemetryEvent {
            RemoteClientTelemetryEvent(deviceID: peer, appVersion: "1", eventType: .connectRequested)
        }
        queue.append(event("first"), attempts: 2)
        queue.append(event("first"), attempts: 1)
        queue.append(event("first"), attempts: 0)
        XCTAssertEqual(queue.drain().map { $0.1 }, [1, 0])
        queue.append(event("first"), attempts: 2)
        queue.removeAll()
        XCTAssertTrue(queue.isEmpty)
        queue.append(event("second"), attempts: 0)
        let batch = queue.drain()
        XCTAssertEqual(batch.compactMap { $0.0.deviceID }, ["second"])
        XCTAssertEqual(batch.map { $0.1 }, [0])
        XCTAssertTrue(queue.drain().isEmpty)
    }
}
