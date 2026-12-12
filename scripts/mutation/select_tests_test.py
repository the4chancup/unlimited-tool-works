"""Tests of `select_tests.py`, the stand-in for cargo that adds a mutant's test filter:
which lines `changed_lines` reports changed, which outcomes make `test_filter` give no
filter, where `cargo_command` inserts `-E`, and that a missing variable exits 2 without
running anything. Run by `just test` (`python scripts/mutation/select_tests_test.py`)."""

import contextlib
import io
import json
import os
import subprocess
import sys
import tempfile
import threading
import time
import types
import unittest
from pathlib import Path
from unittest import mock

SCRIPTS = Path(__file__).resolve().parent
sys.path.insert(0, str(SCRIPTS))
import select_tests  # noqa: E402

SELECT_TESTS = SCRIPTS / "select_tests.py"
SELECT_TESTS_CMD = SCRIPTS / "select_tests.cmd"


def cmd_line(*args: str) -> str:
    """The command line on which cmd.exe runs `select_tests.cmd` with `args`. The line goes
    in one more pair of quotes, which `cmd /c` strips: without them it would strip the
    first and last quote of the line itself when the path holds a space."""
    return f'cmd.exe /d /c "{subprocess.list2cmdline([str(SELECT_TESTS_CMD), *args])}"'


def write_files(root: Path, files: dict[str, bytes]) -> None:
    for name, data in files.items():
        path = root / name
        path.parent.mkdir(parents=True, exist_ok=True)
        path.write_bytes(data)


def make_trees(
    source_files: dict[str, bytes], copy_files: dict[str, bytes]
) -> tuple[tempfile.TemporaryDirectory, Path, Path]:
    """`source/` and `copy/` trees under one TemporaryDirectory: (tempdir, source, copy).
    The caller keeps the tempdir alive."""
    temp = tempfile.TemporaryDirectory()
    source = Path(temp.name) / "source"
    copy = Path(temp.name) / "copy"
    write_files(source, source_files)
    write_files(copy, copy_files)
    return temp, source, copy


def write_selection(path: Path, mutants: list[dict]) -> Path:
    path.write_text(json.dumps({"mutants": mutants}), encoding="utf-8")
    return path


def pass_through_env(temp: str) -> dict:
    """The stand-in's variables with this Python as the real cargo: a call that is no test
    phase passes through, so `-c <code>` runs `<code>`, and the selection is never read."""
    return {
        **os.environ,
        "UTW_REAL_CARGO": sys.executable,
        "UTW_MUTANTS_SOURCE": temp,
        "UTW_MUTANTS_SELECTION": str(Path(temp) / "unread.json"),
    }


def ended_within(pid: int, seconds: float) -> bool:
    """Whether Windows process `pid` is gone, or ends within `seconds`."""
    import ctypes
    from ctypes import wintypes

    kernel32 = ctypes.WinDLL("kernel32")
    kernel32.OpenProcess.restype = wintypes.HANDLE
    kernel32.OpenProcess.argtypes = (wintypes.DWORD, wintypes.BOOL, wintypes.DWORD)
    kernel32.WaitForSingleObject.argtypes = (wintypes.HANDLE, wintypes.DWORD)
    kernel32.CloseHandle.argtypes = (wintypes.HANDLE,)
    synchronize = 0x00100000
    handle = kernel32.OpenProcess(synchronize, False, pid)
    if not handle:
        return True
    try:
        return kernel32.WaitForSingleObject(handle, int(seconds * 1000)) == 0
    finally:
        kernel32.CloseHandle(handle)


def end_process(pid: int) -> None:
    """End Windows process `pid` and its tree if it still runs, then wait for it to be gone:
    a process whose working folder is a test's temporary folder keeps it from removal."""
    if not ended_within(pid, 0):
        subprocess.run(["taskkill", "/F", "/T", "/PID", str(pid)], capture_output=True)
    if not ended_within(pid, 120):
        raise AssertionError(f"process {pid} outlived taskkill")


def remove_folder(temp: tempfile.TemporaryDirectory) -> None:
    """Remove `temp`, trying again while Windows still holds it: once a test's processes are
    gone, something outside their tree can keep the folder busy a moment longer. A hold that
    lasts past the bound is still an error."""
    deadline = time.monotonic() + 120
    while True:
        try:
            temp.cleanup()
            return
        except PermissionError:
            if time.monotonic() > deadline:
                raise
            time.sleep(0.1)


class ChangedLines(unittest.TestCase):
    def test_equal(self):
        self.assertIsNone(select_tests.changed_lines(b"a\nb\n", b"a\nb\n"))

    def test_one_line(self):
        self.assertEqual(
            select_tests.changed_lines(b"1\n2\n3\n4\n5\n", b"1\n2\nX\n4\n5\n"), (3, 3)
        )

    def test_span_replaced_by_one_line(self):
        self.assertEqual(
            select_tests.changed_lines(b"1\n2\n3\n4\n5\n", b"1\nX\n5\n"), (2, 4)
        )

    def test_insertion(self):
        self.assertEqual(
            select_tests.changed_lines(b"1\n2\n3\n", b"1\n2\nX\n3\n"), (3, 3)
        )

    def test_last_line_without_trailing_newline(self):
        self.assertEqual(
            select_tests.changed_lines(b"1\n2\n3\n4\n5", b"1\n2\n3\n4\nX"), (5, 5)
        )


class TestFilter(unittest.TestCase):
    def run_filter(self, source_files, copy_files, selection):
        temp, source, copy = make_trees(source_files, copy_files)
        self.addCleanup(temp.cleanup)
        return select_tests.test_filter(selection, source, copy)

    def test_baseline(self):
        selection = [{"file": "f.rs", "start": 1, "end": 2, "filter": "t"}]
        expression, reason = self.run_filter(
            {"f.rs": b"a\nb\n"}, {"f.rs": b"a\nb\n"}, selection
        )
        self.assertIsNone(expression)
        self.assertEqual(reason, "no listed file differs from the source (the baseline)")

    def test_several_files_changed(self):
        selection = [
            {"file": "a.rs", "start": 1, "end": 1, "filter": "t"},
            {"file": "b.rs", "start": 1, "end": 1, "filter": "t"},
        ]
        expression, reason = self.run_filter(
            {"a.rs": b"1\n", "b.rs": b"1\n"}, {"a.rs": b"2\n", "b.rs": b"2\n"}, selection
        )
        self.assertIsNone(expression)
        self.assertIn("a.rs", reason)
        self.assertIn("b.rs", reason)

    def test_no_listed_mutant(self):
        selection = [{"file": "f.rs", "start": 9, "end": 10, "filter": "t"}]
        expression, reason = self.run_filter(
            {"f.rs": b"1\n2\n3\n"}, {"f.rs": b"1\nX\n3\n"}, selection
        )
        self.assertIsNone(expression)
        self.assertEqual(reason, "no listed mutant on f.rs:2-2")

    def test_null_filter(self):
        selection = [{"file": "f.rs", "start": 2, "end": 2, "filter": None}]
        expression, reason = self.run_filter(
            {"f.rs": b"1\n2\n3\n"}, {"f.rs": b"1\nX\n3\n"}, selection
        )
        self.assertIsNone(expression)
        self.assertEqual(reason, "no test covers f.rs:2-2")

    def test_filters_joined(self):
        selection = [
            {"file": "f.rs", "start": 2, "end": 2, "filter": "a"},
            {"file": "f.rs", "start": 1, "end": 3, "filter": "b"},
        ]
        expression, _ = self.run_filter(
            {"f.rs": b"1\n2\n3\n"}, {"f.rs": b"1\nX\n3\n"}, selection
        )
        self.assertEqual(expression, "a | b")

    def test_non_overlapping_entry_left_out(self):
        selection = [
            {"file": "f.rs", "start": 2, "end": 2, "filter": "a"},
            {"file": "f.rs", "start": 9, "end": 10, "filter": "b"},
        ]
        expression, _ = self.run_filter(
            {"f.rs": b"1\n2\n3\n"}, {"f.rs": b"1\nX\n3\n"}, selection
        )
        self.assertEqual(expression, "a")

    def test_filter_too_long(self):
        too_long = "x" * (select_tests.MAX_FILTER_CHARS + 1)
        selection = [{"file": "f.rs", "start": 2, "end": 2, "filter": too_long}]
        expression, reason = self.run_filter(
            {"f.rs": b"1\n2\n3\n"}, {"f.rs": b"1\nX\n3\n"}, selection
        )
        self.assertIsNone(expression)
        self.assertEqual(
            reason,
            f"the filter is too long ({select_tests.MAX_FILTER_CHARS + 1} characters)",
        )

    def test_filter_at_limit(self):
        at_limit = "x" * select_tests.MAX_FILTER_CHARS
        selection = [{"file": "f.rs", "start": 2, "end": 2, "filter": at_limit}]
        expression, _ = self.run_filter(
            {"f.rs": b"1\n2\n3\n"}, {"f.rs": b"1\nX\n3\n"}, selection
        )
        self.assertEqual(expression, at_limit)

    def test_filter_for_joins_the_overlapping_entries(self):
        selection = [
            {"file": "f.rs", "start": 5, "end": 7, "filter": "a"},
            {"file": "f.rs", "start": 7, "end": 9, "filter": "b"},
            {"file": "g.rs", "start": 5, "end": 9, "filter": "c"},
        ]
        expression, reason = select_tests.filter_for(selection, "f.rs", 6, 8)
        self.assertEqual(expression, "a | b")
        self.assertEqual(reason, "2 mutants' filters on f.rs:6-8")

    def test_filter_for_no_listed_mutant(self):
        selection = [{"file": "f.rs", "start": 5, "end": 7, "filter": "a"}]
        expression, reason = select_tests.filter_for(selection, "f.rs", 1, 4)
        self.assertIsNone(expression)
        self.assertEqual(reason, "no listed mutant on f.rs:1-4")

    def test_filter_for_a_null_filter_runs_the_full_suite(self):
        selection = [{"file": "f.rs", "start": 5, "end": 7, "filter": None}]
        expression, reason = select_tests.filter_for(selection, "f.rs", 6, 6)
        self.assertIsNone(expression)
        self.assertEqual(reason, "no test covers f.rs:6-6")

    def test_filter_for_a_range_touching_an_entrys_edge_overlaps_it(self):
        selection = [{"file": "f.rs", "start": 5, "end": 7, "filter": "a"}]
        for start, end in ((3, 5), (7, 12)):
            expression, _ = select_tests.filter_for(selection, "f.rs", start, end)
            self.assertEqual(expression, "a", (start, end))


class CargoCommand(unittest.TestCase):
    REAL = "real-cargo"

    def env(self, source: Path, selection: Path) -> dict[str, str]:
        return {
            "UTW_REAL_CARGO": self.REAL,
            "UTW_MUTANTS_SOURCE": str(source),
            "UTW_MUTANTS_SELECTION": str(selection),
        }

    def test_build_phase_passes_through(self):
        args = ["nextest", "run", "--no-run", "--workspace"]
        env = {"UTW_REAL_CARGO": self.REAL, "UTW_MUTANTS_SOURCE": "", "UTW_MUTANTS_SELECTION": ""}
        command, line = select_tests.cargo_command(args, env, Path("copy"))
        self.assertEqual(command, [self.REAL, *args])
        self.assertIsNone(line)

    def test_other_call_passes_through(self):
        args = ["metadata", "--format-version", "1"]
        env = {"UTW_REAL_CARGO": self.REAL, "UTW_MUTANTS_SOURCE": "", "UTW_MUTANTS_SELECTION": ""}
        command, line = select_tests.cargo_command(args, env, Path("copy"))
        self.assertEqual(command, [self.REAL, *args])
        self.assertIsNone(line)

    def run_test_phase(
        self, mutated: bytes, args: list[str], test_filter: str | None = "t",
        no_tests_pass: str | None = None,
    ) -> tuple[list[str], str | None]:
        """`cargo_command` on `args` in a copy whose `f.rs` reads `mutated`, against a
        source `f.rs` of `1\\n2\\n` and one listed mutant on line 2 with `test_filter`,
        `no_tests_pass` the environment's `UTW_MUTANTS_NO_TESTS_PASS` (unset when None)."""
        temp, source, copy = make_trees({"f.rs": b"1\n2\n"}, {"f.rs": mutated})
        self.addCleanup(temp.cleanup)
        selection = write_selection(
            Path(temp.name) / "selection.json",
            [{"file": "f.rs", "start": 2, "end": 2, "filter": test_filter}],
        )
        env = self.env(source, selection)
        if no_tests_pass is not None:
            env[select_tests.NO_TESTS_PASS_VAR] = no_tests_pass
        return select_tests.cargo_command(args, env, copy)

    def test_test_phase_appends_filter(self):
        """`UTW_MUTANTS_NO_TESTS_PASS` decides the flag: "1" passes `--no-tests=pass`
        with the filter, anything else — unset included — the filter alone."""
        args = ["nextest", "run", "-p", "crate"]
        command, line = self.run_test_phase(b"1\nX\n", args, no_tests_pass="1")
        self.assertEqual(command, [self.REAL, *args, "-E", "t", "--no-tests=pass"])
        self.assertEqual(line, "select_tests: 1 mutants' filters on f.rs:2-2")
        for value in (None, "0"):
            command, _ = self.run_test_phase(b"1\nX\n", args, no_tests_pass=value)
            self.assertEqual(command, [self.REAL, *args, "-E", "t"], value)

    def test_test_phase_inserts_before_separator(self):
        command, _ = self.run_test_phase(
            b"1\nX\n", ["nextest", "run", "--", "--skip", "slow"], no_tests_pass="1"
        )
        self.assertEqual(
            command,
            [self.REAL, "nextest", "run", "-E", "t", "--no-tests=pass", "--", "--skip", "slow"],
        )

    def test_test_phase_with_a_null_filter_runs_the_full_suite_unchanged(self):
        """No filter, so no `--no-tests` either: the full suite finding no test is a fault."""
        args = ["nextest", "run", "-p", "crate"]
        command, line = self.run_test_phase(
            b"1\nX\n", args, test_filter=None, no_tests_pass="1"
        )
        self.assertEqual(command, [self.REAL, *args])
        self.assertEqual(line, "select_tests: no test covers f.rs:2-2")

    def test_test_phase_baseline(self):
        args = ["nextest", "run"]
        command, line = self.run_test_phase(b"1\n2\n", args, no_tests_pass="1")
        self.assertEqual(command, [self.REAL, *args])
        self.assertEqual(
            line, "select_tests: no listed file differs from the source (the baseline)"
        )

    def test_with_filter_appends_without_a_separator(self):
        args = ["nextest", "run", "-p", "x"]
        self.assertEqual(
            select_tests.with_filter(args, "expr", no_tests_pass=True),
            ["nextest", "run", "-p", "x", "-E", "expr", "--no-tests=pass"],
        )
        self.assertEqual(
            select_tests.with_filter(args, "expr", no_tests_pass=False),
            ["nextest", "run", "-p", "x", "-E", "expr"],
        )

    def test_with_filter_inserts_before_the_separator(self):
        args = ["nextest", "run", "--", "--skip", "s"]
        self.assertEqual(
            select_tests.with_filter(args, "expr", no_tests_pass=True),
            ["nextest", "run", "-E", "expr", "--no-tests=pass", "--", "--skip", "s"],
        )
        self.assertEqual(
            select_tests.with_filter(args, "expr", no_tests_pass=False),
            ["nextest", "run", "-E", "expr", "--", "--skip", "s"],
        )


class WatchParent(unittest.TestCase):
    """`watch_parent` on every platform, its Windows calls faked, so the order is the code's
    and no timing: cargo's tree is killed only once the wait on the parent has returned, and
    at once when the parent is already gone."""

    def start(self, handle: int) -> tuple[threading.Thread, list, mock.Mock, threading.Event]:
        """`watch_parent` started on a thread for a cargo of pid 1234, `OpenProcess`
        answering `handle` and `WaitForSingleObject` returning once the parent has ended
        (the event returned, set by the test) or at once on a null handle, as Windows'
        does. Returns the thread, what it did in order (the command `subprocess.run` was
        given, the code `os._exit` was given), the fake kernel32 and the event.
        `self.acted` is set when the thread first waits, runs a command or exits."""
        parent_ended = threading.Event()
        self.acted = threading.Event()
        done = []
        kernel32 = mock.Mock()
        kernel32.OpenProcess.return_value = handle

        def wait(handle, milliseconds):
            self.acted.set()
            if handle:
                parent_ended.wait(120)
            return 0 if handle else 0xFFFFFFFF

        def run(command, **kwargs):
            done.append(command)
            self.acted.set()

        def exit(code):
            done.append(code)
            self.acted.set()
            raise SystemExit(code)

        kernel32.WaitForSingleObject.side_effect = wait
        for patch in (
            mock.patch("ctypes.WinDLL", lambda name: kernel32, create=True),
            mock.patch.object(select_tests.subprocess, "run", run),
            mock.patch.object(select_tests.os, "_exit", exit),
        ):
            patch.start()
            self.addCleanup(patch.stop)
        cargo = types.SimpleNamespace(pid=1234)
        thread = threading.Thread(target=select_tests.watch_parent, args=(cargo,), daemon=True)
        thread.start()
        self.addCleanup(thread.join, 120)
        self.addCleanup(parent_ended.set)
        return thread, done, kernel32, parent_ended

    def test_cargo_s_tree_is_killed_only_once_the_parent_has_ended(self):
        thread, done, kernel32, parent_ended = self.start(handle=7)
        self.assertTrue(self.acted.wait(120), "the watchdog neither waited nor killed")
        # waitbound: a window in which no kill may show while the parent lives
        thread.join(0.5)
        self.assertEqual(done, [], "cargo's tree killed while its parent lived")
        self.assertTrue(thread.is_alive(), "the watchdog ended while the parent lived")
        kernel32.OpenProcess.assert_called_once_with(0x00100000, False, os.getppid())
        kernel32.WaitForSingleObject.assert_called_once_with(7, 0xFFFFFFFF)
        parent_ended.set()
        thread.join(120)
        self.assertFalse(thread.is_alive(), "the watchdog never ended")
        self.assertEqual(done, [["taskkill", "/F", "/T", "/PID", "1234"], 1])

    def test_a_parent_already_gone_ends_cargo_s_tree_at_once(self):
        thread, done, kernel32, _ = self.start(handle=0)
        thread.join(120)
        self.assertFalse(thread.is_alive(), "the watchdog never ended")
        kernel32.WaitForSingleObject.assert_not_called()
        self.assertEqual(done, [["taskkill", "/F", "/T", "/PID", "1234"], 1])


class Main(unittest.TestCase):
    def test_missing_variable(self):
        err = io.StringIO()
        with (
            mock.patch.dict(os.environ, {}, clear=True),
            mock.patch.object(select_tests.subprocess, "Popen") as popen,
            mock.patch.object(select_tests.os, "execvp") as execvp,
            contextlib.redirect_stderr(err),
        ):
            code = select_tests.main(["nextest", "run"])
        self.assertEqual(code, 2)
        self.assertIn("select_tests: UTW_REAL_CARGO is not set", err.getvalue())
        popen.assert_not_called()
        execvp.assert_not_called()

    def test_an_unreadable_selection_file_exits_2_and_runs_nothing(self):
        err = io.StringIO()
        with tempfile.TemporaryDirectory() as temp:
            variables = {
                "UTW_REAL_CARGO": "real-cargo",
                "UTW_MUTANTS_SOURCE": temp,
                "UTW_MUTANTS_SELECTION": str(Path(temp) / "missing.json"),
            }
            with (
                mock.patch.dict(os.environ, variables, clear=True),
                mock.patch.object(select_tests.subprocess, "Popen") as popen,
                mock.patch.object(select_tests.os, "execvp") as execvp,
                contextlib.redirect_stderr(err),
            ):
                code = select_tests.main(["nextest", "run"])
        self.assertEqual(code, 2)
        self.assertIn("select_tests: the selection file cannot be read", err.getvalue())
        popen.assert_not_called()
        execvp.assert_not_called()

    @unittest.skipUnless(os.name == "nt", "the .cmd and the watchdog are Windows'")
    def test_the_parent_s_death_ends_the_cargo_s_tree(self):
        """cargo-mutants' timeout kills the cmd.exe running `select_tests.cmd` alone: the
        program the stand-in started in cargo's place (here a Python that starts a sleeper
        and waits for it, as cargo waits for its test binaries) ends with its child, and
        not before. Run from a folder that holds no `select_tests.py`, as cargo-mutants
        runs it from its copy of the tree."""
        temp = tempfile.TemporaryDirectory()
        self.addCleanup(remove_folder, temp)
        pidfile = Path(temp.name) / "cargo.pid"
        code = (
            "import os,subprocess,sys;"
            "child=subprocess.Popen([sys.executable,'-c','import time;time.sleep(300)']);"
            "open(sys.argv[1],'w').write(f'{os.getppid()} {os.getpid()} {child.pid}\\n');"
            "child.wait()"
        )
        shell = subprocess.Popen(
            cmd_line("-c", code, str(pidfile)), cwd=temp.name, env=pass_through_env(temp.name)
        )
        self.addCleanup(shell.wait)
        self.addCleanup(shell.kill)
        deadline = time.monotonic() + 120
        while not (pidfile.exists() and pidfile.read_text().endswith("\n")):
            self.assertIsNone(shell.poll(), "the stand-in ended before its cargo wrote the pids")
            self.assertLess(time.monotonic(), deadline, "the stand-in's cargo never wrote the pids")
            time.sleep(0.1)
        stand_in, cargo, child = (int(pid) for pid in pidfile.read_text().split())
        for pid in (child, cargo, stand_in):
            self.addCleanup(end_process, pid)
        self.assertFalse(ended_within(child, 0), "cargo's child ended while the parent lived")
        shell.kill()
        # The sleeper outlives the bound by far, so it ends within it only if it is killed.
        self.assertTrue(ended_within(child, 120), "cargo's child outlived the stand-in's parent")

    @unittest.skipUnless(os.name == "nt", "the .cmd is Windows'")
    def test_the_cmd_passes_the_exit_code_through(self):
        """Run from a folder that holds no `select_tests.py`, as cargo-mutants runs it."""
        with tempfile.TemporaryDirectory() as temp:
            result = subprocess.run(
                cmd_line("-c", "raise SystemExit(3)"), cwd=temp, env=pass_through_env(temp)
            )
        self.assertEqual(result.returncode, 3)

    def test_run_as_program(self):
        """`main` end to end: a filter of several terms reaches the fake cargo
        as one argument, byte for byte, with `--no-tests=pass` when
        `UTW_MUTANTS_NO_TESTS_PASS` holds "1". On Windows the run goes through
        `select_tests.cmd` and the fake cargo it starts is a `.cmd` of its own
        (a `.py` cannot be started there); on POSIX `os.execvp` runs the fake
        cargo's `.py` directly."""
        expression = "(binary_id(=a) & test(=b)) | test(=c)"
        with tempfile.TemporaryDirectory() as temp:
            root = Path(temp)
            write_files(root / "source", {"f.rs": b"1\n2\n"})
            write_files(root / "copy", {"f.rs": b"1\nX\n"})
            selection = write_selection(
                root / "selection.json",
                [{"file": "f.rs", "start": 2, "end": 2, "filter": expression}],
            )
            out = root / "args.txt"
            script = root / "fake-cargo.py"
            script.write_text(
                f"#!{sys.executable}\n"
                "import os, sys\n"
                "with open(os.environ['FAKE_CARGO_OUT'], 'w', newline='') as f:\n"
                "    f.write('\\n'.join(sys.argv[1:]))\n"
                "sys.exit(7)\n",
                encoding="utf-8",
            )
            if os.name == "nt":
                cargo = root / "fake-cargo.cmd"
                cargo.write_text(
                    f'@"{sys.executable}" "{script}" %*\n', encoding="utf-8"
                )
                program = cmd_line("nextest", "run")
            else:
                cargo = script
                cargo.chmod(0o755)
                program = [sys.executable, str(SELECT_TESTS), "nextest", "run"]
            env = {
                **os.environ,
                "UTW_REAL_CARGO": str(cargo),
                "UTW_MUTANTS_SOURCE": str(root / "source"),
                "UTW_MUTANTS_SELECTION": str(selection),
                "FAKE_CARGO_OUT": str(out),
            }
            for value, expected in [
                ("1", ["nextest", "run", "-E", expression, "--no-tests=pass"]),
                (None, ["nextest", "run", "-E", expression]),
            ]:
                run_env = dict(env)
                if value is not None:
                    run_env[select_tests.NO_TESTS_PASS_VAR] = value
                result = subprocess.run(
                    program,
                    cwd=root / "copy",
                    env=run_env,
                )
                self.assertEqual(result.returncode, 7)
                self.assertEqual(out.read_text().splitlines(), expected, value)


if __name__ == "__main__":
    unittest.main()
