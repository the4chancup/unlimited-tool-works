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
# Line 2 replaced: a parser reading the removed line as added lists `if x:` and numbers the
# new line 3.
REPLACED_BASE = "def h(x):\n    if x:\n        return 1\n    return 0\n"
REPLACED = "def h(x):\n    if x > 0:\n        return 1\n    return 0\n"
# One added line per kind of branch (2, 5, 6, 7, 9, 11, 16), and names that begin like one
# (13 to 15), which are none.
KINDS_BASE = "def g(xs):\n    return xs\n"
KINDS = (
    "def g(xs):\n"
    "    while xs:\n"
    "        try:\n"
    "            xs.pop()\n"
    "        except IndexError:\n"
    "            break\n"
    "    if xs:\n"
    "        pass\n"
    "    elif xs is None:\n"
    "        pass\n"
    "    else:\n"
    "        pass\n"
    "    ifx = 1\n"
    "    continue_value = 1\n"
    "    breakage = 2\n"
    '    run = "a || b"\n'
    "    return xs\n"
)
# Two files given the same branch on the same line.
TWIN_BASE = "def f(x):\n    return x\n"
TWIN = "def f(x):\n    if x:\n        return 1\n    return x\n"
TWIN_SPAN = ("a.py", "    if x:\n")
TWIN_EXEMPT = ("a.py", "if x:", "a reason")


class Cover(unittest.TestCase):
    def cover(self, lists, base=None, changed=None, added=None, untracked=None,
              intent=None, gitignore=None) -> tuple[int, set[str]]:
        """`--cover HEAD` over a repository whose commit holds the files `base` (name to
        text; `guarded.py` holding BASE when not given) and a test file, and whose tree holds
        `changed` (`guarded.py` holding CHANGED when not given), the test file with a branch
        added, `added`, files new to the index, `intent`, files added with `git add -N`,
        `untracked`, files written only, and `gitignore`, `.gitignore`'s text when given.
        Each entry of `lists` is one list file: its perturbations' (file, old text) pairs and
        its `UNCOVERED`. Returns the exit code and the lines printed for uncovered branches;
        the whole output goes in `self.out`."""
        tmp = tempfile.TemporaryDirectory()
        self.addCleanup(tmp.cleanup)
        root = Path(tmp.name)

        def git(*args):
            subprocess.run(["git", "-c", "user.name=t", "-c", "user.email=t@t", *args],
                           cwd=root, check=True, capture_output=True)

        def write(files):
            for name, text in files.items():
                (root / name).parent.mkdir(parents=True, exist_ok=True)
                (root / name).write_text(text, encoding="utf-8", newline="\n")

        git("init", "-q")
        write({"guarded.py": BASE} if base is None else base)
        write({"guarded_test.py": "x = 1\n"})
        git("add", "-A")
        git("commit", "-q", "-m", "base")
        write({"guarded.py": CHANGED} if changed is None else changed)
        write({"guarded_test.py": "x = 1\nif x:\n    x = 2\n", **(added or {}),
               **(intent or {}), **(untracked or {})})
        if gitignore is not None:
            write({".gitignore": gitignore})
        for name in added or {}:
            git("add", name)
        for name in intent or {}:
            git("add", "-N", name)
        paths = []
        for i, (olds, uncovered) in enumerate(lists):
            perturbations = [(f"p{i}{j}", rel, old, "pass\n", "T")
                             for j, (rel, old) in enumerate(olds)]
            path = root / f"list{i}.py"
            path.write_text(
                f"ROOT = {str(root)!r}\nCOMMAND = []\nPERTURBATIONS = {perturbations!r}\n"
                f"UNCOVERED = {uncovered!r}\n",
                encoding="utf-8",
            )
            paths.append(str(path))
        out = io.StringIO()
        with contextlib.redirect_stdout(out):
            try:
                code = perturb_check.main(["perturb_check.py", "--cover", "HEAD", *paths])
            finally:
                self.out = out.getvalue()
        return code, {line for line in self.out.splitlines() if "no perturbation" in line}

    def guarded(self, olds: list[str], uncovered) -> tuple[int, set[str]]:
        """`cover` over BASE and CHANGED, with one list perturbing `guarded.py`."""
        return self.cover([([("guarded.py", old) for old in olds], uncovered)])

    def test_each_new_branch_line_no_perturbation_spans_is_listed(self):
        code, lines = self.guarded([FIRST_SKIP], [])
        self.assertEqual(code, 1)
        self.assertEqual(lines, {
            "guarded.py:6: no perturbation spans `if x < 0:`",
            "guarded.py:7: no perturbation spans `continue`",
            'guarded.py:9: no perturbation spans `command = "rm a && touch b"`',
        })
        self.assertIn("3 new branch lines uncovered", self.out)

    def test_a_line_owed_no_wrong_version_needs_its_reason(self):
        code, lines = self.guarded([FIRST_SKIP], [
            ("guarded.py", 'command = "rm a && touch b"', "a fixture's text, run by nothing"),
            ("guarded.py", "if x < 0:", " "),
        ])
        self.assertEqual(code, 1)
        self.assertEqual(lines, {
            "guarded.py:6: no perturbation spans `if x < 0:`",
            "guarded.py:7: no perturbation spans `continue`",
        })

    def test_one_exemption_takes_one_of_two_identical_lines(self):
        _, lines = self.guarded([], [("guarded.py", "continue", "a reason")])
        self.assertEqual(lines, {
            "guarded.py:4: no perturbation spans `if x > 1:`",
            "guarded.py:6: no perturbation spans `if x < 0:`",
            "guarded.py:7: no perturbation spans `continue`",
            'guarded.py:9: no perturbation spans `command = "rm a && touch b"`',
        })

    def test_an_exemption_is_not_spent_on_a_spanned_line(self):
        # Line 5's `continue` is spanned, so the one exemption goes to line 7's.
        _, lines = self.guarded([FIRST_SKIP], [("guarded.py", "continue", "a reason")])
        self.assertEqual(lines, {
            "guarded.py:6: no perturbation spans `if x < 0:`",
            'guarded.py:9: no perturbation spans `command = "rm a && touch b"`',
        })

    def test_a_replaced_line_is_listed_at_its_own_number_and_the_removed_one_is_not(self):
        _, lines = self.cover([([], [])], base={"replaced.py": REPLACED_BASE},
                              changed={"replaced.py": REPLACED})
        self.assertEqual(lines, {"replaced.py:2: no perturbation spans `if x > 0:`"})
        self.assertIn("1 new branch line uncovered", self.out)

    def test_each_kind_of_branch_is_listed_and_a_name_beginning_like_one_is_not(self):
        _, lines = self.cover([([], [])], base={"kinds.py": KINDS_BASE},
                              changed={"kinds.py": KINDS})
        self.assertEqual(lines, {
            "kinds.py:2: no perturbation spans `while xs:`",
            "kinds.py:5: no perturbation spans `except IndexError:`",
            "kinds.py:6: no perturbation spans `break`",
            "kinds.py:7: no perturbation spans `if xs:`",
            "kinds.py:9: no perturbation spans `elif xs is None:`",
            "kinds.py:11: no perturbation spans `else:`",
            'kinds.py:16: no perturbation spans `run = "a || b"`',
        })

    def test_a_file_new_to_the_index_is_read(self):
        _, lines = self.cover([([], [])], changed={"guarded.py": BASE},
                              added={"added.py": "def k(x):\n    if x:\n        return 1\n"})
        self.assertEqual(lines, {"added.py:2: no perturbation spans `if x:`"})

    def test_an_untracked_python_file_is_refused_naming_the_fix(self):
        # An untracked file is not in `git diff`: the check refuses, naming each such file,
        # one in a folder included, and the `git add -N` that puts it in the diff, before a
        # line is printed.
        source = "def k(x):\n    if x:\n        return 1\n"
        with self.assertRaises(SystemExit) as refused:
            self.cover([([], [])], untracked={"sub/new.py": source, "other.py": source})
        self.assertEqual(
            str(refused.exception),
            "perturb_check: --cover reads git diff, which leaves out a new file git does not "
            "track yet: other.py, sub/new.py; mark each with git add -N <file> first",
        )
        self.assertEqual(self.out, "")

    def test_a_file_held_with_intent_to_add_is_read(self):
        _, lines = self.cover([([], [])], changed={"guarded.py": BASE},
                              intent={"new.py": "def k(x):\n    if x:\n        return 1\n"})
        self.assertEqual(lines, {"new.py:2: no perturbation spans `if x:`"})

    def test_an_untracked_test_file_is_not_refused(self):
        code, lines = self.cover([([], [])], changed={"guarded.py": BASE},
                                 untracked={"new_test.py": "def k(x):\n    if x:\n        return 1\n"})
        self.assertEqual((code, lines), (0, set()))

    def test_an_untracked_file_a_gitignore_names_is_not_refused(self):
        code, lines = self.cover(
            [([], [])], changed={"guarded.py": BASE},
            untracked={"ignored.py": "def k(x):\n    if x:\n        return 1\n"},
            gitignore="ignored.py\n")
        self.assertEqual((code, lines), (0, set()))

    def test_a_span_or_an_exemption_in_one_file_leaves_the_same_line_of_another_listed(self):
        for name, olds, uncovered in (("span", [TWIN_SPAN], []), ("exemption", [], [TWIN_EXEMPT])):
            with self.subTest(name):
                _, lines = self.cover([(olds, uncovered)], base={"a.py": TWIN_BASE, "b.py": TWIN_BASE},
                                      changed={"a.py": TWIN, "b.py": TWIN})
                self.assertEqual(lines, {"b.py:2: no perturbation spans `if x:`"})

    def test_every_list_of_the_tree_counts(self):
        # One list spans a.py's branch, the other exempts b.py's; reading one list alone
        # leaves a line, in one order or the other.
        spanning, exempting = ([TWIN_SPAN], []), ([], [("b.py", "if x:", "a reason")])
        for lists in ([spanning, exempting], [exempting, spanning]):
            with self.subTest(first="spanning" if lists[0] is spanning else "exempting"):
                result = self.cover(lists, base={"a.py": TWIN_BASE, "b.py": TWIN_BASE},
                                    changed={"a.py": TWIN, "b.py": TWIN})
                self.assertEqual(result, (0, set()))

    def test_an_old_text_that_recurs_spans_nothing_and_stops_the_check(self):
        with self.assertRaisesRegex(SystemExit, "p00: the old text occurs 2 times"):
            self.guarded(["            continue\n"], [])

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
        code, lines = self.guarded(
            [FIRST_SKIP, "        if x < 0:\n            continue\n", '"rm a && touch b"'], []
        )
        self.assertEqual((code, lines), (0, set()))
        self.assertIn("every new branch line is covered", self.out)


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
