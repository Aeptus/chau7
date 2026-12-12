// Cheap source and module checks for the non-app tree. Native compilers and
// runtime tests still own types, dynamic dispatch and scheduling.
import fs from "node:fs";
import path from "node:path";
import { fileURLToPath } from "node:url";

const root = fileURLToPath(new URL("../", import.meta.url));

export function readSources() {
  const sources = {};
  const read = file => { sources[file] = fs.readFileSync(path.join(root, file), "utf8"); };
  for (const dir of ["scripts/quality", "scripts/git", "services/chau7-relay/src", "services/chau7-issues/src"]) {
    for (const name of fs.readdirSync(path.join(root, dir))) {
      if (/\.(mjs|js|ts)$/.test(name)) read(dir + "/" + name);
    }
  }
  // Some support APIs are used only by the runner's fixture builders.
  for (const name of fs.readdirSync(path.join(root, "scripts/quality/tests"))) {
    if (name.endsWith(".test.mjs")) read("scripts/quality/tests/" + name);
  }
  for (const file of [
    "services/chau7-relay/package.json", "services/chau7-issues/package.json",
  ]) read(file);
  return sources;
}

export function audit(sources) {
  const failures = [];
  const fail = (file, message) => failures.push(file + " " + message);
  // Only private named helpers with no reference anywhere in the runner.
  // Entry modules, convention exports and native public APIs are excluded.
  const runner = Object.entries(sources).filter(([file]) => file.startsWith("scripts/"))
    .map(([, text]) => text.replace(/^\s*\/\/.*$/gm, "")).join("\n");
  const words = new Map();
  for (const word of runner.match(/\b\w+\b/g) ?? []) words.set(word, (words.get(word) ?? 0) + 1);
  for (const [file, text] of Object.entries(sources)) {
    if (/^scripts\/quality\/(helpers|cache)\.mjs$/.test(file)) {
      for (const [, name] of text.matchAll(/^export (?:async )?function (\w+)\(/gm)) {
        if (words.get(name) === 1) fail(file, "unreferenced helper " + name);
      }
    }
    if (file === "scripts/quality/cache.mjs" &&
        (!text.includes("entry.schema !== CACHE_SCHEMA_VERSION") || !text.includes("entry.key !== key") ||
         !text.includes("age >= RETENTION_MS") || !text.includes("resultsDir"))) {
      fail(file, "validate and expire cached results");
    }
    if (file.endsWith("/package.json")) {
      const pkg = JSON.parse(text);
      if (!pkg.private || Object.keys(pkg.dependencies ?? {}).length) {
        fail(file, "review the worker's zero runtime dependency budget");
      }
    }
    if (/^services\/.+\/src\//.test(file)) {
      for (const [, module] of text.matchAll(/(?:from\s+|import\s*\(\s*)['"]([^'"]+)['"]/g)) {
        if (!module.startsWith(".") || (module.startsWith("..") &&
            !(file === "services/chau7-issues/src/worker.js" && /^\.\.\/\.\.\/chau7-relay\/src\/(auth|token)\.js$/.test(module)))) {
          fail(file, "unexpected worker import " + module);
        }
      }
    }
  }
  return failures;
}

if (import.meta.main) {
  const failures = audit(readSources());
  if (failures.length) {
    console.error(failures.join("\n"));
    process.exitCode = 1;
  }
}
