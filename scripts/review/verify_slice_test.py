"""Tests of `verify_slice`: the commands it runs, and how a failed step shows."""
import contextlib
import importlib.util
import io
import subprocess
import tempfile
import unittest
from pathlib import Path
from unittest import mock

SCRIPT = Path(__file__).resolve().with_name("verify_slice.py")
spec = importlib.util.spec_from_file_location("verify_slice", SCRIPT)
verify_slice = importlib.util.module_from_spec(spec)
spec.loader.exec_module(verify_slice)


class FakeRunner:
    """Stands in for `subprocess.run`: records each call and answers with the exit code
    `codes` gives the step's first two words joined by a space (0 when absent) and `lines`
    lines of output."""

    def __init__(self, codes=None, lines=3):
        self.codes = codes or {}
        self.lines = lines
        self.calls = []

    def __call__(self, command, **kwargs):
        self.calls.append((command, kwargs))
        key = " ".join(command[:2])
        output = "".join(f"{key} line {n}\n" for n in range(self.lines))
        return subprocess.CompletedProcess(command, self.codes.get(key, 0), stdout=output)


def run(runner, packages=("team_compiler",), perturb=None):
    out = io.StringIO()
    with contextlib.redirect_stdout(out):
        code = verify_slice.run("wt", list(packages), perturb, runner=runner)
    return code, out.getvalue()


class VerifySlice(unittest.TestCase):
    def test_the_commands_stage_then_check_each_package_then_each_gate(self):
        runner = FakeRunner()
        run(runner, ("team_compiler", "dds_convert"))
        self.assertEqual(
            [command for command, _ in runner.calls],
            [["git", "add", "-A"],
             ["cargo", "test", "-p", "team_compiler", "--no-fail-fast"],
             ["cargo", "test", "-p", "dds_convert", "--no-fail-fast"],
             ["cargo", "clippy", "-p", "team_compiler", "--all-targets", "--", "-D", "warnings"],
             ["cargo", "clippy", "-p", "dds_convert", "--all-targets", "--", "-D", "warnings"],
             ["cargo", "fmt", "--all", "--", "--check"],
             ["just", "line-endings"], ["just", "doc-pointers"], ["just", "changelog"],
             ["just", "comment-refs"], ["just", "colour-literals"], ["just", "corner-radius"],
             ["just", "wait-bounds"], ["just", "draft-save-layout"], ["just", "acceptance"]])

    def test_every_step_runs_in_the_worktree_at_four_jobs_with_its_output_merged(self):
        runner = FakeRunner()
        with mock.patch.dict(verify_slice.os.environ, {"CARGO_TARGET_DIR": "elsewhere"}):
            run(runner)
        for _, kwargs in runner.calls:
            self.assertEqual(kwargs["cwd"], "wt")
            self.assertEqual(kwargs["env"]["CARGO_BUILD_JOBS"], "4")
            self.assertNotIn("CARGO_TARGET_DIR", kwargs["env"])
            self.assertIs(kwargs["stdout"], subprocess.PIPE)
            self.assertIs(kwargs["stderr"], subprocess.STDOUT)
            self.assertEqual((kwargs["encoding"], kwargs["errors"]), ("utf-8", "replace"))

    def test_a_failed_step_is_named_and_the_later_ones_still_run(self):
        runner = FakeRunner(codes={"cargo clippy": 101, "just line-endings": 1})
        code, out = run(runner)
        self.assertEqual(code, 1)
        self.assertEqual(len(runner.calls), 13)
        self.assertIn("clippy team_compiler exit 101", out)
        self.assertTrue(out.rstrip().endswith("failed: clippy team_compiler, line-endings"), out)

    def test_all_steps_passing_exits_0(self):
        code, out = run(FakeRunner())
        self.assertEqual(code, 0)
        self.assertTrue(out.rstrip().endswith("all steps passed"), out)

    def test_only_a_steps_last_lines_are_printed(self):
        _, out = run(FakeRunner(lines=verify_slice.TAIL + 2))
        self.assertNotIn("cargo test line 1\n", out)
        self.assertIn("cargo test line 2\n", out)
        self.assertIn(f"cargo test line {verify_slice.TAIL + 1}\n", out)

    def test_a_result_line_above_the_tail_is_printed_too(self):
        class CargoTestRunner(FakeRunner):
            def __call__(self, command, **kwargs):
                filler = "".join(f"noise {n}\n" for n in range(verify_slice.TAIL))
                output = ("running 382 tests\n"
                          "test result: ok. 382 passed; 0 failed\n" + filler
                          + "test result: ok. 3 passed; 0 failed\n")
                return subprocess.CompletedProcess(command, 0, stdout=output)

        _, out = run(CargoTestRunner())
        # Once per step: the fake answers every step with the same output.
        steps = len(verify_slice.steps(["team_compiler"]))
        self.assertEqual(out.count("test result: ok. 382 passed; 0 failed\n"), steps, out)
        self.assertIn("test result: ok. 3 passed; 0 failed\n", out)
        self.assertNotIn("running 382 tests", out)

    def test_a_failed_tests_name_and_message_above_the_tail_are_printed(self):
        def failures(test, result):
            return (f"failures:\n\n---- {test} stdout ----\n\nthread '{test}' panicked at src/view.rs:9:5:\nleft: 1\n\n"
                    f"failures:\n    {test}\n\ntest result: FAILED. {result}\n")

        unit, cli = failures("view::a_row", "381 passed; 1 failed"), failures("cli::a_save", "70 passed; 1 failed")

        class FailingRunner(FakeRunner):
            def __call__(self, command, **kwargs):
                filler = "".join(f"noise {n}\n" for n in range(verify_slice.TAIL + 1))
                output = "test view::a_row ... FAILED\n\n" + unit + "running 71 tests\n" + cli + filler
                return subprocess.CompletedProcess(command, 101, stdout=output)

        _, out = run(FailingRunner())
        self.assertIn(unit + cli + "noise 1\n", out)
        self.assertNotIn("noise 0", out)

    def test_a_failed_step_fails_the_command(self):
        log = io.TextIOWrapper(io.BytesIO(), encoding="utf-8")
        with tempfile.TemporaryDirectory() as tmp, contextlib.redirect_stdout(log):
            code = verify_slice.main([tmp, "team_compiler"],
                                     runner=FakeRunner(codes={"cargo clippy": 101}))
        self.assertEqual(code, 1)

    def test_a_steps_box_drawing_reaches_a_code_page_log(self):
        class BoxRunner(FakeRunner):
            def __call__(self, command, **kwargs):
                return subprocess.CompletedProcess(command, 0, stdout="── Summary\n")

        log = io.TextIOWrapper(io.BytesIO(), encoding="cp1252")
        with tempfile.TemporaryDirectory() as tmp, contextlib.redirect_stdout(log):
            code = verify_slice.main([tmp, "team_compiler"], runner=BoxRunner())
            log.flush()
            written = log.buffer.getvalue().decode("utf-8")
        self.assertEqual(code, 0)
        self.assertIn("── Summary", written)

    def test_the_wrong_versions_run_last_and_each_ones_line_is_printed(self):
        reds = [f"RED   version {n}: assertion failed" for n in range(verify_slice.TAIL + 5)]

        class ListRunner(FakeRunner):
            def __call__(self, command, **kwargs):
                result = super().__call__(command, **kwargs)
                if "perturb_check" in command:
                    result = subprocess.CompletedProcess(command, 1, stdout="\n".join(reds))
                return result

        runner = ListRunner()
        code, out = run(runner, perturb="C:/lists/slice.py")
        self.assertEqual(runner.calls[-1][0][-2:], ["perturb_check", "C:/lists/slice.py"])
        self.assertEqual([line for line in out.splitlines() if line.startswith("RED")], reds)
        self.assertEqual(code, 1)
        self.assertTrue(out.rstrip().endswith("failed: wrong versions"), out)

    def test_the_list_is_found_from_the_folder_the_command_was_typed_in(self):
        runner = FakeRunner()
        with tempfile.TemporaryDirectory() as tmp:
            listed = Path(tmp).resolve() / "slice.py"
            listed.write_text("", encoding="utf-8")
            log = io.TextIOWrapper(io.BytesIO(), encoding="utf-8")
            with contextlib.chdir(tmp), contextlib.redirect_stdout(log):
                code = verify_slice.main([".", "team_compiler", "--perturb", "slice.py"], runner=runner)
        self.assertEqual(code, 0)
        self.assertEqual(Path(runner.calls[-1][0][-1]).resolve(), listed)

    def test_a_missing_list_is_refused_before_any_step(self):
        runner, said = FakeRunner(), io.StringIO()
        with tempfile.TemporaryDirectory() as tmp, contextlib.redirect_stderr(said):
            with self.assertRaises(SystemExit) as caught:
                verify_slice.main([tmp, "team_compiler", "--perturb", str(Path(tmp) / "absent.py")], runner=runner)
        self.assertEqual((caught.exception.code, runner.calls), (2, []))
        self.assertIn("no such list", said.getvalue())

    def test_a_missing_worktree_is_refused_before_any_step(self):
        with tempfile.TemporaryDirectory() as tmp, contextlib.redirect_stderr(io.StringIO()):
            with self.assertRaises(SystemExit) as caught:
                verify_slice.main([str(Path(tmp) / "absent"), "team_compiler"])
        self.assertEqual(caught.exception.code, 2)


if __name__ == "__main__":
    unittest.main()
