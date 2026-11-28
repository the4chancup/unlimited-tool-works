"""Tests for draft_save_layout.py: what it reads from each side and what it lists."""

import contextlib
import io
import tempfile
import unittest
from pathlib import Path
from unittest import mock

import draft_save_layout
from draft_save_layout import CODE, DRAFT, code_layout, differences, draft_layout

DRAFT_TEXT = """const SAVE_LAYOUT = {
  "2015": ["Pro Evolution Soccer 2015", false, "EDIT.bin"],
  "2019": ["PRO EVOLUTION SOCCER 2019", true, "EDIT00000000"],
};
"""

CODE_TEXT = """pub fn save_layout(version: PesVersion) -> SaveLayout {
    let (game_folder, account_folders, file_name) = match version {
        PesVersion::Pes15 => ("Pro Evolution Soccer 2015", false, "EDIT.bin"),
        PesVersion::Pes19 => ("PRO EVOLUTION SOCCER 2019", true, "EDIT00000000"),
    };
}
"""

ROWS = {
    "2015": ("Pro Evolution Soccer 2015", False, "EDIT.bin"),
    "2019": ("PRO EVOLUTION SOCCER 2019", True, "EDIT00000000"),
}


class ReadTest(unittest.TestCase):
    def test_the_draft_table_is_read_row_by_row(self):
        self.assertEqual(draft_layout(DRAFT_TEXT), ROWS)

    def test_the_match_is_read_row_by_row(self):
        self.assertEqual(code_layout(CODE_TEXT), ROWS)

    def test_an_arm_outside_save_layout_is_not_read(self):
        before = 'fn other() { match v { PesVersion::Pes16 => ("A", true, "B"), } }\n'
        after = 'fn later() { match v { PesVersion::Pes17 => ("C", true, "D"), } }\n'
        self.assertEqual(code_layout(before + CODE_TEXT + after), ROWS)

    def test_a_file_without_save_layout_reads_no_rows(self):
        self.assertEqual(code_layout('PesVersion::Pes15 => ("A", false, "B"),'), {})


class DifferencesTest(unittest.TestCase):
    def test_agreeing_rows_list_nothing(self):
        self.assertEqual(differences(ROWS, dict(ROWS)), [])

    def test_a_version_the_code_lacks_is_listed(self):
        draft = dict(ROWS, **{"2014": ("Pro Evolution Soccer 2014", False, "EDIT.bin")})
        self.assertEqual(differences(ROWS, draft),
                         [f"2014: in {DRAFT} but not in {CODE}: "
                          "('Pro Evolution Soccer 2014', False, 'EDIT.bin')"])

    def test_a_version_the_draft_lacks_is_listed(self):
        draft = {"2015": ROWS["2015"]}
        self.assertEqual(differences(ROWS, draft),
                         [f"2019: in {CODE} but not in {DRAFT}: "
                          "('PRO EVOLUTION SOCCER 2019', True, 'EDIT00000000')"])

    def test_every_difference_is_listed_in_year_order(self):
        draft = {"2019": ("PRO EVOLUTION SOCCER 2019", False, "EDIT00000000"),
                 "2015": ("Pro Evolution Soccer 2015", False, "EDIT00000000")}
        self.assertEqual(differences(ROWS, draft), [
            f"2015: {DRAFT} has {draft['2015']}, {CODE} has {ROWS['2015']}",
            f"2019: {DRAFT} has {draft['2019']}, {CODE} has {ROWS['2019']}",
        ])

    def test_each_field_that_differs_is_listed(self):
        for row in [
            ("Pro Evolution Soccer 2019", True, "EDIT00000000"),
            ("PRO EVOLUTION SOCCER 2019", False, "EDIT00000000"),
            ("PRO EVOLUTION SOCCER 2019", True, "EDIT.bin"),
        ]:
            with self.subTest(row=row):
                draft = dict(ROWS, **{"2019": row})
                self.assertEqual(differences(ROWS, draft),
                                 [f"2019: {DRAFT} has {row}, {CODE} has {ROWS['2019']}"])


class SpeltPathsTest(unittest.TestCase):
    def test_a_draft_spelling_a_save_path_is_listed_and_the_rest_are_not(self):
        # The upgrader's line before the table, a page's path in either case and with single
        # backslashes, a Steam install folder (the game's name alone), a file no draft loads,
        # and the table's own file.
        upgrader = r"  : `${DOCS}\\PRO EVOLUTION SOCCER ${shellPesVersion()}\\save\\EDIT00000000`;"
        page = r"<p>C:\KONAMI\Pro Evolution Soccer 2015\Save\edit.bin</p>"
        with tempfile.TemporaryDirectory() as temp:
            root = Path(temp)
            files = {
                DRAFT: DRAFT_TEXT + "// save\\\\EDIT00000000\n",
                "docs/prototypes/tools/a.js": f"const q = 1;\n{upgrader}\n",
                "docs/prototypes/index.html":
                    f"{page}\n<p>steamapps\\common\\Pro Evolution Soccer 2019</p>\n",
                "docs/prototypes/notes.txt": "save\\EDIT.bin\n",
            }
            for path, text in files.items():
                (root / path).parent.mkdir(parents=True, exist_ok=True)
                (root / path).write_text(text, encoding="utf-8")
            self.assertEqual(draft_save_layout.spelt_paths(root), [
                f"docs/prototypes/index.html:1: {page}",
                f"docs/prototypes/tools/a.js:2: {upgrader.strip()}",
            ])


class MainTest(unittest.TestCase):
    def run_on(self, draft_text: str, code_text: str,
               others: dict[str, str] | None = None) -> tuple[int, str]:
        with tempfile.TemporaryDirectory() as root:
            for path, text in ((DRAFT, draft_text), (CODE, code_text), *(others or {}).items()):
                (Path(root) / path).parent.mkdir(parents=True, exist_ok=True)
                (Path(root) / path).write_text(text, encoding="utf-8")
            out = io.StringIO()
            with mock.patch.object(draft_save_layout, "ROOT", Path(root)), \
                    contextlib.redirect_stdout(out):
                code = draft_save_layout.main()
        return code, out.getvalue()

    def test_agreeing_files_pass(self):
        self.assertEqual(self.run_on(DRAFT_TEXT, CODE_TEXT), (0, ""))

    def test_a_differing_row_fails_and_is_printed(self):
        draft = DRAFT_TEXT.replace("EDIT.bin", "EDIT00000000").replace("true", "false")
        code, out = self.run_on(draft, CODE_TEXT)
        self.assertEqual(code, 1)
        self.assertIn("draft_save_layout: 2015: ", out)
        self.assertIn("draft_save_layout: 2019: ", out)

    def test_a_draft_spelling_a_save_path_fails_and_is_printed(self):
        code, out = self.run_on(DRAFT_TEXT, CODE_TEXT,
                                {"docs/prototypes/tools/a.js": "// save\\EDIT00000000\n"})
        self.assertEqual(code, 1)
        self.assertIn("draft_save_layout: docs/prototypes/tools/a.js:1: // save\\EDIT00000000", out)

    def test_an_unread_draft_fails(self):
        code, out = self.run_on("const SAVE_LAYOUT = {};\n", CODE_TEXT)
        self.assertEqual(code, 1)
        self.assertIn(f"no rows read from {DRAFT}", out)

    def test_an_unread_match_fails(self):
        code, out = self.run_on(DRAFT_TEXT, "pub fn save_layout() {}\n")
        self.assertEqual(code, 1)
        self.assertIn(f"no rows read from {CODE}", out)

    def test_two_unread_files_fail_with_nothing_to_compare(self):
        code, out = self.run_on("const SAVE_LAYOUT = {};\n", "pub fn save_layout() {}\n")
        self.assertEqual(code, 1)
        self.assertIn(f"no rows read from {CODE}", out)

    def test_the_repository_s_table_matches_its_code(self):
        self.assertEqual(draft_save_layout.main(), 0)


if __name__ == "__main__":
    unittest.main()
