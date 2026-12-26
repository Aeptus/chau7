"""Check native dependencies and UI boundaries before Cargo resolves or builds any packages."""

import re
import sys
import tomllib
from pathlib import Path


def check_profiles(cargo):
    # Tests inherit dev. A wildcard override optimizes the full dependency
    # graph even when workspace crates themselves use Cargo's fast default.
    for name in ("dev", "test"):
        profile = cargo.get("profile", {}).get(name, {})
        dependencies = profile.get("package", {}).get("*", {})
        if profile.get("opt-level", 0) != 0 or dependencies.get("opt-level", 0) != 0:
            sys.exit(f"Cargo.toml: avoid blanket optimization in profile.{name}")


def check_layers(root):
    cargo = tomllib.loads((root / "Cargo.toml").read_text())
    check_profiles(cargo)
    # The only legal workspace edges point from an executable to core.
    # This stricter rule also precludes cycles, even behind target cfgs.
    workspace = cargo["workspace"]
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


def check_delivery_fixture(root):
    app = root / "crates/chau7_next"
    runner = app / "src/monitoring/aethyme_delivery.rs"
    if re.search(r"\bwrite\s*\(\s*&?(?:\w+\.)*runner\.executable\b", runner.read_text()):
        sys.exit(f"{runner}: do not rewrite a delivery test executable")
    fixture = app / "tests/fixtures/fake-aethyme.sh"
    if not fixture.is_file() or not (fixture.stat().st_mode & 0o111):
        sys.exit(f"{fixture}: missing executable delivery fixture")


def check_bundle_tools(root):
    release = root.parents[1] / "scripts/release"
    for path in (
        root / "scripts/bundle-macos.sh",
        root / "scripts/update-macos-production.command",
        root / "scripts/upgrade-macos-production.command",
        release / "sign-rust-production.sh",
        release / "refresh-rust-manifest.py",
    ):
        if re.search(r"\bchau7[-_]md\b|HELPER_TARGET_DIR", path.read_text()):
            sys.exit(f"{path}: keep the standalone Markdown CLI out of the app bundle")


def check_retired_optimizer(root):
    shared = root.parents[1] / "crates"
    ui = root / "crates/chau7_next/src"
    core = root / "crates/chau7_next_core/src"
    for path in (shared / "chau7_optim", ui / "cto/mod.rs", core / "token_optimization.rs"):
        if path.exists():
            sys.exit(f"{path}: retired command optimizer")
    # Keep migration fixtures and inherited PATH cleanup outside this boundary.
    forbidden = re.compile(
        r"chau7[-_]optim\b|CHAU7_CTO_|tab_set_cto|TokenOptimization|token_optimization"
        r"|token_opt_override|cto_(?:prefix|mode|active|override)|set_input_prefix"
        r'|"(?:cto\.|debug\.optimizer)|\.cto[A-Z.]|CTOIndicator|CTOToggle'
    )
    for path in (
        shared / "Cargo.toml",
        root / "scripts/bundle-macos.sh",
        root / "scripts/update-macos-production.command",
        ui / "main.rs",
        ui / "mcp/tools/tabs.rs",
        ui / "workspace/hover_card.rs",
        ui / "terminal/session.rs",
        ui / "settings/mod.rs",
        ui / "debug/console.rs",
        core / "settings_search.rs",
        core / "shell_session.rs",
        core / "shell_integration.rs",
        *(ui / "settings_window").glob("*.rs"),
        *(core / "l10n/strings").glob("*.strings"),
    ):
        text = path.read_text()
        if match := forbidden.search(text):
            line = text.count("\n", 0, match.start()) + 1
            sys.exit(f"{path}:{line}: retired command optimizer ({match.group()})")


if __name__ == "__main__":
    root = Path(__file__).resolve().parents[1]
    check_layers(root)
    check_delivery_fixture(root)
    check_controls(root)
    check_retired_optimizer(root)
    check_bundle_tools(root)
