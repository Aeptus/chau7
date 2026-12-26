import fs from "node:fs";
import path from "node:path";
import os from "node:os";
import { fileURLToPath } from "node:url";
import { execFileSync } from "node:child_process";

const budgets = new Map([["chau7-relay", 88 * 1024], ["chau7-issues", 32 * 1024]]);

export function checkBundle(directory, worker) {
  const limit = budgets.get(worker);
  if (!limit) throw new Error("Missing bundle budget for " + worker);
  const files = fs.readdirSync(directory, { recursive: true });
  if (!files.includes("worker.js")) throw new Error("Missing worker.js");
  let bytes = 0;
  for (const file of files) {
    if (file === "README.md" || file.endsWith(".map")) continue;
    const stat = fs.statSync(path.join(directory, file));
    if (!stat.isFile()) continue;
    bytes += stat.size;
    if (/\.[cm]?js$/.test(file) &&
        /\b(?:NEXT_PUBLIC_|VITE_)\w*(?:SECRET|PRIVATE_KEY|PASSWORD|ACCESS_TOKEN)\b/.test(fs.readFileSync(path.join(directory, file), "utf8"))) {
      throw new Error("Private configuration prefix in " + file);
    }
  }
  if (bytes > limit) throw new Error(worker + " bundle exceeds " + limit + " bytes at " + bytes);
  return bytes;
}

if (path.resolve(process.argv[1] ?? "") === fileURLToPath(import.meta.url)) {
  const directory = fs.mkdtempSync(path.join(os.tmpdir(), "chau7-worker-"));
  try {
    const wrangler = path.resolve("node_modules/wrangler/bin/wrangler.js");
    execFileSync(process.execPath, [wrangler, "deploy", "--dry-run", "--outdir", directory], {
      stdio: "inherit", env: { ...process.env, WRANGLER_SEND_METRICS: "false" },
    });
    const worker = path.basename(process.cwd());
    const bytes = checkBundle(directory, worker);
    process.stdout.write(`${worker} bundle uses ${bytes} of ${budgets.get(worker)} bytes\n`);
  } finally {
    fs.rmSync(directory, { recursive: true, force: true });
  }
}
