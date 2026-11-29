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
TWIN = "def f(x):\n    if x:\n        x = 1\n    return x\n"
TWIN_SPAN = ("a.py", "    if x:\n")
TWIN_EXEMPT = ("a.py", "if x:", "a reason")
# The parts of a Python line beyond the branch it opens: an `and`/`or` chain's leaf
# operands (4, three). A string is read as a pattern only when raw, so the `(...)`
# groups of lines 2 and 3 count nothing, and neither do the `|` of 5, the group of 6
# holding no alternative, the comment of 7 nor the string of 8.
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
# A docstring over three lines and an f-string over two: every row a multi-line string
# covers is prose, its first included, so the `and`/`or` inside (3, 4 and 6) owes
# nothing; `if a and b:` on 7, a branch with a two-leaf chain, is owed 2.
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
# Two one-line raw strings implicitly joined across two lines, read as one pattern:
# line 1 holds the first top-level piece and the group's two alternatives (3), line 2
# the `c` and `d` pieces (2).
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
# `clear_for_pause.py`'s and `select_tests.py`'s real lines: the tree counts each `or`
# chain's leaf operands, no comma splitting them, so line 2's three two-operand chains
# count 6, line 3's two count 4 and the single chain of three on 4 counts 3.
CHAINS_BASE = "def f():\n    return 1\n"
CHAINS = (
    "def f():\n"
    '    places = [proc.info["exe"] or "", proc.info["cwd"] or "", *(proc.info["cmdline"] or [])]\n'
    '    lines = changed_lines(_read(source / file) or b"", _read(copy / file) or b"")\n'
    "    chain = a and b or c\n"
    "    return 1\n"
)
# `checkpoint.py`'s real dispatch: `match ...:` and `case ...:` open a branch (2 and
# 3), and a `return` the `case` holds is an early one (4); a `match` name used
# otherwise does not (5).
MATCH_BASE = "def f(argv):\n    return 0\n"
MATCH = (
    "def f(argv):\n"
    "    match argv[1:]:\n"
    '        case ["status"]:\n'
    "            return status(None)\n"
    "    match = FUNC.match(text)\n"
    "    return match\n"
)
# A shell file the one-line reader cannot mask: `echo don't && true` opens a single
# quote no line ends, so its `&&` inside the open quote counts nothing, while line 2's
# chain still counts 2.
UNTERMINATED_BASE = "#!/bin/sh\n"
UNTERMINATED = "#!/bin/sh\nx=1 && y=2\necho don't && true\n"
# Real lines the last review round named, pasted with the context they parse in: a
# JavaScript string's `||` inside `[...]` is no class, a non-raw string being read for
# `&&`/`||` chains alone (1, two operands); a raw pattern's `&&` is alternatives, no
# chain (2 of OPERAND, two pieces).
JS_STRING = (
    'shots = page.evaluate("Object.values(VIEWS).map(view => '
    '[view.id, view.shots || []])")\n'
)
RAW_OPERAND = 'OPERAND = {\n    "shell": re.compile(r"&&|\\|\\|"),\n}\n'
# `clear_caches.py`'s `or` chain: a call's commas are inside its operands, so the tree
# counts three leaves on the `if` row, and its body holds an early `return`.
OR_CALLS = (
    "def f(proc, tree):\n"
    "    if run_from_target or inside(cwd, tree) or inside(target_dir, tree):\n"
    '        return proc.info["name"]\n'
)
# `kit_uv_diff.py`'s `and` chain: a subscript's commas the same, four leaves on the
# `if` row.
AND_SUBSCRIPTS = (
    "if 0 <= ny < h and 0 <= nx < w and s[ny, nx] and not seen[ny, nx]:\n"
    "    seen[ny, nx] = True; stack.append((ny, nx))\n"
)
# `doc_pointers.py`'s raw f-string: the pattern reads with its `{...}` field blank (the
# `'|'` inside it is code building the pattern, not an alternative), four parts.
RAW_FSTRING = (
    'PATH = rf"(?<![\\w/.])`?(?P<path>[\\w./-]+\\.(?:md|html)|'
    "{'|'.join(BARE)})`?[,;]?\"\n"
)
# `checkpoint.py`'s `sys.exit`: a way out wherever it stands.
SYS_EXIT = (
    'def f(argv):\n'
    '    sys.exit("usage: checkpoint.py status [--max-ungated N] | run '
    '[--no-mutants]")\n'
)
# `mutants.py`'s remote-command strings, implicitly joined: each `&&`/`||` operand is
# owed on the row it starts (2, 3, 2, 2 and 1, 1, 1, 1).
REMOTE_JOINED = (
    "remote = (\n"
    '    f"mkdir -p {REMOTE_BASE} && cd {REMOTE_BASE} && "\n'
    '    "(test -d tree/.git || git init -q tree) && cat > snapshot.bundle && "\n'
    '    "cd tree && git fetch -q ../snapshot.bundle refs/mutants/remote && "\n'
    '    "git checkout -q --force --detach FETCH_HEAD && git clean -fdq"\n'
    ")\n"
)
SSH_JOINED = (
    "out = ssh(\n"
    "    host,\n"
    '    f\'d="{REMOTE_TMPDIR}"; mkdir -p "$d" && \'\n'
    '    \'find "$d" -mindepth 1 -maxdepth 1 -exec rm -rf -- {} + && \'\n'
    '    f"du -sk {REMOTE_BASE} | cut -f1 && "\n'
    '    f"df -Pk {REMOTE_BASE} | awk \'NR == 2 {{print $4}}\'",\n'
    "    capture_output=True, text=True, check=True, "
    "timeout=POLL_CALL_TIMEOUT_SECONDS,\n"
    ").stdout\n"
)
# `comment_refs.py`'s `step` pattern, four raw fragments read as one pattern: each
# top-level piece owed where it starts, one of them holding a three-alternative group
# (1, 1, 4, 1).
STEP_PATTERN = (
    "PATTERNS = {\n"
    '    "step": re.compile(\n'
    '        r"\\b\\d+\\.\\d+(?:\\.\\d+)?(?!e[-+]\\d)[a-z]\\d*\\b"\n'
    '        r"|\\b[1-9]\\d*\\.[a-z]\\b"\n'
    '        r"|\\b(?:[Ss]tep|[Ss]lice|[Ww]orklog) \\d+\\.\\d+"\n'
    "        r\"|(?<![\\w.])[1-9]\\d*\\.\\d+'s\\b\"\n"
    "    ),\n"
    "}\n"
)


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
        self.assertEqual(lines, {
            "added.py:2: no perturbation spans `if x:`",
            "added.py:3: no perturbation spans `return 1`",
        })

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
        self.assertEqual(lines, {
            "new.py:2: no perturbation spans `if x:`",
            "new.py:3: no perturbation spans `return 1`",
        })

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
        # Line 4's chain holds three parts and is listed; the other lines hold no
        # counted part and no branch, and keep not counting.
        _, lines = self.cover([([], [])], base={"parts.py": PARTS_BASE},
                              changed={"parts.py": PARTS})
        self.assertEqual(lines, {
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

    def test_a_line_is_uncovered_while_fewer_wrong_versions_span_it_than_it_is_owed(self):
        base, changed = {"parts.py": PARTS_BASE}, {"parts.py": PARTS}
        line = "    chain = a and b or c\n"
        _, lines = self.cover([([("parts.py", line)], [])],
                              base=base, changed=changed)
        self.assertIn(
            "parts.py:4: 1 of 3 parts spanned by a wrong version: "
            "chain = a and b or c", lines)
        olds = [
            ("parts.py", line),
            ("parts.py", '    nested = "(x (a|b) |y)"\n' + line),
            ("parts.py", line + "    pipe = a | b\n"),
        ]
        _, lines = self.cover([(olds, [])], base=base, changed=changed)
        self.assertEqual({m for m in lines if m.startswith("parts.py:4:")}, set())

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
        # Lines 2 to 6 sit inside the strings, all skipped; line 7, `if a and b:`, a
        # branch with a two-leaf chain, and 8, the early `return` it holds, are listed.
        _, lines = self.cover([([], [])], changed={"guarded.py": BASE},
                              added={"doc.py": DOC})
        self.assertEqual(lines, {
            "doc.py:7: 0 of 2 parts spanned by a wrong version: if a and b:",
            "doc.py:8: no perturbation spans `return 1`",
        })

    def test_a_string_implicitly_joined_is_not_a_multiline_string(self):
        _, lines = self.cover([([], [])], changed={"guarded.py": BASE},
                              added={"joined.py": JOINED})
        self.assertEqual(lines, {
            'joined.py:1: 0 of 3 parts spanned by a wrong version: p = (r"(a|b)"',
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
            "match.py:4: no perturbation spans `return status(None)`",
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

    def test_a_shell_file_with_an_unclosed_quote_is_still_counted(self):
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

    def test_the_real_python_lines_each_rule_was_written_for_owe_their_counts(self):
        _, lines = self.cover(
            [([], [])], changed={"guarded.py": BASE},
            added={
                "draft_shots.py": JS_STRING,
                "operand.py": RAW_OPERAND,
                "clear_caches.py": OR_CALLS,
                "kit_uv_diff.py": AND_SUBSCRIPTS,
                "doc_pointers.py": RAW_FSTRING,
                "checkpoint.py": SYS_EXIT,
                "remote.py": REMOTE_JOINED,
                "ssh.py": SSH_JOINED,
                "comment_refs.py": STEP_PATTERN,
            })
        self.assertEqual(lines, {
            "draft_shots.py:1: 0 of 2 parts spanned by a wrong version: "
            "shots = page.evaluate(\"Object.values(VIEWS).map(view => "
            "[view.id, view.shots || []])\")",
            'operand.py:2: 0 of 2 parts spanned by a wrong version: '
            '"shell": re.compile(r"&&|\\|\\|"),',
            "clear_caches.py:2: 0 of 3 parts spanned by a wrong version: "
            "if run_from_target or inside(cwd, tree) or "
            "inside(target_dir, tree):",
            'clear_caches.py:3: no perturbation spans `return proc.info["name"]`',
            "kit_uv_diff.py:1: 0 of 4 parts spanned by a wrong version: "
            "if 0 <= ny < h and 0 <= nx < w and s[ny, nx] and "
            "not seen[ny, nx]:",
            "doc_pointers.py:1: 0 of 4 parts spanned by a wrong version: "
            'PATH = rf"(?<![\\w/.])`?(?P<path>[\\w./-]+\\.(?:md|html)|'
            "{'|'.join(BARE)})`?[,;]?\"",
            "checkpoint.py:2: no perturbation spans "
            '`sys.exit("usage: checkpoint.py status [--max-ungated N] | run '
            '[--no-mutants]")`',
            "remote.py:2: 0 of 2 parts spanned by a wrong version: "
            'f"mkdir -p {REMOTE_BASE} && cd {REMOTE_BASE} && "',
            "remote.py:3: 0 of 3 parts spanned by a wrong version: "
            '"(test -d tree/.git || git init -q tree) && '
            'cat > snapshot.bundle && "',
            "remote.py:4: 0 of 2 parts spanned by a wrong version: "
            '"cd tree && git fetch -q ../snapshot.bundle refs/mutants/remote && "',
            "remote.py:5: 0 of 2 parts spanned by a wrong version: "
            '"git checkout -q --force --detach FETCH_HEAD && git clean -fdq"',
            'ssh.py:3: no perturbation spans '
            '`f\'d="{REMOTE_TMPDIR}"; mkdir -p "$d" && \'`',
            'ssh.py:4: no perturbation spans '
            "`'find \"$d\" -mindepth 1 -maxdepth 1 -exec rm -rf -- {} + && '`",
            'ssh.py:5: no perturbation spans '
            '`f"du -sk {REMOTE_BASE} | cut -f1 && "`',
            'ssh.py:6: no perturbation spans '
            '`f"df -Pk {REMOTE_BASE} | awk \'NR == 2 {{print $4}}\'",`',
            "comment_refs.py:3: no perturbation spans "
            '`r"\\b\\d+\\.\\d+(?:\\.\\d+)?(?!e[-+]\\d)[a-z]\\d*\\b"`',
            'comment_refs.py:4: no perturbation spans `r"|\\b[1-9]\\d*\\.[a-z]\\b"`',
            "comment_refs.py:5: 0 of 4 parts spanned by a wrong version: "
            'r"|\\b(?:[Ss]tep|[Ss]lice|[Ww]orklog) \\d+\\.\\d+"',
            "comment_refs.py:6: no perturbation spans "
            "`r\"|(?<![\\w.])[1-9]\\d*\\.\\d+'s\\b\"`",
        })

    def test_each_branch_and_way_out_the_tree_reads_is_owed(self):
        changed = {"ways.py": (
            "def f(x):\n"
            "    if x:\n"
            "        return 1\n"
            "    for i in x:\n"
            "        return i\n"
            "    while x:\n"
            "        return 2\n"
            "    try:\n"
            "        return 3\n"
            "    except E:\n"
            "        return 4\n"
            "    match x:\n"
            "        case 1:\n"
            "            return 5\n"
            "    raise E()\n"
            "    exit(2)\n"
            "    if x:\n"
            "        def inner():\n"
            "            return 9\n"
            "async def g(x):\n"
            "    async for i in x:\n"
            "        return i\n"
            "def h(x):\n"
            "    try:\n"
            "        return 8\n"
            "    except* E:\n"
            "        return 6\n"
            "    with x:\n"
            "        return 7\n"
            "    return 9\n"
            "y = a if c else b\n"
            "if a or b:\n"
            "    pass\n"
            "for i in x:\n"
            "    pass\n"
            "else:\n"
            "    pass\n"
        )}
        _, lines = self.cover([([], [])], base={"ways.py": "x = 1\n"},
                              changed=changed)
        self.assertEqual(lines, {
            "ways.py:2: no perturbation spans `if x:`",
            "ways.py:3: no perturbation spans `return 1`",
            "ways.py:5: no perturbation spans `return i`",
            "ways.py:6: no perturbation spans `while x:`",
            "ways.py:7: no perturbation spans `return 2`",
            "ways.py:9: no perturbation spans `return 3`",
            "ways.py:10: no perturbation spans `except E:`",
            "ways.py:11: no perturbation spans `return 4`",
            "ways.py:12: no perturbation spans `match x:`",
            "ways.py:13: no perturbation spans `case 1:`",
            "ways.py:14: no perturbation spans `return 5`",
            "ways.py:15: no perturbation spans `raise E()`",
            "ways.py:16: no perturbation spans `exit(2)`",
            "ways.py:17: no perturbation spans `if x:`",
            "ways.py:22: no perturbation spans `return i`",
            "ways.py:25: no perturbation spans `return 8`",
            "ways.py:26: no perturbation spans `except* E:`",
            "ways.py:27: no perturbation spans `return 6`",
            "ways.py:31: no perturbation spans `y = a if c else b`",
            "ways.py:32: 0 of 2 parts spanned by a wrong version: if a or b:",
            "ways.py:36: no perturbation spans `else:`",
        })

    def test_a_chains_leaves_and_a_strings_parts_land_on_their_own_rows(self):
        changed = {"tree.py": (
            "x = a and (b or c)\n"
            'p = r"[^\\]|x]"\n'
            "if (a or\n"
            "        b and c):\n"
            "    pass\n"
            's = """rm a && touch b,\n'
            'more"""\n'
            't = """p\n'
            'q""" or y\n'
            'a = "x"\n'
            'b = "y && z"\n'
            'q = r"x{a|b}y"\n'
            's = f"outer {f\'inner {x}\'} && y"\n'
        )}
        _, lines = self.cover([([], [])], base={"tree.py": "x = 1\n"},
                              changed=changed)
        self.assertEqual(lines, {
            "tree.py:1: 0 of 3 parts spanned by a wrong version: x = a and (b or c)",
            "tree.py:3: no perturbation spans `if (a or`",
            "tree.py:4: 0 of 2 parts spanned by a wrong version: b and c):",
            'tree.py:11: 0 of 2 parts spanned by a wrong version: b = "y && z"',
            'tree.py:12: 0 of 2 parts spanned by a wrong version: q = r"x{a|b}y"',
            'tree.py:13: 0 of 2 parts spanned by a wrong version: '
            's = f"outer {f\'inner {x}\'} && y"',
        })

    def test_shells_branch_forms_carry_and_chains(self):
        changed = {"script.sh": (
            "#!/bin/sh\n"
            'if [ "${1:-}" = "--delete" ]; then\n'
            'rm -rf -- "$TARGET"\n'
            "else\n"
            'echo "would remove $TARGET"\n'
            "fi\n"
            'python3 scripts/builds/clear_caches.py --over "$trim_gb" main ||\n'
            '    echo "gates-wsl: the trim of target/ failed; the gates run without it"\n'
            "test x && curl -o a,b && echo done\n"
            "exitcode=1\n"
            "ifx=1\n"
            "casefile=x\n"
            "elsewhere=1\n"
            "breakfast=1\n"
            "continued=1\n"
            "break\n"
            "continue\n"
            "x=1 && y=2\n"
            "echo done\n"
            "x=1#y && z\n"
            "# a && b\n"
            'x="a" && y\n'
            "x='a\\' && y\n"
            'x="a\\" && b"\n'
            "x=1 # a && b\n"
            "a &&\n"
            "b && c\n"
            "doit &&\n"
            "    echo next\n"
            'pattern="(a|b)"\n'
        )}
        _, lines = self.cover([([], [])], base={"script.sh": "#!/bin/sh\n"},
                              changed=changed)
        self.assertEqual(lines, {
            'script.sh:2: no perturbation spans `if [ "${1:-}" = "--delete" ]; then`',
            "script.sh:4: no perturbation spans `else`",
            "script.sh:7: no perturbation spans `python3 scripts/builds/"
            'clear_caches.py --over "$trim_gb" main ||`',
            'script.sh:8: no perturbation spans `echo "gates-wsl: the trim of '
            'target/ failed; the gates run without it"`',
            "script.sh:9: 0 of 3 parts spanned by a wrong version: "
            "test x && curl -o a,b && echo done",
            "script.sh:16: no perturbation spans `break`",
            "script.sh:17: no perturbation spans `continue`",
            "script.sh:18: 0 of 2 parts spanned by a wrong version: x=1 && y=2",
            "script.sh:20: 0 of 2 parts spanned by a wrong version: x=1#y && z",
            'script.sh:22: 0 of 2 parts spanned by a wrong version: x="a" && y',
            "script.sh:23: 0 of 2 parts spanned by a wrong version: x='a\\' && y",
            "script.sh:26: no perturbation spans `a &&`",
            "script.sh:27: 0 of 2 parts spanned by a wrong version: b && c",
            "script.sh:28: no perturbation spans `doit &&`",
            "script.sh:29: no perturbation spans `echo next`",
            'script.sh:30: 0 of 2 parts spanned by a wrong version: pattern="(a|b)"',
        })

    def test_a_comprehensions_if_opens_a_branch_on_its_own_row(self):
        # `c_crates.py`'s real list is owed only on its `if` row; the synthetic
        # lines owe each `if`'s own row, and a chain inside one its operands'.
        changed = {"comps.py": (
            "ys = [x for x in xs if x]\n"
            "zs = [x for x in xs]\n"
            "ws = [x for x in xs\n"
            "      if a\n"
            "      if b]\n"
            "vs = {x for x in xs if a or b}\n"
            'if code.rstrip().endswith(("&&", "||")):\n'
            "    x = 1\n"
            "complaints = [\n"
            '    f"{name} compiles C through a build dependency on '
            "{\', \'.join(sorted(targets))} and \"\n"
            '    "is no listed exception (scripts/gates/c_crates.py)"\n'
            "    for name, targets in sorted(found.items())\n"
            "    if name not in EXCEPTIONS\n"
            "]\n"
        )}
        _, lines = self.cover([([], [])], base={"comps.py": "x = 1\n"},
                              changed=changed)
        self.assertEqual(lines, {
            "comps.py:1: no perturbation spans `ys = [x for x in xs if x]`",
            "comps.py:4: no perturbation spans `if a`",
            "comps.py:5: no perturbation spans `if b]`",
            "comps.py:6: 0 of 2 parts spanned by a wrong version: "
            "vs = {x for x in xs if a or b}",
            'comps.py:7: no perturbation spans `if code.rstrip().endswith(("&&", "||")):`',
            "comps.py:13: no perturbation spans `if name not in EXCEPTIONS`",
        })

    def test_masked_code_itself(self):
        self.assertEqual(perturb_check.masked_code("# a && b"), ("", []))
        self.assertEqual(perturb_check.masked_code("x=1 #c"), ("x=1 ", []))

    def test_an_fstrings_fields_are_blank_before_the_fields(self):
        # Before 3.12 an f-string is one STRING token and its `{...}` fields are
        # blanked by hand, `{{` and `}}` being literal braces; since 3.12 the
        # FSTRING_MIDDLE tokens do the same.
        self.assertEqual(perturb_check.blank_fields("{a|b}x"), " x")
        self.assertEqual(perturb_check.blank_fields("a{{b}}c{d|e}"), "a{b}c ")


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
