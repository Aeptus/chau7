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

The output is target/bundle/Chau7 Next.app. Both Rust workspaces share this
worktree's target directory by default. An explicit CARGO_TARGET_DIR selects
the cache for both workspaces. HELPER_TARGET_DIR gives the Markdown renderer a separate cache.
OUT_DIR selects the output location, and BUILD_METADATA_DIR changes the
build-evidence output. The selected helper cache is passed to Cargo, so
packaging cannot silently copy an older helper from another cache.
Do not share writable Cargo target directories across worktrees. Set
CARGO_BUILD_JOBS explicitly only when a worker limit is needed; otherwise Cargo
uses its normal jobserver. The bundle contains the app, MCP bridge, standalone
skills CLI and shared app helpers.
The adjacent `Chau7-Next-<target>-<mode>.json` records compiler versions,
source revision and dirty status, profile settings and hashes for the
expected executables. Local builds mark missing optional helpers as null.
CI checks every executable listed in the workflow. When a helper changes,
run `bash scripts/test-build-mode.sh` to check the receipt with stub compilers.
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
