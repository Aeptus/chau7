import { execFileSync } from "node:child_process";
import { fileURLToPath } from "node:url";
import path from "node:path";

const desktopInput = /^(apps\/chau7-next\/|crates\/|services\/chau7-(proxy|remote)\/|\.github\/(desktop-check\.sh|desktop\.Dockerfile|workflows\/chau7-next\.yml)$)/;

const sizeInput = /^(crates\/|scripts\/quality\/check-terminal-size\.mjs$|\.github\/workflows\/terminal-budget\.yml$)/;

export function checkedHead(pr) {
  if (pr.state !== "OPEN" || pr.isDraft !== false || pr.baseRefName !== "main" ||
      pr.mergeable !== "MERGEABLE" || !["CLEAN", "UNSTABLE"].includes(pr.mergeStateStatus) ||
      !["", "APPROVED"].includes(pr.reviewDecision) || !/^[0-9a-f]{40}$/.test(pr.headRefOid)) {
    throw new Error("PR must be open, reviewed as required, mergeable and targeting main");
  }
  if (!pr.files?.length || pr.files.length !== pr.changedFiles) throw new Error("Incomplete file list");
  const required = new Set(["CI/Quality gates"]);
  if (pr.files.some(file => desktopInput.test(file.path))) required.add("Chau7 Next/Linux");
  if (pr.files.some(file => sizeInput.test(file.path))) required.add("Terminal size/Terminal release budget");
  const checks = pr.statusCheckRollup ?? [];
  const key = job => job.workflowName + "/" + job.name;
  for (const job of checks) {
    if (job.context) {
      if (job.state !== "SUCCESS") throw new Error("Blocking status " + job.context);
      continue;
    }
    const id = key(job);
    if (!job.name || job.status !== "COMPLETED") throw new Error("Pending check " + id);
    // A push run can be superseded by the PR run for the same SHA.
    if (job.conclusion === "CANCELLED" && checks.some(other => key(other) === id &&
        other.conclusion === "SUCCESS" && Date.parse(other.startedAt) > Date.parse(job.startedAt))) continue;
    if (job.conclusion === "SUCCESS") required.delete(id);
    else if (!["SKIPPED", "NEUTRAL"].includes(job.conclusion)) throw new Error("Blocking check " + id);
  }
  if (required.size) throw new Error("Missing green checks for " + [...required].join(", "));
  return pr.headRefOid;
}

if (path.resolve(process.argv[1] ?? "") === fileURLToPath(import.meta.url)) {
  const [, , number, mode] = process.argv;
  if (!/^[1-9]\d*$/.test(number) || (mode !== undefined && mode !== "--merge") || process.argv.length > 4) {
    throw new Error("Usage: node scripts/quality/check-merge.mjs PR_NUMBER [--merge]");
  }
  const repo = ["--repo", "Aeptus/chau7"];
  const fields = "state,isDraft,baseRefName,headRefOid,mergeable,mergeStateStatus,reviewDecision,statusCheckRollup,changedFiles,files";
  const json = execFileSync("gh", ["pr", "view", number, ...repo, "--json", fields], { encoding: "utf8", maxBuffer: 8 << 20 });
  const sha = checkedHead(JSON.parse(json));
  if (mode === "--merge") {
    execFileSync("gh", ["pr", "merge", number, ...repo, "--merge", "--match-head-commit", sha], { stdio: "inherit" });
  } else console.log(sha);
}
