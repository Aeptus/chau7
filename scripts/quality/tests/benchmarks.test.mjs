import assert from "node:assert/strict";
import { test } from "node:test";
import { measure } from "../../benchmarks/check-budget.mjs";

test("budget comparisons include equality and use unrounded medians", () => {
  for (const [metric, limit] of [["incremental", 100], ["ci", 150], ["rss", 210], ["binary", 240]]) {
    const baseline = [300, 1000, 100];
    assert.equal(measure(metric, baseline, [limit, 1, 2000]).pass, true);
    assert.equal(measure(metric, baseline, [1, limit + 0.0001, 2000]).pass, false);
  }
});

test("incomplete or invalid comparisons are rejected", () => {
  const valid = [1, 2, 3];
  assert.throws(() => measure("duration", valid, valid));
  for (const samples of [[], [1], [1, 2], [1, 2, 3, 4], [0, 1, 2], [-1, 1, 2], [1, NaN, 2], [1, 2, Infinity]]) {
    assert.throws(() => measure("rss", samples, valid));
    assert.throws(() => measure("ci", valid, samples));
  }
});
