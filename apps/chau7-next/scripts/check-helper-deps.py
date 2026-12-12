"""Check native dependency directions and the optimizer before Cargo resolves or builds any packages."""

import re
import sys
import tomllib
from pathlib import Path


def violations(manifest):
    for section in (manifest, *manifest.get("target", {}).values()):
        for alias, spec in section.get("dependencies", {}).items():
            package = spec.get("package", alias) if isinstance(spec, dict) else alias
            if package == "lazy_static":
                yield "replace lazy_static with std::sync::LazyLock"
            if package == "tempfile":
                yield "keep tempfile in dev-dependencies"


def check_layers(root):
    # The only legal workspace edges point from an executable to core.
    # This stricter rule also precludes cycles, even behind target cfgs.
    workspace = tomllib.loads((root / "Cargo.toml").read_text())["workspace"]
    members = {}
    for member in workspace["members"]:
        manifest = tomllib.loads((root / member / "Cargo.toml").read_text())
        members[manifest["package"]["name"]] = manifest
    core = "chau7_next_core"
    for name, manifest in members.items():
        for section in (manifest, *manifest.get("target", {}).values()):
            for kind in ("dependencies", "build-dependencies", "dev-dependencies"):
                for alias, declared in section.get(kind, {}).items():
                    spec = declared
                    if isinstance(spec, dict) and spec.get("workspace"):
                        spec = workspace["dependencies"][alias]
                    package = spec.get("package", alias) if isinstance(spec, dict) else alias
                    if package in members and (package != core or name == core):
                        sys.exit(f"{name}: forbidden workspace dependency on {package}")
                    if name != "chau7_next" and (package == "gpui" or package.startswith("gpui-")):
                        sys.exit(f"{name}: only the UI may depend on {package}")

    policy = root / "crates/chau7_next_core/src/telemetry/retention/policy.rs"
    source = re.sub(r"(?m)^\s*//.*$", "", policy.read_text())
    if re.search(r"\b(?:rusqlite|gpui|reqwest|ureq|crate)::|\bsuper::(?!\*)", source):
        sys.exit(f"{policy}: keep retention rules independent of adapters")


def check_controls(root):
    settings = root / "crates/chau7_next/src/settings_window"
    controls = settings / "controls.rs"
    source = re.sub(r"(?m)^\s*//.*$", "", controls.read_text())
    forbidden = r"\b(?:super|chau7_next_core|rusqlite|reqwest|ureq)::|\bcrate::(?!theme::)|\bstd::(?:fs|net)::"
    if re.search(forbidden, source):
        sys.exit(f"{controls}: pass values and callbacks to shared controls")
    for path in settings.rglob("*.rs"):
        if path != controls and re.search(
            r"\.w\(px\(38\.0\)\)\s*\.h\(px\(22\.0\)\)\s*\.rounded_full\(\)", path.read_text()
        ):
            sys.exit(f"{path}: reuse the shared switch track")


if __name__ == "__main__":
    root = Path(__file__).resolve().parents[1]
    check_layers(root)
    check_controls(root)
    path = Path(__file__).resolve().parents[3] / "crates/chau7_optim/Cargo.toml"
    with path.open("rb") as source:
        manifest = tomllib.load(source)
    errors = list(violations(manifest))
    main = path.parent / "src/main.rs"
    if "#![deny(unused_crate_dependencies)]" not in main.read_text().splitlines():
        sys.exit(f"{main}: deny unused_crate_dependencies")
    if errors:
        sys.exit("\n".join(f"{path}: {error}" for error in errors))
