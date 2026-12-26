#!/usr/bin/env bash
# Verify the unsigned proxy from two clean working directories, retaining Go VCS records.
set -euo pipefail

root="$(git -C "$(dirname "$0")" rev-parse --show-toplevel)"
revision="$(git -C "$root" rev-parse HEAD)"
scratch="$(mktemp -d "${TMPDIR:-/tmp}/chau7-proxy-rebuild.XXXXXX")"
trap 'rm -rf "$scratch"' EXIT
export GOENV=off GOWORK=off CGO_ENABLED=0 GOTOOLCHAIN=local
unset GOFLAGS GOOS GOARCH BUILD_SHA BUILD_TIMESTAMP VERSION

for name in first second; do
    checkout="$scratch/$name"
    git clone --quiet --shared --no-checkout -- "$root" "$checkout"
    git -C "$checkout" sparse-checkout set --cone services/chau7-proxy
    git -C "$checkout" checkout --quiet --detach "$revision"
    (
        cd "$checkout/services/chau7-proxy"
        if [[ "$name" == first ]]; then
            go mod download
        fi
        GOPROXY=off bash ./build.sh
        git diff --exit-code -- go.mod go.sum
        go version -m build/chau7-proxy > "$checkout/build-info"
        grep -F "vcs.revision=$revision" "$checkout/build-info"
        grep -F 'vcs.modified=false' "$checkout/build-info"
    )
done
binary=services/chau7-proxy/build/chau7-proxy
cmp "$scratch/first/$binary" "$scratch/second/$binary"
echo "Proxy rebuilds match at $revision"
