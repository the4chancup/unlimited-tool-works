"""Tests of `move_tests_out`: where each file's tests go, and the files it refuses, which it
leaves as they were."""
import subprocess
import sys
import tempfile
import unittest
from pathlib import Path

SCRIPT = Path(__file__).resolve().with_name("move_tests_out.py")

HEAD = "pub fn one() -> u8 {\n    1\n}\n\n"
# A blank line opens the body, as rustfmt allows: the moved file starts at its first code line,
# unindented.
BODY = "\n    use super::*;\n\n    #[test]\n    fn one_is_one() {\n        assert_eq!(one(), 1);\n    }\n"
SOURCE = HEAD + "#[cfg(test)]\nmod tests {\n" + BODY + "}\n"


class MoveTestsOut(unittest.TestCase):
    def setUp(self):
        tmp = tempfile.TemporaryDirectory()
        self.addCleanup(tmp.cleanup)
        self.root = Path(tmp.name)

    def file(self, name: str, text: str = SOURCE) -> Path:
        path = self.root / name
        path.parent.mkdir(parents=True, exist_ok=True)
        path.write_bytes(text.encode("utf-8"))
        return path

    def move(self, *args: str) -> subprocess.CompletedProcess:
        return subprocess.run([sys.executable, "-B", str(SCRIPT), *args], capture_output=True,
                              text=True, timeout=120, check=False)

    def assert_moved(self, source: Path, tests: Path) -> None:
        self.assertEqual(source.read_text(encoding="utf-8"), HEAD + "#[cfg(test)]\nmod tests;\n")
        self.assertEqual(tests.read_bytes(), BODY.lstrip().encode("utf-8"))

    def test_a_file_s_tests_go_to_a_folder_of_its_name_and_a_mod_rs_s_beside_it(self):
        theme = self.file("theme.rs")
        settings = self.file("settings/mod.rs")
        moved = self.move(str(theme), str(settings))
        self.assertEqual(moved.returncode, 0, moved.stderr)
        self.assert_moved(theme, self.root / "theme" / "tests.rs")
        self.assert_moved(settings, self.root / "settings" / "tests.rs")
        self.assertEqual(sorted(p.relative_to(self.root).as_posix()
                                for p in self.root.rglob("*") if p.is_file()),
                         ["settings/mod.rs", "settings/tests.rs", "theme.rs", "theme/tests.rs"])

    def test_a_dry_run_writes_nothing(self):
        theme = self.file("theme.rs")
        ran = self.move(str(theme), "--dry-run")
        self.assertEqual(ran.returncode, 0, ran.stderr)
        self.assertIn("lines to", ran.stdout)
        self.assertEqual(theme.read_text(encoding="utf-8"), SOURCE)
        self.assertFalse((self.root / "theme").exists())

    def test_a_file_that_is_no_pure_move_is_refused_and_no_file_is_written(self):
        """Each refused file is the second of two, so the first, which would move, shows that
        nothing is written before every file is checked."""
        module = "#[cfg(test)]\nmod tests {\n" + BODY + "}\n"
        cases = {
            "no test module": HEAD,
            "two test modules": HEAD + module + module,
            "code after the module": SOURCE + "\npub fn two() {}\n",
            "the module closing early": HEAD + "#[cfg(test)]\nmod tests {\n}\n" + BODY + "}\n",
            "tests.rs there already": SOURCE,
        }
        for case, text in cases.items():
            with self.subTest(case=case):
                self.setUp()
                first = self.file("first.rs")
                second = self.file("second.rs", text)
                if case == "tests.rs there already":
                    self.file("second/tests.rs", "kept\n")
                ran = self.move(str(first), str(second))
                self.assertNotEqual(ran.returncode, 0, ran.stdout)
                self.assertIn("second", ran.stderr)
                self.assertEqual(first.read_text(encoding="utf-8"), SOURCE)
                self.assertEqual(second.read_bytes(), text.encode("utf-8"))
                self.assertFalse((self.root / "first").exists())
                if case == "tests.rs there already":
                    self.assertEqual((self.root / "second" / "tests.rs").read_text(
                        encoding="utf-8"), "kept\n")

    def test_no_file_or_an_unknown_option_is_refused(self):
        for args in ([], ["--force", "x.rs"]):
            with self.subTest(args=args):
                ran = self.move(*args)
                self.assertNotEqual(ran.returncode, 0)
                self.assertIn("usage:", ran.stderr)


if __name__ == "__main__":
    unittest.main()
