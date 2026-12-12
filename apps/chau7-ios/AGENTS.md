# iOS audit protocol

Apply these rules before every domain audit of the app, widget or Chau7Core. Follow the repository's broker and publication instructions.

### Execution Rules
1. **Audit First** — Before changing code, report an itemized manifest with `file:line`, root cause, confidence and risk.
2. **Preserve Public Contracts** — Preserve external REST and GraphQL schemas, database column names and URL routes unless explicitly instructed. This includes remote wire keys, deep links, shared package APIs and Rust ABI layouts.
3. **Verify Baseline** — Run the affected typechecks and tests before and after refactoring. Record exact coverage and any existing failures. When the Mac is busy, use serial focused checks and let CI run the native build and simulator suite.
4. **Enforce Gate Immediately** — Commit a blocking static check with the fix. Target less than one second before builds and tests. Time a synthetic violation and prove it is rejected in under two seconds. Test a valid exception too.

Use four phases in this order for every prompt. Trace **Discovery** from both entry points and tests, verify **Exclusions** in source, deliver **Remediation** with regression coverage and register the **Fastest CI Gate** in the static wave. Report unresolved findings and measurements in the PR.

| Domain | Discovery | Exclusions | Remediation | Fastest CI Gate |
| --- | --- | --- | --- | --- |
| 4. Reachability | Trace views, helpers, assets and target membership from app, widget and tests | Framework entry points, generated asset names, delegate methods, public APIs and FFI | Delete only confirmed orphans | Flag unreferenced views, helpers and images |
| 13. Dependencies | Trace package products, imports, SDK references and resource bytes per target | Required native libraries, system frameworks and accessibility primitives | Remove redundant links and use the selected SDK | Reject pinned SDK paths, test imports and over-budget resources |
| 11. Configuration | Inventory launch values, URLs, build substitutions and logging | Public deep links and test fixtures | Parse launch options once and redact private values | Block environment access in views and private build settings in resources |
| 5. Types | Trace QR, JSON, URL, defaults and message decoding, forced casts and unwraps | Verified narrowing and generated code | Decode typed values at entry and propagate errors | Reject forced casts and unchecked parsing |
| 12. Invariants | Follow normalized values through view and store fallbacks | Genuine optional fields and legacy input | Normalize once in the adapter | Flag redundant nil defaults and duplicate parsing |
| 14. Layers | Inspect imports and direct transport or persistence from views | Composition roots, platform adapters | Keep transport behind collaborators and core independent of UI | Check forbidden imports and calls by layer |
| 1. State | Find overlapping status flags, step numbers and impossible transitions | Independent preferences | Use enums with exhaustive switches | Reject parallel lifecycle flags and nonexhaustive rendering |
| 7. Failures | Trace silent catches, discarded writes and optimistic changes | Explicit cancellation and expected absence | Report failure, restore state and allow retry | Reject empty catches and discarded throwing mutations |
| 8. Races | Trace rapid repeats, tab changes and late callbacks | Pure idempotent toggles | Lock before suspension and reject superseded results | Require cancellation or identity checks and double-submit tests |
| 9. Duplication | Compare validation, formatters, visibility and retry policies | Unrelated layouts | Share pure policies with matching semantics | Check formatter construction and duplicate rules |
| 2. Lifetime | Pair observers, tasks, timers, camera and socket starts with stops | Framework-owned bindings | Cancel on disappearance, reset and replacement | Flag unpaired lifecycle operations |
| 3. Async I/O | Trace independent awaits, repeated loads and unbounded fan-out | Ordered handshakes, dependent writes and pacing | Coalesce requests and overlap independent work | Check leaf network calls and serial request loops |
| 6. Payloads | Compare decoded fields, snapshot size and requested streams with rendering | Deliberate preload and legacy peers | Request just the active presentation and bound snapshots | Enforce payload budgets and stream policy |
| 10. Rendering | Inspect sorting, nested searches and high-frequency invalidation in view bodies | Cheap leaf work | Precompute on input changes, index lookups and use lazy rows | Check render-time transforms and equivalent snapshot updates |
| 15. Caches | Trace ownership, limits, migrations, mutation and unpair paths | Immutable assets and device preferences | Bound caches and clear per-peer data on change | Assert eviction and empty state after reset |
