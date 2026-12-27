# Chau7 audit ledger

Aeptus/chau7 · original base f067eb1d72741d75f2a4ede94d974ea25a3e4ef5

[Repeat audit from f1eb96a](#repeat-audit--main-f1eb96a) · [Final checks and limitations](#repeat-audit-verification)

Each checkmark records the completed implementation batch described below. Coverage is scoped to the listed findings and modules. It does not certify every repository path or every proposed lint rule. Later sections supersede the initial read-only status. Line numbers refer to the revision at discovery.

## Wave 1 · Subtract first
- [x] #4 Dead code, zombie exports and orphan artifacts (Green) — native verification limits below
- [x] #13 Bundle, dependency and supply-chain bloat (Green)

## Wave 2 · Trust and architectural boundaries
- [x] #11 Configuration hygiene and secret isolation (Green)
- [x] #5 Type safety and boundary validation (Green)
- [x] #12 Redundant defensive checks (Green)
- [x] #14 Architectural layer boundaries (Red)

## Wave 3 · Domain correctness and concurrency
- [x] #1 State machines and lifecycle flags (Red)
- [x] #7 Error swallowing and silent failures (Green)
- [x] #8 Races and concurrency hazards (Red)
- [x] #9 Duplicate business logic and semantic drift (Red)

## Wave 4 · Latency, CPU and memory
- [x] #2 Memory leaks and resource cleanup (Yellow)
- [x] #3 Data fetching and sequential I/O (Yellow)
- [x] #6 Over-fetching and payload bloat (Green)
- [x] #10 CPU hotspots and render thrashing (Yellow)
- [x] #15 Cache invalidation, stampedes and bounds (Yellow)

Yellow work covers one module at a time. Red work requires a reviewed design before patching on a lightweight worker.

## #4 · Phase A discovery manifest

**Status** · Read-only review complete on the lowercase repository. Only this ledger was written. No gate, dependency installation, build, test, source edit, commit or PR. Candidate confidence measures evidence of in-tree disuse. It does not establish safety for external consumers.

### Runtime and tooling inventory

- Root `package.json:5–21` pins pnpm 12.11.2 and runs Node and Python tests. No pnpm workspace manifest. Both Workers have private npm packages and lockfiles. Issues uses Node tests and Prettier. Relay adds Vitest and TypeScript with strict and unchecked-index checking, but JS checking is off and neither unused switch is set.
- `scripts/quality/registry.mjs:653,687,728,795` registers Clippy, golangci-lint and SwiftLint. Go has package tests. The two Cargo workspaces are `crates/Cargo.toml` and `apps/chau7-next/Cargo.toml`. Desktop CI already runs a reachability check and its fixtures at `.github/workflows/chau7-next.yml:85–88`, then Clippy and Cargo tests. iOS uses Xcode, SwiftPM and a Node audit with fixtures in `scripts/quality/tests/ios-audit.test.mjs:20`.
- Root AGENTS.md references Aethyme. The executable and local onboarding, repo-act and Aethyme skill files were unavailable. This review used Git, text searches and in-memory reference counts on a fresh checkout. No broker session or compiler-derived reachability graph was available.

### Traced entry points and exclusions

| Area | Evidence and disposition |
|---|---|
| Go | `services/chau7-proxy/main.go:41,110–128` mounts handlers including the root ServeHTTP path. `services/chau7-remote/cmd/chau7-remote/main.go:50–84` dispatches viewer, management and agent. No confirmed unmounted route or orphan ORM entity. Baseline remains configurable at `services/chau7-proxy/config.go:151` and read at `main.go:64`. Keep test callers in `billable_endpoint_test.go:38`, `attribution_pipeline_test.go:79` and remote `fixtures_test.go:26`. |
| Workers | `services/chau7-issues/src/worker.js:9–16,184–199` imports relay auth and token helpers and handles issue intake. `services/chau7-relay/src/worker.ts:22–28,128–146` dispatches requests. Preserve IssueRateLimitDO, SessionDO and APNSTokenBrokerDO per respective `wrangler.toml:12` and `:32,36`. Both embedded landing pages use all five CSS selectors. No separate browser SPA, standalone CSS, page router or index.ts barrel found. |
| Desktop | Under `apps/chau7-next/crates/`, roots are `chau7_next/src/main.rs:97`, `chau7_next_core/src/bin/chau7-next-cli.rs:3` and `chau7_next_mcp_bridge/src/main.rs:58,102`. No disconnected desktop source module confirmed. Keep conditional targets, native delegates, parity fixtures, reserved monitoring hooks in `scripts/check-rust-reachability.mjs:19–22`, and icons used by app and bundler. Exclude vendored GPUI. |
| iOS | Under `apps/chau7-ios/`, traced `Chau7RemoteApp/Chau7RemoteApp.swift:17–25,186` and `Chau7RemoteWidget/Chau7RemoteWidget.swift:6–16,184` including DEBUG. Target lists include 33 app, one widget and six app-test Swift filenames. Reviewed shared sources and tests. Preserve QR delegate, generated activityLogo at widget line 88, Chau7Logo at app lines 420–421 and AppIcon build settings. Target membership alone cannot prove use. |
| Shared and tooling | Preserve `crates/chau7_md/src/main.rs:7`, terminal C ABI in `crates/chau7_terminal/src/ffi.rs:44,95` and public graphics module at `src/lib.rs:9`. Kitty Delete is handled in `src/terminal.rs:1701`. Python tool registration occurs by module import at `tools/pentagi-mcp/pentagi_mcp/server.py:22–27`. Decorated functions are roots. |

Searches included `HandleFunc|\.Handle\(|ServeHTTP\(`, `os.Getenv|flag\.|EnableBaseline`, `@main|fn main|export default|class_name`, `allow\(dead_code`, `^\s*//\s*(fn |let |const |function |export |impl |return |if \()` and `100% rollout|fully rolled out`. Compared declarations against whole-word uses including tests, project files and docs with `git grep -nE '\bNAME\b'`. Checked named imports, dynamic helper loading, native target membership and asset references. No confirmed retired rollout or commented-out executable block. Text scans can miss generated names, indirect registration and semantic aliases. Rollout status cannot be established from source alone.

### Unused declaration candidates

Desktop paths below are relative to `apps/chau7-next/crates/chau7_next/src/`.

| File and line | Finding and confidence | Risk and proposed action |
|---|---|---|
| `services/chau7-proxy/aethyme.go:231` | High. ListContextPacks occurs only in declaration and comment. | Low. Remove unused outbound method only. Keep GetContextPack used at baseline.go:23. |
| `services/chau7-proxy/task.go:17–18` | High. TaskStateNone and TaskStateCandidate have no references. Candidates are tracked separately at lines 88 and 212. | Low. Remove unused names only. Preserve existing strings, decoding and endpoints. |
| `services/chau7-remote/internal/agent/agent.go:251` | High. InteractivePromptNotification has no callers. The active models occur at 288–289, 767–774 and 2086–2115. | Medium. Check wire fixtures before removing just the unused type. |
| `workspace/debug.rs:261` | High. selected_debug_session has no callers. Snapshot uses debug_session(id) at debug/snapshot.rs:190. | Low. Remove wrapper only. |
| `platform/process.rs:62,70,91,100` | High. child_process_count is the only caller of platform_child_count across targets and has no caller itself. Close warning uses observed names at pane.rs:1852. | Low. Remove the isolated functions, keep child_pids and correct platform/README.md:31 and docs/rust-port/inventory/Monitoring.md:26. |
| `logging/mod.rs:80,291–292,327` | High. trace_enabled is the sole reader of the stored trace copy and has no callers. | Low. Remove getter and stored copy. Retain env.trace level selection at 301 and 306. |

### Internal exports with no outside reference

**24 export modifiers across ten files.** All named declarations have local uses. No other tracked file references those names as whole words. Both Worker packages and the quality package are private with no published export map. Confidence high, risk low for in-tree users. Verify any out-of-tree script consumers before dropping only the export modifiers. Preserve values, functions and CLI entry points. Relay paths start at `services/chau7-relay/src/`, quality paths at `scripts/quality/`.

| File and lines | Local names in line order |
|---|---|
| `auth.js:3,102,103,137` | MAX_ROTATION_OVERLAP_SECONDS, MAX_PAIR_WINDOW_SECONDS, MAX_PHONES, isPairLabel |
| `token.js:28,34` | TOKEN_VERSION, SCOPES |
| `backpressure.js:3,6` | TERMINAL_GRID_SNAPSHOT_FRAME_TYPE, isReplaceableGridFrame |
| `viewer.js:54` | isViewerFrame |
| `apns.js:89` | APNS_CATEGORY_BY_KIND |
| `ratelimit.js:44` | RATE_LIMITS |
| `cache.mjs:38,50` | cacheRoot, attestationsRoot |
| `helpers.mjs:9,10,33,68,79,126,163,167,285` | VALID_MODES, VALID_SCOPES, HIGH_IMPACT_PATTERNS, FRONTEND_GRAPH, GENERATED_PATH_PATTERNS, isIgnoredQualityPath, isZeroSha, highImpactReasons, mergeBase |
| `registry.mjs:1027` | describeGate |
| `run-duplication.mjs:61` | runDuplication |

### Hold for review and gate coverage

| File and line | Evidence, risk and proposed action |
|---|---|
| Desktop `terminal/session.rs:2064,2070,2370–2377` | High confidence prefill_input and write_restore_line have no callers and are the only positive setters for their flags. Medium behavior risk. Preserve pane.rs:592 → session.rs:1944 queue_restored_resume. Verify retries and event filters against TRM-010 in docs/rust-port/inventory/Terminal.md:28 before deciding whether to reconnect or remove. |
| Desktop `logging/mod.rs:364,373,382` | No direct callers found for category and structured output controls. Medium risk because docs/rust-port/inventory/Logging.md:21,23 describes these capabilities. Keep pending feature review. |
| `apps/chau7-ios/Chau7Core/Sources/Chau7Core/Remote/RemotePushComposition.swift:44,70` | High confidence withSpineSeq and withSeverity have no in-tree callers. High compatibility risk. Retain public extension at line 7 under Chau7Core/Package.swift:18. |
| `apps/chau7-ios/Scripts/audit.mjs:42–44,78–85,115–136` | High confidence coverage gap. Counting target files as roots, pooling tests and matching image names to Swift types can conceal dead views and assets. Medium risk. Add disconnected view, test-only view and asset collision fixtures alongside valid generated references. |
| `apps/chau7-next/scripts/check-rust-reachability.mjs:1–3,19–26` | High confidence limited coverage. Top-level core export check does not establish desktop method reachability. Medium risk of false positives from trait and macro calls. Test against the unused wrapper and a registered callback. |

**Original discovery checkpoint** · Phase B was pending. Prove a failure and a valid exception in under two seconds before remediation. Include JS alongside TS and preserve Worker bindings and cross-service imports. Keep full compiler and native tests separate from gate timing.

### #4 · Gate results and review

The module-aware import scan found one more internal export at `services/chau7-relay/src/viewer.js:18`. HEADER_SIZE has homonyms in Rust, but only local uses in JS. High confidence, low risk. Keep framing logic and drop only export. Total 25 modifiers. The quality runner uses a dynamic import of an already statically imported helper module at runner.mjs:157. Use the same named import to make its consumers explicit.

iOS now excludes tests from production references and checks disconnected views and asset keys. All 13 fixtures passed. In-memory removal of the widget image reference failed in 117 ms, and the clean checkout passed in 118 ms. Xcode unavailable.

Go gate rejected all four unused declarations in 97 ms and passed in 96 ms after removal. Proxy passed on Go 1.27.5. Remote wire fixtures passed. Both original and revised remote suites failed only TestConfirmPendingPairPersistsOnlyTheProvenIdentity and TestKnownPeerRepairDoesNotRequireWritableState on Linux without ioreg. No state storage, endpoint, payload or error path changed.

Desktop gate caught the three helpers in 424 ms, passed after cleanup in 372 ms and rejected a synthetic helper in 45 ms. Retained actual trace level selection, platform child PID enumeration, debug lookups, logging controls and restore behavior. The new method check covers three modules, with homonyms a possible false negative.

Export gate detected all 25 in 58 ms and passed in 64 ms after removal. Both relay unused compiler switches enabled. Formatting, typecheck, Worker unit tests and 48 integration tests passed. Quality and Worker Node suites reported 271 passes and one missing Swift toolchain failure. Reviewed all removals for callers, wire fields, error propagation and ordering. The runner imports the same synchronous prepush classifier directly. No asynchronous mutations changed.

Swift 6.1.2 subsequently passed the manifest tests. Full Apple simulator and macOS verification requires native CI.

## #13 · Dependencies and bundles

A · Worker manifests at services/chau7-{relay,issues}/package.json have only development dependencies. Existing scripts/audit-non-app.mjs rejects runtime packages and bare imports. No heavy JS SDK or SPA route chunks found. SwiftPM has no external package, native asset budgets already exist and Cargo target-specific SDK and binary dependencies are retained. The Go proxy UUID dependency is indirect. No confirmed trivial direct dependency to remove.

At services/chau7-relay/package.json:12 and services/chau7-issues/package.json:11, Wrangler dry runs lack size enforcement. Medium risk of silent growth. Measured 78,139 and 27,716 bytes respectively. Set raw budgets of 88 and 32 KiB including extra chunks, allowing modest compiler variation. Exclude source maps and Wrangler README.

B–D · Synthetic split chunk failed at 32 KiB + 1 in a 157 ms test run. Both dry runs passed with unchanged sizes. 273 Node tests, 48 integration tests and typecheck passed. Review confirmed dry-run-only commands and isolated temporary output, cleaned even on build failure.

## #11 · Configuration and secret isolation

A · services/chau7-issues/src/worker.js:285,406,457 and services/chau7-relay/src/session.ts:563,949,1023 print untrusted exception details. High disclosure risk. Log the operation alone. scripts/quality/worker-build.mjs:15 lacks a client-prefix scan. Reject private public-prefixed assignments without echoing values. Existing gitleaks gate at registry.mjs:399 and iOS plist scan retained. Proxy config.go:93 and relay auth.js:29 already validate externally supplied configuration. Remote agent.go:405 reads credentials path at initialization. Preserve per-launch native shell environment and build conditions. No process.env or import.meta.env in Worker sources.

B–D · Static check caught six log sites in 100 ms. Synthetic private bundle key failed. Both builds, formatting, typecheck, 130 affected tests and 48 integration tests passed. Review confirmed unchanged response codes and catch control flow. Scope excludes wholesale redesign of native environment access.

## #5 · Type boundaries

A · services/chau7-relay/src/session.ts:587 assumes a JSON object and can dereference null. worker.ts:249 trusts the registry response before routing. High risk of unhandled exceptions or invalid forwarding. Parse both through a shared nonempty device string guard. Preserve existing invalid input and missing lookup responses. Existing auth, APNs, viewer-frame and bounded body JSON decoders inspect values at ingress. Preserve native ABI and framework data. iOS already gates forced casts and untyped decoding.

B–D · Gate caught both casts in 73 ms. Null, array, missing, empty, numeric and valid IDs covered. 132 tests, three viewer integrations, formatting and typecheck passed. No valid wire value, storage key or HTTP path changed.

## #12 · Normalize once

A · services/chau7-relay/src/validation.js:234–238,253–265 checks ordering metadata twice. Preserve tolerant sanitizer and strict write semantics by checking normalized output. session.ts:61 marks open_approvals optional and apns.js:84 defaults it again after validation.js:334 already guarantees a boolean. Low drift risk. Make the internal field required and feed tests through the public validator. Keep nullable legacy records, guest and optional display fields.

B–D · Both sites flagged in 99 ms, clean after normalization. Typecheck, 133 tests and 17 integrations passed. Legacy absence and explicit false retained. No storage or retry changes.

## #14 · Layer boundaries

A · services/chau7-issues/src/worker.js:304–316 constructs provider-specific HTTP in the intake handler. Medium coupling risk. Design selected for this batch. Adapter postIssue(repo, token, payload) owns URL, headers and POST transport, returning the upstream Response. Handler retains status classification, reservation release, body cancellation and receipt validation to preserve concurrent cleanup. Dependency direction is handler → adapter, never reverse. SessionDO APNs transport is already isolated in a delivery method. Go endpoint files use repository methods. iOS view network gate remains. No external API or database change.

B–D · Transport flagged in 119 ms. Synthetic three-module cycle rejected. Acyclic fixture, Worker suites, typecheck and issue dry run passed. Diff retains request fields, error statuses and concurrent release semantics.

## #1 · State transitions

A · services/chau7-proxy/task.go:245,310,385,568 writes terminal states separately from timestamps. Reassessment can move completion time and emit a second outcome. High risk. Planner design under the existing manager lock follows this table.

| From | Event | Result |
|---|---|---|
| active | replace | abandoned, set timestamp once |
| active | assess | completed, set timestamp once |
| completed | repeat assessment | idempotent success, no new event |
| any other state | terminal transition | typed invalid transition error, unchanged |

Keep HTTP success shape, task state strings and column names. No mixed lifecycle flags found in iOS views via the existing app gate. Preserve independent visibility flags, viewer socket identities and feature settings.

B–D · Gate rejected direct state changes in 89 ms and a three-flag fixture. Proxy and static tests passed. Transition tests preserve timestamps after invalid events. Review identified existing ignored storage errors requiring the next audit.

## #7 · Error handling

A · services/chau7-proxy/task.go:409,429–434,453 ignores metric, persistence and delivery failures, then returns success. High risk of lost outcomes. Write assessment and task completion together, publish only after commit, preserve wrapped cause internally and return sanitized assess_failed at task_endpoints.go:223. Best-effort candidate and task notifications and writes at task.go:234,266–269,300–336,378,467,583–594 need explicit diagnostics without changing signatures. No empty Worker catches or ignored allSettled identified. Existing iOS catch check retained.

B–D · Static rule rejected ignored writes in 66 ms. Full proxy tests and static fixtures passed including forced failure after insert, rollback, sanitized error and successful retry. Reviewed post-commit ordering and unchanged HTTP status and JSON fields. Rust 1.99 desktop check including tests, locked metadata and formatting also passed on Linux.

## #8 · Concurrent access

A · services/chau7-proxy/task.go:479–503 mutates shared metrics under RLock, exposes live task and candidate pointers, and returns manager-owned start results at 319 and 527. High data race risk. Planner design returns detached snapshots including timestamps and pending ID slices under lock. Existing assessment lock and guarded SQL commit own writes. Test ten concurrent assess calls and reader isolation. Relay src/session.ts:596–610 reads and claims ownership without an explicit transaction. Move compare, put and delete inside one retryable storage callback, preserving response statuses and avoiding external I/O inside transaction. iOS existing guard checks late pending fetches and locked submissions.

B–D · Both hazards rejected in 146 ms. Full proxy tests, 137 Node tests, four viewer integrations, formatting and typecheck passed. Ten goroutines produced one assessment. Ten parallel share requests produced one winner and nine conflicts. Diff review preserved internal locked mutation and kept network calls outside the transaction.

## #9 · Duplicate domain policy

A · services/chau7-proxy/task.go:287–321 and 610–638 duplicate task creation, call reassignment, replacement, persistence and notification. Medium drift risk. Planner design shares activateCandidateLocked(tabID, candidate, startMethod, now). The caller owns validation, mutex and timer rescheduling so the deadline loop schedules once. Preserve distinct triggers and start methods. No ad hoc Worker Intl formatters found. Keep existing jscpd provenance policy.

B–D · Gate caught duplicate creation in 86 ms. Proxy and static tests passed. Pinned jscpd at 60 tokens measured 1.15% against 2%. One activation timestamp now marks both replacement and start. Caller retains lock and scheduling. The focused assessment test also passed under the race detector.

## #2 · Resource lifetime — services/chau7-proxy

A · mockup.go:85–105,340–350 accepts events after the flusher exits and leaves idle HTTP connections open. Medium risk of retained events. Serialize cancellation with admission, reject late sends and close idle connections after the final flush. Existing ticker stop, task timer Close and response body defers retained. proxy.go:535 uses an unbounded TLS dial before hijack. Bound only setup and honor incoming cancellation, without limiting established streams.

B–D · Gate rejected both sites in 105 ms. Proxy and fixture tests passed including repeat Close and rejected post-close sends. Lock is released before waiting, final flush preserved. TLS setup limited to 30 seconds with no established tunnel deadline.

## #3 · I/O cascades — services/chau7-proxy

A · task.go:310–312,339–341 runs one update per pending call inside the manager lock. db.go:665 binds a single ID. High latency risk for large candidate batches. Use one parameterized SQLite update over json_each with the same decimal row identifiers. Preserve serial ordering of manager writes and network handshake dependencies. Do not parallelize transactions.

B–D · Gate flagged pending writes in 77 ms. Full proxy tests and static single-Exec assertion passed. More than 1,000 bound values including duplicate and malformed IDs preserved unrelated rows. Review confirmed both callers use the same assignment and no change in lock order.

## #6 · Projections and payloads

A · services/chau7-proxy/db.go:202,733 binds arbitrary LIMIT values. A negative SQLite limit removes the bound. Current HTTP handler at task_endpoints.go:323 already caps at 200 and defaults to 50. Low current risk, high future amplification. Enforce the same maximum for direct calls and preserve zero as empty page. Keep existing projected event data and offset contract. GetRecentCalls is test-only. No SELECT star, GraphQL schema, SSR data or hydration payload found. Retain Worker bundle and iOS asset budgets.

B–D · Gate rejected both methods in 100 ms. Proxy suite, static fixtures and direct limits -1, 0, 1, 200, 201 passed. Existing event response and fallback pagination unchanged.

## #10 · CPU — services/chau7-proxy

A · task.go:686–695 compiles the same anchored verb expression inside a one-element loop for every task prompt. Medium CPU and allocation cost while holding the manager lock. Compile once with identical expression, normalization and capitalization. Startup pricing load excluded. Request body buffering at proxy.go:83 supports inspection and replay. No unapproved request-size cap introduced.

B–D · Gate caught loop compilation in 84 ms. Same-machine 300 ms microbenchmark changed from 40,900 to 1,694 ns/op and 275 to 3 allocations/op. Full proxy and fixture tests passed. Diff retains the anchored regex, match bounds and capitalization.

## #15 · Cache bounds and isolation — apps/chau7-ios/Chau7RemoteApp

A · RemoteClient.swift:238–240,3248,3281–3295 keeps retry counts in a dictionary after the 100-event FIFO evicts older events. Repeated disconnections can leave unbounded orphaned IDs. Medium risk. Bind attempts to the FIFO positions, drain and reset together, carry attempts through send completion. Preserve the three-attempt cap and the shared public buffer API. Pairing changes at 147–179 already clear the old peer after synchronous socket closure. RemoteTerminalHistory.swift:95–155 has an eight-entry TTL, encrypted versioned file, size cap and peer-specific key. Preserve preferences and reconnect retention. No browser storage or query client in this target.

B–D · The iOS check rejected the unbounded dictionary in 180 ms. Gate fixtures and transit audit passed. Swift 6.1.2 parsed all touched sources. An isolated XCTest compiled the actual buffer, event, retry queue and new test on Linux and passed eviction, drain and peer reset. Full app requires Xcode. Reviewed unchanged transport generation fences, event encoding and retry limits.

### #15 · Follow-up — quality runner cache

A · scripts/quality/registry.mjs:858,872 omits the new shared build script from both cache keys. helpers.mjs:68–77 only traces the existing Worker input graph. Medium risk of stale green results after a budget change. Include the build script in both affected sets and cache keys.

B–D · Regression test failed before the graph and input change in 253 ms, passed after in 207 ms. Cache inputs and affected suites agree. No build or runtime protocol change.

## Final verification and scope

- 289 Node tests across repository quality and both Workers, 49 relay integration tests, relay typecheck, both Worker format checks and dry runs passed. Final bundle sizes were 78,352 and 27,775 bytes. Local Vitest reported optional node:inspector compatibility warnings.
- Proxy full tests, race detector, go vet and changed Go formatting passed. The remote service still has two baseline Linux pairing failures described in #4. No attempt to replace Apple machine identity or bypass its checks.
- Desktop Linux compilation including test targets passed with vendored GPUI warnings. No desktop test execution or native Xcode build. Swift package manifests and the isolated queue test passed. Apple-only UI, CryptoKit, simulator and architecture-specific behavior need native CI.
- Source checks are fast targeted heuristics and fixtures, including imports, SQL, typed boundaries, tasks and native UI. They do not prove global reachability, validate every runtime payload, consolidate every native environment read or guarantee absence of other races, leaks and duplicate policies. No web SPA exists in this checkout. Broader type-aware linting, full dependency discovery and native end-to-end testing remain coverage gaps.
- The checklist tracks one scoped pass per topic. In particular #2, #3 and #10 focus on the proxy. #15 covers the iOS peer queue and quality runner. No production deployment, external publication or remote merge was performed.

Final staged review flagged the build diagnostic at scripts/quality/worker-build.mjs:34 for console.log. Switched to the repository CLI output convention and added a cross-target budget test. Both builds and all affected gates passed after correction.

## Repeat audit · main f1eb96a

The 34 original merges #497–530 are present in first-parent history. The first-pass checklist above describes those batches. This review repeats discovery, verifies gate behavior and records new changes separately. Baseline verification passed 289 Node tests, 49 relay integration tests, the relay typecheck and the proxy race suite. Two remote pairing tests depend on macOS ioreg and failed on Linux.

### Wave 1 · #4

- A · scripts/quality/check-exports.mjs:9–26 missed isolated cycles, nested Worker modules and private issue exports. Traverse relative production edges from both Worker roots. Keep named imports used by tests and framework bindings.
- A · apps/chau7-ios/Scripts/audit.mjs:37–61,90–92 counted strings as references and misread URL literals as comments. Keep public SwiftPM exports and extension providers under manual review. Preserve RemotePushComposition.swift:44,70.
- A · scripts/quality/check-go-unused.mjs:6,23–29 missed self-recursive declarations and could flag interface methods. Exclude reflected JSON fields and preserve agent.go:991 for tests.
- A · apps/chau7-next/crates/chau7_next/src/repository/mod.rs:682 and history/recorder.rs:103 have suppressed unused wrappers. Remove only those wrappers, keeping adopt_metadata and the persisted Marker tag. Test-only helpers in monitoring/file_monitor.rs:38 and logging/mod.rs:381 can be test-gated. Review allow attributes on live methods separately.

- B–D · The disconnected Worker fixture failed before the graph change. The gate passed in 124 ms and both Worker reachability fixtures passed. Only static relative paths and literal dynamic imports are resolved. Worker bindings, routes and data flow are unchanged.
- B–D · Four new Swift and Go fixtures failed before patching. All 20 native preflight fixtures passed. Go completed in 97 ms and iOS in 195 ms. The Go preflight handles self-recursion in single-line free function declarations and implicitly used Close methods. Shared Go names, Swift extensions with inferred receivers and computed imports still require manual review. No runtime changes.

- A · Under apps/chau7-next/crates/chau7_next/src, live methods still suppress dead_code at ai/events_out.rs:31, pane.rs:1392, notifications/mod.rs:315, monitoring_status.rs:45, remote/mod.rs:382, data_explorer.rs:109 and mcp/sources.rs:110. Remove the suppressions to restore compiler feedback. Keep the documented LOG-008 and LOG-010 logging controls, MON-004 and conditional platform hooks.
- B–D · Desktop gate caught both dead wrappers, then all seven live suppressions in 290 ms before removal. Clean rerun took 641 ms. The two test helpers now compile only for tests. The Linux app binary and test checks, format and 29 targeted recording tests passed. A repeat binary check exposed one unused import, now qualified in the test helper. Review confirmed the persisted Marker tag, app bindings and metadata writes are intact.

### Wave 1 · #13

- A · scripts/audit-non-app.mjs:12,159 scans only top-level Worker sources and regular dependencies. Optional dependencies, peers and nested imports could escape review. Extend the existing zero-runtime-dependency gate. Both manifests use dev tools only. Found no heavy Worker imports or web SPA. Keep Go SQLite, OS, WebSocket and crypto packages and native rendering engines. Chau7Core has no SwiftPM runtime dependencies.
- B–D · The optional-package fixture failed before the patch. 23 service and bundle checks passed afterwards, including oversized split chunks. The service gate ran in 52 ms. Both formatting checks and dry runs passed at 78,352 / 90,112 relay bytes and 27,775 / 32,768 issue bytes. No dependency or runtime changes.

### Wave 2 · #11

- A · apps/chau7-next/crates/chau7_next_core/src/notifications/codex_notify.py:234 omits explicit SQLite URI handling. The full Linux core suite produced 2,614 passes, two ignored tests and one failure at hooks_test.py:324. The failure depends on SQLite USE_URI. Explicitly enable URI processing to apply mode=ro on both builds, preserving exact-ID and foreign path checks.
- A · services/chau7-proxy/aethyme.go:259 and mockup.go:309,372 copied untrusted response bodies into errors logged by the flusher. Remove body reads and retain provider, operation and HTTP status. Proxy environment reads go through config.go:93. Relay auth.js:31–41 requires both development switches. Keep the existing fail-closed behavior.
- B–D · The 62 ms service gate and three HTTP probes rejected body leaks before remediation. The focused SQLite check failed on both runtimes before remediation. 25 hook tests now pass on each Python and Rust core passed 2,633 tests with four ignored after enabling loopback. Desktop binary and test checks passed. Go race suite, vet, 13 auth tests, 24 service and bundle fixtures passed. Gitleaks found no leaks in the 42 commits scanned from f067eb1. Updated wrangler.toml:10 to document both required development settings. No changes to authentication policy or provider success handling.

### Wave 2 · #5

- A · services/chau7-relay/src/session.ts:245,402,468,533 casts persisted socket attachments and line 387 casts a phone-list body. Invalid state can interrupt revocation or route malformed viewers. Narrow unknown values by socket role and fail closed. Keep existing credential admission, pairing, viewer tombstones and token formats. The issue intake checks object shape before use. The relay uses strict indexing, but JavaScript still lacks full type checking.
- B–D · Extended the unchecked-input rule. It rejected session.ts before implementation in 101 ms and passed after in 50 ms. 101 relay unit tests, 51 integration tests, typecheck, formatting and the 79,441-byte dry run passed. Closed viewers and iOS connections without phone IDs remain supported. Invalid saved records confer no access.

### Wave 2 · #12

- A · services/chau7-proxy/task.go:427,461 redundantly tests successful aggregate reads for nil. db.go:659–675,859–875 always return a populated aggregate on success including zero-row queries. Share the application of metrics after error handling. Preserve optional analytics, legacy storage and missing snapshot branches. Relay pending expiry and viewer fields still have legitimate absence cases.
- B–D · The nil-guard check failed on the previous assessment and passed after the change in 92 ms. All 25 service and build checks and focused race-enabled assessment, current-task and baseline tests passed. Review confirmed errors still propagate during assessment and leave a logged snapshot fallback during read-only queries.

### Wave 2 · #14

- A · scripts/audit-non-app.mjs:38,180 misses cycles via directory index modules, rejects valid parent imports inside a Worker and allows escapes spelled with ./../. No direct SQL in Go endpoint files or direct network in checked Swift views. Planner design uses one relative resolver for both Worker graphs. Normalize each target inside its own src root. Only issue worker.js may cross into the two shared auth and token helpers. Forbid adapters importing a Worker entry. Preserve routing and transport interfaces.
- B–D · New nested import fixture failed first. The revised service check passed in 96 ms, 28 service, export and bundle checks passed, as did iOS preflight and relay typecheck. Confirmed no application changes and no new cycles.

### Wave 3 · #1

- A · services/chau7-proxy/task.go:149–166 returns early on a manual header, leaving old project and idle history. Lines 185–193 treat a completed task as active for session detection. Either can misclassify the next call. Planner transition table under the existing manager lock follows.

| From | Event | Result |
|---|---|---|
| any | manual start succeeds | active with refreshed session, project and activity |
| active | same project immediately after start | stay active |
| completed or absent | changed session | new-session candidate |
| active | changed session alone | retain existing task |
| completed | repeat assessment | keep original outcome |
- B–D · The new manual-start regression failed with a spurious candidate. The detection gate rejected the previous absence check in 76 ms. Focused task, grace, assessment and lifecycle race tests and 26 fixtures passed. Existing state literals, completion timestamps, header names and grace ordering are unchanged.

### Wave 3 · #7

- A · services/chau7-proxy/proxy.go:101 discards processing errors. task.go:556 changes a live name before UpdateTask succeeds. Report tracking failures while preserving upstream forwarding. Publish a new name only after a successful update.
- A · task.go:240–316 logs insert, abandonment and reassignment failures as if they were secondary delivery failures. This can report a task that was never saved. Commit the replacement, prior state change and pending calls together. Publish and notify only after commit. Leave failed candidates retryable with a timer delay.
- A · task.go:321–353 can delete a candidate after unsuccessful reassignment. Preserve the existing dismissal response and retain pending work on errors. Keep IPC and analytics as secondary notifications.
- A · db.go:772–777 skips scan failures and discards malformed event data errors. Return a sanitized read failure rather than a partial or corrupt page.
- A · db.go:269,486–487,555–586 also discards timestamp, schema scan and migration errors. Handle both supported timestamp formats. Inspect existing columns, close schema readers before DDL and propagate failures. task_endpoints.go:239,283,353,359 ignores optional lookup and response encoding errors. Report those without retrying committed writes.
- B–D · Tests reproduced a visible failed rename, a false successful replacement, a lost dismissal, corrupt reads and an ignored migration failure. The static checks rejected the original patterns in 51–177 ms. All proxy race tests, vet and 26 fixtures passed. Transaction review confirmed commit before IPC and reassignment rollback, with one-second automatic retry delay on persistence failure. Database columns and HTTP envelopes remain unchanged. Dismissal storage failures now use the existing 500 db_error envelope instead of reporting success.

### Wave 3 · #8

- A · services/chau7-proxy/proxy.go:311 and task.go:614 attach a completed request to whichever candidate now occupies its tab. In-flight records can be lost on confirmation or assigned to a replacement. Planner design captures one private assignment pointer per candidate under the manager lock. Pending → append to that candidate only. Confirmed → original confirmed ID. Dismissed → previous active ID if any. Superseded without a mapping → leave unassigned. Resolve after successful persistence, without an unbounded history map. Verify ten overlapping requests, a replacement and a dismissal.
- B–D · The 79 ms service check caught tab-only completion. Ten late completions followed by dismissal, repeated three times under the race detector, preserved all eleven mappings and left the new candidate untouched. Full proxy race suite passed. No change to network or database identifiers. Internal executable methods now carry a pending assignment or persistence error. Snapshots expose neither.

### Wave 3 · #9

- A · services/chau7-relay/src/worker.ts:69 trims bearer payloads, session.ts:347,592 repeat the logic and line 220 strips only the prefix. A token admitted with extra spaces can produce a socket without a valid key. Planner design moves the exact Worker parser to auth.js for admission, replay, phone and attachment handling. Keep issue intake's case-insensitive scheme policy separate. jscpd baseline 1.15% over 878 files at 60 tokens. Preserve unrelated layout and native framework clones.
- B–D · Static gate detected two files in 71 ms and cleared in 87 ms. Live local socket test confirmed a trimmed token retains the admitted key. 101 unit and 52 integration tests, 27 gate fixtures, typecheck and dry run passed. Clones stayed below 2% at 1.15%. No credential verification, nonce, role or token format change.

### Wave 4 · #2 · services/chau7-relay

- A · src/validation.js:59 rejects declared oversize without cancelling the request. src/worker.ts:234,239 and src/session.ts:530,943,970,992 leave unused internal responses unread. Cancel owned bodies without buffering and report cancellation failures without changing status handling. Leave forwarded WebSockets and consumed error payloads with their existing owners.
- B–D · The subrequest check rejected discarded responses in 71 ms. The size fixture failed before cancellation, then passed with the same 413. All 102 relay unit tests, 52 integrations, typecheck, format and build passed. Cancelled only discarded streams. No successful body or upgraded socket was cancelled.

### Wave 4 · #3 · services/chau7-relay

- A · src/session.ts:699–707,922 requests the same APNs broker token per recipient. Fetch once after confirming recipients exist, then fan out concurrently. Keep failures isolated per delivery. Lines 602,826,844 repeat the nonce, registration and pending reads already issued at 754. Return the retained values from expiry inside the transaction. Preserve nonce expiry inclusivity, lock ordering, and register-after-unregister sequencing.
- B–D · The per-recipient token check failed in 106 ms before the change. Two-recipient mixed success and failure tests assert exactly one broker request. All 102 relay unit tests, 52 integrations, typecheck, formatting and dry run passed. Empty deliveries skip provider access and existing failure responses are preserved.
- B–D · Second check detected immediate rereads in 86 ms. Expiry returns only live values, with null-prototype maps for client-supplied names. Alarm updates and grants still share the same transaction. 28 static fixtures, 102 units, 52 integrations, typecheck, formatting and dry run passed.

### Wave 4 · #6

- A · services/chau7-relay/src/session.ts:564,958,982 and worker.ts:240 fully buffer internal share and provider bodies before reading just a device ID, reason or token. Use the existing 64 KiB streaming limit, return only the required fields, preserve status-only APNs fallback. Proxy db.go:218–226,748–751 still uses named projections and bounded pagination. No browser SSR or GraphQL surface found.
- B–D · The source check identified both modules in 67 ms. The bounded reader now handles all four paths. Malformed share lookups return the existing unknown-code response. 28 gate fixtures, 102 unit tests, 52 integrations, typecheck, formatting and the 79,854-byte dry run passed. No public payload fields changed.

### Wave 4 · #10 · services/chau7-proxy

- A · task.go:394,558 scans every tab under the exclusive lock for each assessment and rename. Repeated updates across N tabs cost O(N²). Index current IDs by tab association, publish after a successful start, remove superseded IDs, and look up the live snapshot by tab on each access. Benchmark misses over 10,000 tabs and test replacement, completion and stale IDs. Retain the single shared task verb expression.
- B–D · Static gate detected scans in 83 ms. The synthetic 10,000-tab miss took 107,593–109,285 ns/op before indexing and 18.40–19.33 ns/op after, with zero allocations per lookup. This measures the lookup only. Focused race tests and 28 gate fixtures passed. Review confirmed completed snapshots are resolved through the tab map and failed starts leave the index intact.

### Wave 4 · #15 · services/chau7-proxy

- A · aethyme.go:53–66,97–225 stores unbounded maps, shares mutable pointers, repeats concurrent cold reads and can repopulate stale results after ClearCache. inject.go:366–430 retains every path including negative entries. Use a client-local or injector-local TTL/LRU with bounded in-flight records and per-key coalescing. Keep the existing five-minute metadata and 30-second injection lifetimes. Start with 256 entries per cache. Preserve independent client credentials, resource types and override roots. Cache missing injection files only within the prior TTL. Avoid caching transport or parse errors.
- A · mockup.go:93,259 caps retries only after failure. The live queue can grow while a flush is blocked. Apply the existing ten-batch limit at admission, report overload and test a stalled sender. Active tasks, durable records and session-trigger state are not evictable metadata caches.
- B–D · Gates caught unbounded admission and metadata maps in 133 ms and the repo map in 80 ms. Reproduced caller mutation, a stale post-clear refill and stale parse failure. Verified ten callers, TTL, LRU, retry, clear, isolation, repaired documents and blocked queue recovery. Full proxy race suite passed. New distinct keys bypass retention when all slots are in flight. Limits count entries. Individual payload sizes can vary. No client logout mechanism exists in this module. Long-lived tab state and external file changes within the original TTL remain separate concerns.

### Verification follow-up · remote pairing tests

- A · services/chau7-remote/internal/agent/agent_test.go:350,1038,1058 uses the host identity even for isolated persistence fixtures. Two tests failed on Linux and the unwritable-directory case stopped earlier than intended. state.go:140 already supports a UUID lookup dependency, with fixtureUUID in state_test.go:14. Feed that fixture only to tests. Production must keep using machineUUID with no fallback. Assert both a persisted round trip and rejection on lookup failure.
- B–D · The two baseline failures now pass, the fixture verifies encrypted state reload and the added unavailable-identity case confirms no new trust or file. The entire remote Go test suite passed both normally and under the race detector. Reviewed the production call chain. It still supplies machineUUID and uses the existing persistence implementation with no alternate runtime source or fallback.

## Repeat audit verification

The second pass covers all 15 topics in sequence from f1eb96a. The earlier merged checklist remains historical. This series contains 34 local commits, each touching three to five files. It changes no public route, JSON field, database column or published package export. Operational differences include explicit storage failures, bounded queues, and rejection of malformed or oversized internal messages.

| Check | Result |
|---|---|
| Node quality and Worker tests | 303 passed |
| Relay | 52 integrations passed, typecheck passed |
| Worker formatting and dry builds | Both passed. Relay 79,854 / 90,112 bytes. Issues 27,775 / 32,768 bytes |
| Go proxy and remote | Both normal and race suites passed, both vet runs passed, changed Go files formatted |
| Rust desktop | Linux binary and test compilation, formatting and gate fixtures passed. Core suite 2,633 passed, four ignored. Existing GPUI documentation warnings remain |
| Python | Repository scripts smoke test passed. All 25 desktop hook fixtures passed on both Python builds |
| Fast source gates | Services 51 ms, Go 108 ms, Worker exports 129 ms, iOS 172 ms, desktop 325 ms in a local run |
| Duplication and secrets | jscpd 1.14% with 60 tokens and 2% limit. Gitleaks ran with redaction over the audit range |

The new static rules are targeted source checks with negative fixtures. They cannot establish full reachability, detect every scheduling error or certify all dependencies and inputs. The yellow passes cover the named modules. No full Apple simulator, Xcode or macOS app run was available. The remote tests use the repository identity fixture for persistence and still require an actual machine identity in production. No live provider delivery or production deployment was performed. The broker was unavailable. Local Git, compiler and test results do not constitute a hosted CI run for the second pass.

## Performance follow-up on fd748d4

Focused measurements compare the code after the second audit with the same input on the same host. Wall clock results cover local operations only.

- `services/chau7-proxy/inject.go:155` copied the rule list and repeatedly normalized triggers. Readers now hold an immutable snapshot. The new isolation test originally failed on both allocations and trigger mutations. The race suite passed after the change.
- `services/chau7-proxy/db.go:132,679,782` repeated bindings across three writes. Reuse prepared statements with distinct column lists. A migration fixture checks omitted defaults, NULLs, zero values and request IDs.
- `apps/chau7-ios/Chau7Core/Sources/Chau7Core/RemoteFrame.swift:57` appended individual header bytes. The fixed-size read and write preserve offsets, unsigned lengths and wire bytes. Linux Swift 6 typechecking and 25 frame/grid tests passed. Xcode verification remains outstanding.
- `apps/chau7-next/crates/chau7_next_core/src/escape_sanitizer.rs:79` allocated on every regex pass. Borrow unchanged text, run relevant patterns in order, and combine control removal and space collapse. The optimized and original outputs matched across 32,768 generated cases. The new regression covers adjacent escapes and space separated by control characters.

- `services/chau7-proxy/proxy.go:98,120` decoded complete message histories twice. A shared projection preserves independent model and preview failures. Multipart, legacy prompts and malformed bodies have focused tests.
- `services/chau7-proxy/proxy.go:162` buffered fragmented SSE twice. One framer feeds accounting and optional progress. `metadata.go:360` bypasses decoding only when Anthropic accounting fields cannot occur. Tests cover Unicode, escaped keys, oversized fragments, zero cache counts and independent failures.
- `services/chau7-relay/src/session.ts:602,807` enumerated retained entries repeatedly. The expiry loop counts live entries once. Tests cover 1,999 live entries plus one expired entry, replay and full capacity.
- `services/chau7-proxy/db.go:211,250` applied a UTC conversion to the entire history and copied nullable values. Bound the exact UTC filter with an indexed range including adjacent days for offsets. The query-plan test changed from a scan to a bounded search. Recent reads scan into the result slice.
- `services/chau7-proxy/router.go:92` repeated header reads on known routes. `proxy.go:402` created a map per key. Share path predicates and canonicalize keys once. A mixed-case forwarding test failed before the change and passed afterward.
- Proxy tests now share server and database fixtures, close timers before SQLite, and require a persisted record without sleeping.

The six-run local medians on Linux include 10.13 to 0.111 ms for daily totals over 30,000 calls, 8.71 to 0.878 ms for 1,024 SSE deltas with IPC off, and 1.48 to 0.428 µs per Swift frame round trip. Progress calculation improved 1.56–1.80×. Disk writes varied and did not show a reliable 2× gain. These fixtures exclude production network latency and device UI rendering.

Go tests, shuffled race checks, vet, 303 Node tests, 53 relay integrations and both Worker dry runs passed. Rust core passed 2,634 with four ignored. Production source in the changed files fell by 8,022 bytes excluding tests. The stripped Linux proxy grew by 4,096 bytes and the relay bundle shrank by 139 bytes.

## Build and test follow-up · base 674bb22

- `services/chau7-proxy/db_concurrency_test.go:39,58`, `mockup_test.go:159`, `integration_test.go:730` — real sleeps on retries and asynchronous fixtures. High confidence from package JSON timings. Virtualize just the retry clock, signal actual delivery, seed event history when IPC is disabled. Preserve real locks and timers in integration cases.
- `services/chau7-proxy/task_test.go:11`, `db_test.go:14` — repeated migrations and serial independent private databases. Use a copy of a closed database in isolation, retain fresh migration coverage. Risk of resource overlap is checked by shuffled race tests.
- `services/chau7-relay/vitest.config.ts:25` — each serial integration file boots a Worker. High confidence from per-file startup. Reuse a runtime, reset durable storage per case, restore bindings and mocks, close sockets in `test/integration/phones.test.ts:113,130,138`. Prove isolation by reusing the same storage key and changing credentials twice. Keep real Workers execution and the production configuration.
- `apps/chau7-next/Cargo.toml:50–58` — `profile.dev` optimizes the workspace at level 1 and dependencies at level 2. `cargo build --lib` and inherited `cargo test` both pay optimization costs. High confidence from manifest inspection and a 158.66 s cold core build. Restore Cargo's unoptimized development defaults, retain line tables, debug assertions and macOS build-tool stripping overrides. Check the manifest before Cargo resolves packages via `scripts/check-helper-deps.py`. Risk is slower debug execution. Searches for `profile.dev`, `profile.test` and `CARGO_PROFILE_DEV` exclude vendor snapshots, generated targets and release builds. `scripts/build-mode.sh` selects `--release` independently. No production API or packaging change.

### Verification on four Linux CPUs

- Three paired runs against `674bb22` gave median command times of 6.016 → 1.536 s for `go test -count=1 -json ./...` and 15.847 → 4.476 s with `-race`. All 404 named cases and subtests matched on every run. The relay integration command went from 6.293 to 2.656 s, including npm startup. All 53 previous cases and both new isolation checks passed. Three shuffled relay runs and three shuffled proxy race runs also passed.
- The first Rust core build, test compilation and run went from 396.20 to 160.66 s with empty Cargo targets and the same downloaded dependencies. Compiling tests after the library took 226.841 → 83.510 s. Running already-built tests was slower at 10.996 → 12.593 s median over three pairs. This change favors development build time. All six Rust runs matched on 2,634 passing and four ignored cases. The desktop binary and test typecheck passed. No release or Apple packaging timings were taken.
- The Linux CI helper rejected four synthetic development and test profile violations individually in 0.04–0.07 s and accepted the updated manifest. Its scope is blanket opt-level settings in the workspace manifest. It permits individual crate tuning and does not inspect shell overrides. TOML comparison confirmed that only the two development optimization levels changed.
- Both Go race suites and vet, 303 Node cases, relay TypeScript, both Worker dry runs, formatting, native boundaries and reachability checks passed. The local host has no Xcode. Hosted pipeline status is tracked separately.

### Linux desktop command fixture · base a1a6a8d

- `apps/chau7-next/crates/chau7_next/src/monitoring/aethyme_delivery.rs:670,710,730,968,1008` creates and edits shell executables in concurrent tests. Two hosted Linux reports at lines 773 and 1016 recorded zero delivery or incomplete claims instead of one. A scratch Rust harness using the same Runner, core capture code and Unix tests passed all 17 normally. Retaining a writable descriptor to the generated script reproduced the zero-delivery failure with Linux error 26. High confidence in the local race, uncertain about its frequency on hosted runners.
- Search for `runner.executable`, `set_permissions` and `std::fs::write` identified four script writes. Plan to check this pattern before Cargo and run one immutable Unix test fixture with response controls in each test's private directory. Preserve subprocess argument order, delivery fencing, unsupported CLI, cancellation, oversize output and uncertain acknowledgement semantics. The production resolver and timeout policy are excluded. Verify executable permissions and repeat parallel tests.
- The manifest check rejected the real script writes in 0.091 s and three synthetic writes individually in under 1 ms. The checked-in executable now reads only per-root fixture controls. The held-descriptor reproduction passed and the isolated Runner harness passed all 17 Unix cases five times with eight threads. The second root models its own failed acknowledgement, preserving both acceptance entries. Workspace formatting, reachability, native checks and the Linux desktop binary and test typecheck passed. Production Runner code is unchanged.

### Proxy deadline assertion · base 8b96b1f

- `services/chau7-proxy/task_test.go:667` ignored a possible persistence error and a false dismissal. High confidence from the existing golangci-lint errcheck diagnostic on #565, where the call was at line 624. Record the dismissal result and timer state while holding the manager mutex, then report errors only after unlocking to keep cleanup safe. No change to production timers or dismissal semantics.
- A local run of pinned golangci-lint v2.14.0 on the archived pre-fix tree caught the deadline error plus unchecked IPC cleanup at `stream_capture_perf_test.go:70` and `streaming_sse_test.go:125,138`, a dynamic seed read at `task_test.go:38`, and a noncanonical map lookup at `proxy_test.go:721`. Use a checked cleanup helper, read the fixed seed from the test directory and mutate the source slice directly to preserve the lowercase-header case. All six findings concern test code.
- Final checks passed on both Go services with the pinned linter and vet. Both streaming benchmarks ran and the proxy race suite passed with shuffling. A fresh three-pair comparison after the fixes matched all 404 named cases per run. It supersedes the earlier Go timings above. The full command improved from 5.760 to 1.676 s (3.44×), or 12.572 to 4.830 s (2.60×) with the race detector. Package execution alone improved from 5.093 to 0.830 s and 11.726 to 3.889 s respectively.

### Hermetic build upgrade · base 7f5f9ba

| Baseline location | Risk observed | Change and regression check |
| --- | --- | --- |
| `scripts/quality/runner.mjs:144-158`, `.github/workflows/ci.yml:38,120` | A moving fallback base changed the affected files. Six of seven sampled jobs reported different file counts. | Use the PR event base and verified checkout, plan setup once, verify the gate set at execution and include deletions and both sides of renames. Seven replays restored iOS tests for #532 and removed unnecessary simulator tests for #541 and #544. |
| `scripts/quality/runner.mjs:264,299`, `scripts/quality/registry.mjs:653,672` | A pass could be cached for a changed input. Some tools, targets and configuration were missing from cache keys. | Reject drift, scope dependencies to each gate and disable reuse if required tools are missing. Replaying the original failure executed both versions and rejected the second. |
| `.github/workflows/ci.yml:58,73,89` | Unpinned tools and repeated source builds made setup inconsistent. | Verify pinned release archives and Python wheels, check tool versions, populate shared caches only from main, and test tampering and missing pins. |
| `crates/chau7_terminal/build.rs:6-16` | Desktop compiled a header generator it skipped at runtime. A warm build could miss a deleted tracked header. | Make header generation optional, write only to Cargo output, compare the public header in a test and check the desktop dependency graph. Isolate child working directories in the Linux PTY tests. |
| `apps/chau7-ios/Chau7RemoteApp/Chau7RemoteApp.xcodeproj/project.pbxproj:435-453` | The Rust phase always ran and could share outputs across configurations. | Track source membership, declare the actual archive, isolate outputs by target and configuration, and publish atomically. Script tests cover missing outputs, failed publication, unchanged timestamps and architecture selection. |
| `services/chau7-proxy/build.sh:25,68` | Clock time and checkout paths changed binary contents. | Derive default build time from the revision and trim paths. Three comparisons produced identical unsigned binaries from clean checkouts and retained clean VCS metadata. |
| `scripts/ci-lib.sh:84-89`, `scripts/ci-local-relay-ts:20-31`, `scripts/quality/worker-build.mjs:28-34` | Install timestamps and global tools could hide a failed check. | Fingerprint local installs, invoke the package tools and propagate failures. Both Worker dry runs stayed within their budgets. |
| `.github/workflows/chau7-next.yml:104-131` | Live system packages and mutable lockfiles affected checks. | Pin the Linux base and Ubuntu snapshot. Fetch the locked graph, run offline with read-only inputs, then check the checkout for changes. Keep advisory refreshes separate. |

Three paired runs on Linux compared `7f5f9ba` with `41a138a` using Rust 1.99.0, four jobs and a populated registry. In `apps/chau7-next`, median `cargo check --frozen -p chau7_terminal --lib --jobs 4` took 19.585 → 13.767 s with empty targets and 0.462 → 0.396 s immediately afterwards. The desktop normal and build graph dropped from 582 to 574 packages. These measurements cover the terminal check only. The upgrade keeps the existing native build tools.

All 201 quality tests passed three times. Three frozen shared Rust runs passed 195 library tests and the header comparison each time. The pinned Linux image also passed the desktop terminal check, shared Clippy and the same 196 tests with only loopback available. One unit test and one doctest remain ignored. Workflow lint, ShellCheck, the broader Linux desktop typecheck, proxy race tests and vet passed. The Linux host could exercise the Xcode scripts through fixtures only. Native simulator, signing and hosted macOS timings remain unverified. No public API, published header, route or database change was required.

### Swift formatting follow-up · base 11c62e4

- The macOS full-suite logs for #582 and #584 stopped at SwiftFormat. The pinned 0.63.1 formatter reported the same two files in the existing Chau7Core package. At `Sources/Chau7Core/DataLittleEndian.swift:5-24` it normalized the private integer parameter, multiline helpers and documentation. At `Tests/Chau7CoreTests/Remote/RemoteFrameTests.swift:6-7` it wrapped the frame initializer. The bytes, offsets and assertions are unchanged.
- Rerunning the formatter across Sources and Tests reported zero files needing changes. SwiftLint 0.65.1 with SourceKit and strict mode reported zero violations in 78 files. All 18 RemoteFrame tests passed three times in a focused Linux Swift package using the actual frame and integer sources. This verifies the reported failure locally. macOS verification requires a run containing this follow-up.
- The hosted Linux desktop jobs for #596 and its main merge both passed, including frozen Clippy, workspace tests and the checkout consistency check. Across three pairs of clean checkouts of `11c62e4`, the unsigned proxy binaries matched. All 80 Linux terminal exports matched the baseline in both header configurations. Three Swift bridge round trips using the iOS declarations and Linux static library passed.

### Universal simulator archive · base 6b59558

- The macOS run for #598 passed 493 core tests. At `apps/chau7-ios/Chau7RemoteApp/Chau7RemoteApp.xcodeproj/project.pbxproj:694,739` the build phase declared one `arm64_x86_64` directory but the linker received two search paths ending in `arm64` and `x86_64`. Keep the list expansion quoted in both configurations and retain architecture isolation.
- The new project check rejected the existing unquoted list. The generic iOS simulator build on macOS is the integration check for the resulting linker arguments.

### Performance budget verification · base 6b59558

The [measurement guide](scripts/benchmarks/README.md) distinguishes local
edits, cold dependency builds, complete workflows and peak process memory.
The budget checker rejects incomplete samples and reports missed thresholds
without rounding. The local edit and peak RSS comparisons fall short of the requested targets.

| Source and risk | Change and regression check | Observed result |
| --- | --- | --- |
| `.github/desktop-check.sh:10` · compiler caching can slow one-file edits | Preserve local Cargo incremental mode. Use sccache for exact restored caches and seeding on main. Test Docker arguments and failed cache restores. | Three checks with incremental off versus on took median 1.796 → 0.680 s (2.64×). Separate empty targets with dependencies cached took 29.31 → 7.32 s (4.00×). |
| `crates/chau7_terminal/src/terminal.rs:1742` · folded rows allocated a second grid | Reuse the captured grid and compare exposed fields across 6,000 snapshots. | At 1440×360, peak RSS fell 48,212 → 37,644 KiB (21.9%). The two engine grids plus the output already need 34,972 KiB, above the 33,748 KiB target. |
| `services/chau7-proxy/proxy.go:83,164` · buffer growth repeatedly copied known payloads | Bound initial reservations, keep streaming behavior and verify upstream reuse. | With 512 KiB each way, allocated bytes fell 65.2%. Eight clients × ten requests reduced median process peak 34,356 → 30,344 KiB (11.7%). A pool increased RSS and was discarded. |
| `crates/chau7_terminal/Cargo.toml:18` · regex filtering linked into the embedded library | Preserve default SDK regex support. Check embedded Linux release size and compare all 80 exports. | The embedded shared object fell from 3,149,344 to 1,420,888 bytes in the isolated comparison. With the pending lockfile upgrades the combined binary used 1,420,944 bytes. Static archive savings were below 1%. App size remains unmeasured. |
| `scripts/ci-local:24`, `scripts/quality/registry.mjs:719` · serial independent checks and unnecessary native builds | Overlap service and native checks, propagate both failures, select tests via frozen metadata and fall back to the full workspace. | Eight planning fixtures selected four simulator builds instead of six. The 2× whole-workflow target needs matched hosted runs. |
| `apps/chau7-ios/Scripts/build-rust-terminal-ios.sh` · repeated simulator compilation | Validate architecture, toolchain, SDK, deployment target and input identities before reuse. Build on a miss. | The simulator linker fix passed the full macOS job in #599. The cache and universal builds require separate integration checks. |

The initial combined checkout with the pending Rust and Actions upgrades
passed three rounds of 215 Node, nine Python and 197 Rust tests each, with
two Rust tests ignored. Clippy, Ruff, ShellCheck and actionlint passed.
Three local and three network-isolated loopback Bazel rounds restored all
five actions and reran two after editing. Distributed performance is unknown.

## Third audit on main 4af79d04

The starting tree includes all eight reconciled drafts. Locations below refer to that tree. The existing checklist records the original work. This pass repeats the gates in wave order and emphasizes changes since f1eb96a. Aethyme was unavailable. Work used a clean Git worktree and repository hooks.

### Wave 1

#### #4 · Reachability

- A · scripts/quality/check-exports.mjs:5,25 treats examples in strings or block comments as live Worker imports, masking an orphan. Ignore literal examples while retaining side-effect and literal dynamic imports. apps/chau7-next/scripts/check-rust-reachability.mjs:111–139 follows GPUI but skips disconnected private core modules. Add core library and Cargo binary roots to the traversal.
- A · The two Worker entries, both Go executables, Rust library and GPUI entries, and iOS app and widget passed existing preflights. The reader is mounted from views/help_window.rs:18,91 and the input controls from TerminalView.swift:74,205. Keep platform fixtures, framework callbacks and external SDK exports. No deletion was justified.
- A · apps/chau7-ios/Scripts/audit.mjs:89,209 treats every ButtonStyle as an entry. An unused copy of RemoteActionStyle passes. Follow style declarations from real controls and preserve makeBody callbacks.
- B–D · New fixtures rejected the old gates for both SwiftUI style protocols, four Worker examples and a disconnected Rust module pair. The repaired checks passed on 284 core and 327 GPUI files in 498 ms, Worker exports in 97 ms, Go in 116 ms and iOS in 137 ms. All 28 named Node cases and the Rust fixtures passed. Reviewed only tooling changes. The Worker scanner remains lexical and cannot resolve computed paths.

#### #13 · Dependencies and delivery

- A · services/chau7-{relay,issues}/package.json contain only developer tooling. SQLite, WebSocket, crypto and renderer dependencies serve native features. Chau7Core/Package.swift:10–20 adds no runtime package. Neither new feature adds a manifest or lockfile. No new deferred browser chunk or SPA entry exists.
- B–D · scripts/audit-non-app.mjs:205–209 rejected optional and peer dependencies and the nested import fixture (68 ms on the live tree). All 33 service, bundle and budget checks passed. Locked dry runs measured 79,715 / 90,112 relay bytes and 27,775 / 32,768 issue bytes. Desktop assets measured 203,120 bytes in 49 ms. No safe dependency removal or packaging change identified.

### Wave 2

#### #11 · Configuration and secrets

- A · services/chau7-proxy/main.go:67–82 prints configured endpoint paths and URL parser errors. baseline.go:25 and mockup.go:324,330,335 print wrapped transport errors containing paths or context-pack identifiers. Remove URL values at startup. Classify network errors for logging while preserving original errors for callers and HTTP status diagnostics. The Help controls require exact flags and absolute paths. Live editor permissions are checked again at use. Gitleaks found no leak in the 27 commits since 52a6e505.
- B–D · The new log rule flagged eight sites in 52 ms and passed in 62 ms after remediation. Wrapped URL, timeout and status cases, configuration and provider race tests, vet and 31 Worker gates passed. The log adapter preserves errors for callers. No changes to routing, retries, or API responses.

#### #5 · Boundary validation

- A · apps/chau7-next/crates/chau7_next/src/views/help_window/reader/persistence.rs:93–98 silently coerces a negative, fractional or nonnumeric stored cursor to zero. A narrowing cast can also truncate on small platforms. Require an unsigned in-range cursor when present and retain old first-page records with no cursor. chau7_next_core/src/library/wire.rs:30–33 accepts revision control characters that the persistence reader rejects. Reject them during negotiation. Keep actual source revisions separate from page revisions. The relay has strict indexing and a typed attachment reader. Worker JSON is parsed inside admission and validation adapters.
- B–D · Tests reproduced a negative cursor becoming zero and a control character being misclassified as a stale pin. Both now reject invalid inputs. A focused harness compiled the actual reader, persistence and atomic-file modules. It passed 22 tests in 0.53 s with two external integrations ignored, plus Clippy. The live boundary guard, formatting, relay typecheck, 102 relay units, 55 Worker integrations and 20 issue tests passed. No changes to the saved schema or wire format.

#### #12 · Normalize once

- A · apps/chau7-next/crates/chau7_next/src/views/help_window/reader.rs:163–171 clones a pinned query and overwrites that same revision on every reply, even for history traversal. Pin the displayed query once and clone it only on insertion. Keep optional diagnostic values, guest state, and the first-page compatibility case. Proxy task.go:425–445 already uses validated aggregate values.
- B–D · The redundant repin was caught at line 164 in 46 ms. The revised gate passed in 75 ms. The reader harness, 27 service fixtures, formatting, Ruff and desktop graph checks passed. The history limit, ordering, persistence, pending-read cancellation and page revision are unchanged.

#### #14 · Layers

- A · apps/chau7-next/crates/chau7_next/src/views/help_window/reader.rs:49–54 rereads CHAU7_KNOWLEDGE_ROOT after core Library::configured validated the path. Separate reads can disagree about which repository owns saved state. Reviewed design uses a borrowed repository path on the internal desktop Library. The UI passes it to persistence and has no independent authority over the root. Preserve DataRoot and all public SDK and protocol interfaces. Core remains independent of GPUI and the CLI stays in its adapter.
- B–D · The new reader check rejected the second root lookup in 49 ms. Boundary checks passed in 45 ms and native layering in 83 ms. All 27 service fixtures, including Worker cycles and root escapes, passed alongside the focused reader suite and Clippy. Reviewed dependency direction and lifetime of the borrowed path. No new dependency or changed key encoding.

### Wave 3

#### #1 · State transitions

- A · apps/chau7-next/crates/chau7_next/src/views/help_window/reader/results.rs:97–109,131–158 stores an error inside a copyable preview string and tracks the action independently. The old copy button can copy a rejection. Reviewed transition design below. The operator ticket is independent of terminal draft delivery. Preserve the Swift Delivery enum and proxy task literals.

| Prior preview | Event | Result | Allowed actions |
| --- | --- | --- | --- |
| Any | Selection change or page reset | Empty | None |
| Any | Prepare fails | Rejected with explanation | Retry |
| Any | Prepare succeeds | Ready with action and text | Copy or choose destination |
| Ready | Confirm after recheck | Remain ready and clear destination | Insert only on exact match |
| Empty or rejected | Stale copy or confirm callback | Unchanged | None |
- B–D · The old optional fields triggered the new rule in 54 ms. The enum has exhaustive Ready, Rejected and Empty rendering. Copy and delivery read the current Ready value and recheck the selected action. The extracted transition and handoff tests plus reader modules passed 25 tests with two opt-ins ignored. Clippy, formatting and live gates passed. No change to terminal submission or clipboard text for valid previews.

#### #7 · Error handling

- A · apps/chau7-next/crates/chau7_next/src/views/help_window/reader/persistence.rs:19–40 treats unreadable, malformed or newer saved data as empty. reader.rs:173 then overwrites it after an ordinary page read. Treat only a missing file as fresh. Keep an unreadable or unknown-version store intact, explain that the session is memory-only and surface read failures in the native fixture. Drop malformed individual records from supported files as before. Proxy SQL readers propagate row and decode errors. The Worker rejection and task persistence fixtures remain active.
- B–D · The old silent load fallback failed preflight in 51 ms. The loader caps bytes during the read and withholds the write path on read or format errors. Native verification propagates failures. Supported files retain their version and per-record filtering. The reader harness passed 26 tests with two opt-ins ignored, including missing files, bad data, symlinks, oversized input and future versions. Formatting, Clippy, both desktop gates and whitespace review passed.

#### #8 · Concurrent mutations and stale responses

- A · services/chau7-proxy/db_concurrency_test.go:110 covers 16 simultaneous writers, task_test.go:753 checks snapshot isolation, services/chau7-relay/src/session.ts:369,571,597 serialize shared storage updates. apps/chau7-next/crates/chau7_next/src/views/help_window/reader/delivery.rs:73–123 can accept a queued target change between confirmation and redraw. The previous callback then unconditionally clears the new choice and can still send to the previously confirmed destination. Blocking the redraw alone is insufficient.
- Target design · An idle choice may change. Confirmation acquires the pending slot synchronously. A queued choice cannot mutate a pending delivery. Completion must pass cancellation, destination, selection, preview, live tab and page checks before sending anything. A stale completion cannot clear a different choice. Keep the existing input guard and manual submission.
- B–D · The new gate caught the unconditional clear at line 121 in 54 ms. The stale-target test verifies a changed revision survives, the correct destination is consumed once and duplicate confirmation fails. The reader harness passed 27 tests with two opt-ins ignored, Clippy and formatting passed. The proxy passed ten race-detector runs of the concurrent and snapshot tests. The relay integration suite includes ten parallel registrations followed by concurrent revocations at test/integration/session.test.ts:156. Reviewed that cancellation precedes all changes to pending state and all sends remain guarded.

#### #9 · Shared query policy

- A · apps/chau7-next/crates/chau7_next_core/src/library.rs:92,128 and chau7_next/src/views/help_window/reader/persistence.rs:89–119 maintain separate nine-operation lists, text sizes and cursor bounds. Changing only one can make saved queries unreadable on restart. reader.rs:102,194 also repeat persistence.rs:5’s retention limit. services/chau7-proxy/task.go:293,622 uses one locked activation policy for manual and automatic starts. No independent currency or date policy drift found in the Worker scan.
- Target design · Core supplies a pinned-query constructor with one read-only operation lookup and shared request bounds. Retain the stricter requirement for saved revisions and permit unpinned first requests in live reads. Use the same retention constant when adding and restoring entries. No serialized field or operation names change.
- B–D · The old operation match failed the new gate in 61 ms. The shared constructor rejects non-read operations before allocating strings. Restoring over the retention limit keeps the newest valid entries in order. All 28 active reader tests, Clippy, preflights and the synthetic Worker formatting and candidate policy checks passed. At 60 tokens and a 2% limit, jscpd measured 1.08% duplicated lines overall, 0.58% in core and 1.25% in desktop UI. The scans took 1.17 s, 0.59 s and 0.62 s respectively.

### Wave 4 · Resources and performance

#### #2 · CLI process ownership

- A · apps/chau7-next/crates/chau7_next_core/src/library/controls.rs:69–106 starts the operator before acquiring pipes and starting an infallible thread. A thread allocation failure panics and leaves the child unreaped. The implementation waits for exit before examining a known oversized reply, so a blocked producer can occupy the full timeout. process.rs:96–121 already handles worker startup failure and idle teardown. Focus this batch on the short-lived operator only.
- B–D · Infallible thread startup failed preflight in 55 ms. Use fallible startup, receive the bounded result before waiting for exit and reap on every failed exchange. A local child that writes 65,537 bytes and then sleeps now returns TooLarge immediately. Missing pipes, timeout, normal and failed exit tests passed. The reader harness passed 30 tests plus Clippy, formatting and live guards. Reviewed exit handling and retained the original eight-second deadline and success envelope.

#### #3 · Library request sequence

- A · apps/chau7-next/crates/chau7_next_core/src/library/process/rpc.rs:12–72 requires initialize → capability negotiation → pinned read. A new search needs the current revision. A known method with the same pin skips negotiation. The request ID and child pipe are shared and cannot be reordered. cli_tests.rs:274 asserts one probe for two pinned reads, then fresh probes on unpinned and unnegotiated operations. No independent calls or per-citation I/O remain in this module.
- B–D · The live preflight passed in 57 ms. The synthetic per-ID update failed as expected and the test observed a single batch statement in services/chau7-proxy/db.go:656. Pinned-navigation and concurrent-clone tests passed again. Keep the dependent CLI sequence and existing cancellation checks. No change required.

#### #6 · Projections and payloads

- A · services/chau7-proxy/db.go:245,254,679 validates list bounds and selects specific columns. apps/chau7-next/crates/chau7_next_core/src/library/wire.rs:46–73 materializes every Citation before enforcing six rows per page and 32 total. A malformed large response wastes work and addition can overflow on unchecked input. Check array length and remaining capacity before conversion and compute the next offset once. Keep telemetry and health panels separate. No GraphQL or server-rendered hydration layer is present.
- B–D · The late limit failed preflight in 35 ms. The decoder now uses checked arithmetic, validates the requested capacity before decoding individual items and reuses the offset for the continuation. Oversized malformed arrays, the final legal position, integer overflow and non-array replies are covered. The projection fixture and all 31 active harness tests passed, with Clippy, formatting and live guards. Valid partial pages and list wire shapes are unchanged.

#### #10 · Proxy allocation pressure

- A · services/chau7-proxy/proxy.go:169–209 allocates a fresh capture buffer on every fixed-length non-streaming response. The 512 KiB request and response benchmark on 4af79d04 allocates 1,107,588 B/op and the eight-client peak is 29,612 KiB. Evaluate bounded, cleared response storage per proxy. Keep request buffers owned by the HTTP transport, preserve streaming and unknown length paths, discard oversized capacity and benchmark before adoption. task.go:706 compiles its expression once.
- B · A guard against fresh capture allocation caught the existing path in 86 ms. Reject the proposed response pool. It increased peak RSS from 30,468 to 35,080 KiB against the starting main. Reusing both upload and response storage with lifetime tracking still measured 29,564 vs 29,480 KiB, added over 90 lines and retained idle storage. Neither experiment nor its temporary rule is included. No transport-owned data will be recycled.
- A, revised · services/chau7-proxy/router.go:145 scans every non-streaming request twice for the same key with two whitespace choices. Search the common prefix once and preserve both exact spellings, the provider filter and subsequent matches.
- B–D · Added router.go to preflight and caught the repeated scan in 141 ms. The revised detector handles both accepted markers, earlier false matches and unsupported providers. The 512 KiB absent-marker microbenchmark took 20,101 → 9,406 ns/op (2.14×, median of three alternating pairs, zero allocations). This measures only marker detection. All three shuffled proxy suites passed under the race detector. Vet, golangci-lint and the live gate passed. No change to SSE framing, request bytes or response storage.

#### #15 · Per-client metadata cache

- A · services/chau7-proxy/aethyme.go:53–84,174–182 creates separate caches per client and type and clears all three. bounded_cache.go:33–89 caps resident and in-flight keys, coalesces same-key loads, expires successes and drops failures. Its identity check prevents late completion after clear. Verify with two clients using the same ID, caller mutation, failed load, eviction and concurrent clear. No browser storage or SPA logout path exists for this module.
- B–D · The negative fixture removed each of capacity enforcement, coalescing, expiry and generation checks in turn. The live gate passed in 75 ms. Ten shuffled race runs passed, including a late first read completing after a successful post-clear refresh. No cache invalidation or key changes needed.

### Follow-up from final review · #11

- A · services/chau7-proxy/proxy.go:137–156,499–505 logs the entire upstream URL for debug HTTP and normal WebSocket traffic. A signed query string can also appear in a wrapped error persisted by logError or returned to the caller. Keep the existing method, provider, path without query, status and text response format. Classify failure detail through the same provider error boundary used at startup.
- B–D · The extra rule identified five direct URL or raw error disclosures in 127 ms. The transport fixture confirmed the signed query still reaches the provider. Logs, the 502 body and the stored error omit it. Error status, the plain-text prefix and endpoint path remain unchanged. Three race-enabled diagnostic, HTTP and WebSocket runs, vet, lint and all 27 non-app fixtures passed.

### Final verification

- The combined run found two pre-existing FURB167 violations in apps/chau7-next/scripts/check-data-boundaries.py:199–200 with Ruff 0.17.0. Spell out re.IGNORECASE in the latency query check. This leaves its match semantics unchanged.
- The corrected gate passed both Ruff configurations and the live data check. Combined verification passed 222 quality tests, nine Python tests, 197 shared Rust tests with two ignored, three shuffled race-enabled runs and vet on both Go services, desktop reachability fixtures, formatting and Gitleaks. Desktop application builds and tests run on the hosted Linux jobs. Native Apple device validation and the two operator-owned reader integrations were outside the local environment.
- [Budget report](scripts/benchmarks/results-2026-12-27.md) · the stripped Linux library passed with 55.66% savings and 80 matching exports. The 3× incremental goal measured 1.84×. Peak RSS reductions of 4.04% to 21.91% missed 30%. The hosted 2× CI target lacks comparable pairs. The nine-pair direct proxy comparison measured a 1.16% higher RSS median with overlapping ranges and essentially unchanged allocations. These measurements are distinct from required PR checks. No budgets, required jobs or error thresholds were relaxed.
