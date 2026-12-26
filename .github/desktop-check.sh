#!/usr/bin/env bash
# Called from the desktop workspace after cargo fetch --locked.
set -euo pipefail
export CARGO_NET_OFFLINE=true
if [[ "$RUNNER_OS" != Linux ]]; then
  exec "$@"
fi

root="$(git rev-parse --show-toplevel)"
home="${CARGO_HOME:-$HOME/.cargo}"
sysroot="$(rustc --print sysroot)"
target="${CARGO_TARGET_DIR:-$PWD/target}"
cache="${RUNNER_TEMP:-$target}/chau7-sccache"
mkdir -p "$cache" "$target" "$home/registry" "$home/git"
# Never mount Cargo credentials or the Docker socket.
# Keep the checkout read-only and preserve the same target path for rust-cache.
exec docker run --rm --network none --user "$(id -u):$(id -g)" \
  --mount "type=bind,src=$root,dst=$root,readonly" \
  --mount "type=bind,src=$sysroot,dst=/opt/rust,readonly" \
  --mount "type=bind,src=$home/registry,dst=/tmp/registry,readonly" \
  --mount "type=bind,src=$home/git,dst=/tmp/git,readonly" \
  --mount "type=bind,src=$target,dst=$target" \
  --mount "type=bind,src=$cache,dst=/sccache" \
  --env RUSTC_WRAPPER=/usr/local/bin/sccache --env CARGO_INCREMENTAL=0 \
  --env SCCACHE_DIR=/sccache --env SCCACHE_CACHE_SIZE=1G \
  --workdir "$PWD" --env HOME=/tmp --env CARGO_HOME=/tmp \
  --env CARGO_NET_OFFLINE --env CARGO_TERM_COLOR \
  --env "CARGO_TARGET_DIR=$target" --env PATH=/opt/rust/bin:/usr/local/bin:/usr/bin:/bin \
  --env CI=true chau7-ci-linux:hermetic \
  bash -ec '"$@"; sccache --show-stats' -- "$@"
