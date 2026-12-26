# Quality Gates

Chau7 quality checks are organized around one rule: hooks select a mode, the
registry selects policy, and the runner executes gates.

## Architecture

```text
.husky/pre-commit
  -> pnpm quality:staged
  -> scripts/git/run-staged-checks.mjs
  -> scripts/quality/runner.mjs
  -> scripts/quality/registry.mjs

.husky/pre-push
  -> pnpm quality:prepush --include=prepush-dirty-worktree,release-tag-trigger
  -> scripts/git/run-prepush-checks.mjs
  -> scripts/quality/runner.mjs
  -> scripts/quality/registry.mjs

.github/workflows/ci.yml (pull requests to main)
  -> node scripts/quality/runner.mjs --mode=prepush --plan
  -> pnpm quality:cloud-parity
  -> pnpm quality:prepush
  -> pnpm quality:staged
```

Local pre-push runs only the worktree and release-tag integrity checks. The full affected-surface and high-impact gates remain available through `pnpm quality:prepush` and run in GitHub CI. The pre-commit staged checks still run locally.

`scripts/git/` files are compatibility shims. Real quality policy belongs in
`scripts/quality/registry.mjs`; execution, caching, logging, and filtering
belong in `scripts/quality/runner.mjs`.

## Installation

```bash
pnpm hooks:install
```

This sets `core.hooksPath` to `.husky`. The legacy `scripts/install-hooks` and
`tools/git-hooks/install.sh` entry points delegate to the same command.

## Entry Points

| Command | Purpose |
|---|---|
| `pnpm quality:staged` | Staged-file pre-commit firewall. |
| `pnpm quality:prepush` | Full affected-surface checks (also run in GitHub CI). |
| `pnpm quality:prepush:full` | Conservative full-suite pre-push. |
| `pnpm quality:local` | Local broad validation using registry gates. |
| `pnpm quality:cloud-parity` | Checks required pull request and release workflow policy. |
| `pnpm quality:cache:status` | Inspect content-hash cache state. |
| `pnpm quality:cache:clear` | Remove quality cache entries and outputs. |
| `pnpm test` | Fast unit tests for the quality runner and registry. |

## Swift Strict-Concurrency Checking

The `Chau7Core` Swift package (`apps/chau7-ios/Chau7Core`) enables complete
strict-concurrency checking in warning-only mode. The `swift-core-package` gate
and full local CI run its format, lint and tests; compilation errors and failed
tests remain blocking. The former macOS Swift package, its Periphery dead-code
scan and its concurrency inventory were removed with the Swift app.

## SwiftLint Thresholds

Chau7Core SwiftLint checks run with `--strict`, so reaching a warning threshold
fails the check. The configured caps leave limited room above measured current
source sizes while keeping each threshold below its error cap:

| Rule | Warning | Error |
|---|---:|---:|
| `file_length` | 4,000 | 5,000 |
| `type_body_length` | 3,000 | 4,000 |
| `function_body_length` | 250 | 350 |
| `cyclomatic_complexity` | 40 | 50 |

The length rules ignore whitespace and comment-only lines. `force_try`,
`force_cast`, and `notification_center_detachment` remain enabled; known literal
regexes handle invalid patterns explicitly, test fixtures unwrap casts, and
NotificationCenter observer tokens are retained and removed with their owners.

## Staged Scope

Pre-commit discovers files with:

```bash
git diff --no-renames --name-only -z --cached --diff-filter=ACMT --
```

Local artifacts are filtered centrally: `.aeptus-cache/`, `.cache/`,
`.jscpd-report/`, `.ruff_cache/`, `node_modules/`, `.build/`, `target/`,
`dist/`, `coverage/`, virtualenvs, and Python `__pycache__/`.

Staged gates include:

- local high-signal secret checks plus Gitleaks against the staged index using
  `gitleaks git --pre-commit --staged --redact --no-banner` (Gitleaks 8.20+);
- forbidden credential-path and 5-MiB-or-larger blob checks through the
  registered `staged-legacy-guardrails` gate;
- pinned dependency-manifest policy and lockfile consistency checks. The gate
  compares dependency declarations with the lockfile, so metadata- or
  scripts-only `package.json` edits need no lockfile diff; dependency changes
  must match the lockfile. Lockfile-only edits also validate the matching
  manifest, and staged checks use the index without consulting untracked
  worktree lockfiles;
- Ruff fix/format/verify for staged Python files, with deliberate re-stage;
- Python guardrails for bare/silent exceptions, placeholders, and debuggers;
- Prettier write/check for staged JS/TS files where package-local Prettier is installed;
- JS/TS security and naming guardrails;
- registered source-policy checks for anti-slop, docs hygiene, and
  forbidden-file protection;
- staged ShellCheck.
- quality-runner unit tests when staged files touch `scripts/quality/`,
  `scripts/git/`, or the root quality package.

## Pre-push Scope

In PR CI the runner compares the event base SHA with the tested checkout.
It checks that HEAD matches GITHUB_SHA, records the plan before setup and
verifies the selected gates again before execution. Missing commits or a
different plan fail the job. Routing includes deletions and both sides of
renames. Formatters operate on existing paths.

Local pre-push first reads Git hook stdin update lines. Each pushed local SHA is
diffed against its remote SHA. For new branches, the runner falls back to a
merge base with `origin/main`.

Without hook input the local runner uses the first available base below.

1. current upstream branch
2. `origin/main`
3. `origin/production`
4. `main`
5. `production`
6. `HEAD^`

Before running pre-push gates, the runner checks the dirty worktree state. In
non-interactive contexts it fails closed unless
`AEPTUS_SKIP_DIRTY_WORKTREE_CONFIRM=1` is set.

The pull request workflow runs this check while the checkout is clean. It then
builds an index containing the PR diff against the base commit so
`pnpm quality:staged` checks the proposed changes instead of an empty GitHub
Actions index. CI verifies that staging and staged checks leave the checked-out
tree unchanged.

## Full-Suite Triggers

`pnpm quality:prepush` upgrades to `prepush-full` when scoped validation is
unsafe:

- `--full` is passed;
- no changed files can be resolved;
- hook infrastructure changes;
- runner, registry, cache, or quality helper files change;
- `package.json`, `pnpm-lock.yaml`, or workspace graph files change;
- package manifests or lockfiles change;
- `tsconfig*.json`, Vitest, Playwright, Tailwind, or ESLint config changes;
- Python dependency config changes;
- Swift package/config files change;
- Rust workspace, Cargo lockfile, or `deny.toml` changes;
- Go module files change;
- CI/release workflow files change;
- OpenAPI/spec/generator paths change;
- test setup, build tooling, or environment validation code changes.

Generated contract gates fail closed when a generated artifact or OpenAPI input
changes without a registered freshness check. Add the generator gate before
committing that kind of drift.

The pull request workflow selects Xcode 26.6. The plan determines whether
to prepare an iOS simulator, install platform targets, set up Python and
compare two unsigned Go builds. High-impact changes run the full suite.
The simulator app test still requires an affected native input.

## Reproducing builds

The native checks fetch locked dependencies first, then run Cargo with
`--frozen` and inherited offline mode. Live advisory checks run separately.
For the shared terminal, run the following from the repository root.

```bash
(cd crates && cargo fetch --locked && CARGO_NET_OFFLINE=true cargo test --frozen --workspace --all-features)
bash services/chau7-proxy/check-reproducible.sh
```

The header test compares the checked-in C interface with the generated
header on every run. When adding or renaming Rust modules, update
`apps/chau7-ios/Scripts/rust-terminal.xcfilelist` and run the iOS audit.
The Go comparison uses two clean checkouts of HEAD, so commit the proposed
builder changes locally before measuring.

To reproduce the offline Linux desktop checks on a Linux host with Docker,
use the pinned workspace toolchain and a populated registry.

```bash
docker build -t chau7-ci-linux:hermetic - < .github/desktop.Dockerfile
cd apps/chau7-next
cargo fetch --locked
RUNNER_OS=Linux bash ../../.github/desktop-check.sh cargo clippy --frozen --workspace --all-targets -- -D warnings
RUNNER_OS=Linux bash ../../.github/desktop-check.sh cargo test --frozen --workspace
```

Refresh the image digest and signed Ubuntu snapshot together. The image
definition and wrapper participate in the Rust cache key. The wrapper gives
the container a read-only checkout, dependency sources and Rust toolchain.
Cargo writes build artifacts to the mounted target directory.

The macOS tool installer reads versions from `mise.toml`. When upgrading,
verify each release archive digest and member in
`scripts/quality/install-tools.mjs`, and refresh `scripts/quality/audit-tools.lock`
on the target Python and platform. Main builds populate the shared archive
cache after verification. Pull requests verify restored bytes again and
check tool versions before adding executables to PATH.

## GitHub Actions Policy

The cloud-parity gate requires `.github/workflows/ci.yml` and
`.github/workflows/release.yml`. It also checks that pull request CI runs both
`pnpm quality:prepush` and `pnpm quality:staged`. Additional workflows are
allowed.

Commit `b5ddfafd` removed the former build-and-test workflow and introduced a
release-only workflow gate as part of quality-gate hardening. That commit and
the surrounding documentation did not record why pull request workflows were
disallowed. The repository now keeps release validation and requires pull
request CI so changes are checked before merge.

## Registry Contract

Every gate declares:

```js
{
  id,
  modes,
  scope,
  wave,
  tags,
  cacheable,
  inputs,
  applies,
  run,
  rerun
}
```

The registry validation gate fails if a gate lacks a stable id, valid mode,
wave, scope, rerun command, cache declaration, cache inputs, or an applies
predicate for non-repo gates.

## Cache Behavior

Successful cacheable gates are stored under:

```text
.aeptus-cache/quality/
```

The local cache fingerprints the runner, registry, cache helpers, host,
Node version, mode and gate-specific dependencies. These include the
relevant lockfiles, input contents, executable bits, non-ignored untracked
files, tool versions and selected environment settings. A gate that checks
only changed files must declare its target filter. Missing tools disable
reuse. If a checked input changes during execution the gate fails without
writing a result. Rerun after edits or generated files settle.

Disable cache with:

```bash
AEPTUS_QUALITY_DISABLE_CACHE=1 pnpm quality:prepush
```

`AEPTUS_PREPUSH_DISABLE_CACHE=1` remains supported for compatibility.

## Attestations

Heavy trusted commands may write attestations under:

```text
.aeptus-cache/quality/attestations/
```

The runner accepts an attestation only when HEAD, repository fingerprint,
lockfile fingerprint, registry fingerprint, runner fingerprint, gate id, and
freshness window match. The default freshness window is 30 minutes via
`AEPTUS_ORDER66_ATTESTATION_MAX_AGE_MINUTES`.

Security-sensitive gates and audit gates continue to run live. Full-suite mode
runs `npm audit --audit-level=high` for tracked Node package-lock projects. A
Python dependency audit gate is registered and activates when tracked
`pyproject.toml` or `requirements*.txt` files exist.

Quality runner tests are also registry-backed through `quality-runner-tests`, so
runner/registry behavior changes are exercised by hooks and full-suite modes.

## Runtime Filters

Runtime filters are for diagnosis, not normal weakening of hooks:

```bash
pnpm quality:prepush --include=rust-terminal-static
pnpm quality:prepush --skip=swift-core-package
pnpm quality:local --tags=backend
pnpm quality:local --skip-tags=slow
pnpm quality:prepush --wave=static
pnpm quality:prepush --json
pnpm quality:prepush --debug-cache
pnpm quality:prepush --concurrency=3
```

## Failure Reproduction

Every failed gate prints its id, scope, wave, rerun command, cache/attestation
status, and per-gate log path when available. Detailed command output is kept
under:

```text
.aeptus-cache/quality/outputs/
```

Pre-push/local/cloud-parity runs also tee a run log to:

```text
logs/quality-<mode>-<timestamp>.log
```

Logs older than 7 days are pruned by the runner/post-commit hook.

## Adding a Gate

1. Add the gate to `scripts/quality/registry.mjs`.
2. Give it a stable kebab-case id and explicit `rerun` command.
3. Declare mode, scope, wave, tags, cacheability, and inputs.
4. Use `applies(context)` for scoped gates.
5. Keep tool invocation inside `run(context)`.
6. Add or update `scripts/quality/tests/*`.
7. Run `pnpm test` and the relevant `pnpm quality:*` command.

## `--no-verify`

`--no-verify` is an emergency escape hatch only. Prefer named, narrow, logged
environment overrides when a gate has an intentional escape hatch. Any bypass
should be justified in the commit message.

Documentation policy: implementation behavior changes require a meaningful entry in
the root `CHANGELOG.md`. Tooling,
configuration and test-only changes do not require invented product features. For a
behavior-preserving implementation change, stage `.chau7/docs-exemption.json` containing
`{"reason":"A specific explanation of at least 20 characters","paths":["exact/changed/path"]}`.
Only a staged exemption covering every changed implementation path applies. This policy
never disables credential scanning or other quality gates.

## Checking a pull request before merging

Run `node scripts/quality/check-merge.mjs 123` to print the eligible head SHA for PR 123.
Adding `--merge` requests an ordinary GitHub merge pinned to that SHA.
The check requires successful PR quality checks and a Linux desktop build for
desktop inputs. Crate changes and edits to the terminal size gate or its workflow
also require the release budget check. The command rejects incomplete file lists, unresolved reviews, drafts,
conflicts, pending jobs and failures. A later successful job on the same head
can supersede a canceled run of that job.

This local command protects merges made through it. Administrators can require
the GitHub Actions `Quality gates` check on `main` to cover other merge paths.
The desktop workflow runs only on selected paths, so requiring its Linux job
unconditionally would block unrelated changes.
