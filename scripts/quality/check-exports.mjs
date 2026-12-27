import fs from "node:fs";
import path from "node:path";

const entry = /^services\/chau7-(?:issues|relay)\/src\/worker\.[jt]s$/;
const modulePath = /^services\/chau7-(?:issues|relay)\/src\/.*\.[jt]s$/;
const relative = /\b(?:import|export)\s*(?:type\s+)?(?:\w+\s*,\s*)?(\{[^}]*\}|\*[^'";]*|\w+)\s*from\s*['"](\.[^'"]+)['"]|\bimport\s*(\(\s*)?['"](\.[^'"]+)['"]/g;

// Consume comments and quoted examples before looking for the next edge.
// An actual import consumes its own specifier, including both quotes.
const literal = /\/\/[^\n]*|\/\*[\s\S]*?\*\/|"(?:\\.|[^"\\\n])*"|'(?:\\.|[^'\\\n])*'|\x60(?:\\[\s\S]|[^\x60\\])*\x60/;
const tokens = new RegExp(literal.source + "|" + relative.source, "g");

export function resolveRelative(sources, file, specifier) {
  const target = path.posix.join(path.posix.dirname(file), specifier);
  return ["", ".ts", ".js", "/index.ts", "/index.js"]
    .map(suffix => target + suffix).find(key => sources.has(key));
}

// Tests can consume named helpers, but cannot mount a production module.
// Leave namespace and literal dynamic imports to manual export review.
export function unusedExports(sources) {
  const imports = new Map();
  const opaque = new Set();
  const edges = new Map();
  const reachable = new Set();
  for (const [file, text] of sources) {
    if (entry.test(file)) reachable.add(file);
    const children = new Set();
    edges.set(file, children);
    for (const [, bindings, specifier, dynamic, bare] of text.matchAll(tokens)) {
      if (!specifier && !bare) continue;
      const key = resolveRelative(sources, file, specifier ?? bare);
      if (!key) continue;
      children.add(key);
      if (dynamic || bindings?.startsWith("*")) opaque.add(key);
      if (!bindings?.startsWith("{")) continue;
      if (!imports.has(key)) imports.set(key, new Set());
      for (const item of bindings.slice(1, -1).split(",")) {
        imports.get(key).add(item.trim().replace(/^type\s+/, "").split(/\s+/)[0]);
      }
    }
  }
  for (const file of reachable) {
    for (const child of edges.get(file)) reachable.add(child);
  }
  const failures = [];
  for (const [file, text] of sources) {
    if (modulePath.test(file)) {
      if (entry.test(file) || file.endsWith(".d.ts")) continue;
      if (reachable.size && !reachable.has(file)) {
        failures.push(file + ":1 unreachable Worker module");
        continue;
      }
    } else if (!/^scripts\/quality\/[^/]+\.mjs$/.test(file)) continue;
    if (opaque.has(file)) continue;
    for (const match of text.matchAll(/^export (?:async )?(?:function|class|const) (\w+)/gm)) {
      if (!imports.get(file)?.has(match[1])) failures.push(file + ":" + text.slice(0, match.index).split("\n").length + " unused export " + match[1]);
    }
  }
  return failures;
}

if (import.meta.main) {
  const files = fs.globSync(["scripts/**/*.mjs", "services/chau7-{relay,issues}/{src,test}/**/*.{js,ts}"]);
  const failures = unusedExports(new Map(files.map(file => [file, fs.readFileSync(file, "utf8")])));
  if (failures.length) {
    console.error(failures.join("\n"));
    process.exitCode = 1;
  }
}
