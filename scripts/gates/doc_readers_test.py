"""Tests for doc_readers.py: the table names every crate whose tests read a file under `docs/`,
and a changed path finds its readers."""

import sys
import tempfile
import unittest
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
from doc_readers import ROOT, crates_of, docs_path, unlisted  # noqa: E402


class Table(unittest.TestCase):
    def test_every_reader_in_the_crates_is_in_the_table(self) -> None:
        self.assertEqual(unlisted(ROOT), [])

    def test_a_spec_file_finds_its_crate(self) -> None:
        self.assertEqual(crates_of("docs/spec/kit_config_editor.md"), ("kit_config",))

    def test_a_file_in_a_listed_folder_finds_its_crates(self) -> None:
        self.assertEqual(crates_of("docs/prototypes/assets/logos/dbc7.png"),
                         ("aatf", "ruleset_editor"))

    def test_a_file_no_test_reads_finds_none(self) -> None:
        self.assertEqual(crates_of("docs/spec/kit_config_editor.mdx"), ())
        self.assertEqual(crates_of("docs/prototypes/assets/logos_old/dbc7.png"), ())

    def test_a_literal_s_docs_part_stops_at_a_placeholder(self) -> None:
        self.assertEqual(docs_path("../../../docs/prototypes/assets/logos/{stem}.png"),
                         "docs/prototypes/assets/logos")


class NewReader(unittest.TestCase):
    def setUp(self) -> None:
        self.dir = tempfile.TemporaryDirectory()
        self.root = Path(self.dir.name)
        (self.root / "docs" / "spec").mkdir(parents=True)
        (self.root / "docs" / "spec" / "new.md").write_text("x\n", encoding="utf-8")
        self.source = self.root / "crates" / "libs" / "newcrate" / "src" / "lib.rs"
        self.source.parent.mkdir(parents=True)

    def tearDown(self) -> None:
        self.dir.cleanup()

    def test_a_new_reader_is_named(self) -> None:
        self.source.write_text(
            'let spec = root.join("../../../docs/spec/new.md");\n', encoding="utf-8")
        self.assertEqual(unlisted(self.root), ["docs/spec/new.md (newcrate)"])

    def test_a_listed_path_read_by_another_crate_is_named(self) -> None:
        (self.root / "docs" / "spec" / "kit_config_editor.md").write_text("x\n", encoding="utf-8")
        self.source.write_text('"docs/spec/kit_config_editor.md"\n', encoding="utf-8")
        self.assertEqual(unlisted(self.root), ["docs/spec/kit_config_editor.md (newcrate)"])

    def test_a_comment_or_a_missing_path_is_no_reader(self) -> None:
        self.source.write_text(
            '// see "docs/spec/new.md"\nlet a = "Other/docs/readme.txt";\n', encoding="utf-8")
        self.assertEqual(unlisted(self.root), [])

    def test_an_exempt_reader_is_not_named(self) -> None:
        (self.root / "docs" / "prototypes").mkdir()
        (self.root / "docs" / "prototypes" / "help.js").write_text("x\n", encoding="utf-8")
        studio = self.root / "crates" / "studio" / "src" / "tests.rs"
        studio.parent.mkdir(parents=True)
        studio.write_text('join("../../docs/prototypes/help.js")\n', encoding="utf-8")
        self.assertEqual(unlisted(self.root), [])


if __name__ == "__main__":
    unittest.main()
