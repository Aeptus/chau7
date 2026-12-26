import test from "node:test";
import assert from "node:assert/strict";
import { spawnSync } from "node:child_process";
import fs from "node:fs";
import os from "node:os";
import path from "node:path";

test("full CI overlaps independent checks and waits for both exit codes", t => {
  const root = fs.mkdtempSync(path.join(os.tmpdir(), "parallel-ci-"));
  t.after(() => fs.rmSync(root, { recursive: true, force: true }));
  const bin = path.join(root, "bin");
  for (const dir of ["scripts", "bin", "apps/chau7-ios/Chau7Core", "crates",
    "services/chau7-relay", "services/chau7-proxy", "services/chau7-remote"]) {
    fs.mkdirSync(path.join(root, dir), { recursive: true });
  }
  for (const name of ["ci-local", "ci-lib.sh", "ci-local-relay-ts"]) {
    fs.copyFileSync(new URL("../../" + name, import.meta.url), path.join(root, "scripts", name));
  }
  // The actual preflight pins /usr/bin/swift, unavailable on Linux.
  fs.appendFileSync(path.join(root, "scripts/ci-lib.sh"), '\nci_swift_bin() { echo swift; }\n');
  for (const service of ["chau7-proxy", "chau7-remote"]) {
    fs.writeFileSync(path.join(root, "services", service, "main.go"), "package main\n");
  }
  const fixture = `#!/bin/bash
set -eu
tool=\${0##*/}
dir=\${PWD##*/}
echo "$dir $tool $*" >> "$RUN/calls"
# A serial schedule cannot pass this barrier, regardless of tool speed.
rendezvous() {
  : > "$RUN/$1"
  for ((i=0; i<100; i++)); do
    if [[ -f "$RUN/$2" ]]; then exit "$3"; fi
    sleep 0.01
  done
  echo "$1 never met $2" >&2
  exit 99
}
case "$tool" in
  swiftformat) rendezvous native services "$NATIVE" ;;
  go) if [[ "$dir $1" = "chau7-proxy vet" ]]; then rendezvous services native "$SERVICES"; fi ;;
  cargo)
    case "$1" in
      clippy|test) test "$CARGO_NET_OFFLINE" = true ;;
      deny) test -z "\${CARGO_NET_OFFLINE:-}" ;;
    esac ;;
  git) echo scripts/ci-lib.sh ;;
  npm)
    if [[ "$1" = --version ]]; then echo 11.0.0; fi
    if [[ "$1" = ci ]]; then
      mkdir -p node_modules/.bin
      for name in prettier tsc wrangler vitest; do cp "$0" "node_modules/.bin/$name"; done
    fi ;;
  node) if [[ "$1" = --input-type=module ]]; then echo install-key; fi ;;
esac
`;
  for (const tool of ["swiftformat", "swiftlint", "swift", "cargo", "cargo-deny", "go", "gofmt",
    "golangci-lint", "npm", "node", "shellcheck", "ruff", "git", "jscpd"]) {
    fs.writeFileSync(path.join(bin, tool), fixture, { mode: 0o755 });
  }
  const run = (native, services, fetched = false) => {
    const dir = fs.mkdtempSync(path.join(root, "run-"));
    const result = spawnSync("/bin/bash", ["scripts/ci-local"], {
      cwd: root, encoding: "utf8", timeout: 10000,
      env: { PATH: bin + ":/usr/bin:/bin", RUN: dir, NATIVE: String(native), SERVICES: String(services),
        CHAU7_CARGO_FETCHED: String(fetched) },
    });
    assert.equal(result.status, native || services, result.stderr);
    const calls = fs.readFileSync(path.join(dir, "calls"), "utf8");
    if (native || services) {
      assert.match(result.stderr, new RegExp("native=" + native + " services=" + services));
      assert.doesNotMatch(result.stdout, /Full local CI passed/);
    } else {
      assert.match(result.stdout, /Full local CI passed/);
    }
    assert.equal(calls.includes("swiftlint lint"), !native);
    assert.equal(calls.includes("cargo deny --all-features check"), !native);
    assert.equal(calls.includes("cargo fetch --locked"), !native && !fetched);
    assert.equal(calls.includes("golangci-lint run"), !services);
    assert.equal(calls.includes("node scripts/quality/run-duplication.mjs"), !services);
    return calls;
  };
  run(17, 0);
  run(0, 23);
  run(17, 23);
  const calls = run(0, 0);
  assert.match(calls, /swiftformat Sources.*swiftlint lint.*swift test.*cargo fmt.*cargo clippy.*cargo test.*cargo deny/s);
  for (const service of ["chau7-proxy", "chau7-remote"]) {
    assert.ok(calls.includes(service + " go vet ./..."));
    assert.ok(calls.includes(service + " golangci-lint run ./..."));
    assert.ok(calls.includes(service + " go test -race ./..."));
  }
  assert.match(calls, /npm test.*npm run build.*tsc --noEmit.*prettier --check.*ruff check.*ruff format.*shellcheck -x/s);
  run(0, 0, true);
});
