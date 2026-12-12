"""Keep proxy environment access in the Go and Rust configuration adapters."""

import re
import sys
from pathlib import Path

root = Path(__file__).resolve().parents[3] / "services/chau7-proxy"
if not (root / "config.go").is_file():
    sys.exit("Missing proxy configuration module")

violations = []
for path in root.rglob("*.go"):
    if path == root / "config.go" or path.name.endswith("_test.go"):
        continue
    source = path.read_text()
    aliases = {"os", "syscall"}
    aliases.update(re.findall(r'^\s*(\w+)\s+"(?:os|syscall)"', source, re.MULTILINE))
    reads = re.compile(r"\b(?:" + "|".join(sorted(aliases)) + r")\s*\.\s*(?:Getenv|LookupEnv|Environ)\b")
    for number, line in enumerate(source.splitlines(), 1):
        if reads.search(line.partition("//")[0]):
            violations.append(f"{path}:{number} read environment in config.go")
# GPUI consumes ProxySettings. The process launcher gets its environment
# from chau7_next_core::proxy::proxy_env, never from a settings view.
app = Path(__file__).resolve().parents[1] / "crates/chau7_next/src"
ui = [app / "settings/proxy.rs", app / "settings_window/proxy.rs", app / "proxy/mod.rs"]
ui.extend(path for path in (app / "proxy").rglob("*.rs") if path.name != "mod.rs")
for path in ui:
    for number, line in enumerate(path.read_text().splitlines(), 1):
        code = line.partition("//")[0]
        if re.search(r'\benv::(?:var|var_os|vars|vars_os)\b|"CHAU7_[A-Z_]+"', code):
            violations.append(f"{path}:{number} use ProxySettings or core::proxy_env")

if violations:
    sys.exit("\n".join(violations))
