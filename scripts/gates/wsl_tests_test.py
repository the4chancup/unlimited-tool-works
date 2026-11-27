"""Tests of scripts/gates/wsl_tests.py; `just test` runs them."""

import contextlib
import io
import os
import shutil
import subprocess
import sys
import tempfile
import unittest
from pathlib import Path
from unittest import mock

import wsl_tests

JUSTFILE = """\
script_test := python + " scripts/gates/temp_alias.py"

test:
    {{script_test}} scripts/a_test.py
    {{script_test}} scripts/pages/b_test.py
    {{python}} scripts/gates/run_tests.py

test-changed base="HEAD":
    {{script_test}} scripts/c_test.py
"""


class ScriptTests(unittest.TestCase):
    def test_the_test_recipe_s_script_tests_alone(self) -> None:
        self.assertEqual(wsl_tests.script_tests(JUSTFILE),
                         ["scripts/a_test.py", "scripts/pages/b_test.py"])

    def test_the_repository_s_list_holds_this_test(self) -> None:
        listed = wsl_tests.script_tests((wsl_tests.ROOT / "justfile").read_text(encoding="utf-8"))
        self.assertIn("scripts/gates/wsl_tests_test.py", listed)
        self.assertNotIn("scripts/gates/run_tests.py", listed)

    def test_a_justfile_with_no_test_recipe_stops(self) -> None:
        with self.assertRaises(SystemExit):
            wsl_tests.script_tests("gates:\n    just test\n")


@unittest.skipIf(sys.platform == "win32", "bash here may be WSL's; CI's Linux job runs it")
class BashScript(unittest.TestCase):
    """The script run by bash, in a tree whose tests pass or fail, with a stand-in venv."""

    def setUp(self) -> None:
        self.dir = tempfile.TemporaryDirectory()
        self.addCleanup(self.dir.cleanup)
        self.home = Path(self.dir.name) / "home"
        self.root = Path(self.dir.name) / "tree"
        (self.root / "scripts" / "gates").mkdir(parents=True)
        # temp_alias.py stands in as a runner of the test it is given.
        (self.root / "scripts" / "gates" / "temp_alias.py").write_text(
            "import runpy, sys\nsys.argv = sys.argv[1:]\nrunpy.run_path(sys.argv[0])\n",
            encoding="utf-8")
        (self.root / "pass_test.py").write_text("", encoding="utf-8")
        (self.root / "fail_test.py").write_text("raise SystemExit(1)\n", encoding="utf-8")
        (self.root / "fail2_test.py").write_text("raise SystemExit(1)\n", encoding="utf-8")
        # Passes only with cargo's tools on the PATH, where the script puts `$HOME/.cargo/bin`.
        (self.root / "cargo_test.py").write_text(
            "import shutil\nraise SystemExit(0 if shutil.which('cargo_probe') else 1)\n",
            encoding="utf-8")
        cargo_bin = self.home / ".cargo" / "bin"
        cargo_bin.mkdir(parents=True)
        (cargo_bin / "cargo_probe").write_text("#!/bin/sh\n", encoding="utf-8")
        (cargo_bin / "cargo_probe").chmod(0o755)
        (self.root / "stdin_test.py").write_text(
            "import sys\nraise SystemExit(1 if sys.stdin.read() else 0)\n", encoding="utf-8")

    def run_bash(self, tests: list[str]) -> subprocess.CompletedProcess[str]:
        return subprocess.run(["bash", "-s"], input=wsl_tests.bash_script(str(self.root), tests),
                              capture_output=True, text=True, env={**os.environ, "HOME": str(self.home)})

    def venv(self) -> None:
        """A stand-in venv whose python3 leaves `venv_used` in the home before it runs."""
        bin_dir = self.home / "gates" / "venv" / "bin"
        bin_dir.mkdir(parents=True)
        python = shutil.which("python3") or sys.executable
        (bin_dir / "python3").write_text(
            f'#!/bin/sh\ntouch "$HOME/venv_used"\nexec {python} "$@"\n', encoding="utf-8")
        (bin_dir / "python3").chmod(0o755)

    def test_every_test_runs_and_the_failed_ones_are_named(self) -> None:
        self.venv()
        run = self.run_bash(["fail_test.py", "pass_test.py", "fail2_test.py", "stdin_test.py"])
        self.assertEqual(run.returncode, 1, run.stdout + run.stderr)
        self.assertIn("== pass_test.py", run.stdout)
        self.assertIn("test-wsl: failed: fail_test.py fail2_test.py\n", run.stdout)

    def test_all_passing_exits_0(self) -> None:
        self.venv()
        run = self.run_bash(["pass_test.py", "stdin_test.py", "cargo_test.py"])
        self.assertEqual(run.returncode, 0, run.stdout + run.stderr)
        self.assertIn("test-wsl: all passed", run.stdout)
        self.assertTrue((self.home / "venv_used").exists(), "the tests ran in the gates venv")

    def test_no_venv_exits_2_naming_the_setup(self) -> None:
        run = self.run_bash(["pass_test.py"])
        self.assertEqual(run.returncode, 2, run.stdout + run.stderr)
        self.assertIn(wsl_tests.SETUP, run.stdout)
        self.assertNotIn("== pass_test.py", run.stdout)


class Main(unittest.TestCase):
    def setUp(self) -> None:
        # The tree's path as WSL mounts it; the real conversion reads a Windows path alone.
        # A worktree's run is refused; these tests may run in one (the pipeline's gate).
        for patch in (mock.patch.object(wsl_tests, "wsl_path", lambda path: "/mnt/x/tree"),
                      mock.patch.object(wsl_tests, "is_worktree", lambda root: False)):
            patch.start()
            self.addCleanup(patch.stop)

    def main_quietly(self, tests: list[str]) -> tuple[int, str]:
        """`main(tests)` and what it printed to stderr."""
        err = io.StringIO()
        with contextlib.redirect_stderr(err):
            return wsl_tests.main(tests), err.getvalue()

    def test_the_named_tests_run_in_wsl_s_tree_as_the_build_user(self) -> None:
        with mock.patch.object(wsl_tests.subprocess, "run",
                               return_value=subprocess.CompletedProcess([], 3)) as run:
            self.assertEqual(wsl_tests.main(["scripts/gates/wsl_tests_test.py"]), 3)
        argv = run.call_args.args[0]
        self.assertEqual(argv, ["wsl.exe", "-d", wsl_tests.DISTRO, "-u", wsl_tests.BUILD_USER,
                                "--", "bash", "-s"])
        script = run.call_args.kwargs["input"].decode("utf-8")
        self.assertIn("cd /mnt/x/tree", script)
        self.assertIn("temp_alias.py scripts/gates/wsl_tests_test.py < /dev/null", script)
        self.assertNotIn("inbox_test.py", script)

    def test_no_test_named_runs_the_test_recipe_s_list(self) -> None:
        with mock.patch.object(wsl_tests.subprocess, "run",
                               return_value=subprocess.CompletedProcess([], 0)) as run:
            self.assertEqual(wsl_tests.main([]), 0)
        script = run.call_args.kwargs["input"].decode("utf-8")
        self.assertIn("temp_alias.py scripts/pages/inbox_test.py < /dev/null", script)

    def test_a_windows_spelled_path_reaches_wsl_with_slashes(self) -> None:
        with mock.patch.object(wsl_tests.subprocess, "run",
                               return_value=subprocess.CompletedProcess([], 0)) as run:
            self.assertEqual(wsl_tests.main([".\\scripts\\gates\\wsl_tests_test.py"]), 0)
        script = run.call_args.kwargs["input"].decode("utf-8")
        self.assertIn("temp_alias.py ./scripts/gates/wsl_tests_test.py < /dev/null", script)

    def test_a_test_that_does_not_exist_runs_nothing_even_beside_one_that_does(self) -> None:
        with mock.patch.object(wsl_tests.subprocess, "run") as run:
            code, err = self.main_quietly(["scripts/gates/wsl_tests_test.py",
                                           "scripts/no_such_test.py"])
        self.assertEqual(code, 1)
        run.assert_not_called()
        self.assertEqual(err, "wsl_tests: no such test: scripts/no_such_test.py\n")

    def test_a_worktree_is_refused_and_runs_nothing(self) -> None:
        with (mock.patch.object(wsl_tests, "is_worktree", lambda root: True),
              mock.patch.object(wsl_tests.subprocess, "run") as run):
            code, err = self.main_quietly([])
        self.assertEqual(code, 2)
        run.assert_not_called()
        self.assertIn("is a worktree", err)


class IsWorktree(unittest.TestCase):
    def test_a_git_file_is_a_worktree_and_a_git_folder_is_not(self) -> None:
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp)
            (root / ".git").mkdir()
            self.assertFalse(wsl_tests.is_worktree(root))
            (root / ".git").rmdir()
            (root / ".git").write_text("gitdir: C:/repo/.git/worktrees/x\n", encoding="utf-8")
            self.assertTrue(wsl_tests.is_worktree(root))


if __name__ == "__main__":
    unittest.main()
