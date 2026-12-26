import test from "node:test";
import assert from "node:assert/strict";
import { checkedHead } from "../check-merge.mjs";

const check = (name, workflowName, conclusion = "SUCCESS", startedAt = "2026-01-02T00:00:00Z") =>
  ({ name, workflowName, status: "COMPLETED", conclusion, startedAt });
const quality = check("Quality gates", "CI");
const linux = check("Linux", "Chau7 Next");
const pr = {
  state: "OPEN", baseRefName: "main", headRefOid: "c".repeat(40), isDraft: false,
  mergeable: "MERGEABLE", mergeStateStatus: "CLEAN", reviewDecision: "",
  statusCheckRollup: [quality], files: [{ path: "README.md" }], changedFiles: 1,
};
test("green checks are tied to the exact main-bound PR head", () => {
  assert.equal(checkedHead(pr), pr.headRefOid);
  for (const change of [{ state: "CLOSED" }, { isDraft: true }, { mergeable: "UNKNOWN" },
    { baseRefName: "other" }, { headRefOid: "" }, { mergeStateStatus: "BLOCKED" },
    { reviewDecision: "CHANGES_REQUESTED" }, { reviewDecision: "REVIEW_REQUIRED" },
    { changedFiles: 2 }, { statusCheckRollup: [] }]) {
    assert.throws(() => checkedHead({ ...pr, ...change }));
  }
});
test("missing, pending, skipped and failed required jobs block landing", () => {
  const desktop = { ...pr, files: [{ path: "crates/Cargo.lock" }] };
  assert.throws(() => checkedHead(desktop));
  for (const conclusion of ["FAILURE", "SKIPPED", "CANCELLED", "NEUTRAL", ""]) {
    assert.throws(() => checkedHead({ ...desktop, statusCheckRollup: [quality, { ...linux, conclusion }] }));
  }
  assert.throws(() => checkedHead({ ...pr, statusCheckRollup: [quality, { ...linux, status: "QUEUED" }] }));
  assert.throws(() => checkedHead({ ...pr, statusCheckRollup: [quality, { context: "deploy", state: "ERROR" }] }));
  const canceled = check("Linux", "Chau7 Next", "CANCELLED", "2026-01-01T00:00:00Z");
  assert.equal(checkedHead({ ...desktop, statusCheckRollup: [quality, linux, canceled] }), pr.headRefOid);
  assert.throws(() => checkedHead({ ...desktop, statusCheckRollup: [quality, linux, { ...linux, conclusion: "FAILURE" }] }));
});
