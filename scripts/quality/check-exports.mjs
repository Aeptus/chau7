import fs from "node:fs";
import path from "node:path";

// Private modules only. Include cross-worker imports and test consumers.
// Leave namespace and dynamic imports to manual review.
export function unusedExports(sources) {
  const imports = new Map();
  const opaque = new Set();
  for (const [file, text] of sources) {
    for (const [, bindings, specifier, dynamic] of text.matchAll(/\b(?:import|export)\s*(\{[^}]*\}|\*[^'";]*)\s*from\s*['"](\.[^'"]+)['"]|\bimport\(\s*['"](\.[^'"]+)['"]\s*\)/g)) {
      if (dynamic) { opaque.add(path.join(path.dirname(file), dynamic)); continue; }
      const target = path.join(path.dirname(file), specifier);
      const key = sources.has(target) ? target : target + ".ts";
      if (bindings.startsWith("*")) opaque.add(key);
      if (!imports.has(key)) imports.set(key, new Set());
      for (const item of bindings.slice(1, -1).split(",")) {
        imports.get(key).add(item.trim().replace(/^type\s+/, "").split(/\s+/)[0]);
      }
    }
  }
  const failures = [];
  for (const [file, text] of sources) {
    if (!/^(scripts\/quality\/[^/]+\.mjs|services\/chau7-relay\/src\/(?!worker\.)[^/]+\.[jt]s)$/.test(file) || opaque.has(file)) continue;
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
