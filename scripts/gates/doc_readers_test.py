"""Tests for doc_readers.py: the table names every crate whose tests read a file under `docs/`,
and a changed path finds its readers."""

import sys
import tempfile
import unittest
from pathlib import Path
from types import SimpleNamespace

sys.path.insert(0, str(Path(__file__).resolve().parent))
from doc_readers import ROOT, crates_of, docs_path, main, unlisted  # noqa: E402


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


class FakeRun:
    """`subprocess.run`'s stand-in for `main`: records each command, fails the crates named."""

    def __init__(self, failing: set[str] = frozenset()) -> None:
        self.calls: list[list[str]] = []
        self.failing = failing

    def __call__(self, command: list[str], **kwargs: object) -> SimpleNamespace:
        self.calls.append(command)
        crate = command[command.index("-p") + 1]
        return SimpleNamespace(returncode=1 if crate in self.failing else 0)


class Main(unittest.TestCase):
    def test_a_logos_path_tests_both_its_crates_in_table_order(self) -> None:
        run = FakeRun()
        self.assertEqual(main(["docs/prototypes/assets/logos/dbc7.png"], run=run), 0)
        self.assertEqual(run.calls, [["just", "cargo", "test", "-p", "aatf"],
                                     ["just", "cargo", "test", "-p", "ruleset_editor"]])

    def test_the_second_crate_failing_returns_1(self) -> None:
        run = FakeRun(failing={"ruleset_editor"})
        self.assertEqual(main(["docs/prototypes/assets/logos/dbc7.png"], run=run), 1)
        self.assertEqual(len(run.calls), 2)

    def test_every_crate_passing_returns_0(self) -> None:
        run = FakeRun()
        self.assertEqual(main(["docs/spec/kit_config_editor.md"], run=run), 0)
        self.assertEqual(run.calls, [["just", "cargo", "test", "-p", "kit_config"]])

    def test_a_path_no_crate_reads_runs_nothing(self) -> None:
        run = FakeRun()
        self.assertEqual(main(["docs/spec/other.md"], run=run), 0)
        self.assertEqual(run.calls, [])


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

    def test_a_tool_crate_s_reader_is_named(self) -> None:
        tool = self.root / "crates" / "tools" / "newtool" / "src" / "lib.rs"
        tool.parent.mkdir(parents=True)
        tool.write_text('"docs/spec/new.md"\n', encoding="utf-8")
        self.assertEqual(unlisted(self.root), ["docs/spec/new.md (newtool)"])

    def test_studio_s_reader_of_a_non_exempt_file_is_named(self) -> None:
        studio = self.root / "crates" / "studio" / "src" / "lib.rs"
        studio.parent.mkdir(parents=True)
        studio.write_text('"docs/spec/new.md"\n', encoding="utf-8")
        self.assertEqual(unlisted(self.root), ["docs/spec/new.md (studio)"])

    def test_a_reader_in_a_tests_folder_is_named(self) -> None:
        test = self.root / "crates" / "libs" / "newcrate" / "tests" / "read.rs"
        test.parent.mkdir(parents=True)
        test.write_text('"docs/spec/new.md"\n', encoding="utf-8")
        self.assertEqual(unlisted(self.root), ["docs/spec/new.md (newcrate)"])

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
