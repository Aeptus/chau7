# Measuring build and runtime budgets

Use the same machine class, compiler, lockfile, build profile and workload in
each pair. Alternate the order across rounds. Keep the two series in the same
units and use the same odd sample count of at least three. Keep raw samples
and commit IDs with the result.

| Metric | Measurement | Maximum candidate median |
| --- | --- | --- |
| incremental | Elapsed time from a one-file edit to a checked result, with both targets warm | 1/3 of baseline |
| ci | Time from workflow start to completion of the last required job on equivalent changes | 1/2 of baseline |
| rss | Process peak resident memory during the same fixed workload | 70% of baseline |
| binary | Final stripped release artifact size, identical platform and feature contract | 80% of baseline |

Run the checker with a metric and separate comma-delimited baseline and
candidate lists. It reports both medians as JSON and returns a nonzero status
on invalid input or a missed target. This measured example fails at 2.64×.

```sh
node scripts/benchmarks/check-budget.mjs incremental 1.6647,1.8674,1.7957 0.6796,0.6323,0.6821
```

For the terminal edit test, run `cargo check --frozen -p chau7_terminal --lib
--jobs 4` from `apps/chau7-next` using Rust 1.99.0 and
`CARGO_PROFILE_DEV_DEBUG=0`. Use separate warm target directories with
`CARGO_INCREMENTAL=0` and `CARGO_INCREMENTAL=1`, both without a compiler
wrapper. Change the same default foreground component in
`crates/chau7_terminal/src/color.rs` to a new value per round in a disposable
checkout. Confirm that only the terminal crate recompiles. Time the Cargo
invocation, excluding image initialization. Record dependency cache restoration
and no-op runs separately.

For the proxy, `go test -run '^$' -bench '^BenchmarkProxyPayload$' -benchmem
-count=3` in `services/chau7-proxy` measures allocations. Process RSS requires
a separate executable fixture and a fixed number of concurrent requests.
Measure each process in a fresh run. The same distinction applies to bytes
allocated per terminal frame and the memory held by both screen grids.

Report runner queue delays separately from active build time. Keep a cold
and a populated cache series. The [Bazel pilot](bazel/README.md) exercises a
single graphics target and has no bearing on the end-to-end CI result.

## Recorded measurements

The [27 December 2026 audit](results-2026-12-27.md) lists raw samples,
target decisions and the limits of the hosted CI comparison.
