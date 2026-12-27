// Cheap source and module checks for the non-app tree. Native compilers and
// runtime tests still own types, dynamic dispatch and scheduling.
import fs from "node:fs";
import path from "node:path";
import { resolveRelative } from "./quality/check-exports.mjs";
import { fileURLToPath } from "node:url";

const root = fileURLToPath(new URL("../", import.meta.url));

export function readSources() {
  const sources = {};
  const read = file => { sources[file] = fs.readFileSync(path.join(root, file), "utf8"); };
  for (const dir of ["scripts/quality", "scripts/git", "services/chau7-relay/src", "services/chau7-issues/src"]) {
    for (const name of fs.readdirSync(path.join(root, dir), { recursive: dir.endsWith("/src") })) {
      if (/\.(mjs|js|ts)$/.test(name)) read(dir + "/" + name);
    }
  }
  for (const file of [
    // The attestation writer is also used to build test fixtures.
    "scripts/quality/tests/cache.test.mjs",
    "services/chau7-relay/package.json", "services/chau7-issues/package.json",
    "services/chau7-proxy/inject.go", "services/chau7-proxy/bounded_cache.go",
    "services/chau7-proxy/aethyme.go", "services/chau7-proxy/task_endpoints.go",
    "services/chau7-proxy/mockup.go", "services/chau7-proxy/task.go", "services/chau7-proxy/baseline.go", "services/chau7-proxy/proxy.go", "services/chau7-proxy/db.go",
    "services/chau7-relay/tsconfig.json",
    "services/chau7-proxy/main.go", "services/chau7-proxy/pricing.go",
    "services/chau7-proxy/router.go", "services/chau7-proxy/ipc.go", "services/chau7-proxy/streaming_rate.go",
  ]) read(file);
  return sources;
}

export function audit(sources) {
  const failures = [];
  const modules = new Set(Object.keys(sources));
  const visited = new Set();
  const active = new Set();
  function visit(file) {
    if (active.has(file)) {
      failures.push(file + " circular Worker import");
      return;
    }
    if (visited.has(file)) return;
    active.add(file);
    for (const [, spec] of sources[file].matchAll(/(?:\bfrom\s+|\bimport\s*(?:\(\s*)?)['"](\.[^'"]+)['"]/g)) {
      const child = resolveRelative(modules, file, spec);
      if (child) visit(child);
    }
    active.delete(file);
    visited.add(file);
  }
  for (const file of Object.keys(sources)) {
    if (/^services\/.+\/src\//.test(file)) visit(file);
  }
  const fail = (file, message) => failures.push(file + " " + message);
  // Only private named helpers with no reference anywhere in the runner.
  // Entry modules, convention exports and native public APIs are excluded.
  const runner = Object.entries(sources).filter(([file]) => file.startsWith("scripts/"))
    .map(([, text]) => text.replace(/^\s*\/\/.*$/gm, "")).join("\n");
  const words = new Map();
  for (const word of runner.match(/\b\w+\b/g) ?? []) words.set(word, (words.get(word) ?? 0) + 1);
  for (const [file, text] of Object.entries(sources)) {
    if (/^scripts\/quality\/(helpers|cache)\.mjs$/.test(file)) {
      for (const [, name] of text.matchAll(/^export (?:async )?function (\w+)\(/gm)) {
        if (words.get(name) === 1) fail(file, "unreferenced helper " + name);
      }
    }
    if (file === "scripts/quality/cache.mjs" &&
        (!text.includes("entry.schema !== CACHE_SCHEMA_VERSION") || !text.includes("entry.key !== key") ||
         !text.includes("isFresh(entry.writtenAt, RETENTION_MS)") || !text.includes("resultsDir"))) {
      fail(file, "validate and expire cached results");
    }
    if (file === "scripts/quality/cache.mjs" &&
        (!text.includes("isFresh(attestation.writtenAt, maxAgeMs)") || !text.includes("Array.isArray(attestation.gates)") ||
         !text.includes("services/chau7-issues/package-lock.json"))) {
      fail(file, "verify prior checks against the current lockfiles, age and exact gate list");
    }
    if (file === "scripts/quality/runner.mjs" && !text.includes("hashExistingFiles(root, LOCKFILE_INPUTS)")) {
      fail(file, "share lockfile inputs with the result cache");
    }
    if (/^services\/.+\/src\//.test(file) && /\bcatch\s*(?:\([^)]*\))?\s*(?:=>\s*)?\{\s*\}|\.catch\(\s*\(\)\s*=>\s*\{\s*\}/.test(text))
      fail(file, "handle rejected operations");
    if (file === "services/chau7-proxy/proxy.go") {
      for (const match of text.matchAll(/(?:diagnosticLogf|p\.logError|http\.Error)\([^;{}]*?\)\s*$/gm)) {
        if (/\bupstreamURL\b|\.logError\(.*\berr\.Error\(|Upstream request failed:.*\berr\.Error\(/.test(match[0]))
          fail(file + ":" + text.slice(0, match.index).split("\n").length, "keep upstream URLs out of error reports");
      }
    }
    if (/^services\/chau7-proxy\/(?:main|baseline|mockup)\.go$/.test(file)) {
      for (const [line, statement] of text.split("\n").entries()) {
        if (/(?:log\.Printf|diagnosticLogf)\(.*(?:Aethyme|Mockup|context pack)/.test(statement) &&
            /(?:\.baseURL\b|,\s*err\s*\))/.test(statement)) {
          fail(file + ":" + (line + 1), "keep provider URLs out of logs");
        }
      }
    }
    if (/\/(?:mockup|aethyme)\.go$/.test(file) && /io\.ReadAll\(\w+\.Body\)/.test(text))
      fail(file, "keep provider bodies out of errors");
    if (file.endsWith("/inject.go") && /repoCache\s+map\[/.test(text))
      fail(file, "bound per-project rule entries");
    if (file.endsWith("/bounded_cache.go") &&
        (!text.includes("len(c.entries) >= c.limit") || !text.includes("c.entries[key] != entry") ||
         !text.includes("sync.OnceValues(") || !text.includes("Before(entry.expires)")))
      fail(file, "preserve cache capacity, expiry, clear and coalescing");
    if (file.endsWith("/aethyme.go") && /map\[string\]\*cachedItem|\.cache\.mu\./.test(text))
      fail(file, "bound provider metadata and coalesce concurrent reads");
    if (file.endsWith("/mockup.go") && /c\.batch = append\(c\.batch, event\)/.test(text) &&
        !/if len\(c\.batch\) >= [^\n]+\{[^}]*return [^}]*\}\s*c\.batch = append\(c\.batch, event\)/.test(text))
      fail(file, "limit queue admission before appending");
    if (file.endsWith("/mockup.go") &&
        (!text.includes("defer ticker.Stop()") || !text.includes("CloseIdleConnections()") ||
         !text.includes("c.ctx.Err()"))) fail(file, "stop admission and release flusher resources");
    if (file.endsWith("/router.go") && /bytes\.Contains\(body,[^\n]+\|\|\s*bytes\.Contains\(body,/.test(text))
      fail(file, "scan streaming markers in one pass");
    if (file.endsWith("/proxy.go") && /\btls\.Dial\(/.test(text))
      fail(file, "use a cancellable TLS dial");
    if (file.endsWith("/proxy.go") && /\.AddPendingCall\(\w+\.TabID,/.test(text))
      fail(file, "bind pending calls to their original candidate");
    if (file.endsWith("/proxy.go") && /,\s*_\s*:=\s*\w+\.taskManager\.ProcessAPICall\(/.test(text))
      fail(file, "report task tracking failures");
    if (file.endsWith("/task.go")) {
      if (/task\.Name\s*=\s*newName\s+return tm\.db\./.test(text))
        fail(file, "publish task names after persistence");
      if (/reportTaskError\("[^"]+", tm\.db\.(?:InsertTask|UpdateTask|updateCallTasks)\(/.test(text))
        fail(file, "persist task transitions before publishing");
      if (/\bfor\b[^{}\n]*\brange\s+tm\.tasks\s*\{/.test(text))
        fail(file, "index task ID lookups");
      const detection = text.match(/func \(tm \*TaskManager\) detectTrigger\([^]*?\n\}/)?.[0] ?? "";
      if (/tm\.tasks\[tabID\]\s*==\s*nil/.test(detection))
        fail(file, "distinguish terminal tasks from active tasks");
      const assessment = text.match(/func \(tm \*TaskManager\) AssessTask\([^]*?\n\}/)?.[0] ?? "";
      if (/\b(?:metrics|baselineMetrics)\s*!=\s*nil/.test(assessment))
        fail(file, "consume successful task aggregates directly");
      if ((text.match(/CandidateID:\s*candidate\.ID/g) ?? []).length > 1)
        fail(file, "share candidate activation");
      if (/for\s+[^{}]*range\s+\w+\.PendingCallIDs\s*\{[^}]*tm\.db\./.test(text))
        fail(file, "batch pending call writes");
      if (/^\s+\w+\s*:=\s*regexp\.(?:Must)?Compile\(/m.test(text))
        fail(file, "compile task patterns once");
      const readers = text.slice(text.indexOf("func (tm *TaskManager) GetCurrentTask"), text.indexOf("// StartTask starts"));
      if (/return tm\.candidates\[|task := tm\.tasks\[tabID\]\s*\n\s*if task != nil && task\.State/.test(readers))
        fail(file, "detach reader snapshots under the lock");
      if (/(?:_\s*=|,\s*_\s*:=)\s*tm\.(?:db|ipc|mockup)\./.test(text))
        fail(file, "handle task persistence and notification errors");
      if (/\.State\s*=\s*TaskState/.test(text)) fail(file, "use the task transition method");
      for (const [, body] of text.matchAll(/type \w+ struct\s*\{([^{}]*)\}/g)) {
        if ((body.match(/\b(?:Is)?(?:Pending|Processing|Completed|Failed|Started|Running)\s+bool\b/g) ?? []).length >= 3)
          fail(file, "model lifecycle flags as a state");
      }
    }
    if (file.endsWith("/task_endpoints.go") && /_ = json\.NewEncoder\(|GetTaskBaselineMetrics\([^)]*\); err == nil/.test(text))
      fail(file, "report optional query and response failures");
    if (file.endsWith("/db.go")) {
      if (/_,\s*_\s*=\s*db\.Exec\(/.test(text))
        fail(file, "propagate migration failures");
      if (/_ = json\.Unmarshal\(|, _ = time\.Parse\(|rows\.Scan\(&eventType[^\n]+\{\s*continue/.test(text))
        fail(file, "surface corrupt rows");
      if (/\bSELECT\s+(?:DISTINCT\s+)?(?:\w+\.)?\*\s*(?:,|FROM\b)/i.test(text))
        fail(file, "project query fields");
      for (const [, name, body] of text.matchAll(/func \(d \*Database\) (GetEvents|GetRecentCalls)\([^]*?\{([^]*?)\n\}/g)) {
        if (!/LIMIT\s+\?/i.test(body) || !body.includes("validatePageLimit(limit)"))
          fail(file, "bound page size in " + name);
      }
    }
    if (file.endsWith("/pricing.go") && /\brange\s+PricingTable\b/.test(text)) {
      fail(file, "resolve versioned rates in deterministic order");
    }
    if (file.endsWith("/main.go") && !/^\s*LoadCustomPricing\(\)/m.test(text)) {
      fail(file, "load custom rates before serving");
    }
    if (file.endsWith("/ipc.go")) {
      const progress = text.slice(text.indexOf("func (n *IPCNotifier) NotifyGenerationProgress"), text.indexOf("// NotifyTaskCandidate"));
      const lock = progress.indexOf("n.mu.TryLock()");
      if (lock < 0 || progress.indexOf("go func()") < lock || !progress.includes("n.closed") ||
          !text.includes("n.closed = true")) fail(file, "bound progress before spawning and honor close");
    }
    if (/^services\/chau7-proxy\/.*\.go$/.test(file) &&
        /\b(?:ModelOutputStats|UpdateModelOutputStats|BaselineEstimator|EstimateBaseline|EstimateMessageTokens|BaselineMethodHistoricalAvg)\b|func \([^)]*\) (?:NotifyAPICall|NotifyTaskAssessment|GetTask|InsertTaskAssessment)\(/.test(text)) {
      fail(file, "retired proxy helper or speculative baseline");
    }
    if (file.endsWith("/streaming_rate.go") &&
        (!text.includes("< streamRateSampleInterval") || text.includes("append([]streamRateSample(nil)"))) {
      fail(file, "limit streaming checkpoints and avoid copying the window");
    }
    if (file.endsWith("/tsconfig.json")) {
      const flags = JSON.parse(text).compilerOptions;
      if (!flags.strict || !flags.noUncheckedIndexedAccess) fail(file, "require checked indexing");
    }
    if (/relay\/src\/(?:worker|session)\.ts$/.test(file) && /headers\.get\(['"]Authorization['"]\)/i.test(text))
      fail(file, "share relay bearer extraction");
    if (/relay\/src\/(?:worker|session)\.ts$/.test(file) && /await (?:request|response|lookup)\.(?:json|text)\(\)/.test(text))
      fail(file, "bound relay payload reads");
    if (file.endsWith("relay/src/session.ts")) {
      if (/^\s*await (?:stub|this\.env\.APNS_TOKEN_BROKER[^;]*)\.fetch\(/m.test(text))
        fail(file, "release unused subrequest responses");
      if (/await this\.expireStoredState\([^;]+;\s*(?:const \w+ = |return )?\s*\(?await \w+\.get[<(]/.test(text))
        fail(file, "reuse retained values inside the expiry transaction");
      const send = text.slice(text.indexOf("private async sendAPNSNotification"), text.indexOf("private async getAPNSToken"));
      if (/this\.getAPNSToken\(/.test(send)) fail(file, "request one provider token per notification");
      const share = text.slice(text.indexOf("private async handleShareRegistry"), text.indexOf("// --- Replay defense"));
      if (/this\.state\.storage\.(put|delete)\(SHARE_DEVICE_KEY/.test(share)) fail(file, "transact share ownership changes");
      const registration = text.slice(text.indexOf("private async handlePushRegister"), text.indexOf("private async handlePushNotify"));
      if (!registration.includes("this.changeRegistrations(") || /(?:load|save)Registrations\(/.test(registration)) {
        fail(file, "update registrations in one transaction");
      }
      if (!/await Promise\.all\(\[\s*storage\.get<PendingStatePayload>/.test(text)) fail(file, "start independent expiry reads together");
      if (text.includes("reason ?? text") || !text.includes("status >= 200 && status < 300")) fail(file, "classify push outcomes without raw provider text");
    }
    if (file.endsWith("relay/src/validation.js") && (text.match(/typeof \w+\.session_epoch/g) ?? []).length > 1)
      fail(file, "parse ordering metadata once");
    if (file.endsWith("relay/src/apns.js") && /notify\.open_approvals\s*(?:\?\?|\|\|)/.test(text))
      fail(file, "default open_approvals at ingress only");
    if (file.endsWith("relay/src/validation.js") &&
        (!text.includes("value.byteLength") || !text.includes("reader.releaseLock()") || /await request\.text\(/.test(text))) {
      fail(file, "cap streaming bytes and release the reader");
    }
    if (file.endsWith("issues/src/worker.js")) {
      if (/\bawait\s+fetch\s*\(|api\.github\.com/.test(text)) fail(file, "move GitHub transport into its adapter");
      if (!text.includes("Number.isSafeInteger(githubData.number)") || !text.includes("githubData.number <= 0")) fail(file, "require a positive issue number");
      if (/githubResponse\.text\(/.test(text) || !text.includes("!released.ok")) fail(file, "discard upstream errors and check release status");
    }
    if (file.endsWith("/package.json")) {
      const pkg = JSON.parse(text);
      const runtime = [pkg.dependencies, pkg.optionalDependencies, pkg.peerDependencies];
      if (!pkg.private || runtime.some(group => Object.keys(group ?? {}).length)) {
        fail(file, "review the worker's zero runtime dependency budget");
      }
    }
    if (/^services\/.+\/src\//.test(file)) {
      if (/(?:\.json\(\)|\.deserializeAttachment\(\)|body\.value)\s*\)?\s+as\b|\bas unknown as\b|@ts-(?:ignore|nocheck)|:\s*any\b|\w!\./.test(text.replace(/^\s*\*.*$/gm, ""))) {
        fail(file, "narrow unknown input before use");
      }
      if (/\bIntl\.|\.toLocaleDateString\(/.test(text) && !file.includes("/lib/formatters/"))
        fail(file, "use shared formatters");
      if (/\b(?:process|import\.meta)\.env\b/.test(text)) fail(file, "use validated Worker bindings");
      for (const statement of text.matchAll(/console\.(?:error|warn|log|info)\s*\([^;]+;/g)) {
        if (/(?:,\s*(?:err|error|e)\b|\$\{(?:String\()?(?:err|error|e)\b)/.test(statement[0])) {
          fail(file, "avoid raw exception details in logs");
        }
      }
      for (const [, module] of text.matchAll(/(?:\bfrom\s+|\bimport\s*(?:\(\s*)?)['"]([^'"]+)['"]/g)) {
        const root = file.slice(0, file.indexOf("/src/") + 5);
        const target = path.posix.join(path.posix.dirname(file), module);
        const local = /^\.\.?\//.test(module) && target.startsWith(root) &&
          !/^worker(?:\.[jt]s)?$/.test(target.slice(root.length));
        const shared = file === "services/chau7-issues/src/worker.js" &&
          /^\.\.\/\.\.\/chau7-relay\/src\/(auth|token)\.js$/.test(module);
        if (!local && !shared) {
          fail(file, "unexpected worker import " + module);
        }
      }
    }
  }
  return failures;
}

if (import.meta.main) {
  const failures = audit(readSources());
  if (failures.length) {
    console.error(failures.join("\n"));
    process.exitCode = 1;
  }
}
