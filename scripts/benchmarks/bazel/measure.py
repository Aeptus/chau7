"""Measure a standalone Chau7 terminal graphics test with local Bazel actions."""

import argparse
import hashlib
import io
import os
import re
import shutil
import statistics
import subprocess
import tarfile
import tempfile
import time
import tomllib
from pathlib import Path

BAZEL_SHA256 = "ac6249d1192aea9feaf49dfee2ab50c38cee2454b00cf29bbec985a11795c025"
PILOT = Path(__file__).resolve().parent


def checked_call(command, cwd):
    result = subprocess.run(
        command, cwd=cwd, text=True, stdout=subprocess.PIPE, stderr=subprocess.STDOUT, check=False, timeout=120
    )
    if result.returncode:
        raise SystemExit(result.stdout)
    return result.stdout


def stage(crates, workspace):
    shutil.copy(PILOT / "BUILD.bazel", workspace)
    (workspace / "WORKSPACE").touch()
    cache = Path(os.environ.get("CARGO_HOME", Path.home() / ".cargo")) / "registry/cache"
    packages = tomllib.loads((crates / "Cargo.lock").read_text())["package"]
    terminal = next(p for p in packages if p["name"] == "chau7_terminal")
    for name in ("log", "memchr", "base64"):
        (spec,) = (dep for dep in terminal["dependencies"] if dep.split()[0] == name)
        (package,) = (p for p in packages if p["name"] == name and spec in (name, f"{name} {p['version']}"))
        stem = f"{name}-{package['version']}"
        archive = next(cache.glob(f"index.crates.io-*/{stem}.crate"), None)
        if archive is None:
            raise SystemExit(f"Run cargo fetch --locked in crates to populate {stem}")
        verified = archive.read_bytes()
        if hashlib.sha256(verified).hexdigest() != package["checksum"]:
            raise SystemExit(f"Cargo.lock checksum mismatch for {stem}")
        with tarfile.open(fileobj=io.BytesIO(verified)) as source:
            source.extractall(workspace, filter="data")
        (workspace / stem).rename(workspace / name)
    return (crates / "chau7_terminal/src/graphics.rs").read_bytes()


def measure(crates, bazel, tmp, loopback):
    if hashlib.sha256(bazel.read_bytes()).hexdigest() != BAZEL_SHA256:
        raise SystemExit("Expected the official Bazel 7.6.1 Linux x86_64 binary")
    rustc = Path(checked_call(["rustc", "--print", "sysroot"], crates).strip()) / "bin/rustc"
    pin = tomllib.loads((crates / "rust-toolchain.toml").read_text())["toolchain"]["channel"]
    version = checked_call([rustc, "-Vv"], crates)
    if f"release: {pin}\n" not in version or "host: x86_64-unknown-linux-gnu" not in version:
        raise SystemExit("Use the pinned Linux x86_64 Rust toolchain")

    workspace = tmp / "workspace"
    workspace.mkdir()
    original = stage(crates, workspace)
    src = workspace / "graphics.rs"
    base = [
        bazel,
        "--ignore_all_rc_files",
        "--max_idle_secs=60",
        f"--output_user_root={tmp}/out",
        f"--host_jvm_args=-Djava.io.tmpdir={tmp}",
    ]
    flags = ["--noenable_bzlmod", "--repository_disable_download", "--noshow_progress"]
    timings = {}
    print(version.splitlines()[0], flush=True)

    if loopback and {p.name for p in Path("/sys/class/net").iterdir()} != {"lo"}:
        raise SystemExit("Loopback execution requires a network-isolated container")

    def build(label):
        strategy = "remote" if loopback else "processwrapper-sandbox"
        cache_flags = [f"--disk_cache={cache}"]
        if loopback:
            cache_flags = [
                "--noremote_local_fallback",
                "--remote_timeout=30",
                "--action_env=PATH=/usr/bin:/bin",
                "--remote_executor=grpc://127.0.0.1:49197",
                "--remote_cache=grpc://127.0.0.1:49197",
                "--remote_accept_cached=" + ("true" if label in ("noop", "restored") else "false"),
            ]
        start = time.perf_counter()
        output = checked_call(
            base
            + [
                "build",
                *flags,
                "--jobs=2",
                f"--spawn_strategy={strategy}",
                *cache_flags,
                f"--action_env=RUSTC={rustc}",
                "//:check",
            ],
            workspace,
        )
        seconds = time.perf_counter() - start
        result = (workspace / "bazel-bin/result.txt").read_text()
        passed = re.search(r"test result: ok\. ([1-9]\d*) passed; 0 failed", result)
        if not passed or ("test probe::edited ... ok" in result) != (label == "edited"):
            raise SystemExit("Wrong result for " + label)
        processes = next(line for line in output.splitlines() if re.search(r"INFO: \d+ process", line))
        # Bazel 7.6.1 distinguishes sandboxed actions, in-memory and cache hits.
        action = {
            "cold": f"5 {strategy}",
            "edited": f"2 {strategy}",
            "noop": "1 process: 1 internal",
            "restored": "5 remote cache hit" if loopback else "5 disk cache hit",
        }.get(label)
        if action and action not in processes:
            raise SystemExit(f"Unexpected {label} action counts: {processes}")
        print(f"{label} {seconds:.3f}s, {passed[1]} passed, {processes}", flush=True)
        timings.setdefault(label, []).append(seconds)

    try:
        # Keep JVM startup out of the three paired comparisons.
        cache = tmp / "startup"
        src.write_bytes(original)
        build("startup")
        for index in range(3):
            cache = tmp / f"cache{index}"
            checked_call(base + ["clean", *flags], workspace)
            src.write_bytes(original)
            build("cold")
            build("noop")
            src.write_bytes(original + b"\n#[cfg(test)] mod probe { #[test] fn edited() {} }\n")
            build("edited")
            checked_call(base + ["clean", *flags], workspace)
            src.write_bytes(original)
            build("restored")
    finally:
        checked_call(base + ["shutdown"], workspace)
    for label, samples in timings.items():
        print(f"{label} median {statistics.median(samples):.3f}s")


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("repo", type=Path)
    parser.add_argument("bazel", type=Path)
    parser.add_argument("--loopback", action="store_true", help="use a local REAPI worker with networking disabled")
    args = parser.parse_args()
    with tempfile.TemporaryDirectory(prefix="chau7-bazel-") as root:
        measure(args.repo.resolve() / "crates", args.bazel.resolve(), Path(root), args.loopback)
