import XCTest
@testable import Chau7Core

/// Golden-fixture round-trip tests for the shared wire payloads.
///
/// The fixtures under `services/chau7-remote/docs/fixtures/` are the
/// language-neutral contract: this suite proves the Swift types decode them
/// and re-encode without loss, and `internal/agent/fixtures_test.go` proves
/// the same for the Go mirrors. A payload change that breaks either side
/// fails one of the two suites instead of shipping silent drift.
final class RemoteWirePayloadFixtureTests: XCTestCase {

    private static let fixturesURL = // <repo>/apps/chau7-ios/Chau7Core/Tests/Chau7CoreTests/Remote/ThisFile.swift → <repo>
        URL(fileURLWithPath: #filePath)
        .deletingLastPathComponent() // ThisFile.swift
        .deletingLastPathComponent() // Remote
        .deletingLastPathComponent() // Chau7CoreTests
        .deletingLastPathComponent() // Tests
        .deletingLastPathComponent() // Chau7Core
        .deletingLastPathComponent() // chau7-ios
        .deletingLastPathComponent() // apps
        .appendingPathComponent("services/chau7-remote/docs/fixtures")

    private func fixtureData(_ name: String) throws -> Data {
        try Data(contentsOf: Self.fixturesURL.appendingPathComponent(name))
    }

    /// Decode → encode → decode; assert value equality and semantic JSON
    /// equality with the fixture (key order ignored, absent optionals stay
    /// absent).
    private func assertRoundTrip<T: Codable & Equatable>(
        _ type: T.Type,
        fixture: String,
        file: StaticString = #filePath,
        line: UInt = #line
    ) throws {
        let data = try fixtureData(fixture)
        let decoder = JSONDecoder()
        let encoder = JSONEncoder()

        let decoded = try decoder.decode(T.self, from: data)
        let reencoded = try encoder.encode(decoded)
        let redecoded = try decoder.decode(T.self, from: reencoded)
        XCTAssertEqual(decoded, redecoded, "value round-trip drifted for \(fixture)", file: file, line: line)

        let originalObject = try JSONSerialization.jsonObject(with: data) as? NSDictionary
        let reencodedObject = try JSONSerialization.jsonObject(with: reencoded) as? NSDictionary
        XCTAssertEqual(
            reencodedObject, originalObject,
            "JSON round-trip drifted for \(fixture)", file: file, line: line
        )
    }

    func testApprovalRequestFixture() throws {
        try assertRoundTrip(ApprovalRequestPayload.self, fixture: "approval_request.json")
    }

    func testApprovalResponseFixture() throws {
        try assertRoundTrip(ApprovalResponsePayload.self, fixture: "approval_response.json")
    }

    func testClientStateFixture() throws {
        try assertRoundTrip(RemoteClientStatePayload.self, fixture: "client_state.json")
    }

    func testTerminalViewportUsesBoundedCellDimensions() throws {
        let viewport = RemoteTerminalViewport(cols: 42, rows: 26)
        let encoded = try JSONEncoder().encode(viewport)
        let fields = try XCTUnwrap(JSONSerialization.jsonObject(with: encoded) as? [String: Int])
        XCTAssertEqual(fields, ["cols": 42, "rows": 26])
        XCTAssertEqual(RemoteTerminalViewport(cols: 1, rows: 900), .init(cols: 20, rows: 160))
        XCTAssertEqual(RemoteFrameType.terminalViewport.rawValue, 0x29)
    }

    func testTabListFixture() throws {
        try assertRoundTrip(RemoteTabListPayload.self, fixture: "tab_list.json")
    }

    func testTabSwitchFixture() throws {
        try assertRoundTrip(RemoteTabSwitchPayload.self, fixture: "tab_switch.json")
    }

    func testPendingStateFixture() throws {
        try assertRoundTrip(RemotePendingStatePayload.self, fixture: "pending_state.json")
    }

    func testPendingFixtureSupportsArbitrationAndExactMultiSelectPane() throws {
        let payload = try JSONDecoder().decode(RemotePendingStatePayload.self, from: fixtureData("pending_state.json"))
        var reconciler = PendingStateReconciler()
        XCTAssertTrue(reconciler.admitSnapshot(epoch: payload.sessionEpoch, version: payload.stateVersion))
        XCTAssertFalse(reconciler.admitSnapshot(epoch: payload.sessionEpoch, version: 41))
        let prompt = try XCTUnwrap(payload.interactivePrompts.first)
        let pane = try XCTUnwrap(prompt.paneID)
        XCTAssertEqual(prompt.isMultiSelect, true)
        XCTAssertEqual(prompt.detectedAt.timeIntervalSinceReferenceDate, 804_600_000)
        let toggle = RemotePromptResponse(promptID: prompt.id, paneID: pane, action: .toggle, optionID: "yes")
        XCTAssertEqual(toggle.responseText(for: prompt, tabID: prompt.tabID, availablePaneIDs: [pane]), "y")
        XCTAssertNil(toggle.responseText(for: prompt, tabID: prompt.tabID, availablePaneIDs: [UUID()]))
        let submit = RemotePromptResponse(promptID: prompt.id, paneID: pane, action: .submit)
        XCTAssertEqual(submit.responseText(for: prompt, tabID: prompt.tabID, availablePaneIDs: [pane]), "\r")
        XCTAssertEqual(payload.approvals.first?.severity, "destructive")
        XCTAssertEqual(payload.approvals.first?.spineSeq, 41)
    }

    func testRemoteErrorFixture() throws {
        try assertRoundTrip(RemoteErrorPayload.self, fixture: "remote_error.json")
    }

    func testHelloFixture() throws {
        try assertRoundTrip(RemoteHelloPayload.self, fixture: "hello.json")
    }

    func testPairRequestFixture() throws {
        try assertRoundTrip(RemotePairRequestPayload.self, fixture: "pair_request.json")
    }

    /// The fixtures are the vector shared with the Go agent: the same QR and
    /// iOS key must give the same proof on both sides.
    func testPairRequestProofMatchesTheSharedFixtures() throws {
        let pairing = try JSONDecoder().decode(RemotePairingPayload.self, from: fixtureData("pairing_info.json"))
        let expected = try JSONDecoder().decode(RemotePairRequestPayload.self, from: fixtureData("pair_request.json"))
        let request = RemotePairRequestPayload(pairing: pairing, iosPub: expected.iosPub, iosName: expected.iosName)
        XCTAssertEqual(request, expected)
        XCTAssertNil(request.pairingCode, "the code must not cross the relay when a proof is available")
    }

    func testPairRequestFallsBackToTheCodeForAMacWithoutAPairingKey() {
        let pairing = RemotePairingPayload(relayURL: "wss://r", deviceID: "d", macPub: "m", pairingCode: "123456", expiresAt: "e")
        let request = RemotePairRequestPayload(pairing: pairing, iosPub: "p", iosName: "n")
        XCTAssertEqual(request.pairingCode, "123456")
        XCTAssertNil(request.pairingProof)
    }

    func testPairAcceptFixture() throws {
        try assertRoundTrip(RemotePairAcceptPayload.self, fixture: "pair_accept.json")
    }

    func testSessionReadyFixture() throws {
        try assertRoundTrip(RemoteSessionReadyPayload.self, fixture: "session_ready.json")
    }

    func testPairingInfoFixture() throws {
        try assertRoundTrip(RemotePairingPayload.self, fixture: "pairing_info.json")
    }

    func testNotificationEventFixture() throws {
        try assertRoundTrip(RemoteNotificationEventPayload.self, fixture: "notification_event.json")
    }

    // MARK: - Interop leniency

    func testApprovalRequestDecodesWithoutTimestamp() throws {
        // The Go agent's /pending re-encode historically omitted `timestamp`;
        // the shared type must stay decode-tolerant so a pending snapshot with
        // approvals never fails wholesale.
        let json = #"{"request_id":"r","command":"c","flagged_command":"c"}"#
        let payload = try JSONDecoder().decode(ApprovalRequestPayload.self, from: Data(json.utf8))
        XCTAssertEqual(payload.timestamp, "")
        XCTAssertEqual(payload.requestID, "r")
    }

    func testClientStateDecodesWithoutTerminalPresentation() throws {
        let json = #"{"app_state":"foreground","stream_mode":"full","notifications_authorized":false}"#
        let payload = try JSONDecoder().decode(RemoteClientStatePayload.self, from: Data(json.utf8))
        XCTAssertNil(payload.terminalPresentation)
        XCTAssertNil(payload.supportsOutputTiming)
    }

    func testTabDescriptorDecodesWithoutMCPFlag() throws {
        let json = #"{"tab_id":1,"title":"t","is_active":true}"#
        let tab = try JSONDecoder().decode(RemoteTabDescriptor.self, from: Data(json.utf8))
        XCTAssertFalse(tab.isMCPControlled)
    }

    func testKeyInputFixture() throws {
        try assertRoundTrip(RemoteKeyInputPayload.self, fixture: "key_input.json")
    }

    func testTabListDecodesWithoutCapabilities() throws {
        // Payloads from older Macs omit `capabilities` — clients must read nil.
        let json = #"{"tabs":[{"tab_id":1,"title":"t","is_active":true}]}"#
        let payload = try JSONDecoder().decode(RemoteTabListPayload.self, from: Data(json.utf8))
        XCTAssertNil(payload.capabilities)
    }

    func testKeyInputModifiersOmittedWhenEmpty() throws {
        // omitempty parity with the Go convention: [] encodes as absent.
        let payload = RemoteKeyInputPayload(keys: [.init(key: "enter", modifiers: [])])
        let encoded = try JSONEncoder().encode(payload)
        let object = try XCTUnwrap(JSONSerialization.jsonObject(with: encoded) as? [String: Any])
        let keys = try XCTUnwrap(object["keys"] as? [[String: Any]])
        XCTAssertNil(keys.first?["modifiers"])
    }
}
