"""Tests of scripts/gates/wsl_gates.py and wsl_gates.sh; `just test` runs them."""

import contextlib
import os
import subprocess
import sys
import tempfile
import unittest
from pathlib import Path
from unittest import mock

import wsl_gates

# On the path `wsl_gates` puts first, so imported after it.
import mutants  # noqa: E402


def git(repo: Path, *args: str) -> str:
    return subprocess.run(["git", *args], cwd=repo, capture_output=True, text=True,
                          check=True).stdout.strip()


class Main(unittest.TestCase):
    def setUp(self) -> None:
        self.dir = tempfile.TemporaryDirectory()
        self.addCleanup(self.dir.cleanup)
        self.driver = Path(self.dir.name) / "driver"
        self.hold = self.driver / f"hold-{wsl_gates.driver.LANE}"

    def run_main(self, args: list[str], status: str = "", code: int = 0,
                 held: str | None = None, raises: Exception | None = None):
        """`main(args)` with git answering `status` for the tree's state and `<hash of X>`
        for revision X, the driver's folder a scratch one (holding the PC lane's hold first,
        reading `held`, when `held` is given) and the mutation run lock a recording lock, so a run
        that took it shows; the wsl.exe call, which raises `raises` when given. What the run
        saw when it started goes to `self.seen`: whether the hold existed and the locks held;
        the hold's text goes to `self.seen_text`."""

        def fake_git(*git_args: str) -> str:
            if git_args[:2] == ("rev-parse", "--path-format=absolute"):
                return "C:/repo/.git"
            self.verified.append(git_args)
            if git_args[0] == "status":
                return status
            return f"<hash of {git_args[-1].removesuffix('^{commit}')}>"

        locks: list[tuple] = []

        @contextlib.contextmanager
        def run_lock(*lock_args):
            locks.append(lock_args)
            try:
                yield
            finally:
                locks.remove(lock_args)

        def fake_run(command, **kwargs):
            self.seen = {"hold": self.hold.exists(), "locks": list(locks)}
            self.seen_text = self.hold.read_text(encoding="utf-8") if self.hold.exists() else None
            if raises is not None:
                raise raises
            return subprocess.CompletedProcess(command, code)

        if held is not None:
            self.driver.mkdir()
            self.hold.write_text(held, encoding="utf-8")
        self.verified, self.seen, self.seen_text = [], None, None
        with (
            mock.patch.object(wsl_gates, "git", fake_git),
            mock.patch.object(wsl_gates, "wsl_path", lambda path: f"<wsl {Path(path).name}>"),
            mock.patch.object(wsl_gates.driver, "DRIVER", self.driver),
            mock.patch.object(mutants, "run_lock", run_lock),
            mock.patch.object(wsl_gates.subprocess, "run", side_effect=fake_run) as run,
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
                          "bash", "<wsl wsl_gates.sh>", "<wsl .git>", "<hash of HEAD>",
                          str(wsl_gates.TRIM_GB)])
        self.assertIn(("rev-parse", "--verify", "HEAD^{commit}"), self.verified)
        self.assertNotIn("uncommitted", printed)

    def test_the_trim_threshold_is_pipeline_s_figure(self) -> None:
        with mock.patch.object(wsl_gates, "TRIM_GB", 12.5):
            _, run, _ = self.run_main([])
        self.assertEqual(run.call_args.args[0][-1], "12.5")

    def test_a_named_commit_s_hash_is_the_one_gated(self) -> None:
        _, run, _ = self.run_main(["sk/branch"])
        self.assertIn(("rev-parse", "--verify", "sk/branch^{commit}"), self.verified)
        self.assertEqual(run.call_args.args[0][-2], "<hash of sk/branch>")

    def test_uncommitted_edits_are_said_to_be_left_out_and_the_run_goes_on(self) -> None:
        _, run, printed = self.run_main([], status=" M justfile")
        self.assertIn("uncommitted edits", printed)
        run.assert_called_once()

    def test_a_failed_run_keeps_its_code_and_adds_nothing(self) -> None:
        code, _, printed = self.run_main([], code=4)
        self.assertEqual(code, 4)
        self.assertEqual(printed, "")

    def test_two_commits_is_a_usage_error_and_runs_nothing(self) -> None:
        code, run, _ = self.run_main(["a", "b"])
        self.assertEqual(code, 2)
        run.assert_not_called()
        self.assertFalse(self.hold.exists(), "no hold made")

    def test_the_run_holds_the_pc_lane_and_frees_it_after_without_waiting_for_its_shard(
            self) -> None:
        code, _, _ = self.run_main([])
        self.assertEqual(code, 0)
        # No run_lock(): this machine's mutation run lock, which a PC shard holds for hours, is not
        # waited for.
        self.assertEqual(self.seen, {"hold": True, "locks": []})
        self.assertFalse(self.hold.exists(), "the hold it made is deleted")

    def test_a_failed_run_deletes_the_hold_it_made(self) -> None:
        self.run_main([], code=4)
        self.assertTrue(self.seen["hold"])
        self.assertFalse(self.hold.exists())

    def test_a_launch_that_raises_leaves_its_error_and_no_hold(self) -> None:
        with self.assertRaises(KeyboardInterrupt):
            self.run_main([], raises=KeyboardInterrupt())
        self.assertTrue(self.seen["hold"])
        self.assertFalse(self.hold.exists())

    def test_the_hold_made_names_the_run_s_process(self) -> None:
        self.run_main([])
        self.assertEqual(self.seen_text, str(os.getpid()))

    def test_a_hold_that_was_there_before_stays(self) -> None:
        # Made by hand (empty), or by a run still going.
        for held in ("", str(os.getpid())):
            with self.subTest(held=held):
                code, _, printed = self.run_main([], held=held)
                self.assertEqual(code, 0)
                self.assertEqual(self.seen, {"hold": True, "locks": []})
                self.assertEqual(self.hold.read_text(encoding="utf-8"), held,
                                 "a hold made before is not the run's to delete")
                self.assertEqual(printed, "")
                self.hold.unlink()
                self.driver.rmdir()

    def test_a_killed_run_s_hold_is_taken_over_and_deleted(self) -> None:
        gone = subprocess.Popen([sys.executable, "-c", ""])
        gone.wait()
        code, _, printed = self.run_main([], held=str(gone.pid))
        self.assertEqual(code, 0)
        self.assertEqual(self.seen_text, str(os.getpid()), "the run holds the lane itself")
        self.assertFalse(self.hold.exists(), "deleted when the run ends")
        self.assertIn(f"process {gone.pid}, which no longer runs", printed)


@unittest.skipIf(sys.platform == "win32", "bash here may be WSL's; CI's Linux job runs it")
class Script(unittest.TestCase):
    """wsl_gates.sh with a scratch source repository, a stand-in venv whose python3 leaves
    a marker, and a `just` that records where it ran, on which commit, and whether the clone's
    lock was free."""

    def setUp(self) -> None:
        self.dir = tempfile.TemporaryDirectory()
        self.addCleanup(self.dir.cleanup)
        base = Path(self.dir.name)
        self.home, self.source = base / "home", base / "source"
        self.clone = self.home / "gates" / "utw"
        (self.home / ".cargo" / "bin").mkdir(parents=True)
        (self.home / ".cargo" / "env").write_text('export PATH="$HOME/.cargo/bin:$PATH"\n',
                                                   encoding="utf-8")
        just = self.home / ".cargo" / "bin" / "just"
        just.write_text('#!/bin/bash\necho "$PWD $(git rev-parse HEAD)" > "$HOME/just_ran"\n'
                        'echo "$*" > "$HOME/just_args"\n'
                        'echo "$TMPDIR" > "$HOME/just_tmp"\n'
                        'flock -n "$HOME/gates/utw.lock" true && echo free > "$HOME/lock" '
                        '|| echo held > "$HOME/lock"\n'
                        'exit "${FAKE_CODE:-0}"\n', encoding="utf-8")
        just.chmod(0o755)
        venv = self.home / "gates" / "venv" / "bin"
        venv.mkdir(parents=True)
        python = venv / "python3"
        python.write_text(f'#!/bin/bash\ntouch "$HOME/venv_ran"\nexec {sys.executable} "$@"\n',
                          encoding="utf-8")
        python.chmod(0o755)
        self.source.mkdir()
        git(self.source, "init", "-q", "-b", "main")
        # The trim's stand-in records its arguments.
        trim = self.source / "scripts" / "builds" / "clear_caches.py"
        trim.parent.mkdir(parents=True)
        trim.write_text("import os, sys\nopen(os.path.expanduser('~/trimmed'), 'w')"
                        ".write(' '.join(sys.argv[1:]))\n", encoding="utf-8")
        self.first = self.commit("1")

    def commit(self, text: str) -> str:
        (self.source / "f.txt").write_text(f"{text}\n", encoding="utf-8")
        git(self.source, "add", "-A")
        git(self.source, "-c", "user.name=t", "-c", "user.email=t@example.invalid",
            "commit", "-q", "-m", text)
        return git(self.source, "rev-parse", "HEAD")

    def run_script(self, commit: str, code: int = 0) -> subprocess.CompletedProcess[str]:
        env = {**os.environ, "HOME": str(self.home), "FAKE_CODE": str(code)}
        return subprocess.run(["bash", str(wsl_gates.SCRIPT), str(self.source / ".git"), commit,
                               "30"], capture_output=True, text=True, env=env)

    def just_ran(self) -> str:
        return (self.home / "just_ran").read_text(encoding="utf-8").strip()

    def test_the_gates_run_on_the_commit_in_the_build_user_s_clone(self) -> None:
        run = self.run_script(self.first)
        self.assertEqual(run.returncode, 0, run.stdout + run.stderr)
        self.assertEqual(self.just_ran(), f"{self.clone} {self.first}")
        self.assertEqual((self.home / "just_args").read_text(encoding="utf-8"), "gates\n")
        self.assertEqual((self.home / "trimmed").read_text(encoding="utf-8"), "--over 30 main")
        self.assertTrue((self.home / "venv_ran").exists(), "the trim ran on the gates venv")
        self.assertEqual((self.home / "lock").read_text(encoding="utf-8"), "held\n")
        self.assertIn("gates-wsl: exit 0 after", run.stdout)

    def test_the_gates_get_their_own_temp_folder_emptied_at_each_start(self) -> None:
        tmp = self.home / "gates" / "tmp"
        tmp.mkdir(parents=True)
        (tmp / "leftover").write_text("", encoding="utf-8")
        run = self.run_script(self.first)
        self.assertEqual(run.returncode, 0, run.stdout + run.stderr)
        self.assertEqual((self.home / "just_tmp").read_text(encoding="utf-8"), f"{tmp}\n")
        self.assertTrue(tmp.is_dir())
        self.assertFalse((tmp / "leftover").exists(), "an earlier run's leftover is gone")

    def test_a_failed_trim_is_said_and_the_gates_still_run(self) -> None:
        trim = self.source / "scripts" / "builds" / "clear_caches.py"
        trim.write_text("raise SystemExit(1)\n", encoding="utf-8")
        commit = self.commit("2")
        run = self.run_script(commit)
        self.assertEqual(run.returncode, 0, run.stdout + run.stderr)
        self.assertIn("the trim of target/ failed", run.stdout)
        self.assertEqual(self.just_ran(), f"{self.clone} {commit}")

    def test_a_second_run_fetches_a_newer_commit_and_keeps_only_target(self) -> None:
        self.run_script(self.first)
        (self.clone / "target").mkdir()
        (self.clone / "target" / "kept").write_text("", encoding="utf-8")
        (self.clone / "stray.rs").write_text("", encoding="utf-8")
        (self.clone / "f.txt").write_text("changed\n", encoding="utf-8")
        second = self.commit("2")
        run = self.run_script(second)
        self.assertEqual(run.returncode, 0, run.stdout + run.stderr)
        self.assertEqual(self.just_ran(), f"{self.clone} {second}")
        self.assertTrue((self.clone / "target" / "kept").exists(), "target/ was kept")
        self.assertFalse((self.clone / "stray.rs").exists(), "a leftover was removed")
        self.assertEqual((self.clone / "f.txt").read_text(encoding="utf-8"), "2\n")

    def test_a_commit_only_a_checkpoint_ref_holds_is_gated(self) -> None:
        # The clone first: a local clone copies every object, reachable or not, where a fetch
        # into it brings only what the refs it fetches reach.
        self.run_script(self.first)
        amended = self.commit("2")
        git(self.source, "update-ref", "refs/checkpoints/gated", amended)
        git(self.source, "update-ref", "refs/heads/main", self.first)
        run = self.run_script(amended)
        self.assertEqual(run.returncode, 0, run.stdout + run.stderr)
        self.assertEqual(self.just_ran(), f"{self.clone} {amended}")

    def test_a_changed_tracked_file_is_reset_on_the_same_commit(self) -> None:
        self.run_script(self.first)
        (self.clone / "f.txt").write_text("changed\n", encoding="utf-8")
        run = self.run_script(self.first)
        self.assertEqual(run.returncode, 0, run.stdout + run.stderr)
        self.assertEqual((self.clone / "f.txt").read_text(encoding="utf-8"), "1\n")

    def test_the_gates_exit_code_is_the_script_s(self) -> None:
        run = self.run_script(self.first, code=3)
        self.assertEqual(run.returncode, 3, run.stdout + run.stderr)
        self.assertIn("gates-wsl: exit 3 after", run.stdout)

    def test_a_run_while_another_holds_the_clone_is_refused(self) -> None:
        import fcntl  # Linux alone, like this class

        self.clone.parent.mkdir(parents=True, exist_ok=True)
        with open(f"{self.clone}.lock", "w") as held:
            fcntl.flock(held, fcntl.LOCK_EX | fcntl.LOCK_NB)
            run = self.run_script(self.first)
        self.assertEqual(run.returncode, 2, run.stdout + run.stderr)
        self.assertIn("another run holds", run.stdout)
        self.assertFalse(self.clone.exists(), "refused before the clone")
        self.assertFalse((self.home / "just_ran").exists())
        self.assertFalse((self.home / "gates" / "tmp").exists(),
                         "the temp folder is emptied only under the lock")

    def test_no_setup_exits_2_naming_it_before_any_gate(self) -> None:
        for missing in (self.home / "gates" / "venv" / "bin" / "python3",
                        self.home / ".cargo" / "bin" / "just", self.home / ".cargo" / "env"):
            with self.subTest(missing=missing.name):
                (self.home / "just_ran").unlink(missing_ok=True)
                missing.rename(missing.with_name(missing.name + ".gone"))
                try:
                    run = self.run_script(self.first)
                finally:
                    missing.with_name(missing.name + ".gone").rename(missing)
                self.assertEqual(run.returncode, 2, run.stdout + run.stderr)
                self.assertIn("scripts/release/wsl/setup.sh", run.stdout)
                self.assertFalse((self.home / "just_ran").exists())


if __name__ == "__main__":
    unittest.main()
