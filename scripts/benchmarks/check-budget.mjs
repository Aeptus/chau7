import { resolve } from "node:path";
import { fileURLToPath } from "node:url";

const limits = new Map([["incremental", 1 / 3], ["ci", 1 / 2], ["rss", 0.7], ["binary", 0.8]]);

function median(values) {
  if (values.length < 3 || values.length % 2 !== 1 ||
      !values.every(value => Number.isFinite(value) && value > 0)) {
    throw new Error("Provide an odd number of at least three positive, finite measurements per series");
  }
  return values.toSorted((a, b) => a - b)[Math.floor(values.length / 2)];
}

export function measure(metric, before, after) {
  const limit = limits.get(metric);
  if (!limit || before.length !== after.length) throw new Error("Expected a known metric and equal sample counts");
  const baseline = median(before);
  const candidate = median(after);
  return { metric, baseline, candidate, limit, pass: candidate / baseline <= limit };
}

if (resolve(process.argv[1] ?? "") === fileURLToPath(import.meta.url)) {
  const [metric, before, after] = process.argv.slice(2);
  if (process.argv.length !== 5) throw new Error("Usage: check-budget.mjs incremental|ci|rss|binary BEFORE_CSV AFTER_CSV");
  const result = measure(metric, before.split(",").map(Number), after.split(",").map(Number));
  process.stdout.write(JSON.stringify(result) + "\n");
  if (!result.pass) process.exitCode = 1;
}
