"""Tests of `perturb_check.py`: `python scripts/review/perturb_check_test.py`."""

import contextlib
import io
import os
import subprocess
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

    def test_a_label_run_redirected_prints_a_tests_box_drawing_characters(self):
        """A labelled run prints the test's output, here a line of nextest's box drawing, to a
        pipe with no UTF-8 setting in the environment: Windows gives the pipe its ANSI code
        page, which has no such character, so a print not made UTF-8 raises there."""
        box_test = TEST.replace(
            "import unittest\n", "import sys, unittest\nsys.stdout.buffer.write('\\u2500\\n'.encode())\n"
        )
        env = {key: value for key, value in os.environ.items()
               if key not in ("PYTHONIOENCODING", "PYTHONUTF8")}
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp)
            (root / "guarded.py").write_text(GUARDED, encoding="utf-8")
            (root / "guarded_test.py").write_text(box_test, encoding="utf-8")
            (root / "perturbations.py").write_text(
                f"ROOT = {str(root)!r}\n"
                f"COMMAND = [{sys.executable!r}, 'guarded_test.py']\n"
                "PERTURBATIONS = [('flip', 'guarded.py', 'return 1', 'return 2', "
                "'GuardedTest.test_value')]\n",
                encoding="utf-8",
            )
            run = subprocess.run(
                [sys.executable, "-B", str(Path(perturb_check.__file__)),
                 str(root / "perturbations.py"), "flip"],
                capture_output=True, env=env, timeout=120,
            )
        self.assertEqual(run.returncode, 0, run.stderr.decode("utf-8", "replace"))
        out = run.stdout.decode("utf-8")
        self.assertIn("─", out)
        self.assertIn("RED   flip", out)

    def test_a_test_that_does_not_pass_unperturbed_proves_nothing(self):
        # A misspelt or missing test exits nonzero without running: it read as caught.
        with self.assertRaisesRegex(SystemExit, "flip: GuardedTest.test_missing fails"):
            self.check("GuardedTest.test_missing")


class Reason(unittest.TestCase):
    def test_a_rust_panic_is_named_with_its_assertion_not_cargo_s_closing_line(self):
        stdout = (
            "running 1 test\n"
            "thread 'tests::t' (1) panicked at src\\lib.rs:7:9:\n"
            "assertion `left == right` failed\n"
            "test result: FAILED. 0 passed; 1 failed\n"
        )
        stderr = "error: test failed, to rerun pass `--lib`\n"
        self.assertEqual(
            perturb_check.reason(stdout, stderr),
            "thread 'tests::t' (1) panicked at src\\lib.rs:7:9: assertion `left == right` failed",
        )

    def test_a_wrong_version_that_does_not_build_reads_as_a_compile_error(self):
        stderr = (
            "error[E0308]: mismatched types\n"
            "error: could not compile `fmdl` (lib test) due to 1 previous error\n"
        )
        self.assertEqual(perturb_check.reason("", stderr), "error[E0308]: mismatched types")

    def test_a_python_failure_keeps_its_last_error_line(self):
        stderr = "Traceback\nKeyError: 'a'\nAssertionError: 1 != 2\n"
        self.assertEqual(perturb_check.reason("", stderr), "AssertionError: 1 != 2")


class Write(unittest.TestCase):
    def write_denied(
        self, error: OSError, denials: int
    ) -> tuple[Path, list[float], float, Exception | None]:
        """`perturb_check.write` of `b"original"` over a file holding `b"perturbed"`,
        whose first `denials` calls to `os.replace` raise `error`. Returns the file, the
        sleeps taken, the clock when `write` ended, and what it raised (None when it
        returned). Each sleep moves the clock a whole second. Past 200 calls to
        `os.replace` the test fails, so a retry with no bound stops, with or without a
        sleep between its tries."""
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
            if len(calls) > 200:
                raise AssertionError("write retried with no bound")
            if len(calls) <= denials:
                raise error
            real_replace(source, target)

        def sleep(seconds):
            sleeps.append(seconds)
            now[0] += 1

        raised = None
        with mock.patch.object(perturb_check.os, "replace", replace), \
                mock.patch.object(perturb_check.time, "sleep", sleep), \
                mock.patch.object(perturb_check.time, "monotonic", lambda: now[0]):
            try:
                perturb_check.write(path, b"original")
            except AssertionError:
                raise
            except Exception as exception:
                raised = exception
        return path, sleeps, now[0], raised

    def test_a_replace_denied_for_a_moment_is_retried(self):
        path, sleeps, _, raised = self.write_denied(PermissionError("held"), denials=2)
        self.assertIsNone(raised)
        self.assertEqual(path.read_bytes(), b"original")
        self.assertEqual(len(sleeps), 2)

    def test_a_replace_still_denied_past_the_bound_names_where_the_bytes_are(self):
        """Denied until the bound: `write` gives up once the clock reaches it, no sooner,
        and leaves the file as it was and the bytes meant for it in `<name>.perturb`,
        which its error names."""
        path, _, ended, raised = self.write_denied(PermissionError("held"), denials=10**6)
        self.assertIsInstance(raised, RuntimeError)
        self.assertRegex(str(raised), r"still denied after 60 s; .*guarded\.py\.perturb")
        self.assertEqual(ended, perturb_check.REPLACE_RETRY_SECONDS)
        self.assertEqual(path.read_bytes(), b"perturbed")
        self.assertEqual(path.with_name("guarded.py.perturb").read_bytes(), b"original")

    def test_another_error_raises_at_once(self):
        _, sleeps, _, raised = self.write_denied(FileNotFoundError("gone"), denials=1)
        self.assertIsInstance(raised, FileNotFoundError)
        self.assertEqual(sleeps, [])


if __name__ == "__main__":
    unittest.main()
