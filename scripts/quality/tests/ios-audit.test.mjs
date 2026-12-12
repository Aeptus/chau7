import assert from "node:assert/strict";
import test from "node:test";
import { audit, readInputs } from "../../../apps/chau7-ios/Scripts/audit.mjs";
import { gates } from "../registry.mjs";

const inputs = readInputs();
function check(source, overrides = {}) {
  return audit({ images: [], resources: {}, project: "", sources: { "Chau7RemoteApp/Other.swift": 'let status = "abandoned"', "Chau7RemoteApp/Fixture.swift": source }, ...overrides });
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
