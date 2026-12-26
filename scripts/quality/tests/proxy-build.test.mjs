import assert from "node:assert/strict";
import { spawnSync } from "node:child_process";
import fs from "node:fs";
import os from "node:os";
import path from "node:path";
import test from "node:test";

const script = new URL("../../../services/chau7-proxy/build.sh", import.meta.url);

test("proxy builds trim source paths and use UTC commit time unless release metadata is supplied", t => {
  const root = fs.mkdtempSync(path.join(os.tmpdir(), "chau7 proxy build "));
  t.after(() => fs.rmSync(root, { recursive: true, force: true }));
  const proxy = path.join(root, "services/chau7-proxy");
  fs.mkdirSync(proxy, { recursive: true });
  fs.copyFileSync(script, path.join(proxy, "build.sh"));
  const log = path.join(root, "commands");
  const env = {
    PATH: root + path.delimiter + process.env.PATH,
    HOME: root,
    TZ: "Pacific/Honolulu",
    GIT_COMMITTER_DATE: "2025-01-02T03:04:05+03:00",
    TEST_LOG: log,
  };
  function run(cmd, args, extra) {
    const result = spawnSync(cmd, args, { cwd: root, env: { ...env, ...extra }, encoding: "utf8", timeout: 10_000 });
    assert.equal(result.status, 0, result.stderr);
    return result.stdout.trim();
  }
  run("git", ["init", "-q"]);
  run("git", ["-c", "user.name=Tests", "-c", "user.email=tests@example.invalid", "commit", "-qm", "base", "--allow-empty"]);
  const sha = run("git", ["rev-parse", "--short=12", "HEAD"]);
  fs.writeFileSync(path.join(root, "lipo"), "#!/bin/bash\nexit 0\n", { mode: 0o755 });
  fs.writeFileSync(path.join(root, "go"), `#!/bin/bash
case "$1" in
  version) echo "go version go1.27.5" ;;
  build) echo "$GOOS/$GOARCH $*" >> "$TEST_LOG" ;;
esac
`, { mode: 0o755 });
  run("bash", ["services/chau7-proxy/build.sh", "all"]);
  run("bash", ["services/chau7-proxy/build.sh"], {
    VERSION: "v1", BUILD_SHA: "custom", BUILD_TIMESTAMP: "2024-01-01T00:00:00Z",
  });
  const commands = fs.readFileSync(log, "utf8").trim().split("\n");
  assert.deepEqual(commands.map(line => line.split(" ")[0]), [
    "darwin/arm64", "darwin/amd64", "linux/amd64", "linux/arm64", "windows/amd64", "/",
  ]);
  for (const command of commands) {
    assert.match(command, / -trimpath /);
    assert.match(command, / -mod=readonly /);
    assert.doesNotMatch(command, /-buildvcs=false/);
  }
  for (const command of commands.slice(0, -1)) {
    assert.ok(command.includes("main.BuildSHA=" + sha));
    assert.ok(command.includes("main.BuildTimestamp=2025-01-02T00:04:05Z"));
  }
  assert.ok(commands.at(-1).includes("main.Version=v1 -X main.BuildSHA=custom -X main.BuildTimestamp=2024-01-01T00:00:00Z"));
});
