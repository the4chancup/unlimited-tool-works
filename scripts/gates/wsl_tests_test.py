"""Tests of scripts/gates/wsl_tests.py; `just test` runs them."""

import contextlib
import io
import os
import re
import shutil
import subprocess
import sys
import tempfile
import tomllib
import unittest
from pathlib import Path
from unittest import mock

import wsl_tests

JUSTFILE = """\
script_test := python + " scripts/gates/temp_alias.py"

script-tests:
    {{script_test}} scripts/a_test.py
    {{script_test}} scripts/pages/b_test.py

test: script-tests
    {{python}} scripts/gates/run_tests.py

changelog:
    {{script_test}} scripts/c_test.py
"""


class ScriptTests(unittest.TestCase):
    def test_the_script_tests_recipe_s_tests_alone(self) -> None:
        self.assertEqual(wsl_tests.script_tests(JUSTFILE),
                         ["scripts/a_test.py", "scripts/pages/b_test.py"])

    def test_every_tracked_script_test_is_run_by_a_recipe_or_a_commit_check(self) -> None:
        tracked = subprocess.run(["git", "ls-files", "*_test.py"], cwd=wsl_tests.ROOT,
                                 capture_output=True, text=True, check=True).stdout.split()
        self.assertIn("scripts/gates/wsl_tests_test.py", tracked)
        justfile = (wsl_tests.ROOT / "justfile").read_text(encoding="utf-8")
        run = set(re.findall(r"(?m)^ +\{\{script_test\}\} (\S+)", justfile))
        settings = tomllib.loads((wsl_tests.ROOT / "bonsai.toml").read_text(encoding="utf-8"))
        for check in settings["commit"]["check"]:
            run.update(check["run"])
        self.assertEqual([test for test in tracked if test not in run], [],
                         "tests that nothing runs: name each in the justfile's `script-tests`, or, "
                         "when it needs a package CI does not install, in a check of `bonsai.toml`")

    def test_the_repository_s_list_holds_this_test(self) -> None:
        listed = wsl_tests.script_tests((wsl_tests.ROOT / "justfile").read_text(encoding="utf-8"))
        self.assertIn("scripts/gates/wsl_tests_test.py", listed)
        self.assertNotIn("scripts/gates/run_tests.py", listed)

    def test_a_justfile_with_no_script_tests_recipe_stops(self) -> None:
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
        return subprocess.run(["bash", "-s"], check=False, input=wsl_tests.bash_script(str(self.root), tests),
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
        # These tests may run in a worktree (the pipeline's gate), whose link they leave.
        # None, a link left as it was: anything else is written back to the real tree's link.
        self.relink = mock.Mock(return_value=None)
        # The file marking the run, in a folder of the test's: the real tree's is read by
        # `commit.py`.
        scratch = tempfile.TemporaryDirectory()
        self.addCleanup(scratch.cleanup)
        self.running = Path(scratch.name) / wsl_tests.RUNNING_NAME
        for patch in (mock.patch.object(wsl_tests, "wsl_path", lambda path: "/mnt/x/tree"),
                      mock.patch.object(wsl_tests, "relink", self.relink),
                      mock.patch.object(wsl_tests, "RUNNING", self.running)):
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
        self.assertNotIn("roadmap_test.py", script)

    def test_no_test_named_runs_the_test_recipe_s_list(self) -> None:
        with mock.patch.object(wsl_tests.subprocess, "run",
                               return_value=subprocess.CompletedProcess([], 0)) as run:
            self.assertEqual(wsl_tests.main([]), 0)
        script = run.call_args.kwargs["input"].decode("utf-8")
        self.assertIn("temp_alias.py scripts/pages/roadmap_test.py < /dev/null", script)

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
        self.relink.assert_not_called()
        self.assertEqual(err, "wsl_tests: no such test: scripts/no_such_test.py\n")

    def test_the_tree_s_link_is_rewritten_before_wsl_runs(self) -> None:
        def run(*args, **kwargs) -> subprocess.CompletedProcess[bytes]:
            self.relink.assert_called_once_with(wsl_tests.ROOT)
            return subprocess.CompletedProcess([], 0)
        with mock.patch.object(wsl_tests.subprocess, "run", side_effect=run) as wsl:
            self.assertEqual(wsl_tests.main(["scripts/gates/wsl_tests_test.py"]), 0)
        wsl.assert_called_once()

    def test_the_tree_is_marked_with_the_run_s_pid_while_wsl_runs_and_not_after(self) -> None:
        def run(*args, **kwargs) -> subprocess.CompletedProcess[bytes]:
            self.assertEqual(self.running.read_text(encoding="utf-8"), f"{os.getpid()}\n")
            return subprocess.CompletedProcess([], 1)
        with mock.patch.object(wsl_tests.subprocess, "run", side_effect=run) as wsl:
            self.assertEqual(wsl_tests.main(["scripts/gates/wsl_tests_test.py"]), 1)
        wsl.assert_called_once()
        self.assertFalse(self.running.exists())

    def test_a_run_that_cannot_start_leaves_no_mark(self) -> None:
        with mock.patch.object(wsl_tests.subprocess, "run", side_effect=OSError("no wsl.exe")):
            with self.assertRaises(OSError):
                wsl_tests.main(["scripts/gates/wsl_tests_test.py"])
        self.assertFalse(self.running.exists())

    def test_a_link_rewritten_for_the_run_is_put_back_after_it_whether_it_passed(self) -> None:
        self.relink.return_value = "gitdir: C:/main/.git/worktrees/w\n"
        for code in (0, 1):
            with self.subTest(code=code):
                put_back = mock.Mock()

                def run(*args, **kwargs) -> subprocess.CompletedProcess[bytes]:
                    put_back.assert_not_called()
                    return subprocess.CompletedProcess([], code)
                with (mock.patch.object(wsl_tests, "write_link", put_back),
                      mock.patch.object(wsl_tests.subprocess, "run", side_effect=run)):
                    self.assertEqual(wsl_tests.main(["scripts/gates/wsl_tests_test.py"]), code)
                put_back.assert_called_once_with(wsl_tests.ROOT / ".git",
                                                 "gitdir: C:/main/.git/worktrees/w\n")

    def test_a_link_rewritten_for_a_run_that_cannot_start_is_put_back_too(self) -> None:
        self.relink.return_value = "gitdir: C:/main/.git/worktrees/w\n"
        with (mock.patch.object(wsl_tests, "write_link") as put_back,
              mock.patch.object(wsl_tests.subprocess, "run", side_effect=OSError("no wsl.exe"))):
            with self.assertRaises(OSError):
                wsl_tests.main(["scripts/gates/wsl_tests_test.py"])
        put_back.assert_called_once_with(wsl_tests.ROOT / ".git",
                                         "gitdir: C:/main/.git/worktrees/w\n")

    def test_a_link_left_as_it_was_is_not_written_again(self) -> None:
        self.relink.return_value = None
        with (mock.patch.object(wsl_tests, "write_link") as put_back,
              mock.patch.object(wsl_tests.subprocess, "run",
                                return_value=subprocess.CompletedProcess([], 0))):
            self.assertEqual(wsl_tests.main(["scripts/gates/wsl_tests_test.py"]), 0)
        put_back.assert_not_called()


class Relink(unittest.TestCase):
    """A main tree and a worktree beside it, as `git worktree add` lays them out."""

    def setUp(self) -> None:
        self.dir = tempfile.TemporaryDirectory()
        self.addCleanup(self.dir.cleanup)
        base = Path(self.dir.name)
        self.git = base / "main" / ".git" / "worktrees" / "w"
        self.git.mkdir(parents=True)
        self.tree = base / "temp" / "w"
        self.tree.mkdir(parents=True)
        self.link = self.tree / ".git"

    def relink_quietly(self, root: Path) -> tuple[str | None, str]:
        """What `relink(root)` returned, and what it printed."""
        out = io.StringIO()
        with contextlib.redirect_stdout(out):
            back = wsl_tests.relink(root)
        return back, out.getvalue()

    def test_an_absolute_link_becomes_relative_and_names_the_same_folder(self) -> None:
        self.link.write_text(f"gitdir: {self.git.as_posix()}\n", encoding="utf-8")
        back, printed = self.relink_quietly(self.tree)
        self.assertIsNone(back)
        self.assertEqual(self.link.read_bytes(), b"gitdir: ../../main/.git/worktrees/w\n")
        self.assertEqual((self.tree / "../../main/.git/worktrees/w").resolve(),
                         self.git.resolve())
        self.assertIn("../../main/.git/worktrees/w", printed)
        self.assertEqual(sorted(path.name for path in self.tree.iterdir()), [".git"])

    def test_the_new_link_replaces_the_old_in_one_step(self) -> None:
        # A link written in place and cut short would leave the worktree with no git, and
        # git on Windows marks the file hidden, which an in-place write cannot open.
        self.link.write_text(f"gitdir: {self.git.as_posix()}\n", encoding="utf-8")
        real_replace = os.replace
        with mock.patch.object(wsl_tests.os, "replace", side_effect=real_replace) as replace:
            self.relink_quietly(self.tree)
        replace.assert_called_once_with(self.tree / ".git.wsl_tests", self.link)

    def test_a_relative_link_is_left_as_it_is(self) -> None:
        self.link.write_bytes(b"gitdir: ../../main/.git/worktrees/w\r\n")
        self.assertEqual(self.relink_quietly(self.tree), (None, ""))
        self.assertEqual(self.link.read_bytes(), b"gitdir: ../../main/.git/worktrees/w\r\n")

    def test_a_main_tree_is_left_as_it_is(self) -> None:
        main = self.git.parents[2]
        (self.git.parents[1] / "HEAD").write_text("ref: refs/heads/main\n", encoding="utf-8")
        self.assertEqual(self.relink_quietly(main), (None, ""))
        self.assertTrue((main / ".git").is_dir())
        self.assertEqual(sorted(path.name for path in (main / ".git").iterdir()),
                         ["HEAD", "worktrees"])

    def relink_across_drives(self, link: str, windows: str) -> tuple[str | None, str]:
        """`relink` of the worktree whose link reads `link`, its git folder `windows` on
        another drive (no relative path), which WSL mounts at `/mnt/c/main/.git/worktrees/w`:
        what it returned, and what it printed."""
        self.link.write_text(link, encoding="utf-8")
        with (mock.patch.object(wsl_tests.os.path, "relpath", side_effect=ValueError),
              mock.patch.object(wsl_tests, "wsl_path",
                                lambda path: "/mnt/c/main/.git/worktrees/w"
                                if path == windows else "/mnt/wrong")):
            return self.relink_quietly(self.tree)

    def test_a_link_to_another_drive_names_its_wsl_path_and_returns_its_windows_one(self) -> None:
        # The platform's own absolute path: on Linux, where CI runs this, `C:/x` is relative.
        windows = self.git.as_posix()
        back, printed = self.relink_across_drives(f"gitdir: {windows}\n", windows)
        self.assertEqual(self.link.read_bytes(), b"gitdir: /mnt/c/main/.git/worktrees/w\n")
        self.assertEqual(back, f"gitdir: {windows}\n")
        self.assertIn("as /mnt/c/main/.git/worktrees/w until the run ends", printed)

    def test_a_link_a_killed_run_left_in_wsl_form_is_read_as_its_windows_path(self) -> None:
        back, _ = self.relink_across_drives("gitdir: /mnt/c/main/.git/worktrees/w\n",
                                            "C:/main/.git/worktrees/w")
        self.assertEqual(self.link.read_bytes(), b"gitdir: /mnt/c/main/.git/worktrees/w\n")
        self.assertEqual(back, "gitdir: C:/main/.git/worktrees/w\n")

    def test_a_wsl_path_s_windows_path(self) -> None:
        self.assertEqual(wsl_tests.windows_path("/mnt/g/scratch/x"), "G:/scratch/x")


if __name__ == "__main__":
    unittest.main()
