"""Tests of scripts/gates/pipeline.py; `just test` runs them."""

import contextlib
import io
import subprocess
import tempfile
import unittest
from pathlib import Path
from unittest import mock

import pipeline

HEAD = "0123456789abcdef"
GATES_OUTPUT = "running `just gates` on bonfire\ntest x ... ✕ failed\n".encode()


class Main(unittest.TestCase):
    def setUp(self) -> None:
        folder = tempfile.TemporaryDirectory()
        self.addCleanup(folder.cleanup)
        self.gate = Path(folder.name) / "gate"
        (self.gate / ".git").mkdir(parents=True)
        self.marker = self.gate / ".tmp" / "pipeline.running"
        self.waiting = Path(folder.name) / "main" / ".tmp" / "pipeline.waiting"
        self.waiting.parent.mkdir(parents=True)

    def run_main(self, flags: list[str], fail: str | None = None, refusal: str | None = None,
                 status: str = ""):
        """`main` with `flags`, every command a stand-in: the one whose words start with
        `fail` exits 1, and the gate's `git status` prints `status`. Returns its exit code (a
        refusal's message as a SystemExit's), the commands run, and what it printed. Each
        step's folder goes to `self.cwd`, each git call's to `self.where`, whether the marker
        stood during each step to `self.marked`, whether the remote lock was held when the
        refusal was asked to `self.locked_at_refusal`, and the refusal's `lane_shard` to
        `self.lane_shard`."""
        commands = []
        self.cwd, self.where, self.marked = {}, {}, []
        # Per step: the file its environment names to free its slot, and whether the
        # waiting file stood when it started.
        self.names, self.freed = {}, {}
        held = []

        def run(command, **kwargs):
            commands.append(command)
            self.cwd[" ".join(command)] = kwargs.get("cwd")
            if command[0] == "just":
                self.marked.append(self.marker.exists())
                env = kwargs.get("env") or {}
                self.names[" ".join(command)] = env.get("STUDIO_PIPELINE_WAITING")
                self.freed[" ".join(command)] = self.waiting.exists()
            code = 1 if fail and " ".join(command).startswith(fail) else 0
            return subprocess.CompletedProcess(command, code)

        def popen(command, **kwargs):
            """A process started as `run` records a step, whose wait is recorded as
            `["wait", *command]`, with whether the waiting file stood then in
            `self.freed_at_wait`, and its keywords in `self.popen_kwargs`. Its output holds
            a character cp1252 lacks, as a failing gate's quoted source can."""
            started = run(command, **kwargs)
            self.popen_kwargs = kwargs

            def wait():
                commands.append(["wait", *command])
                self.freed_at_wait = self.waiting.exists()
                return started.returncode

            return mock.Mock(stdout=io.BytesIO(GATES_OUTPUT), wait=wait)

        def git(where, *args):
            commands.append(["git", *args])
            self.where[" ".join(args)] = where
            if args[0] == "status":
                return status
            return HEAD if args == ("rev-parse", "HEAD") else ""

        @contextlib.contextmanager
        def run_lock(name):
            held.append(name)
            try:
                yield
            finally:
                held.remove(name)

        def remote_refusal(host, lane_shard=True):
            self.locked_at_refusal = list(held)
            self.lane_shard = lane_shard
            return refusal

        with (
            mock.patch.object(pipeline, "GATE", self.gate),
            mock.patch.object(pipeline, "MARKER", self.marker),
            mock.patch.object(pipeline, "WAITING", self.waiting),
            mock.patch.object(pipeline.subprocess, "run", run),
            mock.patch.object(pipeline.subprocess, "Popen", popen),
            mock.patch.object(pipeline, "git", git),
            mock.patch.object(pipeline.mutants, "remote_host", return_value="bonfire") as host,
            mock.patch.object(pipeline.mutants, "remote_refusal", remote_refusal),
            mock.patch.object(pipeline.mutants, "run_lock", run_lock),
            mock.patch("sys.stdout") as out,
        ):
            try:
                code = pipeline.main(["pipeline.py", *flags])
            except SystemExit as stop:
                code = stop.code
        printed = "".join(c.args[0] for c in out.write.call_args_list)
        self.relayed = b"".join(c.args[0] for c in out.buffer.write.call_args_list)
        self.host = host
        return code, commands, printed

    def steps(self, commands):
        """The commands run in the gate, after its checkout."""
        return [c for c in commands if c[0] == "just"]

    def assert_passed_moved(self, commands, moved: bool) -> None:
        """`PASSED` moved to the commit gated, in main, after every step, or not moved."""
        update = ["git", "update-ref", pipeline.PASSED, HEAD]
        updates = [c for c in commands if c[:2] == ["git", "update-ref"]]
        self.assertEqual(updates, [update] if moved else [])
        if moved:
            self.assertEqual(self.where[" ".join(update[1:])], pipeline.ROOT)
            last_step = max(i for i, c in enumerate(commands) if c[0] in ("just", "wait"))
            self.assertGreater(commands.index(update), last_step)

    WSL_START = ["wsl.exe", "-d", pipeline.DISTRO, "-u", pipeline.BUILD_USER, "--", "true"]

    def test_the_linux_gates_run_in_wsl_on_the_commit_gated_after_the_checkpoint(self) -> None:
        code, commands, printed = self.run_main([])
        self.assertEqual(code, 0)
        self.assertEqual(self.steps(commands), [["just", "checkpoint"], ["just", "gates-wsl", HEAD]])
        self.assertLess(commands.index(self.WSL_START), commands.index(["just", "checkpoint"]))
        # The commit is main's, the gate is moved to it first, and both steps run there.
        self.assertEqual(self.where["rev-parse HEAD"], pipeline.ROOT)
        self.assertLess(commands.index(["git", "checkout", "-q", "--detach", HEAD]),
                        commands.index(["just", "checkpoint"]))
        self.assertEqual(self.where["checkout -q --detach " + HEAD], self.gate)
        self.assertEqual([self.cwd["just checkpoint"], self.cwd["just gates-wsl " + HEAD]],
                         [self.gate, self.gate])
        self.assertEqual(self.marked, [True, True], "the marker stands while each step runs")
        self.host.assert_not_called()
        self.assertIn("passed the checkpoint and the Linux gates", printed)
        self.assert_passed_moved(commands, True)
        self.assertFalse(self.marker.exists())

    def test_a_run_frees_its_slot_only_once_it_builds_nothing_more_here(self) -> None:
        """Remote and local runs name the waiting file to their checkpoint, whose mutation
        wait creates it, and a remote run waits for its VPS gates with it standing. A WSL run,
        whose gates build here, never does. A killed run's file goes at the start, and every
        run's at its end."""
        self.waiting.touch()
        code, _, _ = self.run_main(["--remote"])
        self.assertEqual(code, 0)
        self.assertEqual(self.names["just checkpoint"], str(self.waiting))
        self.assertEqual(self.freed, {"just checkpoint": False, "just gates-remote": False})
        self.assertTrue(self.freed_at_wait)
        self.assertFalse(self.waiting.exists())

        self.run_main(["--local"])
        self.assertEqual(self.names["just checkpoint"], str(self.waiting))
        self.assertFalse(self.waiting.exists())

        self.run_main([])
        self.assertEqual(self.names, {"just checkpoint": None, "just gates-wsl " + HEAD: None})
        self.assertEqual(self.freed, {"just checkpoint": False, "just gates-wsl " + HEAD: False})
        self.assertFalse(self.waiting.exists())

    def test_the_waiting_file_is_the_one_the_launch_check_reads(self) -> None:
        # `launchcheck.py` (the shared agent configuration) reads `.tmp/pipeline.waiting` in
        # the pipeline's working folder, which is the main tree's root; the tests above patch
        # the path, so this one holds the name both sides use.
        self.assertEqual(pipeline.WAITING, pipeline.ROOT / ".tmp" / "pipeline.waiting")

    def test_a_vm_that_will_not_start_is_refused_before_the_checkpoint(self) -> None:
        code, commands, _ = self.run_main([], fail="wsl.exe")
        self.assertIn("--remote", code)
        self.assertEqual(commands[-1], self.WSL_START)
        self.assertEqual(self.steps(commands), [])
        self.assertFalse(self.marker.exists())

    def test_remote_starts_the_linux_gates_on_the_vps_beside_the_checkpoint(self) -> None:
        """Started first, so their hold on the VPS lane keeps the checkpoint's queued shards
        waiting, and waited for once the checkpoint ends; their output, stderr included,
        reaches the log as the bytes they printed, each line under its prefix."""
        code, commands, printed = self.run_main(["--remote"])
        self.assertEqual(code, 0)
        self.assertEqual(self.steps(commands), [["just", "gates-remote"], ["just", "checkpoint"]])
        self.assertLess(commands.index(["git", "checkout", "-q", "--detach", HEAD]),
                        commands.index(["just", "gates-remote"]))
        self.assertGreater(commands.index(["wait", "just", "gates-remote"]),
                           commands.index(["just", "checkpoint"]))
        self.assertEqual(self.cwd["just gates-remote"], self.gate)
        self.assertEqual(self.marked, [True, True], "the marker stands while each step runs")
        prefix = pipeline.GATES_PREFIX.encode()
        self.assertEqual(self.relayed, b"".join(prefix + line
                                                for line in GATES_OUTPUT.splitlines(keepends=True)))
        self.assertIs(self.popen_kwargs["stdout"], subprocess.PIPE)
        self.assertIs(self.popen_kwargs["stderr"], subprocess.STDOUT)
        self.assertNotIn(self.WSL_START, commands)
        self.host.assert_called_once()
        self.assertEqual(self.locked_at_refusal, [pipeline.mutants.REMOTE_LOCK])
        self.assertIs(self.lane_shard, False, "a running shard is left to `just gates-remote`")
        self.assertIn("passed the checkpoint and the Linux gates", printed)
        self.assert_passed_moved(commands, True)

    def test_a_failed_checkpoint_still_waits_for_the_remote_gates_and_keeps_its_code(self) -> None:
        code, commands, printed = self.run_main(["--remote"], fail="just checkpoint")
        self.assertEqual(code, 1)
        self.assertIn(["wait", "just", "gates-remote"], commands)
        self.assertTrue(self.freed_at_wait, "only the VPS's gates are left, building nothing here")
        self.assertIn("`just checkpoint` failed", printed)
        self.assertNotIn("passed", printed)
        self.assertFalse(self.marker.exists())
        self.assert_passed_moved(commands, False)

    def test_failed_remote_gates_fail_a_run_whose_checkpoint_passed(self) -> None:
        code, commands, printed = self.run_main(["--remote"], fail="just gates-remote")
        self.assertEqual(code, 1)
        self.assertIn(f"`just gates-remote` failed on {HEAD[:8]}", printed)
        self.assertNotIn("passed", printed)
        self.assert_passed_moved(commands, False)

    def test_remote_refuses_a_busy_remote_before_the_checkpoint(self) -> None:
        code, commands, _ = self.run_main(["--remote"], refusal="the gates run there")
        self.assertIn("the gates run there", code)
        self.assertEqual(self.steps(commands), [])
        self.assertFalse(self.marker.exists())

    def test_a_missing_gate_is_refused_and_runs_nothing(self) -> None:
        (self.gate / ".git").rmdir()
        code, commands, _ = self.run_main([])
        self.assertIn("no gate worktree", code)
        self.assertEqual(commands, [])

    def test_a_run_going_is_refused_and_its_marker_left(self) -> None:
        self.marker.parent.mkdir()
        self.marker.write_text("01234567, pid 1\n", encoding="utf-8")
        code, commands, _ = self.run_main([])
        self.assertIn("a pipeline run is going (01234567, pid 1)", code)
        self.assertEqual(commands, [])
        self.assertTrue(self.marker.exists())

    def test_a_gate_not_clean_is_refused_before_wsl_and_any_step(self) -> None:
        code, commands, _ = self.run_main([], status=" M justfile")
        self.assertIn("not clean", code)
        self.assertEqual(commands, [["git", "status", "--porcelain"]])

    def test_local_runs_the_checkpoint_alone_and_says_the_linux_gates_are_owed(self) -> None:
        code, commands, printed = self.run_main(["--local"])
        self.assertEqual(code, 0)
        self.assertEqual(self.steps(commands), [["just", "checkpoint"]])
        self.assertNotIn(self.WSL_START, commands)
        self.host.assert_not_called()
        self.assertIn("the Linux gates are still owed", printed)
        self.assert_passed_moved(commands, False)

    def test_a_failed_checkpoint_runs_no_linux_gates_and_keeps_its_code(self) -> None:
        code, commands, printed = self.run_main([], fail="just checkpoint")
        self.assertEqual(code, 1)
        self.assertEqual(self.steps(commands), [["just", "checkpoint"]])
        self.assert_passed_moved(commands, False)
        self.assertIn("`just checkpoint` failed", printed)
        self.assertFalse(self.marker.exists())

    def test_failed_linux_gates_keep_their_code(self) -> None:
        code, commands, printed = self.run_main([], fail="just gates-wsl")
        self.assertEqual(code, 1)
        self.assertIn(f"`just gates-wsl {HEAD}` failed", printed)
        self.assert_passed_moved(commands, False)

    def test_no_mutants_reaches_the_checkpoint(self) -> None:
        _, commands, _ = self.run_main(["--no-mutants"])
        self.assertEqual(self.steps(commands)[0], ["just", "checkpoint", "--no-mutants"])

    def test_both_hosts_a_flag_twice_or_an_unknown_one_is_a_usage_error_and_runs_nothing(self) -> None:
        for flags in (["--local", "--remote"], ["--remote", "--remote"], ["--wsl"]):
            with self.subTest(flags=flags):
                code, commands, _ = self.run_main(flags)
                self.assertIn("usage", code)
                self.assertEqual(commands, [])


if __name__ == "__main__":
    unittest.main()
