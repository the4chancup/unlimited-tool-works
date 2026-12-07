"""Tests for draft_help.py: the `studio` test it runs compares and never writes, and a run in
which that test did not run passes only where it cannot run."""

import os
import subprocess
import sys
import unittest
from pathlib import Path
from unittest import mock

sys.path.insert(0, str(Path(__file__).resolve().parent))
import draft_help  # noqa: E402

PASSED = "running 1 test\ntest tests::the_draft_help_file_is_the_builds_help ... ok\n\n" \
         "test result: ok. 1 passed; 0 failed; 0 ignored; 0 measured; 96 filtered out\n"
NONE_RAN = "running 0 tests\n\ntest result: ok. 0 passed; 0 failed; 0 ignored; 0 measured; " \
           "97 filtered out\n"


class Main(unittest.TestCase):
    def run_main(self, stdout: str, code: int = 0, platform: str = "win32") -> tuple[int, list]:
        calls = []

        def fake_run(command, **kwargs):
            calls.append((command, kwargs))
            return subprocess.CompletedProcess(command, code, stdout=stdout, stderr="")

        with mock.patch.object(draft_help.subprocess, "run", fake_run), \
                mock.patch.object(draft_help.sys, "platform", platform), \
                mock.patch.dict(os.environ, {draft_help.WRITE: "1"}), \
                mock.patch("builtins.print"):
            return draft_help.main(), calls

    def test_it_runs_the_help_test_with_the_write_mode_left_out(self) -> None:
        _, calls = self.run_main(PASSED)
        (command, kwargs), = calls
        self.assertEqual(command, ["just", "cargo", "test", "-p", "studio", "--bin", "utw",
                                   "draft_help"])
        self.assertNotIn(draft_help.WRITE, kwargs["env"])

    def test_a_run_in_which_the_test_passed_passes(self) -> None:
        self.assertEqual(self.run_main(PASSED)[0], 0)

    def test_a_failing_test_fails(self) -> None:
        self.assertEqual(self.run_main("test result: FAILED. 0 passed; 1 failed", 101)[0], 101)

    def test_a_run_in_which_no_test_ran_fails_on_windows(self) -> None:
        self.assertEqual(self.run_main(NONE_RAN)[0], 1)

    def test_a_run_in_which_no_test_ran_passes_where_the_test_does_not_exist(self) -> None:
        self.assertEqual(self.run_main(NONE_RAN, platform="linux")[0], 0)


if __name__ == "__main__":
    unittest.main()
