import assert from "node:assert/strict";
import test from "node:test";
import { audit, readSources } from "../../audit-non-app.mjs";
import { gates } from "../registry.mjs";

test("service checks run before tests in affected and full suites", () => {
  const gate = gates.find(candidate => candidate.id === "non-app-audit");
  assert.equal(gate.wave, "static");
  for (const mode of ["prepush", "prepush-full"]) assert.ok(gate.modes.includes(mode));
  for (const file of ["crates/chau7_optim/src/go_cmd.rs", "services/chau7-proxy/ipc.go", "scripts/quality/cache.mjs"]) {
    assert.ok(gate.applies({ changedFiles: [file] }));
  }
  assert.deepEqual(audit(readSources()), []);
});

test("shared inputs both trigger and invalidate the consuming worker", () => {
  const issues = gates.find(candidate => candidate.id === "issues-worker-build");
  const relay = gates.find(candidate => candidate.id === "relay-typecheck-test-build");
  for (const file of ["services/chau7-relay/src/auth.js", "services/chau7-relay/src/token.js"]) {
    assert.ok(issues.applies({ changedFiles: [file] }));
    assert.ok(issues.inputs.includes(file));
  }
  assert.ok(issues.inputs.includes("services/chau7-issues/test"));
  assert.ok(issues.modes.includes("prepush-full"));
  assert.ok(relay.inputs.includes("services/chau7-relay/wrangler.toml"));
  assert.ok(relay.applies({ changedFiles: ["services/chau7-remote/docs/fixtures/pending_state.json"] }));
});

test("retire unused helper exports and keep worker imports local", () => {
  const helper = "scripts/quality/helpers.mjs";
  const worker = "services/chau7-issues/src/worker.js";
  assert.deepEqual(audit({ [helper]: "export function used() {}\nused()", [worker]: "import x from '../../chau7-relay/src/token.js'" }), []);
  assert.match(audit({ [helper]: "export function abandoned() {}" }).join(), /unreferenced/);
  assert.match(audit({ [worker]: "import x from '../../chau7-relay/src/session.ts'" }).join(), /unexpected worker import/);
  assert.match(audit({ "services/chau7-issues/package.json": '{"private":true,"dependencies":{"unused":"1"}}' }).join(), /dependency budget/);
  assert.match(audit({ "scripts/quality/cache.mjs": "return entry" }).join(), /expire cached/);
});
