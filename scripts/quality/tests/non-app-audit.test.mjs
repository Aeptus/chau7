import assert from "node:assert/strict";
import test from "node:test";
import { audit, readSources } from "../../audit-non-app.mjs";
import { gates } from "../registry.mjs";


test("reject historical output as a measure of token savings", () => {
  assert.match(audit({ "services/chau7-proxy/proxy.go": "p.db.UpdateModelOutputStats(model, 1)" }).join(), /speculative/);
});

test("service checks run before tests in affected and full suites", () => {
  const gate = gates.find(candidate => candidate.id === "non-app-audit");
  assert.equal(gate.wave, "static");
  for (const mode of ["prepush", "prepush-full"]) assert.ok(gate.modes.includes(mode));
  for (const file of ["crates/chau7_md/src/main.rs", "services/chau7-proxy/ipc.go", "scripts/quality/cache.mjs"]) {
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

test("worker rules reject unsafe indexing, split writes, unbounded payloads and invalid receipts", () => {
  const sources = readSources();
  for (const [file, before, after, issue] of [
    ["relay/tsconfig.json", '"noUncheckedIndexedAccess": true', '"noUncheckedIndexedAccess": false', "indexing"],
    ["relay/src/session.ts", "const response = await stub.fetch(", "await stub.fetch(", "release unused"],
    ["relay/src/session.ts", "await readJsonBody(response)", "await response.json()", "bound relay payload"],
    ["relay/src/session.ts", "this.changeRegistrations(", "this.saveRegistrations(", "one transaction"],
    ["relay/src/session.ts", "Promise.all([", "sequential([", "expiry reads"],
    ["relay/src/session.ts", "status >= 200 && status < 300", "status < 400", "push outcomes"],
    ["relay/src/validation.js", "value.byteLength", "value.length", "streaming bytes"],
    ["issues/src/worker.js", "Number.isSafeInteger(githubData.number)", "true", "issue number"],
    ["issues/src/worker.js", "!released.ok", "false", "release status"],
  ]) {
    const path = "services/chau7-" + file;
    assert.ok(audit({ [path]: sources[path].replaceAll(before, after) }).join().includes(issue), issue);
  }
});

test("reject backlogged IPC and unbounded samples", () => {
  const sources = readSources();
  const ipc = "services/chau7-proxy/ipc.go";
  const rate = "services/chau7-proxy/streaming_rate.go";
  for (const [file, before, after, issue] of [
    [ipc, "n.mu.TryLock()", "true", "bound progress"],
    [ipc, "n.closed = true", "n.closed = false", "honor close"],
    [rate, "< streamRateSampleInterval", "< 0", "limit streaming"],
  ]) {
    assert.ok(audit({ [file]: sources[file].replace(before, after) }).join().includes(issue), issue);
  }
});

test("reject partial gate names, stale proofs and mismatched dependency lists", () => {
  const sources = readSources();
  const cache = "scripts/quality/cache.mjs";
  const runner = "scripts/quality/runner.mjs";
  for (const token of ["Array.isArray(attestation.gates)", "isFresh(attestation.writtenAt, maxAgeMs)", "services/chau7-issues/package-lock.json"]) {
    assert.match(audit({ [cache]: sources[cache].replace(token, "true") }).join(), /verify prior checks/);
  }
  assert.match(audit({ [runner]: sources[runner].replace("root, LOCKFILE_INPUTS", "root, []") }).join(), /share lockfile/);
});

test("retire unused helper exports and keep worker imports local", () => {
  const helper = "scripts/quality/helpers.mjs";
  const worker = "services/chau7-issues/src/worker.js";
  assert.deepEqual(audit({ [helper]: "export function used() {}\nused()", [worker]: readSources()[worker] }), []);
  assert.match(audit({ [helper]: "export function abandoned() {}" }).join(), /unreferenced/);
  assert.match(audit({ [worker]: "import 'nonlocal'" }).join(), /unexpected worker import/);
  assert.match(audit({ [worker]: "import x from '../../chau7-relay/src/session.ts'" }).join(), /unexpected worker import/);
  assert.match(audit({ "services/chau7-issues/package.json": '{"private":true,"dependencies":{"unused":"1"}}' }).join(), /dependency budget/);
  assert.match(audit({ "scripts/quality/cache.mjs": "return entry" }).join(), /expire cached/);
});

test("pricing requires ordered resolution and startup configuration", () => {
  assert.match(audit({ "proxy/pricing.go": "for name := range PricingTable {" }).join(), /deterministic/);
  assert.match(audit({ "proxy/main.go": "func main() {}" }).join(), /custom rates/);
});

test("Worker JSON is narrowed before use", () => {
  const review = text => audit({ "services/chau7-relay/src/api.ts": text });
  assert.match(review("const x = (await res.json()) as Input;").join(), /narrow/);
  assert.match(review("const x = ws.deserializeAttachment() as SocketAttachment;").join(), /narrow/);
  assert.deepEqual(review("const x: unknown = await res.json();"), []);
});

test("normalized notification booleans retain explicit false", () => {
  const review = text => audit({ "services/chau7-relay/src/apns.js": text });
  assert.match(review("notify.open_approvals || true").join(), /ingress/);
  assert.deepEqual(review("notify.open_approvals"), []);
});

test("Worker import graph rejects indirect cycles", () => {
  const sources = {
    "services/chau7-relay/src/a.ts": "import './b'",
    "services/chau7-relay/src/b.ts": "export { c } from './c.js'",
    "services/chau7-relay/src/c.js": "export const c = 1",
  };
  assert.deepEqual(audit(sources), []);
  sources["services/chau7-relay/src/c.js"] = "import './a'";
  assert.match(audit(sources).join(), /circular/);
});

test("terminal task states must transition together with their timestamps", () => {
  const review = text => audit({ "services/chau7-proxy/task.go": text });
  assert.match(review("task.State = TaskStateCompleted").join(), /transition/);
  assert.match(review("type Job struct { Pending bool; Running bool; Failed bool }").join(), /flags/);
  assert.deepEqual(review("type Job struct { State TaskState; Enabled bool }"), []);
});

test("task writes and Worker promise errors cannot silently disappear", () => {
  assert.match(audit({ "services/chau7-proxy/task.go": "_ = tm.db.UpdateTask(task)" }).join(), /persistence/);
  assert.match(audit({ "services/chau7-relay/src/a.js": "send().catch(() => {})" }).join(), /rejected/);
});

test("shared task pointers and unguarded share writes are rejected", () => {
  const sources = readSources();
  const file = "services/chau7-proxy/task.go";
  assert.match(audit({ [file]: sources[file].replace("// StartTask starts", "return tm.candidates[id]\n// StartTask starts") }).join(), /snapshots/);
  const session = "services/chau7-relay/src/session.ts";
  const injected = sources[session].replace("// --- Replay defense", "this.state.storage.delete(SHARE_DEVICE_KEY);\n// --- Replay defense");
  assert.match(audit({ [session]: injected }).join(), /ownership/);
});

test("candidate creation and formatting have one owner", () => {
  assert.match(audit({ "services/chau7-proxy/task.go": "CandidateID: candidate.ID,\n".repeat(2) }).join(), /activation/);
  assert.match(audit({ "services/chau7-relay/src/a.js": "new Intl.NumberFormat()" }).join(), /formatters/);
});

test("proxy resource ownership includes cancellation and idle cleanup", () => {
  assert.match(audit({ "services/chau7-proxy/proxy.go": "tls.Dial(addr)" }).join(), /cancellable/);
  const file = "services/chau7-proxy/mockup.go";
  assert.match(audit({ [file]: readSources()[file].replace("CloseIdleConnections()", "") }).join(), /flusher/);
});

test("pending calls must be reassigned in a batch", () => {
  const file = "services/chau7-proxy/task.go";
  assert.match(audit({ [file]: "for _, id := range c.PendingCallIDs { tm.db.Update(id) }" }).join(), /batch/);
  const batch = readSources()["services/chau7-proxy/db.go"].split("func assignPendingCalls(")[1].split("\n}")[0];
  assert.equal(batch.match(/\.Exec\(/g)?.length, 1);
  assert.doesNotMatch(batch, /\bfor\b/);
});

test("query projection gate distinguishes aggregates from wildcard rows", () => {
  const review = text => audit({ "services/chau7-proxy/db.go": text });
  assert.match(review("select e.* from events e").join(), /project/);
  assert.deepEqual(review("SELECT COUNT(*) FROM events"), []);
});

test("task expressions compile at package scope", () => {
  const review = text => audit({ "services/chau7-proxy/task.go": text });
  assert.match(review("  re := regexp.MustCompile(pattern)").join(), /compile task/);
  assert.deepEqual(review('var re = regexp.MustCompile("task")'), []);
});

test("Worker dependency budget covers peers and optional packages", () => {
  for (const field of ["optionalDependencies", "peerDependencies"]) {
    const pkg = JSON.stringify({ private: true, [field]: { moment: "1" } });
    assert.match(audit({ "services/chau7-issues/package.json": pkg }).join(), /dependency budget/);
  }
  assert.match(audit({ "services/chau7-relay/src/nested/component.ts": "import('lodash')" }).join(), /unexpected worker import/);
});

test("service clients report status without raw provider bodies", () => {
  const file = "services/chau7-proxy/aethyme.go";
  assert.match(audit({ [file]: "body, _ := io.ReadAll(resp.Body)" }).join(), /provider bodies/);
  assert.deepEqual(audit({ [file]: "json.NewDecoder(resp.Body).Decode(&pack)" }), []);
});

test("assessment consumes aggregate values after handling query errors", () => {
  const file = "services/chau7-proxy/task.go";
  const code = readSources()[file];
  const guard = "if metrics != nil { task.applyMetrics(*metrics) }";
  assert.match(audit({ [file]: code.replace("task.applyMetrics(*metrics)", guard) }).join(), /successful task aggregates/);
});

test("normalized Worker imports stay inside their layer and follow directory indexes", () => {
  const root = "services/chau7-relay/src/";
  const files = {
    [root + "root.ts"]: "import './nested'",
    [root + "nested/index.ts"]: "import '../util'",
    [root + "util.ts"]: "export const x = 1"
  };
  assert.deepEqual(audit(files), []);
  files[root + "util.ts"] = "import './root'";
  assert.match(audit(files).join(), /circular/);
  for (const specifier of ["./../test/example", "./worker", "./worker.ts"]) {
    assert.match(audit({ [root + "util.ts"]: "import '" + specifier + "'" }).join(), /unexpected worker import/);
  }
});

test("relay credential parsing stays in the auth adapter", () => {
  const file = "services/chau7-relay/src/worker.ts";
  assert.match(audit({ [file]: "request.headers.get('Authorization')" }).join(), /share relay bearer/);
  assert.deepEqual(audit({ [file]: "extractBearerToken(request)" }), []);
});

test("relay fan-out and expiry do not repeat I/O", () => {
  const file = "services/chau7-relay/src/session.ts";
  const code = readSources()[file];
  const repeated = code.replace("return registrations;", "return await storage.get(REGISTRATIONS_KEY);");
  assert.match(audit({ [file]: repeated }).join(), /reuse retained/);
  const perRecipient = code.replace("const host =", "await this.getAPNSToken(team, key); const host =");
  assert.match(audit({ [file]: perRecipient }).join(), /one provider token/);
});

test("proxy writes, candidate ownership and indexed lookups reject prior failure modes", () => {
  for (const [file, code, issue] of [
    ["task", "task.Name = newName\nreturn tm.db.UpdateTask(task)", /after persistence/],
    ["task", 'reportTaskError("update", tm.db.updateCallTasks(ids, id))', /persist task transitions/],
    ["task", "for _, task := range tm.tasks {", /index task ID/],
    ["task", "func (tm *TaskManager) detectTrigger() {\nif tm.tasks[tabID] == nil {}\n}", /terminal tasks/],
    ["proxy", "p.taskManager.AddPendingCall(headers.TabID, id)", /original candidate/],
    ["proxy", "taskID, pending, _ := p.taskManager.ProcessAPICall(headers, prompt)", /tracking failures/],
    ["db", "_, _ = db.Exec(migration)", /migration failures/],
    ["db", "_ = json.Unmarshal(data, &event)", /corrupt rows/],
    ["task_endpoints", "_ = json.NewEncoder(w).Encode(data)", /response failures/],
  ]) {
    assert.match(audit({ ["services/chau7-proxy/" + file + ".go"]: code }).join(), issue);
  }
});

test("metadata, repository misses and in-flight retries stay bounded", () => {
  const sources = readSources();
  const file = "services/chau7-proxy/bounded_cache.go";
  for (const token of ["len(c.entries) >= c.limit", "c.entries[key] != entry", "sync.OnceValues(", "Before(entry.expires)"]) {
    assert.match(audit({ [file]: sources[file].replace(token, "") }).join(), /cache capacity/);
  }
  assert.match(audit({ "services/chau7-proxy/inject.go": "repoCache map[string]repoRuleEntry" }).join(), /per-project/);
  assert.match(audit({ "services/chau7-proxy/mockup.go": "c.batch = append(c.batch, event)" }).join(), /queue admission/);
});
