"""Tests of scripts/gates/pipeline.py; `just test` runs them."""

import contextlib
import subprocess
import tempfile
import unittest
from pathlib import Path
from unittest import mock

import pipeline

HEAD = "0123456789abcdef"


class Main(unittest.TestCase):
    def setUp(self) -> None:
        folder = tempfile.TemporaryDirectory()
        self.addCleanup(folder.cleanup)
        self.gate = Path(folder.name) / "gate"
        (self.gate / ".git").mkdir(parents=True)
        self.marker = self.gate / ".tmp" / "pipeline.running"

    def run_main(self, flags: list[str], fail: str | None = None, refusal: str | None = None):
        """`main` with `flags`, every command a stand-in: the one whose words start with
        `fail` exits 1. Returns its exit code (a refusal's message as a SystemExit's), the
        commands run, and what it printed."""
        commands = []

        def run(command, **kwargs):
            commands.append(command)
            code = 1 if fail and " ".join(command).startswith(fail) else 0
            return subprocess.CompletedProcess(command, code)

        def git(where, *args):
            commands.append(["git", *args])
            return HEAD if args == ("rev-parse", "HEAD") else ""

        with (
            mock.patch.object(pipeline, "GATE", self.gate),
            mock.patch.object(pipeline, "MARKER", self.marker),
            mock.patch.object(pipeline.subprocess, "run", run),
            mock.patch.object(pipeline, "git", git),
            mock.patch.object(pipeline.mutants, "remote_host", return_value="bonfire") as host,
            mock.patch.object(pipeline.mutants, "remote_refusal", return_value=refusal),
            mock.patch.object(pipeline.mutants, "run_lock", lambda _: contextlib.nullcontext()),
            mock.patch("sys.stdout") as out,
        ):
            try:
                code = pipeline.main(["pipeline.py", *flags])
            except SystemExit as stop:
                code = stop.code
        printed = "".join(c.args[0] for c in out.write.call_args_list)
        self.host = host
        return code, commands, printed

    def steps(self, commands):
        """The commands run in the gate, after its checkout."""
        return [c for c in commands if c[0] == "just"]

    WSL_START = ["wsl.exe", "-d", pipeline.DISTRO, "-u", pipeline.BUILD_USER, "--", "true"]

    def test_the_linux_gates_run_in_wsl_on_the_commit_gated_after_the_checkpoint(self) -> None:
        code, commands, printed = self.run_main([])
        self.assertEqual(code, 0)
        self.assertEqual(self.steps(commands), [["just", "checkpoint"], ["just", "gates-wsl", HEAD]])
        self.assertLess(commands.index(self.WSL_START), commands.index(["just", "checkpoint"]))
        self.host.assert_not_called()
        self.assertIn("passed the checkpoint and the Linux gates", printed)
        self.assertFalse(self.marker.exists())

    def test_a_vm_that_will_not_start_is_refused_before_the_checkpoint(self) -> None:
        code, commands, _ = self.run_main([], fail="wsl.exe")
        self.assertIn("--remote", code)
        self.assertEqual(commands[-1], self.WSL_START)
        self.assertEqual(self.steps(commands), [])
        self.assertFalse(self.marker.exists())

    def test_remote_runs_the_linux_gates_on_the_vps_and_starts_no_vm(self) -> None:
        code, commands, printed = self.run_main(["--remote"])
        self.assertEqual(code, 0)
        self.assertEqual(self.steps(commands), [["just", "checkpoint"], ["just", "gates-remote"]])
        self.assertNotIn(self.WSL_START, commands)
        self.host.assert_called_once()
        self.assertIn("passed the checkpoint and the Linux gates", printed)

    def test_remote_refuses_a_busy_remote_before_the_checkpoint(self) -> None:
        code, commands, _ = self.run_main(["--remote"], refusal="the gates run there")
        self.assertIn("the gates run there", code)
        self.assertEqual(self.steps(commands), [])
        self.assertFalse(self.marker.exists())

    def test_local_runs_the_checkpoint_alone_and_says_the_linux_gates_are_owed(self) -> None:
        code, commands, printed = self.run_main(["--local"])
        self.assertEqual(code, 0)
        self.assertEqual(self.steps(commands), [["just", "checkpoint"]])
        self.assertNotIn(self.WSL_START, commands)
        self.host.assert_not_called()
        self.assertIn("the Linux gates are still owed", printed)

    def test_a_failed_checkpoint_runs_no_linux_gates_and_keeps_its_code(self) -> None:
        code, commands, printed = self.run_main([], fail="just checkpoint")
        self.assertEqual(code, 1)
        self.assertEqual(self.steps(commands), [["just", "checkpoint"]])
        self.assertIn("`just checkpoint` failed", printed)
        self.assertFalse(self.marker.exists())

    def test_failed_linux_gates_keep_their_code(self) -> None:
        code, _, printed = self.run_main([], fail="just gates-wsl")
        self.assertEqual(code, 1)
        self.assertIn(f"`just gates-wsl {HEAD}` failed", printed)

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
