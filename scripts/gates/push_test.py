"""Tests of scripts/gates/push.py, in a temporary repository with a bare one as its origin;
`just test` runs them."""

import contextlib
import io
import os
import subprocess
import tempfile
import unittest
from pathlib import Path
from unittest import mock

import push


def git(repo: Path, *args: str, date: str | None = None) -> str:
    env = None
    if date:
        env = {**os.environ, "GIT_AUTHOR_DATE": date, "GIT_COMMITTER_DATE": date}
    return subprocess.run(["git", "-c", "user.name=t", "-c", "user.email=t@example.invalid",
                           "-c", "commit.gpgsign=false", *args], cwd=repo, check=True,
                          capture_output=True, text=True, env=env).stdout.strip()


class Push(unittest.TestCase):
    def setUp(self) -> None:
        folder = tempfile.TemporaryDirectory()
        self.addCleanup(folder.cleanup)
        self.origin = Path(folder.name) / "origin.git"
        self.repo = Path(folder.name) / "repo"
        self.origin.mkdir()
        self.repo.mkdir()
        git(self.origin, "init", "-q", "--bare", "-b", "main")
        git(self.repo, "init", "-q", "-b", "main")
        git(self.repo, "remote", "add", "origin", str(self.origin))
        self.first = self.commit("first", "09:00")
        git(self.repo, "push", "-q", "origin", "main")

    def commit(self, text: str, time: str) -> str:
        """A commit of `text` made at `time` on 2026-12-12, in UTC; returns its hash."""
        (self.repo / "f.txt").write_text(f"{text}\n", encoding="utf-8")
        git(self.repo, "add", "-A")
        git(self.repo, "commit", "-q", "-m", text, date=f"2026-12-12T{time}:00+0000")
        return git(self.repo, "rev-parse", "HEAD")

    def passed(self, sha: str) -> None:
        git(self.repo, "update-ref", push.PASSED, sha)

    def origin_main(self) -> str:
        return git(self.origin, "rev-parse", "main")

    def run_push(self, *flags: str):
        """`push.main` with `flags` in the temporary repository: its exit code (a refusal's
        message) and what it printed."""
        printed = io.StringIO()
        with mock.patch.object(push, "ROOT", self.repo), contextlib.redirect_stdout(printed):
            try:
                code = push.main(["push.py", *flags])
            except SystemExit as stop:
                code = stop.code
        return code, printed.getvalue()

    def test_it_sends_the_commit_the_pipeline_passed_and_no_later_one(self) -> None:
        second = self.commit("second", "10:00")
        self.commit("third", "11:00")
        self.passed(second)
        code, printed = self.run_push()
        self.assertEqual(code, 0)
        self.assertEqual(self.origin_main(), second)
        self.assertIn(f"pushing to origin's main, up to {second[:8]}, 1 commit:", printed)
        short = git(self.repo, "rev-parse", "--short", second)
        self.assertIn(f"{short} 2026-12-12 10:00 second", printed)
        self.assertNotIn("third", printed)

    def test_before_sends_mains_newest_own_commit_made_before_the_time(self) -> None:
        """A branch's commit made between main's and the time is not main's own: it goes with
        its merge, made after the time."""
        second = self.commit("second", "10:00")
        git(self.repo, "checkout", "-q", "-b", "side")
        self.commit("side", "10:20")
        git(self.repo, "checkout", "-q", "main")
        git(self.repo, "merge", "-q", "--no-ff", "-m", "merge", "side", date="2026-12-12T11:00:00+0000")
        self.passed(git(self.repo, "rev-parse", "HEAD"))
        code, _ = self.run_push("--before", "2026-12-12 10:30 +0000")
        self.assertEqual(code, 0)
        self.assertEqual(self.origin_main(), second)

    def test_before_a_time_past_the_passed_commit_sends_that_commit_and_no_later_one(self) -> None:
        second = self.commit("second", "10:00")
        self.commit("third", "11:00")
        self.passed(second)
        code, _ = self.run_push("--before", "2026-12-12 12:00 +0000")
        self.assertEqual(code, 0)
        self.assertEqual(self.origin_main(), second)

    def test_a_merge_sent_lists_its_branchs_commits(self) -> None:
        git(self.repo, "checkout", "-q", "-b", "side")
        self.commit("side", "10:20")
        git(self.repo, "checkout", "-q", "main")
        git(self.repo, "merge", "-q", "--no-ff", "-m", "merge", "side", date="2026-12-12T11:00:00+0000")
        merge = git(self.repo, "rev-parse", "HEAD")
        self.passed(merge)
        code, printed = self.run_push()
        self.assertEqual(code, 0)
        self.assertEqual(self.origin_main(), merge)
        self.assertIn(f"up to {merge[:8]}, 2 commits:", printed)
        self.assertIn("2026-12-12 10:20 side", printed)

    def test_before_a_time_with_no_commit_is_refused(self) -> None:
        self.passed(self.commit("second", "10:00"))
        code, _ = self.run_push("--before", "2026-12-12 08:00 +0000")
        self.assertIn("no commit on main", code)
        self.assertEqual(self.origin_main(), self.first)

    def test_no_pipeline_pass_is_refused(self) -> None:
        self.commit("second", "10:00")
        code, _ = self.run_push()
        self.assertIn("no commit has passed a whole pipeline run yet", code)
        self.assertEqual(self.origin_main(), self.first)

    def test_a_commit_off_main_is_refused(self) -> None:
        git(self.repo, "checkout", "-q", "-b", "other")
        other = self.commit("other", "10:00")
        git(self.repo, "checkout", "-q", "main")
        self.passed(other)
        code, _ = self.run_push()
        self.assertIn("is not in main's history", code)
        self.assertEqual(self.origin_main(), self.first)

    def test_a_remote_main_moved_elsewhere_is_refused(self) -> None:
        git(self.repo, "checkout", "-q", "-b", "elsewhere")
        elsewhere = self.commit("elsewhere", "10:00")
        git(self.repo, "push", "-q", "origin", "elsewhere:main")
        git(self.repo, "checkout", "-q", "main")
        self.passed(self.commit("second", "10:30"))
        code, _ = self.run_push()
        self.assertIn("not a fast-forward", code)
        self.assertEqual(self.origin_main(), elsewhere)

    def test_a_commit_origin_has_already_is_nothing_to_push(self) -> None:
        self.passed(self.first)
        code, printed = self.run_push()
        self.assertEqual(code, 0)
        self.assertIn("nothing to push", printed)

    def test_a_flag_without_its_time_or_an_unknown_one_is_a_usage_error(self) -> None:
        self.passed(self.commit("second", "10:00"))
        for flags in (["--before"], ["--before", ""], ["--now"], ["--before", "x", "y"]):
            with self.subTest(flags=flags):
                code, _ = self.run_push(*flags)
                self.assertEqual(code, push.USAGE)
                self.assertEqual(self.origin_main(), self.first)


if __name__ == "__main__":
    unittest.main()
