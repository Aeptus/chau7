# macOS application audits

### Execution Rules
1. **Audit First:** Output an itemized manifest (`file:line`, root cause, confidence, risk) before modifying code.
2. **Preserve Public Contracts:** Do not alter external REST/GraphQL schemas, DB column names, or URL routes unless explicitly instructed.
3. **Verify Baseline:** Run existing typechecks and tests before and after refactoring.
4. **Enforce Gate Immediately:** Implement the required static gate (ESLint / Semgrep / `ast-grep` / compiler rule) in the same commit and prove it catches a synthetic violation in under 2 seconds.

Run one domain prompt per PR, backend then frontend. Finish each PR before
starting the next. Use the actual runtime's equivalent when a named framework
is absent. Record any coverage differences. Never quit the installed app for
testing. Use isolated fixtures and private temporary data.

## Required phases for each prompt

1. **Discovery** — State the base commit, entry points, exact search patterns,
   data flow, and edge cases. Verify candidates against callers and tests.
   Publish the manifest before edits, including uncertainty.
2. **Exclusions** — List the prompt's exceptions and the concrete evidence
   for each exclusion. Check conditional targets, runtime registration,
   generated code, external consumers, and compatibility requirements.
3. **Remediation** — Name the invariant and the module that owns it. Make
   the smallest contract-preserving change. Add behavior regressions and
   rerun the baseline on the final revision. Report any untested platforms.
4. **Fastest CI Gate** — Run a deterministic static assertion before tests.
   Target less than one second. Time an isolated failing fixture, check its
   diagnostic and exit status, then verify the clean case. Report timing,
   scope and blind spots. Keep full compiler and runtime checks.

## Order

1. Dead code → dependency bloat
2. Configuration → type safety → redundant checks → layer boundaries
3. State transitions → errors → races → duplicated rules
4. Resource cleanup → sequential I/O → over-fetching → CPU and rendering → caches
