# Linux Bazel pilot for terminal graphics

This optional experiment measures local action reuse for the terminal graphics
tests. The normal Cargo and Xcode builds stay unchanged. Run from the repository
root on x86_64 Linux with Python 3.12+, a C linker, Rust 1.99.0 and the official
[Bazel 7.6.1 binary](https://releases.bazel.build/7.6.1/release/bazel-7.6.1-linux-x86_64).
The runner checks the Bazel digest and the repository's Rust toolchain pin.
Bazel 7 supports this isolated WORKSPACE without fetching external rules.

```bash
(cd crates && cargo fetch --locked)
python3 scripts/benchmarks/bazel/measure.py "$PWD" /path/to/bazel-7.6.1-linux-x86_64
```

Set `TMPDIR` to a writable scratch directory with at least 400 MiB free.
The Bazel server needs loopback access. In containers, run with an init
process that reaps children, for example by prefixing the Python command
with `tini -s --`. The pilot ignores Bazel rc files and disables repository
downloads. The default run uses only a local disk cache.

Five Bazel actions compile three Cargo.lock dependencies from locally cached,
checksum-verified crates, compile the unchanged `graphics.rs` tests, then run
them. The dependency list and Rust feature flags in BUILD.bazel are manual.
Review them when Cargo changes. This focused test does not cover Cargo build
scripts, all feature combinations or the rest of the terminal crate.

The first run measures startup separately. Each of three rounds measures
a clean build with a new disk cache, an unchanged repeat, a temporary source
edit adding one passing test, and a clean rebuild of the original sources
restored from that round's disk cache. The script checks the expected action
counts and the presence or absence of the extra test. Timings include
the Bazel client invocation and exclude workspace preparation and cleaning.

The local process sandbox uses the host Rust sysroot, linker and system tools.
Keep the cache private and disposable.

## Optional loopback worker

The `--loopback` flag requires a Linux container with only the loopback
interface. Start a trusted NativeLink worker in the same container as an
unprivileged user, with a private temporary directory and the same Rust
sysroot path. Use the [NativeLink 1.10.3 self-test configuration](https://github.com/TraceMachina/nativelink/blob/v1.10.3/nativelink-config/examples/local_rbe_self_test.json5)
with the execution service bound to 127.0.0.1 on port 49197 and the worker
API on port 49831. Keep the toolchain read-only. Stop the worker and discard
the workspace and caches after testing.

```bash
python3 scripts/benchmarks/bazel/measure.py "$PWD" /path/to/bazel-7.6.1-linux-x86_64 --loopback
```

Local fallback is disabled. A clean round forces execution of all five actions
with action cache reads off and a warm content store. An edit reruns two
actions. Restoring the original after cleaning requires five cache hits.
These checks exercise the Remote Execution API locally. A distributed trial
would need a pinned execution image, fully declared toolchains and measurements
of network and queue time.
