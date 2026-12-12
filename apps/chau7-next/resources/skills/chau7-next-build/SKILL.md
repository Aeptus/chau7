---
name: chau7-next-build
description: Build and package the Rust Chau7 Next macOS application while preserving session data.
---

# Chau7 Next build

Work in the managed Chau7 repository checkout. Read its AGENTS.md and the
Rust port handoff before changing sources. Build from apps/chau7-next:

```sh
./scripts/bundle-macos.sh
```

This selects the fast optimized release build. If it fails, explicitly request
one symbol-rich rebuild with `BUILD_MODE=diagnostic ./scripts/bundle-macos.sh`;
there is no automatic second build. `CARGO_BUILD_VERBOSE=1 BUILD_LOG=target/logs/fast.log`
adds verbose Cargo commands and records their output.

The default output is `target/bundle/Chau7 Next.app`. Use `CARGO_TARGET_DIR`
to select a private Cargo cache for this worktree, `OUT_DIR` for the bundle
and `BUILD_METADATA_DIR` for the build evidence. Never share a writable
Cargo target directory between worktrees. Set `CARGO_BUILD_JOBS` only when
a worker limit is needed.

The production bundle includes the app, MCP bridge, skills CLI, proxy and
remote agent. The standalone Markdown CLI is built separately.
The adjacent `Chau7-Next-<target>-<mode>.json` records compiler versions,
source revision and dirty status, profile settings and hashes for the
expected executables. Local builds mark missing optional helpers as null.

When changing bundled executables, update the bundle script, release signing
list, manifest refresh, updater and upgrade script together. Each checks the
expected files or hashes. Keep the CI artifact list in sync. Verify the
receipt with stub compilers and exercise the updater fixtures before a
full build.

```sh
python3 scripts/check-helper-deps.py
bash scripts/test-build-mode.sh
python3 scripts/test-production-update.py
```

Verify the bundle signature before launch.

The standalone CLI installer reads Cargo's executable-artifact message, so it
uses the binary Cargo actually built when `CARGO_BUILD_TARGET` or Cargo config
selects a target. `CHAU7_NEXT_CLI_PRODUCT_BIN` remains an explicit source path;
when `CHAU7_NEXT_CLI_SKIP_BUILD=1`, set it to select a non-default target
artifact. Python 3 is required when the installer must resolve the Cargo
artifact message itself.

Chau7 Next uses its own state and settings directories. Preserve its saved
tabs, splits and scrollback. Do not remove state or quit a running app unless
the user authorizes it. Launch test bundles separately; keep the Swift Chau7
application and its helpers untouched. Report the source revision, build
result and checks actually performed.
