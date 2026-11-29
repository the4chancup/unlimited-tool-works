"""Tests of `perturb_check.py`: `python scripts/review/perturb_check_test.py`."""

import contextlib
import io
import os
import re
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
# The parts of a Python line beyond the branch it opens: the `(...)` groups of a string's
# regex, each `|` at its own level giving the group one more alternative (2 and 4), an
# `and`/`or` chain's operands (3), and the none of a `|` outside a string, of a group
# holding none, of a comment's or of a string's text (5 to 8).
PARTS_BASE = "def h(x):\n    return x\n"
PARTS = (
    "def h(x):\n"
    '    alt = "(a|b)"\n'
    '    nested = "(x (a|b) |y)"\n'
    "    chain = a and b or c\n"
    "    pipe = a | b\n"
    '    single = "(ab)"\n'
    "    note=1#and or\n"
    '    esc = "x\\" and y"\n'
    "    return x\n"
)
# A raw string's alternatives count at its top level too, as the non-empty pieces between
# its `|`s (lines 2, 3, 5 and 6): a continuation piece of an implicitly joined pattern is one
# non-empty piece, one part (3), a plain string's top-level `|` counts nothing either,
# a shell pipe or a table row (4), and a raw string holding no `|` counts none (7).
RAWS_BASE = "def h(x):\n    return x\n"
RAWS = (
    "def h(x):\n"
    '    kinds = r"\\bplans/|\\bcore plan\\b|\\bPhase \\d"\n'
    '    cont = r"|\\b[1-9]\\d*\\.[a-z]\\b"\n'
    '    plain = "a|b"\n'
    '    both = r"(a|b)|c"\n'
    '    raw = rb"a|b"\n'
    '    bare = r"abc"\n'
    "    return x\n"
)
# A docstring over three lines and an f-string over two: the lines inside read as code to
# a check that sees one line at a time ("and" on 3, "or" on 4 and 6), until `tokenize`
# shows they are inside multi-line strings and are owed nothing.
DOC = (
    "def f():\n"
    '    """Does this and that,\n'
    "    and continues here,\n"
    '    or this."""\n'
    '    other = f"""{x} and\n'
    '    or here."""\n'
    "    if a and b:\n"
    "        return 1\n"
)
# Two one-line raw strings implicitly joined across two lines: each counts its own parts,
# neither inside a multi-line string.
JOINED = (
    "p = (r\"(a|b)\"\n"
    "     r\"|c|d\")\n"
)
# The same on a shell line: the commands of a `$(...)` joined by `;` (3, and 4 whose nested
# `$(...)` inside quotes holds none), a `||` chain's operands (5) and an `&&` one's (10),
# the `case` arm's patterns (12) and a one-pattern arm (13), and the branch forms `if`,
# `elif`, `case` and `exit` (8, 9, 11 and 16). Line 6's `&&` sits in a comment, which is
# cut before the line is read, so the line is owed nothing; line 7 is a whole
# comment, never read.
SHELL_BASE = "#!/bin/sh\nx=1\n"
SHELL = (
    "#!/bin/sh\n"
    "x=1\n"
    "for pid in $(pgrep a; pgrep b); do\n"
    '    ids=$(x "$(id)"; y)\n'
    "    cwd=$(readlink x) || continue\n"
    "    x=1 # a && b\n"
    "    # for pid in $(a; b); do\n"
    '    if [ "$pid" = x ]; then\n'
    '    elif [ "$pid" = y ]; then\n'
    "    ok=a && fallback=b\n"
    '    case "$pid" in\n'
    "        a|b|c)\n"
    "        x)\n"
    "            echo found ;;\n"
    "    esac\n"
    "    exit 1\n"
    "done\n"
)
# `remote_clean_target.sh`'s real lines: a shell branch form opens a branch at a command's
# start after `;` (3) or `{` (4 and 5), while a `;` inside a string is no separator (6).
SEMICOLON_BASE = "#!/bin/sh\nx=1\n"
SEMICOLON = (
    "#!/bin/sh\n"
    "x=1\n"
    'echo "studio-gates is running; nothing done"; exit 1\n'
    '[ -d "$TARGET" ] || { echo "no $TARGET"; exit 0; }\n'
    "{ exit 2; }\n"
    'echo "a;b"\n'
)
# `derive_savefile_schema.py`'s real line: `continue` and `break` open a branch after `;`
# too (3 and 4); inside a string (5) or a comment (6) they are none.
STATEMENTS_BASE = "def f():\n    x = 1\n"
STATEMENTS = (
    "def f():\n"
    "    x = 1\n"
    "    walk.advance(1); continue\n"
    "    y = f(); break\n"
    '    s = "; continue"\n'
    "    z = 1  # ; break\n"
)
# `clones.py`'s `ACTING` and `citation_audit.py`'s `RULING_ROW`, real lines whose patterns
# hold escapes and `[...]` classes: a `\` escapes the next character and a class's inside
# is skipped, so they count 12 and 2; a `(` inside a class (4) opens no group.
PATTERNS_BASE = "import re\n"
PATTERNS = (
    "import re\n"
    'ACTING = re.compile(r"\\(|(?<![=!<>])=(?![=>])|\\. I|\\b(if|let|match|for|while|return|loop)\\b|\\?")\n'
    'RULING_ROW = re.compile(r"^\\| (?P<key>[0-9a-f]{16}) \\| (?P<verdict>accepted|rejected) \\|")\n'
    'BRACKET = re.compile(r"a[(]b|c")\n'
)
# `clear_for_pause.py`'s and `select_tests.py`'s real lines: a `,` ends one `and`/`or`
# chain and starts another, so line 2's three two-operand chains count 6 and line 3's two
# count 4; the single chain of 4 still counts 3.
CHAINS_BASE = "def f():\n    return 1\n"
CHAINS = (
    "def f():\n"
    '    places = [proc.info["exe"] or "", proc.info["cwd"] or "", *(proc.info["cmdline"] or [])]\n'
    '    lines = changed_lines(_read(source / file) or b"", _read(copy / file) or b"")\n'
    "    chain = a and b or c\n"
    "    return 1\n"
)
# `checkpoint.py`'s real dispatch: `match ...:` and `case ...:` open a branch (2 and 3),
# a `match` name used otherwise does not (5).
MATCH_BASE = "def f(argv):\n    return 0\n"
MATCH = (
    "def f(argv):\n"
    "    match argv[1:]:\n"
    '        case ["status"]:\n'
    "            return status(None)\n"
    "    match = FUNC.match(text)\n"
    "    return match\n"
)
# A shell file `tokenize` cannot read: `echo don't && true` opens a single quote no line
# ends, so the file is owed nothing past the `&&` line it holds.
UNTERMINATED_BASE = "#!/bin/sh\n"
UNTERMINATED = "#!/bin/sh\nx=1 && y=2\necho don't && true\n"


class Cover(unittest.TestCase):
    def cover(self, lists, base=None, changed=None, added=None, untracked=None,
              intent=None, gitignore=None, deleted=None) -> tuple[int, set[str]]:
        """`--cover HEAD` over a repository whose commit holds the files `base` (name to
        text; `guarded.py` holding BASE when not given) and a test file, and whose tree holds
        `changed` (`guarded.py` holding CHANGED when not given), the test file with a branch
        added, `added`, files new to the index, `intent`, files added with `git add -N`,
        `untracked`, files written only, `deleted`, names removed from the tree, and
        `gitignore`, `.gitignore`'s text when given.
        Each entry of `lists` is one list file: its perturbations' (file, old text) pairs
        ((file, old, new) when a wrong version's new text matters), its `UNCOVERED`, and
        optionally its (`TEXTS_GREP`, `TEXTS`), `TEXTS_GREP` left out when None; without
        them the list searches for a word no file holds.
        Returns the exit code and the printed lines, one per line short of wrong
        versions; the whole output goes in `self.out`."""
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
        for name in deleted or []:
            (root / name).unlink()
        if gitignore is not None:
            write({".gitignore": gitignore})
        for name in added or {}:
            git("add", name)
        for name in intent or {}:
            git("add", "-N", name)
        paths = []
        for i, (olds, uncovered, *texts) in enumerate(lists):
            perturbations = [
                (f"p{i}{j}", entry[0], entry[1],
                 entry[2] if len(entry) > 2 else "pass\n", "T")
                for j, entry in enumerate(olds)
            ]
            words, rulings = texts[0] if texts else (["no tracked file holds this"], [])
            path = root / f"list{i}.py"
            path.write_text(
                f"ROOT = {str(root)!r}\nCOMMAND = []\nPERTURBATIONS = {perturbations!r}\n"
                f"UNCOVERED = {uncovered!r}\n"
                + (f"TEXTS_GREP = {words!r}\n" if words is not None else "")
                + f"TEXTS = {rulings!r}\n",
                encoding="utf-8",
            )
            paths.append(str(path))
        out = io.StringIO()
        with contextlib.redirect_stdout(out):
            try:
                code = perturb_check.main(["perturb_check.py", "--cover", "HEAD", *paths])
            finally:
                self.out = out.getvalue()
        return code, {line for line in self.out.splitlines() if re.search(r":\d+: ", line)}

    def guarded(self, olds: list[str], uncovered) -> tuple[int, set[str]]:
        """`cover` over BASE and CHANGED, with one list perturbing `guarded.py`."""
        return self.cover([([("guarded.py", old) for old in olds], uncovered)])

    def test_each_new_branch_line_no_perturbation_spans_is_listed(self):
        code, lines = self.guarded([FIRST_SKIP], [])
        self.assertEqual(code, 1)
        self.assertEqual(lines, {
            "guarded.py:6: no perturbation spans `if x < 0:`",
            "guarded.py:7: no perturbation spans `continue`",
            'guarded.py:9: 0 of 2 parts spanned by a wrong version: '
            'command = "rm a && touch b"',
        })
        self.assertIn("3 new lines short of wrong versions", self.out)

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
            'guarded.py:9: 0 of 2 parts spanned by a wrong version: '
            'command = "rm a && touch b"',
        })

    def test_an_exemption_is_not_spent_on_a_spanned_line(self):
        # Line 5's `continue` is spanned, so the one exemption goes to line 7's.
        _, lines = self.guarded([FIRST_SKIP], [("guarded.py", "continue", "a reason")])
        self.assertEqual(lines, {
            "guarded.py:6: no perturbation spans `if x < 0:`",
            'guarded.py:9: 0 of 2 parts spanned by a wrong version: '
            'command = "rm a && touch b"',
        })

    def test_a_replaced_line_is_listed_at_its_own_number_and_the_removed_one_is_not(self):
        _, lines = self.cover([([], [])], base={"replaced.py": REPLACED_BASE},
                              changed={"replaced.py": REPLACED})
        self.assertEqual(lines, {"replaced.py:2: no perturbation spans `if x > 0:`"})
        self.assertIn("1 new line short of wrong versions", self.out)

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
            'kinds.py:16: 0 of 2 parts spanned by a wrong version: run = "a || b"',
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
            [
                FIRST_SKIP,
                "        if x < 0:\n            continue\n",
                '"rm a && touch b"',
                '    command = "rm a && touch b"\n    total *= 2\n',
            ],
            [],
        )
        self.assertEqual((code, lines), (0, set()))
        self.assertIn("every new line has its wrong versions", self.out)

    def test_each_part_of_a_python_line_is_counted(self):
        # Lines 2 to 4 hold two or more parts each and are read whatever BRANCH says;
        # lines 5 and 6 hold one part and no branch, and keep not counting.
        _, lines = self.cover([([], [])], base={"parts.py": PARTS_BASE},
                              changed={"parts.py": PARTS})
        self.assertEqual(lines, {
            'parts.py:2: 0 of 2 parts spanned by a wrong version: alt = "(a|b)"',
            'parts.py:3: 0 of 4 parts spanned by a wrong version: nested = "(x (a|b) |y)"',
            "parts.py:4: 0 of 3 parts spanned by a wrong version: chain = a and b or c",
        })

    def test_each_part_of_a_shell_line_is_counted(self):
        _, lines = self.cover([([], [])], base={"script.sh": SHELL_BASE},
                              changed={"script.sh": SHELL})
        self.assertEqual(lines, {
            "script.sh:3: 0 of 2 parts spanned by a wrong version: "
            "for pid in $(pgrep a; pgrep b); do",
            'script.sh:4: 0 of 2 parts spanned by a wrong version: ids=$(x "$(id)"; y)',
            "script.sh:5: 0 of 2 parts spanned by a wrong version: "
            "cwd=$(readlink x) || continue",
            'script.sh:8: no perturbation spans `if [ "$pid" = x ]; then`',
            'script.sh:9: no perturbation spans `elif [ "$pid" = y ]; then`',
            "script.sh:10: 0 of 2 parts spanned by a wrong version: "
            "ok=a && fallback=b",
            'script.sh:11: no perturbation spans `case "$pid" in`',
            "script.sh:12: 0 of 3 parts spanned by a wrong version: a|b|c)",
            "script.sh:13: no perturbation spans `x)`",
            "script.sh:16: no perturbation spans `exit 1`",
        })

    def test_a_line_is_uncovered_while_fewer_wrong_versions_span_it_than_it_has_parts(self):
        base, changed = {"parts.py": PARTS_BASE}, {"parts.py": PARTS}
        line = '    alt = "(a|b)"\n'
        _, lines = self.cover([([("parts.py", line)], [])],
                              base=base, changed=changed)
        self.assertIn(
            'parts.py:2: 1 of 2 parts spanned by a wrong version: alt = "(a|b)"', lines)
        _, lines = self.cover(
            [([("parts.py", line), ("parts.py", f"def h(x):\n{line}")], [])],
            base=base, changed=changed)
        self.assertEqual({m for m in lines if m.startswith("parts.py:2:")}, set())

    def test_a_wrong_version_spans_only_the_lines_it_changes(self):
        # The old text holds lines 4 and 5; its new text changes line 4 only, so 5 is
        # listed while 4 is not. (The default new text changes every line, which is why
        # `test_every_branch_spanned_passes` spans each.)
        old = "        if x > 1:\n            continue\n"
        new = "        while x > 1:\n            continue\n"
        _, lines = self.cover([([("guarded.py", old, new)], [])])
        self.assertEqual(lines, {
            "guarded.py:5: no perturbation spans `continue`",
            "guarded.py:6: no perturbation spans `if x < 0:`",
            "guarded.py:7: no perturbation spans `continue`",
            'guarded.py:9: 0 of 2 parts spanned by a wrong version: '
            'command = "rm a && touch b"',
        })

    def test_an_insertion_spans_the_old_line_it_precedes(self):
        # The new text inserts a line between the two old lines: the insertion spans the
        # second (line 5), so line 4 is listed.
        old = "        if x > 1:\n            continue\n"
        new = "        if x > 1:\n            total -= x\n            continue\n"
        _, lines = self.cover([([("guarded.py", old, new)], [])])
        self.assertEqual(lines, {
            "guarded.py:4: no perturbation spans `if x > 1:`",
            "guarded.py:6: no perturbation spans `if x < 0:`",
            "guarded.py:7: no perturbation spans `continue`",
            'guarded.py:9: 0 of 2 parts spanned by a wrong version: '
            'command = "rm a && touch b"',
        })

    def test_a_raw_strings_top_level_alternatives_count(self):
        _, lines = self.cover([([], [])], base={"raws.py": RAWS_BASE},
                              changed={"raws.py": RAWS})
        self.assertEqual(lines, {
            'raws.py:2: 0 of 3 parts spanned by a wrong version: '
            'kinds = r"\\bplans/|\\bcore plan\\b|\\bPhase \\d"',
            'raws.py:3: no perturbation spans `cont = r"|\\b[1-9]\\d*\\.[a-z]\\b"`',
            'raws.py:5: 0 of 4 parts spanned by a wrong version: both = r"(a|b)|c"',
            'raws.py:6: 0 of 2 parts spanned by a wrong version: raw = rb"a|b"',
        })

    def test_a_line_inside_a_multiline_string_is_owed_nothing(self):
        # Lines 3 and 4 sit inside the docstring and 6 inside the f-string, all skipped;
        # line 7, `if a and b:`, a branch with a two-operand chain, is listed.
        _, lines = self.cover([([], [])], changed={"guarded.py": BASE},
                              added={"doc.py": DOC})
        self.assertEqual(lines, {
            "doc.py:7: 0 of 2 parts spanned by a wrong version: if a and b:",
        })

    def test_a_string_implicitly_joined_is_not_a_multiline_string(self):
        _, lines = self.cover([([], [])], changed={"guarded.py": BASE},
                              added={"joined.py": JOINED})
        self.assertEqual(lines, {
            'joined.py:1: 0 of 2 parts spanned by a wrong version: p = (r"(a|b)"',
            'joined.py:2: 0 of 2 parts spanned by a wrong version: r"|c|d")',
        })

    def test_an_unreadable_python_file_fails_loudly_naming_it(self):
        with self.assertRaisesRegex(SystemExit, "bad.py: cannot read Python"):
            self.cover([([], [])], changed={"guarded.py": BASE},
                       added={"bad.py": "def broken(:\n"})

    def test_shell_branch_forms_after_a_separator_count(self):
        _, lines = self.cover([([], [])], base={"script.sh": SEMICOLON_BASE},
                              changed={"script.sh": SEMICOLON})
        self.assertEqual(lines, {
            'script.sh:3: no perturbation spans '
            '`echo "studio-gates is running; nothing done"; exit 1`',
            'script.sh:4: 0 of 2 parts spanned by a wrong version: '
            '[ -d "$TARGET" ] || { echo "no $TARGET"; exit 0; }',
            'script.sh:5: no perturbation spans `{ exit 2; }`',
        })

    def test_python_statements_after_a_semicolon_count(self):
        _, lines = self.cover([([], [])], base={"stmts.py": STATEMENTS_BASE},
                              changed={"stmts.py": STATEMENTS})
        self.assertEqual(lines, {
            "stmts.py:3: no perturbation spans `walk.advance(1); continue`",
            "stmts.py:4: no perturbation spans `y = f(); break`",
        })

    def test_escapes_and_classes_in_a_pattern_count(self):
        _, lines = self.cover([([], [])], base={"patterns.py": PATTERNS_BASE},
                              changed={"patterns.py": PATTERNS})
        self.assertEqual(lines, {
            "patterns.py:2: 0 of 12 parts spanned by a wrong version: "
            'ACTING = re.compile(r"\\(|(?<![=!<>])=(?![=>])|\\. I|'
            '\\b(if|let|match|for|while|return|loop)\\b|\\?")',
            "patterns.py:3: 0 of 2 parts spanned by a wrong version: "
            'RULING_ROW = re.compile(r"^\\| (?P<key>[0-9a-f]{16}) \\| '
            '(?P<verdict>accepted|rejected) \\|")',
            'patterns.py:4: 0 of 2 parts spanned by a wrong version: '
            'BRACKET = re.compile(r"a[(]b|c")',
        })

    def test_each_chain_of_a_line_counts_its_own_operands(self):
        _, lines = self.cover(
            [([], [])],
            base={"chains.py": CHAINS_BASE, "script.sh": "#!/bin/sh\n"},
            changed={"chains.py": CHAINS,
                     "script.sh": "#!/bin/sh\na && b; c && d\nx=1 && y=2\n"})
        self.assertEqual(lines, {
            "chains.py:2: 0 of 6 parts spanned by a wrong version: "
            'places = [proc.info["exe"] or "", proc.info["cwd"] or "", '
            '*(proc.info["cmdline"] or [])]',
            "chains.py:3: 0 of 4 parts spanned by a wrong version: "
            'lines = changed_lines(_read(source / file) or b"", '
            '_read(copy / file) or b"")',
            "chains.py:4: 0 of 3 parts spanned by a wrong version: chain = a and b or c",
            "script.sh:2: 0 of 4 parts spanned by a wrong version: a && b; c && d",
            "script.sh:3: 0 of 2 parts spanned by a wrong version: x=1 && y=2",
        })

    def test_python_match_and_case_open_a_branch(self):
        _, lines = self.cover([([], [])], base={"match.py": MATCH_BASE},
                              changed={"match.py": MATCH})
        self.assertEqual(lines, {
            "match.py:2: no perturbation spans `match argv[1:]:`",
            'match.py:3: no perturbation spans `case ["status"]:`',
        })

    def test_a_comment_holds_no_branch(self):
        # Line 3's `&&` sits in a comment and is owed nothing; line 4's sits in a string
        # and stays two parts.
        _, lines = self.cover(
            [([], [])], base={"masked.py": "def f():\n    x = 1\n"},
            changed={"masked.py": "def f():\n    x = 1\n    x = 1  # a && b\n"
                                  '    cmd = "make && install"\n    return 1\n'})
        self.assertEqual(lines, {
            'masked.py:4: 0 of 2 parts spanned by a wrong version: '
            'cmd = "make && install"',
        })

    def test_an_untracked_shell_file_is_refused_naming_the_fix(self):
        with self.assertRaises(SystemExit) as refused:
            self.cover([([], [])], untracked={"new.sh": "x=1 && y=2\n"})
        self.assertEqual(
            str(refused.exception),
            "perturb_check: --cover reads git diff, which leaves out a new file git does "
            "not track yet: new.sh; mark each with git add -N <file> first",
        )
        self.assertEqual(self.out, "")

    def test_a_shell_file_tokenize_cannot_read_is_still_counted(self):
        _, lines = self.cover([([], [])], base={"script.sh": UNTERMINATED_BASE},
                              changed={"script.sh": UNTERMINATED})
        self.assertEqual(lines, {
            "script.sh:2: 0 of 2 parts spanned by a wrong version: x=1 && y=2",
        })

    def test_a_deleted_python_file_is_neither_read_nor_listed(self):
        code, lines = self.cover(
            [([], [])],
            base={"guarded.py": BASE, "gone.py": "def g():\n    return 1\n"},
            changed={"guarded.py": BASE}, deleted=["gone.py"])
        self.assertEqual((code, lines), (0, set()))

    TEXTS_BASE = {"guarded.py": BASE, "docs/a.md": "the a.b check\n", "sub/b.md": "a.b\n",
                  "subway.md": "a.b\n", "deep/c.md": "a.b\n", "blank.md": "a.b\n",
                  "other.md": "the axb check\n", "zz.md": "zz\n"}

    def texts(self, lists) -> tuple[int, set[str]]:
        """`cover` over TEXTS_BASE with no line added, so only the texts decide; returns the
        exit code and the names listed as unruled."""
        code, _ = self.cover(lists, base=self.TEXTS_BASE, changed={"guarded.py": BASE},
                             untracked={"loose.md": "a.b\n"})
        return code, {line.split(":")[0] for line in self.out.splitlines()
                      if line.endswith("with no ruling in TEXTS")}

    def test_a_list_with_no_search_for_the_texts_is_refused(self):
        with self.assertRaisesRegex(SystemExit, "owes the texts that state the changed"):
            self.texts([([], [], (None, [("docs/a.md", "brought up to date")]))])
        with self.assertRaisesRegex(SystemExit, "owes the texts that state the changed"):
            self.texts([([], [], ([], []))])

    def test_each_text_the_search_finds_needs_a_ruling(self):
        # `sub/` takes the file under it, not the `subway` one; `deep` without its `/` takes
        # nothing; a blank ruling counts for nothing; the search is for the fixed string, so `axb` is no
        # hit, and an untracked file is not searched.
        code, unruled = self.texts([([], [], (["a.b"], [
            ("docs/a.md", "brought up to date"), ("sub/", "fixtures, unrelated"),
            ("deep", "a folder named without its slash"), ("blank.md", " "),
        ]))])
        self.assertEqual((code, unruled), (1, {"subway.md", "deep/c.md", "blank.md"}))
        self.assertIn("3 texts found and not ruled", self.out)

    def test_every_text_found_and_ruled_passes(self):
        code, unruled = self.texts([([], [], (["a.b"], [
            ("docs/a.md", "up to date"), ("sub/", "x"), ("subway.md", "x"),
            ("deep/", "x"), ("blank.md", "x"),
        ]))])
        self.assertEqual((code, unruled), (0, set()))
        self.assertNotIn("not ruled", self.out)

    def test_the_words_and_rulings_of_every_list_count(self):
        # The second list's word alone finds the `zz` file; the second list rules what the
        # first list's word finds.
        code, unruled = self.texts([
            ([], [], (["a.b"], [("blank.md", "x")])),
            ([], [], (["zz"], [("docs/a.md", "x"), ("sub/", "x"), ("subway.md", "x"),
                               ("deep/", "x")])),
        ])
        self.assertEqual((code, unruled), (1, {"zz.md"}))

    def test_an_insertion_after_the_old_texts_last_line_spans_it(self):
        # The new text appends a line after the two-line old text: the insertion spans
        # the old text's last line (5), so line 4 is listed.
        old = "        if x > 1:\n            continue\n"
        new = "        if x > 1:\n            continue\n            total -= x\n"
        _, lines = self.cover([([("guarded.py", old, new)], [])])
        self.assertEqual(lines, {
            "guarded.py:4: no perturbation spans `if x > 1:`",
            "guarded.py:6: no perturbation spans `if x < 0:`",
            "guarded.py:7: no perturbation spans `continue`",
            'guarded.py:9: 0 of 2 parts spanned by a wrong version: '
            'command = "rm a && touch b"',
        })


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
