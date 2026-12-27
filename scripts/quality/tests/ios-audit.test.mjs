import assert from "node:assert/strict";
import test from "node:test";
import { audit, readInputs } from "../../../apps/chau7-ios/Scripts/audit.mjs";
import { auditTransit, readTransit } from "../../../apps/chau7-ios/Scripts/audit-transit.mjs";
import { gates } from "../registry.mjs";

const inputs = readInputs();
function check(source, overrides = {}) {
  return audit({ images: [], resources: {}, project: "", sources: { "Chau7RemoteApp/Other.swift": 'let status = "abandoned"', "Chau7RemoteApp/FixtureView.swift": source }, ...overrides });
}

test("iOS audit runs before native work in affected and full CI", () => {
  const gate = gates.find(candidate => candidate.id === "ios-audit");
  assert.equal(gate.wave, "static");
  for (const mode of ["prepush", "prepush-full"]) assert.ok(gate.modes.includes(mode));
  assert.ok(gate.applies({ changedFiles: ["apps/chau7-ios/Chau7RemoteWidget/View.swift"] }));
  assert.deepEqual(audit(inputs), []);
});

test("inserting another suite must not take the transport actor annotation", () => {
  const file = "Chau7RemoteAppTests/RemoteClientCollaboratorTests.swift";
  const suite = "final class RemoteTransportTests: XCTestCase {}";
  const inspect = text => check("", { sources: { [file]: text } });
  assert.deepEqual(inspect("@MainActor\n" + suite), []);
  const misplaced = "@MainActor\nfinal class NewTests: XCTestCase {}\n" + suite;
  assert.match(inspect(misplaced).join(), /keep RemoteTransportTests on the main actor/);
});

test("keep terminal editing local and available during a send", () => {
  const panel = "Chau7RemoteApp/TerminalInputPanel.swift";
  const editor = "Chau7RemoteApp/RemoteTerminalComposer.swift";
  const failures = check("", { sources: {
    [panel]: "RemoteTerminalComposer(text: binding\n).disabled(submission.isPending)\nPasteButton(payloadType: String.self)",
    [editor]: "func textViewDidChange() { client.sendInput(text) }",
  } }).join();
  assert.match(failures, /keep native editing local/);
  assert.match(failures, /keep the draft editable/);
  assert.match(failures, /use native paste/);
  assert.deepEqual(check("", { sources: {
    [panel]: "RemoteTerminalComposer(text: binding\n)\nButton(action: submit).disabled(submission.isPending)",
    [editor]: "parent.text = textView.text",
  } }), []);
});

test("terminal holds must capture the command and revalidate it at dispatch", () => {
  const panel = "Chau7RemoteApp/TerminalInputPanel.swift";
  const valid = inputs.sources[panel];
  const inspect = code => check("", { sources: {
    [panel]: code, "Chau7RemoteApp/Host.swift": "let editor = TerminalInputPanel()",
  } });
  assert.deepEqual(inspect(valid), []);
  for (const unsafe of [
    valid.replace("hold.begin(intent)", ""),
    valid.replace("hold.finish(for: intent)", "Optional(intent)"),
    valid.replace("onFire(held)", "onFire(intent)"),
    valid.replaceAll("intent == inputIntent, ", ""),
  ]) assert.match(inspect(unsafe).join(), /pin terminal input/);
});

test("reject dead UI, stale recovery text and orphan assets but keep generated images and framework callbacks", () => {
  assert.deepEqual(check("func metadataOutput() {}\nlet image = Image(.activityLogo)", { images: ["ActivityLogo"] }), []);
  assert.match(check("struct NeverShown: View {} // NeverShown()").join(), /unreferenced NeverShown/);
  assert.match(check("private func abandoned() {}").join(), /unreferenced abandoned/);
  assert.match(check("var isFinished: Bool { self == .done }").join(), /unreferenced isFinished/);
  assert.match(check('Text("Paste the pairing text instead.")').join(), /QR only/);
  assert.match(check("", { images: ["ForgottenAsset"] }).join(), /unused image/);
});

test("reject test dependencies, fixed SDK paths and oversized catalogs", () => {
  assert.match(check("import XCTest").join(), /test module/);
  assert.match(check("", { project: "/SDKs/iPhoneOS18.0.sdk/System/" }).join(), /SDKROOT/);
  assert.match(check("", { resources: { Chau7RemoteWidget: 20481 } }).join(), /catalog exceeds/);
});

test("UI boundaries reject unchecked decoding, environment reads and direct HTTP", () => {
  for (const source of ["let x = data as! String", "let x = try! decode()", "JSONSerialization.jsonObject(with: data)"]) {
    assert.match(check(source).join(), /typed decoding/);
  }
  assert.deepEqual(check("if let title = value as? String {}"), []);
  assert.match(check("ProcessInfo.processInfo.environment").join(), /launch configuration/);
  assert.match(check("URLSession.shared.data(for: request)").join(), /network access/);
  assert.match(check('let base = "https://example.test"').join(), /network access/);
});

test("UI lifecycle, task cancellation, render and failure rules", () => {
  assert.match(check("var isLoading = false\nvar isSuccess = false\nvar isError = false").join(), /enum/);
  assert.match(check("Task { await draft.submit() }").join(), /lock/);
  assert.match(check("try? await Task.sleep(for: delay)\ndismiss()").join(), /cancellation/);
  assert.match(check("catch { /* ignored */ }").join(), /unhandled/);
  assert.match(check("tabs.sorted(by: order)").join(), /rendering/);
  assert.deepEqual(check("try? await Task.sleep(for: delay)\nguard !Task.isCancelled else { return }"), []);
});

test("pairing, diagnostics and pending-state checks detect removed cleanup", () => {
  const sources = {};
  for (const [file, text] of Object.entries(inputs.sources)) {
    if (file.endsWith("/RemoteClient.swift")) {
      sources[file] = text.replace("approvalHistory.removeAll()", "")
        .replace("task.cancel()", "").replaceAll("guard isCurrentPendingStateFetch(fence)", "guard true");
    }
    if (file.endsWith("/DiagnosticsLog.swift")) {
      sources[file] = text.replaceAll("saveQueue.async", "Task") + "\nlet extra = ISO8601DateFormatter()";
    }
  }
  const failures = check("", { sources }).join();
  for (const message of ["approval history", "confirmation tasks", "stale pending", "formatter", "deletion"]) {
    assert.ok(failures.includes(message), message);
  }
});

test("reject private plist substitutions and a missing worker budget before any network calls", () => {
  assert.match(check("", { settings: ["$(REPORT_SIGNING_KEY)"] }).join(), /private build setting/);
  assert.deepEqual(check("@objc\nprivate func handleTap() {}", { settings: ["$(MARKETING_VERSION)"] }), []);
  assert.match(check("", { sources: { "Chau7RemoteApp/RemoteIssueService.swift": "enum RemoteIssueService {}" } }).join(), /body limit/);
});

test("iOS transit gate follows both peers and rejects drift before native tests", () => {
  const gate = gates.find(candidate => candidate.id === "ios-transit");
  assert.equal(gate.wave, "static");
  for (const file of [
    "apps/chau7-ios/Chau7RemoteApp/RemoteClient.swift",
    "apps/chau7-next/crates/chau7_next_core/src/telemetry/remote_client_event.rs",
    "apps/chau7-next/crates/chau7_next/src/remote/host.rs",
    "services/chau7-remote/internal/agent/agent.go",
  ]) assert.ok(gate.applies({ changedFiles: [file] }), file);

  const input = readTransit();
  assert.deepEqual(auditTransit(input), []);
  for (const [file, before, after, issue] of [
    ["rustEvents", "remote_state_fetched", "wrong_name", "missing iOS event remote_state_fetched"],
    ["swiftEvents", "case disconnected", "case newEvent", "missing iOS event newEvent"],
    ["goFrame", "FlagOutputTiming", "WrongFlag", "timing bit"],
    ["host", "supports_output_timing.unwrap_or(false)", "supports_output_timing.unwrap_or(true)", "negotiate"],
    ["activity", "applicationState == .active", "applicationState != .active", "defer Live Activity"],
    ["diagnostics", "markForegroundActive()", "return", "foreground marker"],
    ["agent", "defer ticker.Stop()", "", "heartbeat"],
    ["agent", 'lifecycleLog.Printf("session ready:', 'log.Printf("session ready:', "stderr"],
  ]) {
    const result = auditTransit({ ...input, [file]: input[file].replaceAll(before, after) });
    assert.ok(result.some(message => message.includes(issue)), issue);
  }
  // Old Mac-only event variants need not be emitted by today's client.
  assert.deepEqual(auditTransit({ ...input, swiftEvents: input.swiftEvents.replace("case disconnected", "") }), []);
});

test("core reachability follows the widget and excludes test-only cycles", () => {
  const sources = {
    "Chau7RemoteWidget/Activity.swift": "let state = Live()",
    "Chau7RemoteAppTests/LegacyTests.swift": "let legacy = Legacy()",
  };
  const core = {
    "Live.swift": "public struct Live { var payload: Payload }",
    "Payload.swift": "struct Payload {}",
    "Legacy.swift": "enum Legacy { static let state = Obsolete() }",
    "Obsolete.swift": "struct Obsolete { var x: Legacy }",
  };
  const failures = check("", { sources, core }).filter(item => item.includes("no app or widget"));
  assert.equal(failures.length, 2);
  assert.match(failures.join(), /Legacy.swift/);
  assert.match(failures.join(), /Obsolete.swift/);
});

test("terminal replay requires a bounded same-stream suffix", () => {
  const valid = readTransit();
  assert.deepEqual(auditTransit(valid), []);
  for (const token of ["200_000", "s.end.stream == cursor.stream", "checked_sub(cursor.offset)"]) {
    assert.match(auditTransit({ ...valid, replay: valid.replay.replace(token, "") }).join(), /bound replay/);
  }
});

test("offline terminal previews stay protected and read-only", () => {
  const valid = readTransit();
  for (const [file, token] of [
    ["client", "historyFile(for: oldValue).clear()"],
    ["client", "confirmedTerminalID == tabID"],
    ["history", "AES.GCM.seal("],
    ["history", ".completeFileProtection"],
    ["replay", "0x04"],
  ]) {
    assert.match(auditTransit({ ...valid, [file]: valid[file].replace(token, "") }).join(), /protect offline history/);
  }
});

test("test callers cannot keep an isolated view or a disconnected UI cycle alive", () => {
  const sources = {
    "Chau7RemoteApp/Home.swift": "@main\nstruct Home: App { var body: some Scene { WindowGroup { First() } } }",
    "Chau7RemoteApp/First.swift": "struct First: View { var body: some View { Second() } }",
    "Chau7RemoteApp/Second.swift": "struct Second: View { var body: some View { First() } }",
    "Chau7RemoteApp/Old.swift": "struct Old: View { var body: some View { EmptyView() } }",
    "Chau7RemoteAppTests/LegacyTests.swift": "let old = Old()\nlet first = First()",
  };
  assert.match(check("", { sources }).join(), /unreferenced Old/);
  delete sources["Chau7RemoteApp/Old.swift"];
  assert.deepEqual(check("", { sources }), []);
  delete sources["Chau7RemoteApp/Home.swift"];
  const failures = check("", { sources });
  assert.equal(failures.length, 2);
  for (const file of ["First", "Second"]) {
    assert.ok(failures.includes("Chau7RemoteApp/" + file + ".swift has no app or widget consumer"));
  }
});

test("a same-named Swift type and test-only lookup cannot mask a missing image consumer", () => {
  const images = ["ActivityLogo"];
  const sources = {
    "Chau7RemoteWidget/Activity.swift": "struct ActivityLogo {}",
    "Chau7RemoteAppTests/ActivityTests.swift": 'let logo = Image("ActivityLogo")',
  };
  assert.deepEqual(check("", { images, sources }), ["unused image ActivityLogo"]);
  for (const lookup of ['UIImage(named: "ActivityLogo")', "Image(.activityLogo)"]) {
    assert.deepEqual(check("let logo = " + lookup, { images }), []);
  }
});

test("telemetry retries cannot outlive queue eviction or a pairing change", () => {
  const file = "Chau7RemoteApp/RemoteClient.swift";
  const source = inputs.sources[file];
  for (const broken of [
    source.replace("telemetryBuffer.removeAll()", ""),
    source + "\nprivate var telemetrySendAttempts: [String: Int] = [:]",
  ]) {
    assert.match(audit({ ...inputs, sources: { ...inputs.sources, [file]: broken } }).join(), /bound telemetry/);
  }
});

test("Swift references survive URLs and interpolation but literal labels cannot keep views alive", () => {
  const sources = { "Chau7RemoteApp/Live.swift": "struct Live: View { var body: some View { EmptyView() } }" };
  for (const use of ['let url = "https://example.com"; let v = Live()', 'let text = "https://x/\\(describe(Live(), "ok"))"']) {
    assert.deepEqual(check("", { sources: { ...sources, "Chau7RemoteApp/App.swift": use } }), []);
  }
  for (const literal of ['"Live"', '"\\\\(Live())"', '#"Live"#']) {
    const failures = check("", { sources: { ...sources, "Chau7RemoteApp/App.swift": "let title = " + literal } });
    assert.match(failures.join(), /unreferenced Live/);
  }
  assert.match(check('private func label() {}\nlet text = "label"').join(), /unreferenced label/);
  assert.deepEqual(check('private func label() -> String { "ok" }\nlet text = "\\(label())"'), []);
});

test("exported SwiftPM APIs retain their dependencies without hiding internal orphans", () => {
  const core = {
    "API.swift": "public struct Exported { private let helper = Helper() }",
    "Helper.swift": "struct Helper {}",
    "Unused.swift": "/* public struct Example {} */\nstruct Unused {}",
  };
  assert.deepEqual(check('let label = "Unused"', { core }), ["Chau7Core/Unused.swift has no app or widget consumer"]);
});

test("the Xcode input list tracks every terminal source", () => {
  const { rustSources, rustInputs } = inputs;
  const fixture = { rustInputs, rustSources };
  assert.match(check("", { ...fixture, rustSources: [...rustSources, "new.rs"] }).join(), /Missing Rust build input .*new.rs/);
  assert.match(check("", { ...fixture, rustSources: rustSources.slice(1) }).join(), /Unexpected Rust build input/);
});

test("SwiftUI styles require a reachable consumer", () => {
  for (const kind of ["ButtonStyle", "PrimitiveButtonStyle"]) {
    const file = "Chau7RemoteApp/ActionStyle.swift";
    const style = "struct ActionStyle: " + kind + " {}";
    const sources = { [file]: style, "Chau7RemoteApp/Host.swift": "let hint = \"ActionStyle()\"" };
    assert.match(check("", { sources }).join(), /unreferenced ActionStyle/);
    sources["Chau7RemoteApp/Host.swift"] = "let control = action.buttonStyle(ActionStyle())";
    assert.deepEqual(check("", { sources }), []);
  }
});
