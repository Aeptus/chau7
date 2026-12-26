#!/usr/bin/env bash
set -euo pipefail

CI_REPO_ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"

ci_repo_root() {
  printf '%s\n' "$CI_REPO_ROOT"
}

ci_note() {
  printf '%s\n' "$*"
}

ci_section() {
  printf '\n==> %s\n' "$1"
}

ci_fail() {
  printf 'ERROR: %s\n' "$*" >&2
  exit 1
}

ci_require_cmd() {
  local cmd="$1"
  # shellcheck disable=SC2016 # $cmd inside ${...:-...} default expands in outer double-quote context
  local hint="${2:-Install '$cmd' and try again.}"
  if ! command -v "$cmd" >/dev/null 2>&1; then
    ci_fail "$cmd is required. $hint"
  fi
}

ci_swift_bin() {
  local swift_bin="/usr/bin/swift"
  if [[ ! -x "$swift_bin" ]]; then
    ci_fail "Expected Swift at $swift_bin. Install Xcode and try again."
  fi
  printf '%s\n' "$swift_bin"
}

ci_run_in() {
  local label="$1"
  local dir="$2"
  shift 2
  ci_section "$label"
  (
    cd "$CI_REPO_ROOT/$dir"
    "$@"
  )
}

ci_gofmt_check_dir() {
  local dir="$1"
  local label="$2"
  local find_bin="/usr/bin/find"
  local sort_bin="/usr/bin/sort"
  local gofmt_bin
  gofmt_bin="$(command -v gofmt)"

  if ! "$find_bin" "$CI_REPO_ROOT/$dir" -type f -name '*.go' -print -quit | grep . >/dev/null; then
    return 0
  fi

  ci_section "$label"
  local output
  output="$("$find_bin" "$CI_REPO_ROOT/$dir" -type f -name '*.go' -exec "$gofmt_bin" -l '{}' + | "$sort_bin")"
  if [[ -n "$output" ]]; then
    printf '%s\n' "$output" >&2
    ci_fail "gofmt reported unformatted Go files in $dir"
  fi
}

ci_go_test_dir() {
  local dir="$1"
  local label="$2"
  ci_run_in "$label" "$dir" go test -race ./...
}

ci_go_vet_dir() {
  local dir="$1"
  local label="$2"
  ci_run_in "$label" "$dir" go vet ./...
}

ci_relay_ensure_deps() (
  cd "$CI_REPO_ROOT/services/chau7-relay"
  local marker=node_modules/.chau7-install-key key npm_version
  npm_version="$(npm --version)"
  key="$(node --input-type=module - "$npm_version" <<'NODE'
import { createHash } from "node:crypto";
import { readFileSync, existsSync } from "node:fs";
const inputs = [process.version, process.platform, process.arch, process.argv[2]];
for (const file of ["package.json", "package-lock.json", ".npmrc"]) {
  inputs.push(existsSync(file) ? readFileSync(file, "utf8") : null);
}
process.stdout.write(createHash("sha256").update(JSON.stringify(inputs)).digest("hex"));
NODE
)"
  if [[ -f "$marker" && "$(<"$marker")" == "$key" &&
        -x node_modules/.bin/tsc && -x node_modules/.bin/prettier &&
        -x node_modules/.bin/wrangler && -x node_modules/.bin/vitest ]]; then
    return 0
  fi
  ci_section "Relay dependencies"
  npm ci --include=dev --no-audit --no-fund || return "$?"
  printf '%s\n' "$key" > "$marker"
)

ci_golangci_lint_dir() {
  local dir="$1"
  local label="$2"
  if ! command -v golangci-lint >/dev/null 2>&1; then
    ci_fail "golangci-lint is required. Install with 'brew install golangci-lint'."
  fi
  ci_section "$label"
  (
    cd "$CI_REPO_ROOT/$dir"
    export GOCACHE="$CI_REPO_ROOT/.cache/go-build"
    export GOLANGCI_LINT_CACHE="$CI_REPO_ROOT/.cache/golangci-lint"
    mkdir -p "$GOCACHE" "$GOLANGCI_LINT_CACHE"
    golangci-lint run ./...
  )
}

ci_shellcheck_tracked() {
  local label="${1:-Shellcheck (full)}"
  if ! command -v shellcheck >/dev/null 2>&1; then
    ci_fail "shellcheck is required. Install with 'brew install shellcheck'."
  fi
  ci_section "$label"
  local files
  files="$(git -C "$CI_REPO_ROOT" ls-files '*.sh' '**/*.sh')"
  if [[ -z "$files" ]]; then
    return 0
  fi
  local list=()
  while IFS= read -r f; do
    list+=("$CI_REPO_ROOT/$f")
  done <<<"$files"
  shellcheck -x "${list[@]}"
}

ci_ruff_check_dir() {
  local dir="$1"
  local label="${2:-Ruff check}"
  if ! command -v ruff >/dev/null 2>&1; then
    ci_fail "ruff is required. Install with 'brew install ruff'."
  fi
  local config="$CI_REPO_ROOT/scripts/ruff.toml"
  ci_run_in "$label" "$dir" ruff check --config "$config" .
  ci_run_in "$label format" "$dir" ruff format --config "$config" --check .
}

ci_require_cmd_strict() {
  local cmd="$1"
  # shellcheck disable=SC2016 # $cmd inside ${...:-...} default expands in outer double-quote context
  local hint="${2:-Install '$cmd' and try again.}"
  if ! command -v "$cmd" >/dev/null 2>&1; then
    ci_fail "$cmd is required. $hint"
  fi
}

ci_success() {
  printf '\n✅ %s\n' "$1"
}
