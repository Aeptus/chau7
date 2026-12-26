"""Check both JSON projections of the committed public reading list."""

import json
import subprocess
import sys
import unittest
from pathlib import Path


def inventory(*args):
    script = Path(__file__).with_name("reading-list.py")
    output = subprocess.check_output([sys.executable, str(script), *args])
    return json.loads(output)


class ReadingListTests(unittest.TestCase):
    def test_tool_capabilities_keep_banner_flag(self):
        tools = inventory()["tools"]
        self.assertTrue(tools)
        for name, tool in tools.items():
            with self.subTest(tool=name):
                self.assertIs(tool["banner"], tool["patterns"] > 0)
                self.assertIsInstance(tool["commands"], list)
                self.assertIsInstance(tool["resume"], bool)
                self.assertIsInstance(tool["event"], bool)

    def test_selection_only_contains_public_excerpts(self):
        selection = inventory("--selection")
        self.assertEqual(selection, inventory()["selection"])
        self.assertEqual(set(selection), {"domain", "documents"})


if __name__ == "__main__":
    unittest.main()
