"""`windows_only_census` over short strings: `unmatched`, a row's two entries
matched against the listed mutants and a row function reported only when no
matched line names it (` in <fn>` ending a cargo-mutants line, ` in <fn>:` in
an extra line, `replace <fn> ` for `replaced` alone), or a `whole` row with no
matched line; and `crate_of`, a path's workspace crate by the crate folders."""

import re
import unittest
from pathlib import Path

import windows_only_census

FILE = "crates/dev/x/src/lib.rs"
OTHER = "crates/dev/x/src/other.rs"


def row(functions, whole=False, replaced=()):
    """One WINDOWS_ONLY_CASES row for `FILE` and its two list entries."""
    if whole:
        tests = [re.compile(rf"{re.escape(FILE)}:\d+:\d+: ")]
        extra = [re.compile(rf"{re.escape(FILE)}:\d+: \[call\] ")]
    else:
        names = "|".join(functions)
        branch = (
            rf"replace ({'|'.join(replaced)}) -> |" if replaced else ""
        )
        tests = [
            re.compile(rf"{re.escape(FILE)}:\d+:\d+: ({branch}.* in ({names})$)")
        ]
        extra = [re.compile(rf"{re.escape(FILE)}:\d+: \[call\] in ({names}):")]
    return [(FILE, list(functions), whole, list(replaced))], tests, extra


class Unmatched(unittest.TestCase):
    def test_a_function_named_only_by_another_function_s_lines_is_reported(self):
        """`run_inner`'s lines do not name `run`: ` in run` inside ` in
        run_inner` and ` in run:` inside ` in run_inner:` count for nothing."""
        rows, tests, extra = row(["run", "run_inner"])
        failures = windows_only_census.unmatched(
            rows, tests, extra,
            [f"{FILE}:9:5: replace x -> bool with true in run_inner"],
            [f"{FILE}:9: [call] in run_inner: x | removed: x();"],
        )
        self.assertEqual(
            failures,
            [f"{FILE}: run: no listed mutant names it "
             "(the WINDOWS_ONLY_CASES row's function)"],
        )

    def test_a_function_named_by_a_cargo_or_an_extra_line_alone_is_covered(self):
        rows, tests, extra = row(["run"])
        self.assertEqual(
            windows_only_census.unmatched(
                rows, tests, extra,
                [f"{FILE}:9:5: delete ! in run"], [],
            ),
            [],
        )
        self.assertEqual(
            windows_only_census.unmatched(
                rows, tests, extra, [],
                [f"{FILE}:9: [call] in run: x | removed: x();"],
            ),
            [],
        )

    def test_a_whole_row_with_only_another_file_s_lines_is_reported(self):
        rows, tests, extra = row(["main", "parse"], whole=True)
        failures = windows_only_census.unmatched(
            rows, tests, extra,
            [f"{OTHER}:9:5: replace parse -> i32 with 0"],
            [f"{OTHER}:9: [call] in parse: x | removed: x();"],
        )
        self.assertEqual(
            failures,
            [f"{FILE}: no listed mutant matches the whole WINDOWS_ONLY_CASES row"],
        )

    def test_the_replace_form_counts_for_replaced_alone(self):
        """`replace run ` counts for `run` only when the row's `replaced` names
        it."""
        rows, tests, extra = row(["run"], replaced=["run"])
        self.assertEqual(
            windows_only_census.unmatched(
                rows, tests, extra,
                [f"{FILE}:9:5: replace run -> i32 with 0"], [],
            ),
            [],
        )
        # A `replace run ` line the entry matches (as when `replaced` lost
        # `run` while its branch stayed) counts for nothing without `replaced`.
        rows = [(FILE, ["run"], False, [])]
        tests = [re.compile(rf"{re.escape(FILE)}:\d+:\d+: replace run -> ")]
        extra = [re.compile(rf"{re.escape(FILE)}:\d+: \[call\] in run:")]
        self.assertEqual(
            windows_only_census.unmatched(
                rows, tests, extra,
                [f"{FILE}:9:5: replace run -> i32 with 0"], [],
            ),
            [f"{FILE}: run: no listed mutant names it "
             "(the WINDOWS_ONLY_CASES row's function)"],
        )

    def test_a_function_named_only_by_another_file_s_lines_is_reported(self):
        """The row's entries match no line of `OTHER`: `run` read through
        every listed line instead of `matched` would pass."""
        rows, tests, extra = row(["run"])
        failures = windows_only_census.unmatched(
            rows, tests, extra,
            [f"{OTHER}:9:5: delete ! in run"],
            [f"{OTHER}:9: [call] in run: x | removed: x();"],
        )
        self.assertEqual(
            failures,
            [f"{FILE}: run: no listed mutant names it "
             "(the WINDOWS_ONLY_CASES row's function)"],
        )

    def test_a_whole_row_with_a_matched_line_outside_its_functions_is_covered(self):
        rows, tests, extra = row(["main", "parse"], whole=True)
        self.assertEqual(
            windows_only_census.unmatched(
                rows, tests, extra,
                [f"{FILE}:9:5: replace helper -> bool with true"], [],
            ),
            [],
        )

    def test_a_replace_line_for_a_longer_name_covers_it_alone(self):
        """`replace run_inner ` names `run_inner`, not `run`: the trailing
        space of `replace <fn> ` keeps a prefixed name out."""
        rows, tests, extra = row(
            ["run", "run_inner"], replaced=["run", "run_inner"]
        )
        failures = windows_only_census.unmatched(
            rows, tests, extra,
            [f"{FILE}:9:5: replace run_inner -> i32 with 0"], [],
        )
        self.assertEqual(
            failures,
            [f"{FILE}: run: no listed mutant names it "
             "(the WINDOWS_ONLY_CASES row's function)"],
        )


class CrateOf(unittest.TestCase):
    """`crate_of` over made-up paths: the crate folder that holds the path
    wins, and a path under none raises."""

    def test_a_path_under_one_crate_s_folder_gives_that_crate(self):
        """`studio` comes first in `crates` and is a string prefix of
        `studio_core`: a string-prefix match would answer `studio` for a
        `studio_core` file, a path-component match does not."""
        root = Path("/made/up/root")
        crates = {
            "studio": root / "crates" / "studio",
            "studio_core": root / "crates" / "studio_core",
        }
        self.assertEqual(
            windows_only_census.crate_of(
                root / "crates" / "studio_core" / "src" / "files.rs", crates
            ),
            "studio_core",
        )

    def test_a_path_under_no_crate_s_folder_raises(self):
        root = Path("/made/up/root")
        crates = {"studio": root / "crates" / "studio"}
        with self.assertRaises(SystemExit):
            windows_only_census.crate_of(
                root / "crates" / "elsewhere" / "x.rs", crates
            )


if __name__ == "__main__":
    unittest.main()
