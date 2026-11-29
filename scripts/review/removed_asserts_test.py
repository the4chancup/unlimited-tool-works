"""Tests of `removed_asserts.py`: `python scripts/review/removed_asserts_test.py`."""

import contextlib
import io
import subprocess
import sys
import tempfile
import unittest
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))

import removed_asserts  # noqa: E402


def git(repo: Path, *args: str) -> str:
    return subprocess.run(["git", *args], cwd=repo, check=True,
                          capture_output=True, text=True).stdout.strip()


class RemovedAsserts(unittest.TestCase):
    """Each test edits the working copy of a throwaway repository (one commit
    made in `setUp`) and runs `main` with its output captured."""

    def setUp(self) -> None:
        self.dir = tempfile.TemporaryDirectory()
        self.addCleanup(self.dir.cleanup)
        self.repo = Path(self.dir.name) / "repo"
        self.repo.mkdir()
        git(self.repo, "init", "-q")

    def write(self, name: str, text: str) -> None:
        (self.repo / name).write_text(text, encoding="utf-8", newline="\n")

    def commit(self, files: dict[str, str]) -> str:
        for name, text in files.items():
            self.write(name, text)
        git(self.repo, "add", "-A")
        git(self.repo, "-c", "user.name=t", "-c", "user.email=t@example.invalid",
            "commit", "-q", "-m", "base")
        return git(self.repo, "rev-parse", "HEAD")

    def run_main(self, *args: str) -> tuple[int, str]:
        out, err = io.StringIO(), io.StringIO()
        with contextlib.redirect_stdout(out), contextlib.redirect_stderr(err):
            code = removed_asserts.main(["removed_asserts.py", *args])
        return code, out.getvalue() + err.getvalue()

    def test_an_assertion_removed_under_an_inserted_test_is_listed(self):
        # The new test is added above test_a while test_a's last line goes
        # away: the deletion must not hide behind the insertion, and the
        # plain `x = 1` removed beside it is not an assertion.
        base = self.commit({"test_t.py": (
            "import unittest\n"
            "\n"
            "\n"
            "class T(unittest.TestCase):\n"
            "    x = 1\n"
            "\n"
            "    def test_a(self):\n"
            "        self.assertEqual(1, 1)\n"
        )})
        self.write("test_t.py", (
            "import unittest\n"
            "\n"
            "\n"
            "class T(unittest.TestCase):\n"
            "\n"
            "    def test_new(self):\n"
            "        self.assertEqual(2, 2)\n"
            "\n"
            "    def test_a(self):\n"
        ))
        code, out = self.run_main(base, str(self.repo))
        self.assertEqual(code, 0)
        self.assertEqual(out, "test_t.py:8: self.assertEqual(1, 1)\n"
                              "1 assertion line removed\n")

    def test_two_assertions_removed_in_one_hunk_each_get_their_line(self):
        # Both go in `@@ -5,2 ...`: listed at 5 and 6, not both at 5.
        base = self.commit({"t.py": (
            "import unittest\n"
            "\n"
            "class T(unittest.TestCase):\n"
            "    def test_a(self):\n"
            "        self.assertEqual(1, 1)\n"
            "        self.assertEqual(2, 2)\n"
        )})
        self.write("t.py", (
            "import unittest\n"
            "\n"
            "class T(unittest.TestCase):\n"
            "    def test_a(self):\n"
        ))
        code, out = self.run_main(base, str(self.repo))
        self.assertEqual(code, 0)
        self.assertEqual(out, "t.py:5: self.assertEqual(1, 1)\n"
                              "t.py:6: self.assertEqual(2, 2)\n"
                              "2 assertion lines removed\n")

    def test_rust_assert_macros_with_and_without_a_path_are_listed(self):
        base = self.commit({"t.rs": (
            "fn f() {\n"
            "    assert!(ok);\n"
            "    assert_eq!(a, b);\n"
            "    pretty_assertions::assert_eq!(a, b);\n"
            "}\n"
        )})
        self.write("t.rs", "fn f() {\n}\n")
        code, out = self.run_main(base, str(self.repo))
        self.assertEqual(code, 0)
        self.assertEqual(out, "t.rs:2: assert!(ok);\n"
                              "t.rs:3: assert_eq!(a, b);\n"
                              "t.rs:4: pretty_assertions::assert_eq!(a, b);\n"
                              "3 assertion lines removed\n")

    def test_assert_raises_under_with_and_fail_are_listed(self):
        # Lines 5 and 7 go in separate hunks, the kept `f()` between them.
        base = self.commit({"t.py": (
            "import unittest\n"
            "\n"
            "class T(unittest.TestCase):\n"
            "    def test_a(self):\n"
            "        with self.assertRaises(ValueError):\n"
            "            f()\n"
            "        self.fail(\"never\")\n"
        )})
        self.write("t.py", (
            "import unittest\n"
            "\n"
            "class T(unittest.TestCase):\n"
            "    def test_a(self):\n"
            "        f()\n"
        ))
        code, out = self.run_main(base, str(self.repo))
        self.assertEqual(code, 0)
        self.assertEqual(out, "t.py:5: with self.assertRaises(ValueError):\n"
                              "t.py:7: self.fail(\"never\")\n"
                              "2 assertion lines removed\n")

    def test_an_identical_added_line_is_noted_only_within_its_file(self):
        # b.py loses the text a.py gains earlier in the diff (no note), m.py
        # moves it within itself (the note).
        base = self.commit({
            "a.py": "x = 1\n",
            "b.py": (
                "import unittest\n"
                "\n"
                "\n"
                "class T(unittest.TestCase):\n"
                "    def test_b(self):\n"
                "        self.assertEqual(1, 1)\n"
            ),
            "m.py": (
                "import unittest\n"
                "\n"
                "\n"
                "class T(unittest.TestCase):\n"
                "    def test_a(self):\n"
                "        self.assertEqual(1, 1)\n"
                "        x = 1\n"
            ),
        })
        self.write("a.py", "x = 1\nself.assertEqual(1, 1)\n")
        self.write("b.py", (
            "import unittest\n"
            "\n"
            "\n"
            "class T(unittest.TestCase):\n"
            "    def test_b(self):\n"
        ))
        self.write("m.py", (
            "import unittest\n"
            "\n"
            "\n"
            "class T(unittest.TestCase):\n"
            "    def test_a(self):\n"
            "        x = 1\n"
            "        self.assertEqual(1, 1)\n"
        ))
        code, out = self.run_main(base, str(self.repo))
        self.assertEqual(code, 0)
        self.assertEqual(out, "b.py:6: self.assertEqual(1, 1)\n"
                              "m.py:6: self.assertEqual(1, 1)"
                              " (an identical line is added in this file)\n"
                              "2 assertion lines removed\n")

    def test_a_rename_lists_the_removed_assertion_under_the_old_path(self):
        # With -M followed, only the line the edit removed is listed; without
        # it every assertion of the deleted old.py would list.
        base = self.commit({"old.py": (
            "import unittest\n"
            "\n"
            "class T(unittest.TestCase):\n"
            "    def test_a(self):\n"
            "        self.assertEqual(1, 1)\n"
            "        self.assertEqual(2, 2)\n"
        )})
        git(self.repo, "mv", "old.py", "new.py")
        self.write("new.py", (
            "import unittest\n"
            "\n"
            "class T(unittest.TestCase):\n"
            "    def test_a(self):\n"
            "        self.assertEqual(2, 2)\n"
        ))
        code, out = self.run_main(base, str(self.repo))
        self.assertEqual(code, 0)
        self.assertEqual(out, "old.py:5: self.assertEqual(1, 1)\n"
                              "1 assertion line removed\n")

    def test_a_markdown_file_is_not_read(self):
        base = self.commit({"notes.md": "text\nassert x\n"})
        self.write("notes.md", "text\n")
        code, out = self.run_main(base, str(self.repo))
        self.assertEqual(code, 0)
        self.assertEqual(out, "no assertion line removed\n")

    def test_a_diff_removing_no_assertion_says_so_and_passes(self):
        base = self.commit({"t.py": "x = 1\ny = 2\n"})
        self.write("t.py", "x = 1\n")
        code, out = self.run_main(base, str(self.repo))
        self.assertEqual(code, 0)
        self.assertEqual(out, "no assertion line removed\n")

    def test_a_base_that_does_not_resolve_is_gits_error(self):
        self.commit({"t.py": "x = 1\n"})
        code, out = self.run_main("refs/none", str(self.repo))
        self.assertEqual(code, 1)
        self.assertIn("refs/none", out)

    def test_a_wrong_argument_count_prints_the_usage(self):
        for args in ((), ("a", "b", "c")):
            with self.subTest(args=args):
                code, out = self.run_main(*args)
                self.assertEqual(code, 1)
                self.assertIn("usage: removed_asserts.py <base> [<tree>]", out)


if __name__ == "__main__":
    unittest.main()
