import test from "node:test";
import assert from "node:assert/strict";
import { spawnSync } from "node:child_process";
import fs from "node:fs";
import os from "node:os";
import path from "node:path";

test("Relay checks ignore global tools and refresh installs by content", t => {
  const root = fs.mkdtempSync(path.join(os.tmpdir(), "relay-tools-"));
  t.after(() => fs.rmSync(root, { recursive: true, force: true }));
  const bin = path.join(root, "bin");
  const pkg = path.join(root, "services/chau7-relay");
  const log = path.join(root, "calls");
  for (const dir of ["scripts", bin, pkg]) fs.mkdirSync(path.resolve(root, dir), {recursive: true});
  for (const name of ["ci-lib.sh", "ci-local-relay-ts"]) {
    fs.copyFileSync(new URL("../../" + name, import.meta.url), path.join(root, "scripts", name));
  }
  for (const name of ["package.json", "package-lock.json"]) fs.writeFileSync(path.join(pkg, name), "{}");
  const stub = (name, body) => fs.writeFileSync(path.join(bin, name), "#!/bin/bash\nset -eu\n" + body + "\n", {mode: 0o755});
  for (const name of ["tsc", "prettier", "npx"]) stub(name, 'echo global >> "$LOG"');
  stub("npm", `if [[ "$1" == "--version" ]]; then echo 11.0.0; exit; fi
test "$1" = ci
echo install >> "$LOG"
mkdir -p node_modules/.bin
for tool in tsc prettier wrangler vitest; do
  cp "$TOOLS/local" "node_modules/.bin/$tool"
done`);
  stub("local", 'echo "${0##*/}" >> "$LOG"\nif [[ "${0##*/}" == "$FAIL" ]]; then exit 19; fi');
  const run = (fail = "") => {
    fs.writeFileSync(log, "");
    const result = spawnSync("bash", ["scripts/ci-local-relay-ts"], {cwd: root, encoding:"utf8",
      env: {...process.env, PATH: bin + path.delimiter + process.env.PATH, LOG: log, TOOLS: bin, FAIL: fail}});
    assert.equal(result.status, fail ? 19 : 0, result.stderr);
    return fs.readFileSync(log, "utf8").trim().split("\n");
  };
  assert.deepEqual(run(), ["install", "tsc", "prettier"]);
  assert.deepEqual(run("tsc"), ["tsc"]);
  assert.deepEqual(run("prettier"), ["tsc", "prettier"]);
  for (const file of ["package.json", "package-lock.json"]) {
    const target = path.join(pkg, file);
    fs.appendFileSync(target, "\n");
    fs.utimesSync(target, 1, 1);
    assert.deepEqual(run(), ["install", "tsc", "prettier"]);
    assert.deepEqual(run(), ["tsc", "prettier"]);
  }
});
