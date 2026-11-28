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

    def test_a_test_that_does_not_pass_unperturbed_proves_nothing(self):
        # A misspelt or missing test exits nonzero without running: it read as caught.
        with self.assertRaisesRegex(SystemExit, "flip: GuardedTest.test_missing fails"):
            self.check("GuardedTest.test_missing")


BASE = "def f(xs):\n    total = 0\n    for x in xs:\n        total += x\n    return total\n"
# Lines 4 to 7 and 9 open a branch, and 5 and 7 are the same text, so a perturbation of one
# proves nothing of the other; lines 10 and 11, added too, open none (11 is a comment).
CHANGED = (
    "def f(xs):\n"
    "    total = 0\n"
    "    for x in xs:\n"
    "        if x > 1:\n"
    "            continue\n"
    "        if x < 0:\n"
    "            continue\n"
    "        total += x\n"
    '    command = "rm a && touch b"\n'
    "    total *= 2\n"
    "    # rm a && touch b, said in a comment\n"
    "    return total\n"
)
FIRST_SKIP = "        if x > 1:\n            continue\n"


class Cover(unittest.TestCase):
    def cover(self, olds: list[str], uncovered: list[tuple[str, str, str]]) -> tuple[int, set[str]]:
        """`--cover HEAD` over a repository whose commit holds BASE as `guarded.py` and
        whose tree holds CHANGED, a changed test file beside it, and one list whose
        perturbations of `guarded.py` have the old texts `olds`. Returns the exit code and
        the lines printed for uncovered branches."""
        tmp = tempfile.TemporaryDirectory()
        self.addCleanup(tmp.cleanup)
        root = Path(tmp.name)

        def git(*args):
            subprocess.run(["git", "-c", "user.name=t", "-c", "user.email=t@t", *args],
                           cwd=root, check=True, capture_output=True)

        git("init", "-q")
        (root / "guarded.py").write_text(BASE, encoding="utf-8", newline="\n")
        (root / "guarded_test.py").write_text("x = 1\n", encoding="utf-8", newline="\n")
        git("add", "-A")
        git("commit", "-q", "-m", "base")
        (root / "guarded.py").write_text(CHANGED, encoding="utf-8", newline="\n")
        (root / "guarded_test.py").write_text("x = 1\nif x:\n    x = 2\n", encoding="utf-8",
                                              newline="\n")
        perturbations = [(f"p{i}", "guarded.py", old, "pass\n", "T") for i, old in enumerate(olds)]
        (root / "perturbations.py").write_text(
            f"ROOT = {str(root)!r}\nCOMMAND = []\nPERTURBATIONS = {perturbations!r}\n"
            f"UNCOVERED = {uncovered!r}\n",
            encoding="utf-8",
        )
        out = io.StringIO()
        with contextlib.redirect_stdout(out):
            code = perturb_check.main(
                ["perturb_check.py", "--cover", "HEAD", str(root / "perturbations.py")]
            )
        return code, {line for line in out.getvalue().splitlines() if "no perturbation" in line}

    def test_each_new_branch_line_no_perturbation_spans_is_listed(self):
        code, lines = self.cover([FIRST_SKIP], [])
        self.assertEqual(code, 1)
        self.assertEqual(lines, {
            "guarded.py:6: no perturbation holds `if x < 0:`",
            "guarded.py:7: no perturbation holds `continue`",
            'guarded.py:9: no perturbation holds `command = "rm a && touch b"`',
        })

    def test_a_line_owed_no_wrong_version_needs_its_reason(self):
        code, lines = self.cover([FIRST_SKIP], [
            ("guarded.py", 'command = "rm a && touch b"', "a fixture's text, run by nothing"),
            ("guarded.py", "if x < 0:", " "),
        ])
        self.assertEqual(code, 1)
        self.assertEqual(lines, {
            "guarded.py:6: no perturbation holds `if x < 0:`",
            "guarded.py:7: no perturbation holds `continue`",
        })

    def test_an_old_text_that_recurs_spans_nothing_and_stops_the_check(self):
        with self.assertRaisesRegex(SystemExit, "p0: the old text occurs 2 times"):
            self.cover(["            continue\n"], [])

    def test_lists_of_two_trees_stop_the_check(self):
        tmp = tempfile.TemporaryDirectory()
        self.addCleanup(tmp.cleanup)
        lists = []
        for name in ("a", "b"):
            path = Path(tmp.name) / f"{name}.py"
            path.write_text(f"ROOT = {str(Path(tmp.name) / name)!r}\nPERTURBATIONS = []\n",
                            encoding="utf-8")
            lists.append(str(path))
        with self.assertRaisesRegex(SystemExit, "the lists name different ROOTs"):
            perturb_check.main(["perturb_check.py", "--cover", "HEAD", *lists])

    def test_cover_with_no_list_is_refused_with_the_usage(self):
        with self.assertRaisesRegex(SystemExit, "usage: .*--cover <base> <list.py>"):
            perturb_check.main(["perturb_check.py", "--cover", "HEAD"])

    def test_every_branch_spanned_passes(self):
        code, lines = self.cover(
            [FIRST_SKIP, "        if x < 0:\n            continue\n", '"rm a && touch b"'], []
        )
        self.assertEqual((code, lines), (0, set()))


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
