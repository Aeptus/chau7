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
  for (const file of [
    // The attestation writer is also used to build test fixtures.
    "scripts/quality/tests/cache.test.mjs",
    "services/chau7-relay/package.json", "services/chau7-issues/package.json",
    "services/chau7-relay/tsconfig.json",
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
    if (file.endsWith("/tsconfig.json")) {
      const flags = JSON.parse(text).compilerOptions;
      if (!flags.strict || !flags.noUncheckedIndexedAccess) fail(file, "require checked indexing");
    }
    if (file.endsWith("relay/src/session.ts")) {
      const registration = text.slice(text.indexOf("private async handlePushRegister"), text.indexOf("private async handlePushNotify"));
      if (!registration.includes("this.changeRegistrations(") || /(?:load|save)Registrations\(/.test(registration)) {
        fail(file, "update registrations in one transaction");
      }
      if (!/await Promise\.all\(\[\s*storage\.get<PendingStatePayload>/.test(text)) fail(file, "start independent expiry reads together");
      if (text.includes("reason ?? text") || !text.includes("status >= 200 && status < 300")) fail(file, "classify push outcomes without raw provider text");
    }
    if (file.endsWith("relay/src/validation.js") &&
        (!text.includes("value.byteLength") || !text.includes("reader.releaseLock()") || /await request\.text\(/.test(text))) {
      fail(file, "cap streaming bytes and release the reader");
    }
    if (file.endsWith("issues/src/worker.js")) {
      if (!text.includes("Number.isSafeInteger(githubData.number)") || !text.includes("githubData.number <= 0")) fail(file, "require a positive issue number");
      if (/githubResponse\.text\(/.test(text) || !text.includes("!released.ok")) fail(file, "discard upstream errors and check release status");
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
