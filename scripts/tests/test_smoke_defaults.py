import runpy
import unittest
from pathlib import Path


class SmokeDefaults(unittest.TestCase):
    def test_production_socket_and_checkout_without_starting_a_session(self):
        script = Path(__file__).resolve().parents[1] / "manual-mcp-codex-smoke.py"
        defaults = runpy.run_path(str(script))
        self.assertEqual(defaults["SOCKET_PATH"], Path.home() / ".chau7/rust-v1/mcp.sock")
        self.assertEqual(Path(defaults["DEFAULT_DIRECTORY"]), script.parents[1])
