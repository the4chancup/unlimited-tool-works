"""Tests of scripts/gates/wsl_gates.py and wsl_gates.sh; `just test` runs them."""

import os
import subprocess
import sys
import tempfile
import unittest
from pathlib import Path
from unittest import mock

import wsl_gates

SHA = "a" * 40


def git(repo: Path, *args: str) -> str:
    return subprocess.run(["git", *args], cwd=repo, capture_output=True, text=True,
                          check=True).stdout.strip()


class Main(unittest.TestCase):
    def run_main(self, args: list[str], status: str = "", code: int = 0):
        """`main(args)` with git answering `status` for the tree's state; the wsl.exe call."""
        answers = {"rev-parse": SHA, "status": status}

        def fake_git(*git_args: str) -> str:
            if git_args[:2] == ("rev-parse", "--path-format=absolute"):
                return "C:/repo/.git"
            self.verified.append(git_args)
            return answers[git_args[0]]

        self.verified = []
        with (
            mock.patch.object(wsl_gates, "git", fake_git),
            mock.patch.object(wsl_gates, "wsl_path", lambda path: f"<wsl {Path(path).name}>"),
            mock.patch.object(wsl_gates.subprocess, "run",
                              return_value=subprocess.CompletedProcess([], code)) as run,
            mock.patch("sys.stdout") as out, mock.patch("sys.stderr") as err,
        ):
            result = wsl_gates.main(args)
        printed = "".join(c.args[0] for c in out.write.call_args_list + err.write.call_args_list)
        return result, run, printed

    def test_head_s_commit_runs_in_wsl_as_the_build_user(self) -> None:
        code, run, printed = self.run_main([])
        self.assertEqual(code, 0)
        self.assertEqual(run.call_args.args[0],
                         ["wsl.exe", "-d", wsl_gates.DISTRO, "-u", wsl_gates.BUILD_USER, "--",
                          "bash", "<wsl wsl_gates.sh>", "<wsl .git>", SHA])
        self.assertIn(("rev-parse", "--verify", "HEAD^{commit}"), self.verified)
        self.assertNotIn("uncommitted", printed)

    def test_a_named_commit_is_the_one_verified(self) -> None:
        self.run_main(["sk/branch"])
        self.assertIn(("rev-parse", "--verify", "sk/branch^{commit}"), self.verified)

    def test_uncommitted_edits_are_said_to_be_left_out(self) -> None:
        _, _, printed = self.run_main([], status=" M justfile")
        self.assertIn("uncommitted edits", printed)

    def test_a_failed_run_keeps_its_code_and_names_the_setup(self) -> None:
        code, _, printed = self.run_main([], code=4)
        self.assertEqual(code, 4)
        self.assertIn(wsl_gates.SETUP, printed)

    def test_two_commits_is_a_usage_error_and_runs_nothing(self) -> None:
        code, run, _ = self.run_main(["a", "b"])
        self.assertEqual(code, 2)
        run.assert_not_called()


@unittest.skipIf(sys.platform == "win32", "bash here may be WSL's; CI's Linux job runs it")
class Script(unittest.TestCase):
    """wsl_gates.sh with a scratch source repository and a `just` that records where it ran."""

    def setUp(self) -> None:
        self.dir = tempfile.TemporaryDirectory()
        self.addCleanup(self.dir.cleanup)
        base = Path(self.dir.name)
        self.home, self.source = base / "home", base / "source"
        (self.home / ".cargo").mkdir(parents=True)
        (self.home / ".cargo" / "env").write_text("", encoding="utf-8")
        (self.home / "bin").mkdir()
        just = self.home / "bin" / "just"
        just.write_text('#!/bin/bash\ngit rev-parse HEAD > "$HOME/just_ran_at"\n'
                        'exit "${FAKE_CODE:-0}"\n', encoding="utf-8")
        just.chmod(0o755)
        self.source.mkdir()
        git(self.source, "init", "-q", "-b", "main")
        for n in (1, 2):
            (self.source / "f.txt").write_text(f"{n}\n", encoding="utf-8")
            git(self.source, "add", "-A")
            git(self.source, "-c", "user.name=t", "-c", "user.email=t@example.invalid",
                "commit", "-q", "-m", f"c{n}")
        self.first, self.second = git(self.source, "rev-parse", "HEAD~1"), git(self.source, "rev-parse", "HEAD")

    def run_script(self, commit: str, code: int = 0) -> subprocess.CompletedProcess[str]:
        env = {**os.environ, "HOME": str(self.home), "FAKE_CODE": str(code)}
        return subprocess.run(["bash", str(wsl_gates.SCRIPT), str(self.source / ".git"), commit],
                              capture_output=True, text=True, env=env)

    def test_the_gates_run_on_the_commit_in_the_build_user_s_clone(self) -> None:
        run = self.run_script(self.first)
        self.assertEqual(run.returncode, 0, run.stdout + run.stderr)
        self.assertEqual((self.home / "just_ran_at").read_text().strip(), self.first)
        self.assertEqual(git(self.home / "gates" / "utw", "rev-parse", "HEAD"), self.first)
        self.assertIn("gates-wsl: exit 0 after", run.stdout)

    def test_a_second_run_reuses_the_clone_on_a_newer_commit(self) -> None:
        self.run_script(self.first)
        (self.home / "gates" / "utw" / "kept").write_text("", encoding="utf-8")
        run = self.run_script(self.second)
        self.assertEqual(run.returncode, 0, run.stdout + run.stderr)
        self.assertEqual((self.home / "just_ran_at").read_text().strip(), self.second)
        self.assertTrue((self.home / "gates" / "utw" / "kept").exists(), "the clone was kept")

    def test_the_gates_exit_code_is_the_script_s(self) -> None:
        run = self.run_script(self.first, code=3)
        self.assertEqual(run.returncode, 3, run.stdout + run.stderr)
        self.assertIn("gates-wsl: exit 3 after", run.stdout)


if __name__ == "__main__":
    unittest.main()
