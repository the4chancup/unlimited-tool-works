"""Tests of `kit_config_lists.py`: `python scripts/census/kit_config_lists_test.py`."""

import sys
import tempfile
import unittest
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))

import kit_config_lists  # noqa: E402


class KitConfigLists(unittest.TestCase):
    def test_the_three_searches_write_the_three_lists(self):
        calls = []
        with tempfile.TemporaryDirectory() as folder:
            kit_config_lists.main(folder, lambda search, out: calls.append((search, out)))
        expected = [
            ("_realUni.bin", "loose.txt"),
            ("path:uniform\\team\\referee\\referee_ .bin", "referee.txt"),
            ("UniformParameter .bin", "containers.txt"),
        ]
        self.assertEqual(
            calls,
            [(search, str(Path(folder) / name)) for search, name in expected],
        )


if __name__ == "__main__":
    unittest.main()
