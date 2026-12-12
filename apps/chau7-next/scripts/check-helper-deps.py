"""Check the optimizer before Cargo resolves or builds any packages."""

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


if __name__ == "__main__":
    path = Path(__file__).resolve().parents[3] / "crates/chau7_optim/Cargo.toml"
    with path.open("rb") as source:
        manifest = tomllib.load(source)
    errors = list(violations(manifest))
    main = path.parent / "src/main.rs"
    if "#![deny(unused_crate_dependencies)]" not in main.read_text().splitlines():
        sys.exit(f"{main}: deny unused_crate_dependencies")
    if errors:
        sys.exit("\n".join(f"{path}: {error}" for error in errors))
