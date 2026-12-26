#!/usr/bin/env bash
# Called before any PR staging. Use Git's tracked paths and blob IDs for
# reproducible keys across checkouts, including renames and deletions.
set -euo pipefail
{
  xcodebuild -version
  xcrun --sdk iphonesimulator --show-sdk-build-version
  (cd crates && rustc -vV && cargo -V)
  git ls-files --stage -- 'crates/*.toml' crates/Cargo.lock \
    crates/chau7_terminal/src crates/chau7_terminal/build.rs \
    apps/chau7-ios/Scripts/build-rust-terminal-ios.sh \
    .github/workflows/ci.yml .github/ios-cache-key.sh
} > "$RUNNER_TEMP/ios-inputs"
echo "key=ios-debug-v1-$RUNNER_ARCH-$(shasum -a 256 "$RUNNER_TEMP/ios-inputs" | cut -d' ' -f1)" >> "$GITHUB_OUTPUT"
