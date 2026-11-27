"""Tests of scripts/gates/wsl_tests.py; `just test` runs them."""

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
        (self.root / "stdin_test.py").write_text(
            "import sys\nraise SystemExit(1 if sys.stdin.read() else 0)\n", encoding="utf-8")

    def run_bash(self, tests: list[str]) -> subprocess.CompletedProcess[str]:
        return subprocess.run(["bash", "-s"], input=wsl_tests.bash_script(str(self.root), tests),
                              capture_output=True, text=True, env={**os.environ, "HOME": str(self.home)})

    def venv(self) -> None:
        bin_dir = self.home / "gates" / "venv" / "bin"
        bin_dir.mkdir(parents=True)
        (bin_dir / "python3").symlink_to(shutil.which("python3") or sys.executable)

    def test_every_test_runs_and_the_failed_ones_are_named(self) -> None:
        self.venv()
        run = self.run_bash(["fail_test.py", "pass_test.py", "stdin_test.py"])
        self.assertEqual(run.returncode, 1, run.stdout + run.stderr)
        self.assertIn("== pass_test.py", run.stdout)
        self.assertIn("test-wsl: failed: fail_test.py\n", run.stdout)

    def test_all_passing_exits_0(self) -> None:
        self.venv()
        run = self.run_bash(["pass_test.py", "stdin_test.py"])
        self.assertEqual(run.returncode, 0, run.stdout + run.stderr)
        self.assertIn("test-wsl: all passed", run.stdout)

    def test_no_venv_exits_2_naming_the_setup(self) -> None:
        run = self.run_bash(["pass_test.py"])
        self.assertEqual(run.returncode, 2, run.stdout + run.stderr)
        self.assertIn(wsl_tests.SETUP, run.stdout)
        self.assertNotIn("== pass_test.py", run.stdout)


class Main(unittest.TestCase):
    def setUp(self) -> None:
        # The tree's path as WSL mounts it; the real conversion reads a Windows path alone.
        patch = mock.patch.object(wsl_tests, "wsl_path", lambda path: "/mnt/x/tree")
        patch.start()
        self.addCleanup(patch.stop)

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

    def test_a_test_that_does_not_exist_runs_nothing(self) -> None:
        with mock.patch.object(wsl_tests.subprocess, "run") as run:
            self.assertEqual(wsl_tests.main(["scripts/no_such_test.py"]), 1)
        run.assert_not_called()


if __name__ == "__main__":
    unittest.main()
