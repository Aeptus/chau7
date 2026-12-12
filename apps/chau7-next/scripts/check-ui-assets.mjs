// Limit the source bytes embedded by the launch screen and tab bar.
// The platform bundle and decoded texture sizes are separate budgets.
import { createHash } from "node:crypto";
import { readFileSync, readdirSync, statSync } from "node:fs";
import { join } from "node:path";
import { fileURLToPath } from "node:url";

const root = fileURLToPath(new URL("../crates/chau7_next/assets/", import.meta.url));
const files = readdirSync(root, { recursive: true, withFileTypes: true })
  .filter(entry => entry.isFile());
if (!files.length) throw new Error("Missing UI assets");

const unique = new Map();
let total = 0;
let logos = 0;
for (const file of files) {
  const path = join(file.parentPath, file.name);
  const size = statSync(path).size;
  if (file.name.endsWith("-logo.png")) logos += size;
  total += size;
  if (logos > 100 * 1024) throw new Error("Logo budget exceeded: " + logos);
  if (total > 200 * 1024) throw new Error("UI asset budget exceeded: " + total);

  const digest = createHash("sha256").update(readFileSync(path)).digest("hex");
  if (unique.has(digest)) throw new Error(path + " duplicates " + unique.get(digest));
  unique.set(digest, path);
}
process.stdout.write("UI bytes " + total + ", including logos " + logos + "\n");
