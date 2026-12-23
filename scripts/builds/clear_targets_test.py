"""Tests of `clear_targets`: the worktrees it clears and the ones it refuses."""
import os
import shutil
import subprocess
import sys
import tempfile
import unittest
from pathlib import Path

SCRIPT = Path(__file__).resolve().with_name("clear_targets.py")

# A commit needs an identity; the scratch repositories may not inherit one.
GIT_ENV = {
    "GIT_AUTHOR_NAME": "utw test",
    "GIT_AUTHOR_EMAIL": "utw@test",
    "GIT_COMMITTER_NAME": "utw test",
    "GIT_COMMITTER_EMAIL": "utw@test",
}


def git(*args: str, cwd: Path) -> None:
    subprocess.run(["git", *args], cwd=cwd, capture_output=True, text=True, timeout=120,
                   env={**os.environ, **GIT_ENV}, check=True)


class ClearTargets(unittest.TestCase):
    """The script finds its repository and temp folder from its own path, so each test runs a
    copy of it beside a scratch `4cc-studio` repository and its `4cc-studio-temp` worktrees."""

    def setUp(self):
        self.tmp = tempfile.TemporaryDirectory(ignore_cleanup_errors=True)
        # The first cleanup registered runs last: after a test's workers are ended.
        self.addCleanup(self.tmp.cleanup)
        self.scratch = Path(self.tmp.name).resolve()
        self.repo = self.scratch / "4cc-studio"
        self.temp = self.scratch / "4cc-studio-temp"
        self.script = self.repo / "scripts" / "builds" / SCRIPT.name
        self.script.parent.mkdir(parents=True)
        shutil.copy(SCRIPT, self.script)
        (self.repo / ".gitignore").write_text("target/\n", encoding="utf-8")
        git("init", "-b", "main", cwd=self.repo)
        git("add", ".gitignore", cwd=self.repo)
        git("commit", "-m", "init", cwd=self.repo)

    def under_scratch(self, *paths: Path) -> None:
        """Fails unless every path resolves under the scratch folder: a copy or lookup that
        did not take would point the script at the real worktrees."""
        for path in paths:
            self.assertTrue(Path(path).resolve().is_relative_to(self.scratch), path)

    def worktree(self, name: str) -> Path:
        """A clean worktree `<temp>/<name>` at main's HEAD, holding `target/debug/x` and
        `target/dist/y`."""
        tree = self.temp / name
        git("worktree", "add", "--detach", str(tree), "main", cwd=self.repo)
        (tree / "target" / "debug").mkdir(parents=True)
        (tree / "target" / "debug" / "x").write_bytes(b"x")
        (tree / "target" / "dist").mkdir()
        (tree / "target" / "dist" / "y").write_bytes(b"y")
        return tree

    def run_script(self, *names: str) -> subprocess.CompletedProcess:
        """The copied script on the named worktrees; fails first if any path it can reach is
        not under the scratch folder."""
        self.under_scratch(self.script, self.repo, self.temp,
                           *[self.temp / name for name in names])
        return subprocess.run([sys.executable, str(self.script), *names], check=False, cwd=self.repo,
                              capture_output=True, text=True, timeout=120,
                              env={**os.environ, **GIT_ENV})

    def test_a_clean_merged_worktree_is_cleared_but_its_dist(self):
        tree = self.worktree("sk_clean")
        out = self.run_script("sk_clean")
        self.assertEqual(out.returncode, 0, out.stdout + out.stderr)
        self.assertFalse((tree / "target" / "debug" / "x").exists())
        self.assertTrue((tree / "target" / "dist" / "y").exists())

    def test_a_dirty_worktree_is_refused_and_a_clean_one_still_cleared(self):
        dirty = self.worktree("sk_dirty")
        (dirty / "stray.txt").write_text("x", encoding="utf-8")
        clean = self.worktree("sk_clean")
        out = self.run_script("sk_dirty", "sk_clean")
        self.assertEqual(out.returncode, 1, out.stdout + out.stderr)
        self.assertIn("sk_dirty", out.stdout)
        self.assertIn("uncommitted changes", out.stdout)
        self.assertTrue((dirty / "target" / "debug" / "x").exists())
        self.assertFalse((clean / "target" / "debug" / "x").exists())

    def test_a_worktree_a_process_works_in_is_refused_and_a_clean_one_still_cleared(self):
        # A run that has not edited yet: its tree is clean and on main, and nothing runs
        # from its target, but its processes work in the tree, here in a folder under it
        # (cargo runs a crate's tests in the crate's folder). The busy tree's name extends
        # the clean one's, which a process in the busy tree must not make busy.
        busy = self.worktree("sk_cleanbusy")
        clean = self.worktree("sk_clean")
        (busy / "crates").mkdir()
        worker = subprocess.Popen([sys.executable, "-c", "import time; time.sleep(600)"],
                                  cwd=busy / "crates")
        self.addCleanup(worker.wait, timeout=120)
        self.addCleanup(worker.kill)
        out = self.run_script("sk_cleanbusy", "sk_clean")
        self.assertEqual(out.returncode, 1, out.stdout + out.stderr)
        self.assertIn(f"sk_cleanbusy: processes [{worker.pid}] work in it", out.stdout)
        self.assertNotIn("sk_clean:", out.stdout)
        self.assertTrue((busy / "target" / "debug" / "x").exists())
        self.assertFalse((clean / "target" / "debug" / "x").exists())

    def test_a_worktree_whose_head_is_not_in_main_is_refused(self):
        tree = self.worktree("sk_ahead")
        git("checkout", "-b", "own", cwd=tree)
        (tree / "new.txt").write_text("x", encoding="utf-8")
        git("add", "new.txt", cwd=tree)
        git("commit", "-m", "ahead", cwd=tree)
        out = self.run_script("sk_ahead")
        self.assertEqual(out.returncode, 1, out.stdout + out.stderr)
        self.assertIn("is in neither", out.stdout)
        self.assertTrue((tree / "target" / "debug" / "x").exists())

    def test_a_dry_run_names_what_it_would_remove_and_removes_nothing(self):
        tree = self.worktree("sk_clean")
        out = self.run_script("--dry-run", "sk_clean")
        self.assertEqual(out.returncode, 0, out.stdout + out.stderr)
        self.assertIn("would remove", out.stdout)
        self.assertIn("sk_clean", out.stdout)
        self.assertTrue((tree / "target" / "debug" / "x").exists())

    def test_a_misspelled_option_stops_the_script_and_removes_nothing(self):
        tree = self.worktree("sk_clean")
        out = self.run_script("sk_clean", "--dryrun")
        self.assertNotEqual(out.returncode, 0)
        self.assertIn("unrecognized arguments: --dryrun", out.stderr)
        self.assertTrue((tree / "target" / "debug" / "x").exists())

    def test_a_name_outside_the_worktree_patterns_is_refused(self):
        tree = self.worktree("other")
        out = self.run_script("other")
        self.assertNotEqual(out.returncode, 0)
        self.assertIn("other", out.stderr)
        self.assertTrue((tree / "target" / "debug" / "x").exists())


if __name__ == "__main__":
    unittest.main()
