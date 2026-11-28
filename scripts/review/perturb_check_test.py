"""Tests of `perturb_check.py`: `python scripts/review/perturb_check_test.py`."""

import contextlib
import io
import os
import sys
import tempfile
import unittest
from pathlib import Path
from unittest import mock

sys.path.insert(0, str(Path(__file__).resolve().parent))

import perturb_check  # noqa: E402

GUARDED = "def value():\n    return 1\n"
TEST = (
    "import unittest\n"
    "import guarded\n"
    "class GuardedTest(unittest.TestCase):\n"
    "    def test_value(self):\n"
    "        self.assertEqual(guarded.value(), 1)\n"
    "unittest.main()\n"
)


class PerturbCheck(unittest.TestCase):
    def check(self, test: str) -> tuple[int, str]:
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp)
            (root / "guarded.py").write_text(GUARDED, encoding="utf-8")
            (root / "guarded_test.py").write_text(TEST, encoding="utf-8")
            (root / "perturbations.py").write_text(
                f"ROOT = {str(root)!r}\n"
                f"COMMAND = [{sys.executable!r}, 'guarded_test.py']\n"
                f"PERTURBATIONS = [('flip', 'guarded.py', 'return 1', 'return 2', {test!r})]\n",
                encoding="utf-8",
            )
            out = io.StringIO()
            with contextlib.redirect_stdout(out):
                code = perturb_check.main(["perturb_check.py", str(root / "perturbations.py")])
            self.assertEqual((root / "guarded.py").read_text(encoding="utf-8"), GUARDED)
            return code, out.getvalue()

    def test_a_test_that_fails_under_the_perturbation_is_red(self):
        code, out = self.check("GuardedTest.test_value")
        self.assertEqual(code, 0)
        self.assertIn("RED   flip", out)

    def test_a_test_that_does_not_pass_unperturbed_proves_nothing(self):
        # A misspelt or missing test exits nonzero without running: it read as caught.
        with self.assertRaisesRegex(SystemExit, "flip: GuardedTest.test_missing fails"):
            self.check("GuardedTest.test_missing")


class Write(unittest.TestCase):
    def write_denied(self, error: OSError, denials: int) -> tuple[Path, list[float]]:
        """`perturb_check.write` over a file whose first `denials` replaces raise
        `error`; returns the file and the sleeps taken. Each sleep moves the clock
        a whole second; past 200 sleeps the test fails, so a retry with no bound
        stops."""
        tmp = tempfile.TemporaryDirectory()
        self.addCleanup(tmp.cleanup)
        path = Path(tmp.name) / "guarded.py"
        path.write_bytes(b"perturbed")
        real_replace = os.replace
        calls = []
        now = [0.0]
        sleeps = []

        def replace(source, target):
            calls.append(source)
            if len(calls) <= denials:
                raise error
            real_replace(source, target)

        def sleep(seconds):
            sleeps.append(seconds)
            if len(sleeps) > 200:
                raise AssertionError("write retried with no bound")
            now[0] += 1

        with mock.patch.object(perturb_check.os, "replace", replace), \
                mock.patch.object(perturb_check.time, "sleep", sleep), \
                mock.patch.object(perturb_check.time, "monotonic", lambda: now[0]):
            perturb_check.write(path, b"original")
        return path, sleeps

    def test_a_replace_denied_for_a_moment_is_retried(self):
        path, sleeps = self.write_denied(PermissionError("held"), denials=2)
        self.assertEqual(path.read_bytes(), b"original")
        self.assertEqual(len(sleeps), 2)

    def test_a_replace_still_denied_past_the_bound_names_where_the_bytes_are(self):
        with self.assertRaisesRegex(RuntimeError, r"still denied after 60 s; .*guarded\.py\.perturb"):
            self.write_denied(PermissionError("held"), denials=10**6)

    def test_another_error_raises_at_once(self):
        with self.assertRaises(FileNotFoundError):
            self.write_denied(FileNotFoundError("gone"), denials=1)


if __name__ == "__main__":
    unittest.main()
