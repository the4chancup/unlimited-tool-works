"""Tests of `clones.py`: `python scripts/review/clones_test.py`."""

import contextlib
import io
import sys
import tempfile
import unittest
from pathlib import Path
from unittest import mock

sys.path.insert(0, str(Path(__file__).resolve().parent))

import clones  # noqa: E402
from repo_case import RepoCase, git  # noqa: E402

# Four acting lines, the block each test below copies.
BLOCK = [
    "let mut window = Headless::new();",
    "let nodes = window.frame(vec![], draw);",
    "let bounds = entry(&nodes, \"Save\").bounds();",
    "assert!(bounds.x0 > 10.0, \"the button sits right\");",
]


def sequence(lines, first=1):
    """`lines` as `clusters`' input: (line number, shape) per line, numbered from `first`."""
    return [(first + index, clones.shape(line)) for index, line in enumerate(lines)]


class Shape(unittest.TestCase):
    def test_names_strings_and_numbers_reduce_to_one_letter_each(self):
        self.assertEqual(
            clones.shape('let width = text_width(ui, "Save") + 2.5;'),
            "let I = I ( I , S ) + N ;",
        )

    def test_comments_are_blanked_and_the_line_count_kept(self):
        text = 'let a = "// kept"; // gone\n/* one\ntwo */ let b = 1;\n'
        stripped = clones.strip_comments(text)
        self.assertEqual(stripped.count("\n"), text.count("\n"))
        self.assertIn('"// kept"', stripped)
        self.assertNotIn("gone", stripped)
        self.assertNotIn("two", stripped)


class Clusters(unittest.TestCase):
    def test_three_copies_of_a_window_are_one_cluster(self):
        sequences = {
            "a.rs": sequence(BLOCK + ["let other = 1;"] + BLOCK),
            "b.rs": sequence(BLOCK, first=40),
        }
        found = clones.clusters(sequences, window=4, long=10)
        self.assertEqual(
            found, [(4, [("a.rs", 1, 4), ("a.rs", 6, 9), ("b.rs", 40, 43)])]
        )

    def test_two_copies_shorter_than_long_are_not_a_cluster(self):
        sequences = {"a.rs": sequence(BLOCK), "b.rs": sequence(BLOCK)}
        self.assertEqual(clones.clusters(sequences, window=4, long=10), [])
        self.assertEqual(len(clones.clusters(sequences, window=4, long=4)), 1)

    def test_a_run_of_declarations_is_not_copied_logic(self):
        fields = ["pub width: f32,", "pub height: f32,", "pub name: String,", "pub id: u32,"]
        sequences = {name: sequence(fields) for name in ("a.rs", "b.rs", "c.rs")}
        self.assertEqual(clones.clusters(sequences, window=4, long=10), [])


class FileRanking(unittest.TestCase):
    def test_files_rank_by_their_lines_inside_a_run_counted_once(self):
        # Listed least repeated first: only the ranking's sort puts a.rs on top.
        sequences = {
            "c.rs": sequence(["let alone = 2;"]),
            "b.rs": sequence(BLOCK, first=40),
            "a.rs": sequence(BLOCK + ["let other = 1;"] + BLOCK),
        }
        found = clones.clusters(sequences, window=4, long=10)
        # A second cluster over a.rs's first copy covers no new line.
        found.append((2, [("a.rs", 1, 2), ("b.rs", 40, 41)]))
        self.assertEqual(
            clones.file_ranking(sequences, found),
            [("a.rs", 9, 8), ("b.rs", 4, 4), ("c.rs", 1, 0)],
        )


# Twelve acting lines no two neighbours of which share a shape, so a copy's run
# is exactly the block. `# end of list` is a whole-line comment: a reader that
# keeps comments (Rust's does not remove `#`) shapes one line more.
PY_LINES = [
    "    total = read(folder, strict)",
    "    names = sort_entries(total)",
    "    window = open_view()",
    "    bounds = window.find('Save')",
    "    delta = bounds.right - bounds.left",
    "    margin = delta * 2",
    "    report = format_line(margin)",
    "    status = pick(report)[0]",
    "    result = validate(status, total)",
    "    commit = build(result, names, 3)",
    "    summary = commit.describe()",
    "    emit(summary)",
]
PY_BLOCK = "\n".join(PY_LINES + ["    # end of list"]) + "\n"

# One copy of the block in a function, then the same file with a second copy
# appended by the diff. The two `def` lines differ in shape (one and two
# arguments) so the run cannot extend over them.
PY_ONE = "def helper_one(folder):\n" + PY_BLOCK + "    return total\n"
PY_TWO = PY_ONE + "\ndef helper_two(path, strict):\n" + PY_BLOCK

# The same file with filler lines after the copy and thirteen comment lines
# inserted at the top: added lines far from the copies, so a reader of the
# hunk's `-a` side numbers them below every copy's span.
PY_PADDED_ONE = PY_ONE + "".join(f"pad_{i} = {i}\n" for i in range(1, 26))
PY_PADDED_TWO = (
    "".join(f"# filler {i}\n" for i in range(13))
    + PY_PADDED_ONE
    + "\ndef helper_two(path, strict):\n"
    + PY_BLOCK
)

# A nine-line copy: `long` is the boundary the test stands on.
PY_SHORT_ONE = (
    "def short_one(folder):\n"
    + "\n".join(PY_LINES[:9])
    + "\n    return total\n"
)
PY_SHORT_TWO = (
    PY_SHORT_ONE + "\ndef short_two(path, strict):\n" + "\n".join(PY_LINES[:9]) + "\n"
)

# The same block in Rust: the `}` lines are brackets-only, the two `fn` lines
# differ in shape, and `fn tail` keeps the first copy's run from reaching the
# second copy's.
RS_LINES = [
    "    let total = read(folder, true);",
    "    let names = sort_entries(&total);",
    "    let window = open_view();",
    "    let bounds = window.find(\"Save\");",
    "    let delta = bounds.right - bounds.left;",
    "    let margin = delta * 2;",
    "    let report = format_line(&margin);",
    "    let status = pick(&report)[0];",
    "    let result = validate(status, &total);",
    "    let commit = build(result, &names, 3);",
    "    let summary = commit.describe();",
    "    emit(&summary);",
]
RS_ONE = (
    "fn helper_one(folder: &str) {\n"
    + "\n".join(RS_LINES)
    + "\n}\nfn tail() {}\n"
)
RS_TWO = (
    RS_ONE + "\nfn helper_two(path: &str, strict: bool) {\n" + "\n".join(RS_LINES) + "\n}\n"
)

# A markdown file holding the Python block's text: read, it would cluster.
MD_ONE = "# Notes\n" + PY_BLOCK
MD_TWO = MD_ONE + "\n## Again\n" + PY_BLOCK


class PyShaped(unittest.TestCase):
    def test_comment_import_and_decorator_lines_leave_the_shape_alone(self):
        with tempfile.TemporaryDirectory() as folder:
            path = Path(folder) / "t.py"
            path.write_text(
                "import os\n"
                "from pkg import thing\n"
                "# a comment\n"
                "@decorator\n"
                "value = compute(1)\n"
                "\n"
                "config = {\n"
                "}\n"
                "result = value + 2\n"
                "a = 0\n"
                "b = 0\n"
                "d += 1\n",  # shapes as `I + = N`: `+=` is not a compound token
                encoding="utf-8", newline="\n",
            )
            self.assertEqual(
                list(clones.python_shaped_lines(path)),
                [
                    (5, "I = I ( N )"),
                    (7, "I = {"),
                    (9, "I = I + N"),
                    (10, "I = N"),
                    (12, "I + = N"),
                ],
            )


class Diff(RepoCase):
    """Each test commits its base, edits the working copy, then reads
    `diff_clusters`' result through `print_diff` (one test runs `main` with a
    patched ROOT and argv instead)."""

    def listing(self, base: str, window: int = 4, long: int = 10) -> str:
        results = clones.diff_clusters(base, self.repo, window, long)
        out = io.StringIO()
        with contextlib.redirect_stdout(out):
            clones.print_diff(results)
        return out.getvalue()

    def assert_copy_listed(self, arg1: str, arg2: str) -> None:
        """The block twice, `find`'s argument `arg1` in the first copy and
        `arg2` in the second added by the diff: one copy is listed."""
        def block(arg):
            return "\n".join(
                f"    bounds = window.find({arg})" if "find(" in line else line
                for line in PY_LINES
            ) + "\n    # end of list\n"

        one = "def helper_one(folder):\n" + block(arg1) + "    return total\n"
        two = one + "\ndef helper_two(path, strict):\n" + block(arg2)
        base = self.commit({"t.py": one})
        self.write("t.py", two)
        self.assertEqual(
            self.listing(base),
            "== t.py: 1 copy made by the diff\n"
            "  2 copies x 12 lines:\n"
            "    t.py:2-13\n"
            "    t.py:18-29\n"
            "1 file with copies\n",
        )

    def test_a_python_copy_added_by_the_diff_is_listed_with_both_spans(self):
        base = self.commit({"t.py": PY_ONE})
        self.write("t.py", PY_TWO)
        self.assertEqual(
            self.listing(base),
            "== t.py: 1 copy made by the diff\n"
            "  2 copies x 12 lines:\n"
            "    t.py:2-13\n"
            "    t.py:18-29\n"
            "1 file with copies\n",
        )

    def test_a_new_file_holding_both_copies_counts_two(self):
        base = self.commit({"other.py": "x = 1\n"})
        self.write("t.py", PY_TWO)
        git(self.repo, "add", "-N", "t.py")
        self.assertEqual(
            self.listing(base),
            "== t.py: 2 copies made by the diff\n"
            "  2 copies x 12 lines:\n"
            "    t.py:2-13\n"
            "    t.py:18-29\n"
            "1 file with copies\n",
        )

    def test_a_copy_in_lines_the_diff_did_not_touch_is_not_listed(self):
        # Both copies are already in the base; the diff's only added line is
        # past them, so the kept cluster's spans hold no added line.
        base = self.commit({"t.py": PY_TWO})
        self.write("t.py", PY_TWO + "tail = 1\n")
        self.assertEqual(self.listing(base), "no copy made by the diff\n")

    def test_added_lines_are_counted_on_the_new_side_of_the_hunk(self):
        # Thirteen lines inserted at the top push the second hunk's `-a` side
        # below the copies: read on the wrong side, its added lines would land
        # on no span.
        base = self.commit({"t.py": PY_PADDED_ONE})
        self.write("t.py", PY_PADDED_TWO)
        self.assertEqual(
            self.listing(base),
            "== t.py: 1 copy made by the diff\n"
            "  2 copies x 12 lines:\n"
            "    t.py:15-26\n"
            "    t.py:56-67\n"
            "1 file with copies\n",
        )

    def test_a_nine_line_copy_is_listed_at_long_9_not_long_10(self):
        base = self.commit({"t.py": PY_SHORT_ONE})
        self.write("t.py", PY_SHORT_TWO)
        self.assertEqual(self.listing(base, long=10), "no copy made by the diff\n")
        self.assertEqual(
            self.listing(base, long=9),
            "== t.py: 1 copy made by the diff\n"
            "  2 copies x 9 lines:\n"
            "    t.py:2-10\n"
            "    t.py:14-22\n"
            "1 file with copies\n",
        )

    def test_a_rust_copy_is_listed_the_same_way_and_the_files_count(self):
        base = self.commit({"t.rs": RS_ONE, "t.py": PY_ONE})
        self.write("t.rs", RS_TWO)
        self.write("t.py", PY_TWO)
        self.assertEqual(
            self.listing(base),
            "== t.py: 1 copy made by the diff\n"
            "  2 copies x 12 lines:\n"
            "    t.py:2-13\n"
            "    t.py:18-29\n"
            "== t.rs: 1 copy made by the diff\n"
            "  2 copies x 12 lines:\n"
            "    t.rs:2-13\n"
            "    t.rs:18-29\n"
            "2 files with copies\n",
        )

    def test_a_markdown_file_is_not_read(self):
        # The file holds the block's text twice, the second copy added by the
        # diff: read, it would list.
        base = self.commit({"notes.md": MD_ONE})
        self.write("notes.md", MD_TWO)
        self.assertEqual(self.listing(base), "no copy made by the diff\n")

    def test_the_diff_flag_runs_through_main(self):
        base = self.commit({"t.py": PY_ONE})
        self.write("t.py", PY_TWO)
        out = io.StringIO()
        with mock.patch.object(clones, "ROOT", self.repo), \
                mock.patch.object(sys, "argv", ["clones.py", "--diff", base]), \
                contextlib.redirect_stdout(out):
            clones.main()
        self.assertEqual(
            out.getvalue(),
            "== t.py: 1 copy made by the diff\n"
            "  2 copies x 12 lines:\n"
            "    t.py:2-13\n"
            "    t.py:18-29\n"
            "1 file with copies\n",
        )

    def test_a_python_copy_differing_inside_a_single_quoted_string_is_listed(self):
        # 'Save' and 'Open sesame' shape to the same `S`: the copies differ
        # inside the string only, so the whole block still counts as one.
        self.assert_copy_listed("'Save'", "'Open sesame'")

    def test_a_python_copy_differing_inside_a_double_quoted_string_is_listed(self):
        self.assert_copy_listed('"Save"', '"Open sesame"')

    def test_a_python_copy_differing_inside_a_triple_quoted_string_is_listed(self):
        # A quote inside the string reaches the triple-quote pattern: read as
        # single-quoted strings, the two copies would shape apart.
        for form in (("'''Save'''", "'''Open sesame'''"),
                     ('"""Save"""', '"""Open sesame"""'),
                     ("'''it's saved'''", "'''Open'''"),
                     ('"""say "hi" now"""', '"""Open"""')):
            with self.subTest(form=form):
                self.assert_copy_listed(*form)

    def test_a_python_copy_differing_inside_a_prefixed_string_is_listed(self):
        # An `r`, `b`, `f` or `u` prefix or two, either case, keeps the `S`.
        for form in (("r'Save'", "r'Open sesame'"),
                     ("b'Save'", "b'Open sesame'"),
                     ("f'Save'", "f'Open sesame'"),
                     ("u'Save'", "u'Open sesame'"),
                     ("rb'Save'", "rb'Open sesame'"),
                     ("RB'Save'", "RB'Open sesame'"),
                     ("F'Save'", "F'Open sesame'")):
            with self.subTest(form=form):
                self.assert_copy_listed(*form)

    def test_a_comment_added_inside_an_existing_copy_lists_no_copy(self):
        # Both copies are already in the base; the diff's only added line is
        # a comment inside the second copy's span: no line of its shape is
        # added, so the diff made no copy.
        base = self.commit({"t.py": PY_TWO})
        marker = PY_TWO.rfind("    delta = bounds.right - bounds.left")
        self.write("t.py", PY_TWO[:marker] + "    # a note\n" + PY_TWO[marker:])
        self.assertEqual(self.listing(base), "no copy made by the diff\n")

    def test_a_touched_span_is_not_a_made_one(self):
        # The diff adds the second copy but also a comment inside the first:
        # the first span is touched, not made, so the header says one.
        base = self.commit({"t.py": PY_ONE})
        marker = PY_ONE.find("    delta = bounds.right - bounds.left")
        touched = PY_ONE[:marker] + "    # a note\n" + PY_ONE[marker:]
        self.write("t.py",
                   touched + "\ndef helper_two(path, strict):\n" + PY_BLOCK)
        self.assertEqual(
            self.listing(base),
            "== t.py: 1 copy made by the diff\n"
            "  2 copies x 12 lines:\n"
            "    t.py:2-14\n"
            "    t.py:19-30\n"
            "1 file with copies\n",
        )

    def test_diff_refuses_the_crate_mode_arguments(self):
        # `--diff` is a mode of its own: it takes no `--across`, `--files`
        # or crate path prefix, and argparse says so on its usage line.
        for extra in (["--across"], ["--files"], ["libs/cpk"]):
            err = io.StringIO()
            with mock.patch.object(sys, "argv",
                                   ["clones.py", "--diff", "b", *extra]), \
                    contextlib.redirect_stderr(err), \
                    self.assertRaises(SystemExit) as caught:
                clones.main()
            self.assertEqual(caught.exception.code, 2, extra)
            self.assertIn("--diff", err.getvalue())

    def test_a_base_that_does_not_resolve_is_gits_error(self):
        self.commit({"t.py": PY_ONE})
        err = io.StringIO()
        with contextlib.redirect_stderr(err), self.assertRaises(SystemExit) as caught:
            clones.diff_clusters("refs/none", self.repo, 4, 10)
        self.assertEqual(caught.exception.code, 1)
        self.assertIn("refs/none", err.getvalue())


if __name__ == "__main__":
    unittest.main()
