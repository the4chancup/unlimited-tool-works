"""Tests of scripts/gates/run_tests.py's selection; `just test` runs them before the tests."""

import json
import os
import sys
import tempfile
import time
import unittest
from pathlib import Path
from unittest import mock

import temp_alias
from run_tests import (ROOT, SUMMARY, Binary, binaries, dependents, limit_seconds, owner,
                       packages, run, select, times_file)


def meta(*crates: tuple[str, str, list[str]]) -> dict:
    """`cargo metadata` output for crates given as (name, folder under ROOT, dependencies)."""
    return {"packages": [
        {"name": name, "manifest_path": str(ROOT / folder / "Cargo.toml"),
         "dependencies": [{"name": d} for d in deps] + [{"name": "serde"}]}
        for name, folder, deps in crates
    ]}


# A workspace shaped like this one: a format lib, a lib on it, a tool, the binary on all.
PKGS = packages(meta(
    ("pes_version", "crates/libs/pes_version", []),
    ("pes_savefile", "crates/libs/pes_savefile", ["pes_version"]),
    ("save_editor", "crates/tools/save_editor", ["pes_savefile"]),
    ("ruleset_editor", "crates/tools/ruleset_editor", ["pes_version"]),
    ("studio", "crates/studio", ["save_editor", "ruleset_editor"]),
))


class Summary(unittest.TestCase):
    def test_a_summary_line_gives_its_passed_count(self) -> None:
        ok = "test result: ok. 172 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out"
        failed = "test result: FAILED. 3 passed; 1 failed; 0 ignored; 0 measured"
        self.assertEqual(SUMMARY.match(ok)[1], "172")
        self.assertEqual(SUMMARY.match(failed)[1], "3")

    def test_a_summary_line_another_process_wrote_into_is_not_one(self) -> None:
        mixed = "test result: ok. gui_log::tests::unclean_text_with_a_dump ... ok"
        self.assertIsNone(SUMMARY.match(mixed))


class Packages(unittest.TestCase):
    def test_only_workspace_dependencies_are_kept(self) -> None:
        self.assertEqual(PKGS["pes_savefile"].deps, {"pes_version"})

    def test_a_file_belongs_to_the_package_whose_folder_holds_it(self) -> None:
        path = ROOT / "crates/tools/save_editor/tests/fixtures/x.bin"
        self.assertEqual(owner(path, PKGS), "save_editor")
        self.assertIsNone(owner(ROOT / "resources/fonts/a.ttf", PKGS))

    def test_a_nested_package_wins_over_its_parent_folder(self) -> None:
        nested = packages(meta(("outer", "crates/outer", []), ("inner", "crates/outer/inner", [])))
        self.assertEqual(owner(ROOT / "crates/outer/inner/src/lib.rs", nested), "inner")
        self.assertEqual(owner(ROOT / "crates/outer/src/lib.rs", nested), "outer")

    def test_dependents_follow_the_graph_up_to_the_binary(self) -> None:
        self.assertEqual(dependents({"pes_savefile"}, PKGS),
                         {"pes_savefile", "save_editor", "studio"})
        self.assertEqual(dependents({"studio"}, PKGS), {"studio"})

    def test_dependents_do_not_rely_on_the_metadata_order(self) -> None:
        # `cargo metadata` lists packages by name, not dependencies first: the binary
        # before the tool before the lib.
        top_down = packages(meta(
            ("a_binary", "crates/a_binary", ["b_tool"]),
            ("b_tool", "crates/tools/b_tool", ["c_lib"]),
            ("c_lib", "crates/libs/c_lib", []),
        ))
        self.assertEqual(dependents({"c_lib"}, top_down), {"a_binary", "b_tool", "c_lib"})

    def test_the_timings_live_in_the_target_folder_cargo_names(self) -> None:
        # A worktree can build into another tree's target folder through
        # CARGO_TARGET_DIR and have no `target/` of its own.
        with tempfile.TemporaryDirectory() as tmp:
            self.assertNotEqual(Path(tmp), ROOT / "target", "premise")
            self.assertEqual(
                times_file({"target_directory": tmp}),
                Path(tmp) / "run_tests_times.json",
            )


class Select(unittest.TestCase):
    def test_a_tool_change_runs_the_tool_and_the_binary(self) -> None:
        changed = [ROOT / "crates/tools/save_editor/src/view/tactics.rs"]
        self.assertEqual(select(changed, PKGS), {"save_editor", "studio"})

    def test_a_lib_change_runs_everything_above_it(self) -> None:
        changed = [ROOT / "crates/libs/pes_version/src/lib.rs"]
        self.assertEqual(select(changed, PKGS), set(PKGS))

    def test_docs_alone_run_no_package(self) -> None:
        changed = [ROOT / "docs/WORKLOG.md", ROOT / "docs/plans/core/gui.md", ROOT / "README.md"]
        self.assertEqual(select(changed, PKGS), set())

    def test_the_mutation_exclusions_run_no_package(self) -> None:
        changed = [ROOT / ".cargo/mutants.toml", ROOT / ".cargo/extra_mutants.toml",
                   ROOT / ".cargo/mutants_windows.toml"]
        self.assertEqual(select(changed, PKGS), set())

    def test_a_script_no_test_run_goes_through_runs_no_package(self) -> None:
        changed = [ROOT / "scripts/release/release.py", ROOT / "scripts/mutation/mutants.py",
                   ROOT / "scripts/provenance/fixtures/interchange_fixtures.py"]
        self.assertEqual(select(changed, PKGS), set())

    def test_a_file_outside_every_package_runs_them_all(self) -> None:
        for outside in ["Cargo.lock", "rust-toolchain.toml", ".cargo/config.toml",
                        "resources/fonts/a.ttf", "scripts/gates/test_runner.py",
                        "scripts/gates/test_runner.cmd", "scripts/gates/run_tests.py", "justfile"]:
            with self.subTest(outside):
                changed = [ROOT / "crates/tools/save_editor/src/lib.rs", ROOT / outside]
                self.assertEqual(select(changed, PKGS), set(PKGS))

    def test_a_markdown_file_inside_a_package_is_that_packages(self) -> None:
        # A crate's README or help chapter can be read by its tests (`include_str!`).
        changed = [ROOT / "crates/tools/ruleset_editor/help/01.md"]
        self.assertEqual(select(changed, PKGS), {"ruleset_editor", "studio"})


class Binaries(unittest.TestCase):
    def test_test_executables_are_taken_and_named_by_package(self) -> None:
        def artifact(folder: str, target: str, test: bool, exe: str | None) -> str:
            return json.dumps({
                "reason": "compiler-artifact",
                "manifest_path": str(ROOT / folder / "Cargo.toml"),
                "target": {"name": target},
                "profile": {"test": test},
                "executable": exe,
            })
        lines = "\n".join([
            artifact("crates/tools/save_editor", "save_editor", True, "a.exe"),
            artifact("crates/tools/save_editor", "cli", True, "b.exe"),
            artifact("crates/studio", "utw", False, "studio.exe"),
            artifact("crates/libs/pes_version", "pes_version", True, None),
            '{"reason": "build-finished", "success": true}',
            "Compiling a line that is not JSON",
        ])
        found = binaries(lines, PKGS)
        self.assertEqual([(b.key, b.exe) for b in found],
                         [("save_editor/save_editor", "a.exe"), ("save_editor/cli", "b.exe")])


# CONTRIBUTING.md "A test fails, it never hangs": one bound for every wait on another process.
BOUND = 120

# A stand-in's child: it ignores SIGTERM and sleeps an hour, so only a kill ends it.
CHILD = ("import signal, time; signal.signal(signal.SIGTERM, signal.SIG_IGN); "
         "time.sleep(3600)")


def gone(pid: int) -> bool:
    """`pid` is gone or a zombie (killed, not yet reaped)."""
    import psutil

    try:
        return psutil.Process(pid).status() == psutil.STATUS_ZOMBIE
    except psutil.NoSuchProcess:
        return True


def end(*pids: int) -> None:
    """Kills each of `pids` still running: a test whose kill failed leaves nothing behind."""
    import psutil

    for pid in pids:
        try:
            psutil.Process(pid).kill()
        except psutil.NoSuchProcess:
            pass


class Limit(unittest.TestCase):
    """A stand-in for a test binary: a script printing libtest's lines, run by the Python
    running these tests, with a limit one second past libtest's 60-second notice."""

    def binary(self, folder: str, body: str) -> Binary:
        script = Path(folder) / "fake_binary.py"
        script.write_text("import sys, time\n" + body, encoding="utf-8")
        return Binary("save_editor", "fake", str(script))

    def wait_gone(self, pid: int, what: str) -> None:
        deadline = time.monotonic() + BOUND
        while not gone(pid):
            self.assertLess(time.monotonic(), deadline, f"{what} outlived the stop")
            time.sleep(0.05)

    def test_the_limit_is_nextests(self) -> None:
        self.assertEqual(limit_seconds(), 180)

    def test_a_test_past_the_limit_stops_its_binary_and_what_it_started_and_fails_it(
            self) -> None:
        with tempfile.TemporaryDirectory() as tmp:
            pid_file = Path(tmp) / "pids"
            binary = self.binary(tmp, (
                "import os, subprocess\n"
                f"child = subprocess.Popen([sys.executable, '-c', {CHILD!r}])\n"
                f"open({str(pid_file)!r}, 'w').write(f'{{os.getpid()}} {{child.pid}}')\n"
                "print('test a::quick ... ok', flush=True)\n"
                "print('test a::hangs has been running for over 60 seconds', flush=True)\n"
                "time.sleep(3600)\n"))
            pids = []
            try:
                code, _, output = run(binary, PKGS, [sys.executable], dict(os.environ), 61)
                pids = [int(pid) for pid in pid_file.read_text().split()]
                self.wait_gone(pids[0], "the stand-in binary")
                self.wait_gone(pids[1], "the binary's child")
            finally:
                if not pids and pid_file.exists():
                    pids = [int(pid) for pid in pid_file.read_text().split()]
                end(*pids)
        self.assertNotEqual(code, 0)
        self.assertIn("test a::quick ... ok", output)
        self.assertTrue(output.endswith(
            'run_tests: stopped: a::hangs ran past 61 s '
            '(CONTRIBUTING.md "A test fails, it never hangs")\n'), output)

    @unittest.skipUnless(os.name == "nt", "the wrapper chain exists on Windows alone")
    def test_on_windows_the_stop_reaches_the_binary_under_the_wrapper(self) -> None:
        from run_tests import runner

        with tempfile.TemporaryDirectory() as tmp:
            pid_file = Path(tmp) / "pid"
            script = self.binary(tmp, (
                f"open({str(pid_file)!r}, 'w').write(str(__import__('os').getpid()))\n"
                "print('test a::hangs has been running for over 60 seconds', flush=True)\n"
                "time.sleep(3600)\n"))
            # The real chain: the `.cmd` wrapper's cmd.exe, the memory-cap runner, then the
            # stand-in binary, which the runner starts as `python <script>`.
            wrapper = [*runner(), sys.executable]
            try:
                code, _, output = run(script, PKGS, wrapper, dict(os.environ), 61)
                self.wait_gone(int(pid_file.read_text()), "the stand-in binary")
            finally:
                if pid_file.exists():
                    end(int(pid_file.read_text()))
        self.assertNotEqual(code, 0)
        self.assertIn("run_tests: stopped: a::hangs", output)

    def test_a_test_that_ends_after_the_notice_is_not_stopped(self) -> None:
        with tempfile.TemporaryDirectory() as tmp:
            binary = self.binary(tmp, (
                "print('test a::slow has been running for over 60 seconds', flush=True)\n"
                "print('test a::slow ... ok', flush=True)\n"
                "time.sleep(3)\n"
                "print('test result: ok. 1 passed;', flush=True)\n"
                "sys.exit(0)\n"))
            code, _, output = run(binary, PKGS, [sys.executable], dict(os.environ), 61)
        self.assertEqual(code, 0)
        self.assertNotIn("stopped", output)
        self.assertTrue(output.endswith("test result: ok. 1 passed;\n"), output)

    def test_a_binarys_own_exit_code_and_both_streams_come_through(self) -> None:
        with tempfile.TemporaryDirectory() as tmp:
            binary = self.binary(tmp, (
                "print('test a::b ... FAILED', flush=True)\n"
                "print('panicked', file=sys.stderr, flush=True)\n"
                "sys.exit(101)\n"))
            code, _, output = run(binary, PKGS, [sys.executable], dict(os.environ), 61)
        self.assertEqual(code, 101)
        self.assertIn("test a::b ... FAILED", output)
        self.assertIn("panicked", output)


class TempFolder(unittest.TestCase):
    def test_the_tests_get_a_temp_folder_that_is_not_its_own_real_path(self) -> None:
        # From a temp folder that is its own real path, as a developer's machine has.
        real = Path(tempfile.gettempdir()).resolve()
        with mock.patch.object(tempfile, "tempdir", str(real)):
            env = temp_alias.env()
        folder = Path(env["TEMP"])
        self.assertTrue(folder.is_dir())
        self.assertNotEqual(folder.resolve(), folder)
        self.assertEqual(folder.resolve().parent, real)
        self.assertEqual({env[name] for name in temp_alias.VARIABLES}, {str(folder)})

    def test_a_temp_folder_already_reached_through_a_link_is_kept(self) -> None:
        real = Path(tempfile.gettempdir()).resolve()
        with mock.patch.object(tempfile, "tempdir", str(real)):
            link = temp_alias.alias()
        with mock.patch.object(tempfile, "tempdir", str(link)):
            self.assertEqual(temp_alias.alias(), link)

    def script(self, body: str) -> Path:
        """A one-off `script.py` in a temp folder of this test's own."""
        folder = tempfile.TemporaryDirectory()
        self.addCleanup(folder.cleanup)
        path = Path(folder.name) / "script.py"
        path.write_text(body, encoding="utf-8")
        return path

    def test_a_script_gets_its_arguments_and_the_aliased_temp_folder_and_its_exit_code_is_kept(
            self) -> None:
        script = self.script("import os, sys\nfrom pathlib import Path\n"
                             "Path(__file__).with_name('seen.txt').write_text(os.environ['TEMP'])\n"
                             "sys.exit(int(sys.argv[1]))\n")
        # `just test` runs this file through the alias already: a run that let the script
        # inherit this process's temp folder would pass unless it is something else here.
        with mock.patch.dict(os.environ, dict.fromkeys(temp_alias.VARIABLES, "inherited")):
            code = temp_alias.run([str(script), "3"])
            expected = temp_alias.env()["TEMP"]
        self.assertEqual(code, 3)
        self.assertEqual(script.with_name("seen.txt").read_text(), expected)

    def test_a_script_still_running_past_the_limit_is_stopped_with_what_it_started(self) -> None:
        import contextlib
        import io

        script = self.script(
            "import subprocess, sys, time\nfrom pathlib import Path\n"
            f"child = subprocess.Popen([sys.executable, '-c', {CHILD!r}])\n"
            "Path(__file__).with_name('pids.txt').write_text(f'{child.pid}')\n"
            "time.sleep(3600)\n")
        pids = script.with_name("pids.txt")
        err = io.StringIO()
        try:
            with contextlib.redirect_stderr(err):
                code = temp_alias.run([str(script)], limit=10)
            child = int(pids.read_text())
            deadline = time.monotonic() + BOUND
            while not gone(child):
                self.assertLess(time.monotonic(), deadline, "the script's own child is stopped too")
                time.sleep(0.05)
        finally:
            if pids.exists():
                end(int(pids.read_text()))
        self.assertEqual(code, 1)
        self.assertEqual(err.getvalue(), f"{script}: still running after 10 s, stopped with "
                                         "the processes it started: a test hangs\n")


if __name__ == "__main__":
    unittest.main()
