import assert from "node:assert/strict";
import test from "node:test";
import { audit, readInputs } from "../../../apps/chau7-ios/Scripts/audit.mjs";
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
