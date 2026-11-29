"""Tests of `removed_asserts.py`: `python scripts/review/removed_asserts_test.py`."""

import contextlib
import io
import os
import subprocess
import sys
import unittest
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))

import removed_asserts  # noqa: E402
from repo_case import RepoCase, git  # noqa: E402


class RemovedAsserts(RepoCase):
    """Each test of a diff runs `main` with its output captured. One runs
    it on a base that does not resolve, one runs the script as a process
    instead, and one only runs `main` with wrong arguments."""

    def run_main(self, *args: str) -> tuple[int, str]:
        out, err = io.StringIO(), io.StringIO()
        with contextlib.redirect_stdout(out), contextlib.redirect_stderr(err):
            code = removed_asserts.main(["removed_asserts.py", *args])
        return code, out.getvalue() + err.getvalue()

    def test_an_assertion_removed_under_an_inserted_test_is_listed(self):
        # The new test is added above test_a while test_a's last line goes
        # away: the deletion must not hide behind the insertion, and the
        # plain `x = 1` removed beside it is not an assertion.
        base = self.commit({"sub/test_t.py": (
            "import unittest\n"
            "\n"
            "\n"
            "class T(unittest.TestCase):\n"
            "    x = 1\n"
            "\n"
            "    def test_a(self):\n"
            "        self.assertEqual(1, 1)\n"
        )})
        self.write("sub/test_t.py", (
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
        self.assertEqual(out, "sub/test_t.py:8: self.assertEqual(1, 1)\n"
                              "1 assertion line removed\n")

    def test_two_assertions_removed_in_one_hunk_each_get_their_line(self):
        # `@@ -5,2 ...` removes two identical lines: both listed, at 5 and
        # 6, where keying on the text would keep one.
        base = self.commit({"t.py": (
            "import unittest\n"
            "\n"
            "class T(unittest.TestCase):\n"
            "    def test_a(self):\n"
            "        self.assertEqual(1, 1)\n"
            "        self.assertEqual(1, 1)\n"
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
                              "t.py:6: self.assertEqual(1, 1)\n"
                              "2 assertion lines removed\n")

    def test_an_assertion_in_a_hunk_starting_past_line_9_is_numbered(self):
        # Nine inert lines push the hunk's start to 10, where a one-digit
        # read of `@@ -10` would report line 1.
        base = self.commit({"t.py": (
            "import unittest\n"
            "\n"
            "\n"
            "class T(unittest.TestCase):\n"
            "    def test_a(self):\n"
            "        x = 1\n"
            "        y = 2\n"
            "        z = 3\n"
            "        w = 4\n"
            "        self.assertEqual(1, 1)\n"
        )})
        self.write("t.py", (
            "import unittest\n"
            "\n"
            "\n"
            "class T(unittest.TestCase):\n"
            "    def test_a(self):\n"
            "        x = 1\n"
            "        y = 2\n"
            "        z = 3\n"
            "        w = 4\n"
        ))
        code, out = self.run_main(base, str(self.repo))
        self.assertEqual(code, 0)
        self.assertEqual(out, "t.py:10: self.assertEqual(1, 1)\n"
                              "1 assertion line removed\n")

    def test_bare_assert_statements_are_listed(self):
        base = self.commit({"t.py": (
            "def check(x, y):\n"
            "    assert x == 1\n"
            "    assert(y)\n"
        )})
        self.write("t.py", "def check(x, y):\n    return x\n")
        code, out = self.run_main(base, str(self.repo))
        self.assertEqual(code, 0)
        self.assertEqual(out, "t.py:2: assert x == 1\n"
                              "t.py:3: assert(y)\n"
                              "2 assertion lines removed\n")

    def test_rust_assert_macros_with_and_without_a_path_are_listed(self):
        # `debug_assert!`'s name holds `assert` with a prefix; `panic!` is a
        # macro but no assertion, and goes away beside them.
        base = self.commit({"t.rs": (
            "fn f() {\n"
            "    assert!(ok);\n"
            "    assert_eq!(a, b);\n"
            "    debug_assert!(x);\n"
            "    pretty_assertions::assert_eq!(a, b);\n"
            "    panic!(\"x\");\n"
            "}\n"
        )})
        self.write("t.rs", "fn f() {\n}\n")
        code, out = self.run_main(base, str(self.repo))
        self.assertEqual(code, 0)
        self.assertEqual(out, "t.rs:2: assert!(ok);\n"
                              "t.rs:3: assert_eq!(a, b);\n"
                              "t.rs:4: debug_assert!(x);\n"
                              "t.rs:5: pretty_assertions::assert_eq!(a, b);\n"
                              "4 assertion lines removed\n")

    def test_assert_raises_under_with_and_fail_are_listed(self):
        # Lines 5 and 7 go in separate hunks, the kept `f()` between them:
        # it must stay byte-identical, a reindent would merge the hunks.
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
            "            f()\n"
        ))
        code, out = self.run_main(base, str(self.repo))
        self.assertEqual(code, 0)
        self.assertEqual(out, "t.py:5: with self.assertRaises(ValueError):\n"
                              "t.py:7: self.fail(\"never\")\n"
                              "2 assertion lines removed\n")

    def test_helper_calls_match_arms_and_midline_assertions_are_listed(self):
        # An assert-named call, a Rust assert macro and `self.fail(` count
        # anywhere in the line, not only at its start: after a match arm's
        # `=>`, inside a `with` line and inside expressions. Comments,
        # definitions, other macros, a string and a `with` line holding no
        # assertion are not.
        base = self.commit({
            "t.py": (
                "def assert_page_committed(self, run):\n"
                "    pass\n"
                "\n"
                "\n"
                "def check(host, run):\n"
                "    x = \"assert\"\n"
                "    # assert x\n"
                "    # return self.fail(\"boom\")\n"
                "    self.host.assert_not_called()\n"
                "    run.assert_called_once()\n"
                "    self.assert_page_committed(run)\n"
                "    with mock.patch.object(driver.time, \"sleep\", sleep), self.assertRaises(Stop):\n"
                "        f()\n"
                "    handler(\n"
                "        lambda root: self.fail(\"a test reached cargo metadata\"),\n"
                "    )\n"
                "    return self.fail(f\"unexpected subprocess {argv}\")\n"
                "    with open(path) as f:\n"
                "        f.read()\n"
            ),
            "t.rs": (
                "fn f() {\n"
                "    let out = run();\n"
                "    assert_refused(&out, 2, &[\"--no-deploy\"]);\n"
                "    helpers::assert_refused(&out, 1, &[]);\n"
                "    match err {\n"
                "        CheckError::Values { function, .. } => assert_eq!(function, \"tier_values\"),\n"
                "        _ => vec![1],\n"
                "    }\n"
                "    let s = format!(\"{x}\");\n"
                "    panic!(\"x\");\n"
                "    // assert!(x)\n"
                "    // _ => assert!(x)\n"
                "}\n"
                "fn assert_refused(output: &Output, n: i32, args: &[&str]) {\n"
                "}\n"
            ),
        })
        self.write("t.py", "def check(host, run):\n    return run\n")
        self.write("t.rs", "fn f() {\n}\n")
        code, out = self.run_main(base, str(self.repo))
        self.assertEqual(code, 0)
        self.assertEqual(out,
            "t.py:9: self.host.assert_not_called()\n"
            "t.py:10: run.assert_called_once()\n"
            "t.py:11: self.assert_page_committed(run)\n"
            "t.py:12: with mock.patch.object(driver.time, \"sleep\", sleep), self.assertRaises(Stop):\n"
            "t.py:15: lambda root: self.fail(\"a test reached cargo metadata\"),\n"
            "t.py:17: return self.fail(f\"unexpected subprocess {argv}\")\n"
            "t.rs:3: assert_refused(&out, 2, &[\"--no-deploy\"]);\n"
            "t.rs:4: helpers::assert_refused(&out, 1, &[]);\n"
            "t.rs:6: CheckError::Values { function, .. } => assert_eq!(function, \"tier_values\"),\n"
            "9 assertion lines removed\n")

    def test_an_assertion_with_a_trailing_comment_is_listed(self):
        # The guard reads a comment only at the line's start: an
        # assertion's own trailing comment does not silence it.
        base = self.commit({
            "t.py": (
                "def check(put):\n"
                "    self.assertEqual(put[\"circles\"][\"A\"][\"cx\"], \"10\")   # A's lane's column\n"
            ),
            "t.rs": (
                "fn f() {\n"
                "    assert_eq!(chain[0].pixels[0], 10); // (0+4+16+20)/4\n"
                "}\n"
            ),
        })
        self.write("t.py", "def check(put):\n    return put\n")
        self.write("t.rs", "fn f() {\n}\n")
        code, out = self.run_main(base, str(self.repo))
        self.assertEqual(code, 0)
        self.assertEqual(out,
            "t.py:2: self.assertEqual(put[\"circles\"][\"A\"][\"cx\"], \"10\")   # A's lane's column\n"
            "t.rs:2: assert_eq!(chain[0].pixels[0], 10); // (0+4+16+20)/4\n"
            "2 assertion lines removed\n")

    def test_an_assertion_anywhere_in_a_line_is_listed(self):
        # An assert-named call, `AssertionError(` or a Rust assert macro
        # counts anywhere in the stripped line: mid-line after a `)` or a
        # `.`, inside a `with`, on a chain's own continuation line. The
        # definition of an assert-named function (`pub` and `pub(...)` forms
        # included), an import of assert-named helpers, a name that merely
        # holds `assert` and `except AssertionError:` do not; a `def`/`fn`
        # keyword inside a string is no definition, so the `assertIn` holding
        # one lists, and a one-line test method's own assertion lists too.
        base = self.commit({
            "t.py": (
                "import unittest\n"
                "\n"
                "\n"
                "class T(unittest.TestCase):\n"
                "    def test_a(self):\n"
                "        try:\n"
                "            f()\n"
                "        except AssertionError:\n"
                "            pass\n"
                "        if is_assertion(inner) and found:\n"
                "            mark()\n"
                "        raise AssertionError(f\"unexpected git call {args}\")\n"
                "        mock.Mock(side_effect=AssertionError(\"the baseline ran\")),\n"
                "        with self.assertRaisesRegex(ValueError, \"x\"):\n"
                "            g()\n"
                "        self.assertIn(f\"fn {function}(\", source, file)\n"
                "    def test_b(self): self.assertEqual(x, 1)\n"
            ),
            "sub/t.rs": (
                "use helpers::{assert_wrote_and_kept, assert_refused};\n"
                "\n"
                "fn f() {\n"
                "    assert_eq!(Comparison::from_keyword(\"=>\"), None);\n"
                "    assert_ne!(a, b);\n"
                "    check(&sandbox, \"EDIT\", &[\"--teams\", \"9999\"]).assert_refused(2, &[\"9999\"]);\n"
                "    run(&sandbox, \"EDIT\")\n"
                "        .assert_refused(2, &[\"--savefile\"]);\n"
                "    let bundle = assert_wrote_and_kept(&view.recorder, &dir, &written, \"outputs/0-settings.toml\");\n"
                "    panic!(\"x\");\n"
                "    cfg!(debug_assertions);\n"
                "    let g = AssertUnwindSafe(f());\n"
                "    let assert_row_at = |i: usize| rows[i];\n"
                "    // assert!(x)\n"
                "}\n"
                "pub(crate) fn assert_wrote_and_kept(\n"
                "    view: &View) {\n"
                "}\n"
                "pub fn assert_refused(&self, exit_code: u8, names: &[&str]) {\n"
                "}\n"
            ),
        })
        self.write("t.py", "x = 1\n")
        self.write("sub/t.rs", "fn f() {\n}\n")
        code, out = self.run_main(base, str(self.repo))
        self.assertEqual(code, 0)
        self.assertEqual(out,
            "sub/t.rs:4: assert_eq!(Comparison::from_keyword(\"=>\"), None);\n"
            "sub/t.rs:5: assert_ne!(a, b);\n"
            "sub/t.rs:6: check(&sandbox, \"EDIT\", &[\"--teams\", \"9999\"]).assert_refused(2, &[\"9999\"]);\n"
            "sub/t.rs:8: .assert_refused(2, &[\"--savefile\"]);\n"
            "sub/t.rs:9: let bundle = assert_wrote_and_kept(&view.recorder, &dir, &written, \"outputs/0-settings.toml\");\n"
            "t.py:12: raise AssertionError(f\"unexpected git call {args}\")\n"
            "t.py:13: mock.Mock(side_effect=AssertionError(\"the baseline ran\")),\n"
            "t.py:14: with self.assertRaisesRegex(ValueError, \"x\"):\n"
            "t.py:16: self.assertIn(f\"fn {function}(\", source, file)\n"
            "t.py:17: def test_b(self): self.assertEqual(x, 1)\n"
            "10 assertion lines removed\n")

    def test_an_assertion_reindented_under_an_if_gets_no_note(self):
        # `assert x` moved under a new `if` keeps its stripped text but not
        # its line: only an identical added line earns the note, so a
        # reindented assertion lists plainly.
        base = self.commit({"t.py": (
            "def check(x):\n"
            "    assert x == 1\n"
        )})
        self.write("t.py", (
            "def check(x):\n"
            "    if x:\n"
            "        assert x == 1\n"
        ))
        code, out = self.run_main(base, str(self.repo))
        self.assertEqual(code, 0)
        self.assertEqual(out, "t.py:2: assert x == 1\n"
                              "1 assertion line removed\n")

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

    def test_a_deleted_file_lists_each_assertion_under_its_old_path(self):
        base = self.commit({"t.py": (
            "import unittest\n"
            "\n"
            "class T(unittest.TestCase):\n"
            "    def test_a(self):\n"
            "        self.assertEqual(1, 1)\n"
            "\n"
            "    def test_b(self):\n"
            "        self.assertEqual(2, 2)\n"
        )})
        (self.repo / "t.py").unlink()
        code, out = self.run_main(base, str(self.repo))
        self.assertEqual(code, 0)
        self.assertEqual(out, "t.py:5: self.assertEqual(1, 1)\n"
                              "t.py:8: self.assertEqual(2, 2)\n"
                              "2 assertion lines removed\n")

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

    def test_the_script_as_a_process_prints_each_line_as_utf8(self):
        # `main` reconfigures stdout to UTF-8: a pipe defaults to the
        # locale's encoding (cp1252 here), where `⚠` cannot print. `<base>`
        # alone diffs the working folder, the process's cwd.
        base = self.commit({"t.py": (
            "def check(x):\n"
            "    assert x == \"⚠\"\n"
        )})
        self.write("t.py", "def check(x):\n    return x\n")
        env = dict(os.environ, PYTHONIOENCODING="cp1252", PYTHONUTF8="0")
        script = str(Path(removed_asserts.__file__).resolve())
        run = subprocess.run([sys.executable, script, base], cwd=self.repo,
                             capture_output=True, env=env)
        self.assertEqual(run.returncode, 0)
        self.assertEqual(run.stdout.decode("utf-8"),
                         "t.py:2: assert x == \"⚠\"\n"
                         "1 assertion line removed\n")
        bad = subprocess.run([sys.executable, script], cwd=self.repo,
                             capture_output=True, env=env)
        self.assertEqual(bad.returncode, 1)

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
