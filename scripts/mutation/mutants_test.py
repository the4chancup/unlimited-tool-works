"""Tests of the shared mutation machinery in `mutants.py`, `extra_mutants.py` and
`mutants_diff.py`: their readings of a finished run's files (which builds were killed,
which list holds a crate's survivors), each built in a temporary directory the way
cargo-mutants writes one; the Windows rechecks; the cost cache; the remote's refusals and
`just gates-remote`; the source and config a local run reads (cargo itself stubbed); and
the snapshot taken before a run waits for the one in progress (`run_lock`). Nothing
reaches the host: ssh is stubbed, and every ssh call in the scripts is checked to name its
timeout. The mutation driver's own tests are in `driver_test.py`.
Run by `just test` (`python scripts/mutation/mutants_test.py`)."""
import ast
import contextlib
import errno
import io
import json
import math
import os
import re
import shutil
import signal
import stat
import subprocess
import sys
import tempfile
import threading
import time
import tomllib
import unittest
from collections import Counter
from pathlib import Path
from unittest import mock

SCRIPTS = Path(__file__).resolve().parent
sys.path.insert(0, str(SCRIPTS))
import driver  # noqa: E402
import extra_mutants  # noqa: E402
import mutants  # noqa: E402
import mutants_diff  # noqa: E402
import select_tests  # noqa: E402
import remote_gates  # noqa: E402
import rm_mutant_copies  # noqa: E402
from fakes import completed  # noqa: E402

HEAD_TREE = subprocess.run(
    ["git", "rev-parse", "HEAD^{tree}"], cwd=SCRIPTS, capture_output=True, text=True, check=True
).stdout.strip()
# Git's empty tree: a diff from it holds every file of the tree it is diffed with.
EMPTY_TREE = "4b825dc642cb6eb9a060e54bf8d69288fbee4904"

# Where runs keep their results, this machine's cost table, the driver folder and the
# lock files, pointed at a scratch folder for the whole module: a test that reached
# `mutants.diff/` unpatched set a running run's results aside. The scripts' `ROOT` stays
# the repository, where git runs and whose objects the
# snapshot tests extract; a test that writes under it patches it itself.
SCRATCH = tempfile.TemporaryDirectory()
REPOSITORY = mutants.ROOT
def no_ssh() -> str:
    raise AssertionError("a test reached ssh: stub mutants.ssh or the call")


ISOLATION = [
    # Every ssh call goes through `mutants.ssh_binary`: a test reaching this
    # guard would really call the host.
    mock.patch.object(mutants, "ssh_binary", no_ssh),
    mock.patch.object(mutants_diff, "RESULTS", Path(SCRATCH.name) / "mutants.diff"),
    mock.patch.object(extra_mutants, "OUT_DIR", Path(SCRATCH.name) / "extra_mutants.out"),
    mock.patch.object(mutants_diff, "ROLLING", Path(SCRATCH.name) / "mutants.rolling"),
    mock.patch.object(mutants, "COST_CACHE", Path(SCRATCH.name) / "mutants-cost.json"),
    mock.patch.object(mutants, "LOCAL_TMPDIR", Path(SCRATCH.name) / "copies"),
    mock.patch.object(driver, "DRIVER", Path(SCRATCH.name) / "driver"),
    mock.patch.object(mutants, "RUN_LOCK", Path(SCRATCH.name) / "mutants.lock"),
    mock.patch.object(mutants, "REMOTE_LOCK", Path(SCRATCH.name) / "mutants.remote.lock"),
    mock.patch.object(mutants, "COST_LOCK", Path(SCRATCH.name) / "mutants.cost.lock"),
    # A run's refusals ask the real host otherwise; a test that needs a host patches its own.
    mock.patch.object(mutants, "remote_host", lambda: None),
]


def setUpModule():
    global _studio_mutants_remote
    _studio_mutants_remote = os.environ.get("STUDIO_MUTANTS_REMOTE")
    os.environ["STUDIO_MUTANTS_REMOTE"] = ""
    for patcher in ISOLATION:
        patcher.start()


def tearDownModule():
    for patcher in reversed(ISOLATION):
        patcher.stop()
    if _studio_mutants_remote is None:
        os.environ.pop("STUDIO_MUTANTS_REMOTE", None)
    else:
        os.environ["STUDIO_MUTANTS_REMOTE"] = _studio_mutants_remote
    SCRATCH.cleanup()


def hand_built_completed(name: str, source: str) -> list[int]:
    """The line of each call in `source` that builds a `CompletedProcess`
    outside `fakes.py`'s function `completed` (which builds the fakes' own,
    exempt by its place): a call by the bare name (`CompletedProcess(...)`)
    or by an attribute of any value (`sp.CompletedProcess(...)`)."""
    tree = ast.parse(source)
    exempt = (
        [
            (func.lineno, func.end_lineno)
            for func in ast.walk(tree)
            if isinstance(func, ast.FunctionDef) and func.name == "completed"
        ]
        if name == "fakes.py"
        else []
    )
    return [
        node.lineno
        for node in ast.walk(tree)
        if isinstance(node, ast.Call)
        and (
            isinstance(node.func, ast.Attribute)
            and node.func.attr == "CompletedProcess"
            or isinstance(node.func, ast.Name)
            and node.func.id == "CompletedProcess"
        )
        and not any(lo <= node.lineno <= hi for lo, hi in exempt)
    ]


class Isolation(unittest.TestCase):
    def test_no_test_reaches_the_real_results_or_cost_table(self):
        # The real copies' folder is under the system's temporary folder too.
        scratch = Path(SCRATCH.name)
        for path in (
            mutants_diff.RESULTS, extra_mutants.OUT_DIR, mutants.COST_CACHE,
            mutants.LOCAL_TMPDIR, mutants_diff.ROLLING, driver.DRIVER,
            mutants.RUN_LOCK, mutants.REMOTE_LOCK, mutants.COST_LOCK,
        ):
            self.assertTrue(path.is_relative_to(scratch), path)
        self.assertIsNone(mutants.remote_host())

    def test_run_lock_s_default_resolves_the_patched_lock(self):
        """`run_lock()` resolves `RUN_LOCK` when it is called: bound when the
        module loaded, it would still open the user's real lock file under
        this file's patch."""
        opened = []
        with (
            mock.patch.object(
                mutants, "try_lock", lambda handle: opened.append(handle.name) or True
            ),
            mock.patch.object(mutants, "unlock", lambda handle: None),
        ):
            with mutants.run_lock():
                pass
        self.assertEqual(opened, [str(Path(SCRATCH.name) / "mutants.lock")])

    def test_every_ssh_call_to_the_vps_names_its_timeout(self):
        """Each call of `mutants.ssh` in the scripts (`ssh(` inside
        `mutants.py`) names its `timeout`: a call that hangs with the link
        up, which ssh's keepalives never notice, would hang its command for
        good. In `mutants.py` and `remote_gates.py` each call's bound is the
        one its site takes in the table below (a transfer call
        `TRANSFER_TIMEOUT_SECONDS`, the gates' whole run no bound since it
        lasts as long as the gates do, every other call
        `POLL_CALL_TIMEOUT_SECONDS`); `driver.py`'s sites are only checked to
        name one, `driver_test.py`'s own test of them holding the table."""
        # (file, the call's enclosing function, a phrase of its command) -> the
        # bound's name, or None for the gates' run. A call no entry names fails
        # the test, and so does an entry no call matched.
        BOUNDS = {
            ("mutants.py", "remote_state", ""): "POLL_CALL_TIMEOUT_SECONDS",
            ("mutants.py", "transfer", ""): "TRANSFER_TIMEOUT_SECONDS",
            ("mutants.py", "remote_refusal", "GATES_UNIT"): "POLL_CALL_TIMEOUT_SECONDS",
            ("mutants.py", "remote_refusal", "SHARD_UNIT"): "POLL_CALL_TIMEOUT_SECONDS",
            ("mutants.py", "remote_disk_use", ""): "POLL_CALL_TIMEOUT_SECONDS",
            ("mutants.py", "remote_memory_max", ""): "POLL_CALL_TIMEOUT_SECONDS",
            ("remote_gates.py", "status_call", ""): "POLL_CALL_TIMEOUT_SECONDS",
            ("remote_gates.py", "run_on_host", "cat >"): "POLL_CALL_TIMEOUT_SECONDS",
            ("remote_gates.py", "run_on_host", "systemd-run --unit="): None,
            ("remote_gates.py", "run_on_host", "systemctl stop"): "POLL_CALL_TIMEOUT_SECONDS",
            ("remote_gates.py", "run_on_host", "bash -s -- --delete"): "TRANSFER_TIMEOUT_SECONDS",
        }

        def calls_ssh(node: ast.AST, in_mutants: bool) -> bool:
            if not isinstance(node, ast.Call):
                return False
            called = node.func
            if isinstance(called, ast.Attribute):
                return (
                    called.attr == "ssh"
                    and isinstance(called.value, ast.Name) and called.value.id == "mutants"
                )
            return in_mutants and isinstance(called, ast.Name) and called.id == "ssh"

        def command_text(node: ast.Call) -> str:
            """The literal parts of the call's command, its second argument,
            with each name it interpolates, so `GATES_UNIT` and `SHARD_UNIT`
            tell two calls of one function apart."""
            if len(node.args) < 2:
                return ""
            return "".join(
                part.value if isinstance(part, ast.Constant)
                else part.id if isinstance(part, ast.Name) else ""
                for part in ast.walk(node.args[1])
                if isinstance(part, (ast.Constant, ast.Name))
                and (not isinstance(part, ast.Constant) or isinstance(part.value, str))
            )

        def timeout_of(node: ast.Call):
            """The `timeout` keyword's value: None, the constant's name, or a
            marker for a missing or computed one."""
            for keyword in node.keywords:
                if keyword.arg == "timeout":
                    value = keyword.value
                    if isinstance(value, ast.Constant):
                        return value.value
                    if isinstance(value, ast.Name):
                        return value.id
                    if isinstance(value, ast.Attribute):
                        return value.attr
                    return "<computed>"
            return "<missing>"

        def enclosing(tree: ast.AST, node: ast.AST) -> str:
            """The name of the innermost function holding `node`."""
            spans = [
                func for func in ast.walk(tree)
                if isinstance(func, ast.FunctionDef)
                and func.lineno <= node.lineno <= func.end_lineno
            ]
            return min(spans, key=lambda f: node.lineno - f.lineno).name if spans else ""

        scripts = SCRIPTS.parent
        found, unbounded, wrong = set(), [], []
        unmatched = set(BOUNDS)
        for path in sorted(scripts.rglob("*.py")):
            if path.name.endswith("_test.py"):
                continue
            in_mutants = path == SCRIPTS / "mutants.py"
            tree = ast.parse(path.read_text(encoding="utf-8"))
            for node in ast.walk(tree):
                if not calls_ssh(node, in_mutants):
                    continue
                found.add(path.name)
                bound = timeout_of(node)
                if path.name not in ("mutants.py", "remote_gates.py"):
                    if bound in (None, "<missing>"):
                        unbounded.append((path.relative_to(scripts).as_posix(), node.lineno))
                    continue
                func, text = enclosing(tree, node), command_text(node)
                sites = [
                    site for site in BOUNDS
                    if site[:2] == (path.name, func) and site[2] in text
                ]
                if len(sites) != 1:
                    wrong.append(
                        f"{path.name}:{node.lineno}: {len(sites)} table entries "
                        f"for {func} ({text[:60]!r})"
                    )
                    continue
                unmatched.discard(sites[0])
                if bound != BOUNDS[sites[0]]:
                    wrong.append(
                        f"{path.name}:{node.lineno}: timeout is {bound}, "
                        f"{BOUNDS[sites[0]]} expected"
                    )
        self.assertEqual(
            sorted(found), ["driver.py", "mutants.py", "remote_gates.py"],
            "the search did not reach the calls",
        )
        self.assertEqual([f"{file}:{line}" for file, line in sorted(unbounded)], [])
        self.assertEqual(wrong, [])
        self.assertEqual(sorted(unmatched), [], "table entries no call matched")

    def test_no_ssh_call_reaches_a_host(self):
        """`mutants.ssh` goes through `ssh_binary`, which the module's guard
        replaces: a call here raises instead of reaching bonfire."""
        with self.assertRaisesRegex(AssertionError, "a test reached ssh"):
            mutants.ssh("bonfire", "true")

    def test_every_fake_completed_process_is_built_by_completed(self):
        """`fakes.completed` builds each fake's `CompletedProcess`, in
        `fakes.py` and every `*_test.py` beside it: a hand-built one hands back
        the output it was given whatever the faked call asked for, so a call
        that stopped asking for its output would still get it."""
        hand_built = []
        for path in [SCRIPTS / "fakes.py", *sorted(SCRIPTS.glob("*_test.py"))]:
            hand_built += [
                f"{path.name}:{line}"
                for line in hand_built_completed(
                    path.name, path.read_text(encoding="utf-8")
                )
            ]
        self.assertEqual(hand_built, [])

    def test_hand_built_completed_names_each_call_outside_fakes_completed(self):
        """`hand_built_completed` exempts `fakes.py`'s `completed` alone: a
        `CompletedProcess` built anywhere else — another function of
        `fakes.py`, a `completed` of a test file, by the bare name or by an
        attribute of any value — is returned by line."""
        cases = [
            ("fakes.py",
             "subprocess.CompletedProcess(args, 0)\n"
             "def completed(args, kwargs):\n"
             "    return subprocess.CompletedProcess(args, 0)\n"
             "def other():\n"
             "    return subprocess.CompletedProcess([], 0)\n",
             [1, 5]),
            ("x_test.py",
             "def completed():\n"
             "    return CompletedProcess([])\n",
             [2]),
            ("x_test.py",
             "def f():\n"
             "    return CompletedProcess([])\n",
             [2]),
            ("x_test.py",
             "def f():\n"
             "    return sp.CompletedProcess([])\n",
             [2]),
        ]
        for name, source, expected in cases:
            self.assertEqual(hand_built_completed(name, source), expected, source)

    def test_a_fake_refuses_input_of_the_kind_its_call_does_not_read(self):
        """`completed` refuses bytes for a call that reads text and text for
        one that reads bytes, as the real call fails on them; the matching
        kinds, and no input, pass."""
        for kwargs in (
            {"input": b"x", "text": True}, {"input": b"x", "encoding": "utf-8"}, {"input": "x"},
        ):
            with self.subTest(**{key: repr(value) for key, value in kwargs.items()}):
                with self.assertRaises(TypeError):
                    completed(["ssh"], kwargs)
        for kwargs in ({"input": b"x"}, {"input": "x", "text": True}, {}):
            with self.subTest(**{key: repr(value) for key, value in kwargs.items()}):
                self.assertEqual(completed(["ssh"], kwargs).returncode, 0)


def mutant(name: str) -> dict:
    return {"Mutant": {"name": name}}


def write_run(
    out: Path, selected: int, outcomes: list[dict], logs: dict[str, str] | None = None
) -> None:
    """A `mutants.out` at `out`: a selection of `selected` mutants, the baseline and
    `outcomes`, and each `logs` entry as the log file of that name. A phase result an
    outcome leaves without its name and exit status gets them as cargo-mutants writes
    a test phase: nextest's 100 for a catch, success otherwise."""
    out.mkdir(parents=True, exist_ok=True)
    (out / "mutants.json").write_text(json.dumps([{}] * selected), encoding="utf-8")
    baseline = {"scenario": "Baseline", "summary": "Success", "phase_results": [{"duration": 1.0}]}
    written = []
    for outcome in [baseline, *outcomes]:
        status = {"Failure": 100} if outcome["summary"] == "CaughtMutant" else "Success"
        phases = [
            {"phase": "Test", "process_status": status, **phase}
            for phase in outcome.get("phase_results", [{"duration": 1.0}])
        ]
        written.append({**outcome, "phase_results": phases})
    (out / "outcomes.json").write_text(json.dumps({"outcomes": written}), encoding="utf-8")
    for name, text in (logs or {}).items():
        (out / name).parent.mkdir(parents=True, exist_ok=True)
        (out / name).write_text(text, encoding="utf-8")


def caught_outcome(name: str, status: dict) -> dict:
    """Mutant `name`'s outcomes.json entry as cargo-mutants writes a catch, its test
    phase ended with `status`, its log at `log/<name>.log`."""
    test = {"phase": "Test", "duration": 1.0, "process_status": status}
    return {
        "scenario": mutant(name), "summary": "CaughtMutant",
        "log_path": f"log/{name}.log", "phase_results": [test],
    }


# The lock files `lock_probes` maps each `run_lock` path to under its root, by
# the name the tests call it.
LOCK_NAMES = {
    "mutants.diff.lock": "diff",
    "mutants.tree.lock": "tree",
    "mutants.lock": "build",
    "mutants.remote.lock": "remote",
    "mutants.cost.lock": "cost",
}


def run_lock_recording(root: Path, taken: list):
    """A `mutants.run_lock` taking each lock for real in `root/<its file's
    name>` (their names kept distinct, so one hold does not shadow another)
    and appending the name to `taken`. A take while already held raises
    `AssertionError` where `run_lock` would poll forever. `record.held` is
    the set of file names held right now: `probe` reads it rather than
    `try_lock`, so no `os.name` patch can reach a real lock."""
    real_lock = mutants.run_lock
    held = set()

    @contextlib.contextmanager
    def hold(name, lock):
        held.add(name)
        try:
            with lock:
                yield
        finally:
            held.discard(name)

    def record(path=mutants.RUN_LOCK):
        name = Path(path).name
        taken.append(name)
        target = root / name
        with open(target, "a+b") as handle:
            if not mutants.try_lock(handle):
                raise AssertionError(f"{name} taken while already held")
        return hold(name, real_lock(target))

    record.held = held
    return record


@contextlib.contextmanager
def lock_probes(root: Path):
    """Patches `mutants.run_lock` to `run_lock_recording(root)` and yields
    `probe`: `probe(tag)` appends (tag, the locks then held, named as
    `LOCK_NAMES` does) to `probe.calls`, asserted after the run — a whole run's
    wait holds none; `probe.taken` lists the takes' file names in order."""
    calls, taken = [], []
    record = run_lock_recording(root, taken)

    def probe(tag):
        calls.append((tag, {LOCK_NAMES[filename] for filename in record.held}))

    probe.calls, probe.taken = calls, taken
    with mock.patch.object(mutants, "run_lock", record):
        yield probe


class KilledBuilds(unittest.TestCase):
    def test_a_driver_job_s_untested_mutants_are_every_shard_s(self):
        with tempfile.TemporaryDirectory() as tmp:
            out = Path(tmp)
            for k in (0, 1):
                shard = out / f"shard-{k}" / "mutants.out"
                shard.mkdir(parents=True)
                (shard / "outcomes.json").write_text(json.dumps({"outcomes": [
                    {"scenario": mutant(f"signalled {k}"), "summary": "Failure",
                     "phase_results": []},
                ]}), encoding="utf-8")
            self.assertEqual(mutants.killed_builds(out), ["signalled 0", "signalled 1"])

    def test_every_spelling_of_a_killed_build_and_a_signal_ended_cargo_count(self):
        logs = {
            "log/oom": "error: could not compile (signal: 9, SIGKILL: kill)",
            "log/linker": "collect2: fatal error: ld terminated with signal 9 [Killed]",
            "log/llvm": "LLVM ERROR: out of memory",
            "log/windows": "memory allocation of 1048576 bytes failed",
            "log/console": "process didn't exit successfully (exit code: 0xc0000142, STATUS_DLL_INIT_FAILED)",
            # A Windows SDK update had removed the system libraries mid-run (2026-11-01).
            "log/link": "error: linking with `rust-lld` failed: exit code: 1\n  = note: rust-lld: "
                        "error: could not open 'kernel32.lib': no such file or directory",
            # A build that failed outside the compilation: no "could not
            # compile" at its 101, so the mutant is untested, not unviable.
            "log/buildscript": "error: failed to run custom build command for `cpk v0.1.0`\n"
                               "Caused by:\n  could not find `protoc` in PATH",
            "log/disk": "error: could not compile `cpk` (lib)\nCaused by:\n  "
                        "No space left on device (os error 28)",
            "log/mutant": "error[E0308]: mismatched types\n"
                          "error: could not compile `cpk` (lib) due to 1 previous error",
            # An ordinary failing test's log: the catch stands.
            "log/caught.log": "        FAIL [   0.289s] pes_strings "
                              "tests::an_absent_section_or_string_is_none\n"
                              "error: test run failed",
            # A test binary killed while its tests ran is a catch all the same:
            # the mutant made it blow up.
            "log/sigkilled.log": "     SIGKILL [   4.120s] pes_strings "
                                 "tests::an_absent_section_or_string_is_none",
            "log/oomed.log": "        FAIL [   0.289s] pes_strings "
                             "tests::an_absent_section_or_string_is_none\n"
                             "memory allocation of 25769803776 bytes failed\n"
                             "error: test run failed",
            # A test binary that lost its console ran nothing, whatever
            # nextest's 100 says: the mutant is untested, not caught.
            "log/lost_console.log": "        ABORT [   0.003s] pes_strings "
                                    "tests::an_absent_section_or_string_is_none\n"
                                    "           - with code 0xc0000142: The application "
                                    "failed to initialize properly.",
        }
        def unviable(name: str, code: int = 101) -> dict:
            return {
                "scenario": mutant(name), "summary": "Unviable",
                "log_path": f"log/{name}",
                "phase_results": [
                    {"phase": "Build", "process_status": {"Failure": code}}
                ],
            }
        outcomes = [
            unviable(name)
            for name in ("oom", "linker", "llvm", "windows", "console", "link",
                         "buildscript", "disk", "mutant")
        ]
        outcomes.append({"scenario": mutant("signal"), "summary": "Failure"})
        outcomes.append(caught_outcome("caught", {"Failure": 100}))
        outcomes.append(caught_outcome("sigkilled", {"Failure": 100}))
        outcomes.append(caught_outcome("oomed", {"Failure": 100}))
        # A catch whose log never made it home: the catch stands.
        outcomes.append(caught_outcome("no_log", {"Failure": 100}))
        # Nextest's exit when it cannot list the tests: no test ran, so nothing caught it.
        outcomes.append(caught_outcome("no_tests_ran", {"Failure": 104}))
        outcomes.append(caught_outcome("lost_console", {"Failure": 100}))
        with tempfile.TemporaryDirectory() as tmp:
            out = Path(tmp)
            write_run(out, len(outcomes), outcomes, logs)
            self.assertEqual(
                mutants.killed_builds(out),
                ["oom", "linker", "llvm", "windows", "console", "link",
                 "buildscript", "disk", "signal", "no_tests_ran", "lost_console"],
            )


class StarvedCatches(unittest.TestCase):
    """`starved_catches`: the catches whose log shows a test nextest stopped at
    its time limit and none that failed. The status lines are nextest's own."""

    TIMEOUT = "     TIMEOUT [ 180.035s] (3/3) cpk tests::starved\n"
    FAIL = "        FAIL [   0.051s] (2/3) cpk tests::fails\n"

    def test_a_catch_by_a_timeout_alone_is_listed(self):
        logs = {
            "log/timeout.log": self.TIMEOUT,
            "log/both.log": self.FAIL + self.TIMEOUT,
            "log/fail.log": self.FAIL,
            # Each status word in a test's name, under the other status.
            "log/named.log": "     TIMEOUT [ 180.035s] (1/1) cpk tests::FAIL_on_empty\n",
            "log/killed.log": "     SIGKILL [   4.120s] (1/1) cpk tests::TIMEOUT_is_read\n",
            "log/missed.log": self.TIMEOUT,
        }
        outcomes = [
            caught_outcome(name, {"Failure": 100})
            for name in ("timeout", "both", "fail", "named", "killed", "no_log")
        ]
        outcomes.append({
            "scenario": mutant("missed"), "summary": "MissedMutant",
            "log_path": "log/missed.log",
        })
        with tempfile.TemporaryDirectory() as tmp:
            out = Path(tmp)
            write_run(out, len(outcomes), outcomes, logs)
            self.assertEqual(mutants.starved_catches(out), ["timeout", "named"])

    def test_a_driver_job_s_starved_catches_are_every_shard_s(self):
        with tempfile.TemporaryDirectory() as tmp:
            out = Path(tmp)
            for k in (1, 0):
                write_run(
                    out / f"shard-{k}" / "mutants.out", 1,
                    [caught_outcome(f"starved {k}", {"Failure": 100})],
                    {f"log/starved {k}.log": self.TIMEOUT},
                )
            self.assertEqual(mutants.starved_catches(out), ["starved 0", "starved 1"])


class SizedConfig(unittest.TestCase):
    def test_the_snapshots_config_writes_toml_tomllib_reads_back(self):
        with tempfile.TemporaryDirectory() as tmp:
            source = Path(tmp)
            (source / ".cargo").mkdir()
            # Keys the live tree's file does not hold: only the snapshot's file has them.
            (source / ".cargo" / "mutants.toml").write_text(
                'test_tool = "nextest"\n'
                'exclude_globs = ["crates/libs/cpk/src/snapshot_only.rs"]\n'
                "timeout_multiplier = 7.0\n"
                # The file's own thread count is replaced by the jobs' share,
                # not kept beside it.
                'additional_cargo_test_args = ["--test-threads=7"]\n',
                encoding="utf-8",
            )
            text = mutants.sized_config(16, source=source)
            one_cpu = mutants.sized_config(1, source=source)
        parsed = tomllib.loads(text)
        self.assertEqual(parsed["exclude_globs"], ["crates/libs/cpk/src/snapshot_only.rs"])
        self.assertEqual(parsed["timeout_multiplier"], 7.0)
        self.assertIsInstance(parsed["timeout_multiplier"], float)
        # The VPS's jobserver cap goes on cargo-mutants' own command line;
        # `additional_cargo_args` would reach `cargo nextest run`.
        self.assertNotIn("additional_cargo_args", parsed)
        self.assertEqual(parsed["additional_cargo_test_args"], ["--test-threads=8"])
        # The jobs' share of the CPUs, never under 1.
        self.assertEqual(
            tomllib.loads(one_cpu)["additional_cargo_test_args"], ["--test-threads=1"]
        )


class TestCommand(unittest.TestCase):
    """`mutants.test_command` is the command both runners test a mutant with:
    `sized_config` hands cargo-mutants the same nextest args the extra kinds'
    `run_tests` starts, so how mutants are tested lives in one place."""

    def test_the_nextest_command_runs_the_crate_with_the_sized_threads(self):
        config = {
            "test_tool": "nextest",
            "additional_cargo_args": ["--frozen"],
            "additional_cargo_test_args": ["--test-threads=7"],
        }
        self.assertEqual(
            mutants.test_command("cpk", config, 13),
            ["cargo", "nextest", "run", "-p", "cpk", "--frozen", "--test-threads=13"],
        )

    def test_the_file_s_profile_reaches_nextest(self):
        """cargo-mutants builds with the file's `profile`; the extra kinds'
        runner passes it to nextest, so both test the same binaries."""
        config = {"test_tool": "nextest", "profile": "mutants"}
        self.assertEqual(
            mutants.test_command("cpk", config, 4),
            ["cargo", "nextest", "run", "-p", "cpk", "--cargo-profile", "mutants",
             "--test-threads=4"],
        )

    def test_another_test_tool_fails_naming_it(self):
        for config in ({"test_tool": "cargo"}, {}):
            with self.assertRaisesRegex(ValueError, "'cargo'"):
                mutants.test_command("cpk", config, 8)

    def test_a_key_only_cargo_mutants_would_honor_stops_both_runners(self):
        config = {"test_tool": "nextest", "features": ["gpu"]}
        with self.assertRaisesRegex(ValueError, "features"):
            mutants.test_command("cpk", config, 8)
        with tempfile.TemporaryDirectory() as tmp:
            source = Path(tmp)
            (source / ".cargo").mkdir()
            (source / ".cargo" / "mutants.toml").write_text(
                'test_tool = "nextest"\nfeatures = ["gpu"]\n', encoding="utf-8"
            )
            with self.assertRaisesRegex(ValueError, "features"):
                mutants.sized_config(16, source=source)

    def test_an_examine_globs_in_the_file_stops_the_run(self):
        """In the file, `examine_globs` would narrow cargo-mutants' run alone,
        not the extra kinds' pass."""
        config = {
            "test_tool": "nextest",
            "examine_globs": ["crates/libs/cpk/src/read.rs"],
        }
        with self.assertRaisesRegex(ValueError, "examine_globs"):
            mutants.check_test_config(config)

    def test_an_additional_test_arg_the_runs_would_drop_is_named(self):
        """`sized_config` replaces `additional_cargo_test_args` and
        `test_command` drops it, so only `--test-threads=` entries are
        accepted; anything else is refused, named."""
        config = {
            "test_tool": "nextest",
            "additional_cargo_test_args": ["--test-threads=7", "--retries=1"],
        }
        with self.assertRaisesRegex(ValueError, "'--retries=1'"):
            mutants.check_test_config(config)
        mutants.check_test_config(
            {"test_tool": "nextest", "additional_cargo_test_args": ["--test-threads=7"]}
        )

    def test_the_repositorys_config_passes_the_check(self):
        text = (REPOSITORY / ".cargo" / "mutants.toml").read_text(encoding="utf-8")
        mutants.check_test_config(tomllib.loads(text))

    def test_every_line_pinned_exclusion_names_what_stands_at_its_place(self):
        # cargo-mutants says nothing of an `exclude_re` pattern that matches no
        # mutant, so a pattern pinned to `file:line:column`, or to several as
        # `file:(line:column|...)`, goes stale silently when its file moves or
        # its line shifts, and the equivalent mutant it excluded comes back as a
        # survivor. A pinned operator must stand whole at its place, not as
        # part of a longer one (`>` of `>=`); a pinned function's body must
        # start there, on the line after its `fn`. A trailing `in <function>`
        # is refused: the place already pins the mutant, and a rename of the
        # function would make the pattern match nothing.
        text = (REPOSITORY / ".cargo" / "mutants.toml").read_text(encoding="utf-8")
        sources = [path.relative_to(REPOSITORY).as_posix()
                   for path in (REPOSITORY / "crates").rglob("*.rs")]
        stale = []
        for pattern in tomllib.loads(text)["exclude_re"]:
            if not re.search(r"\.rs:\(?\d+:\d+", pattern):
                continue
            pinned = re.fullmatch(
                r"(.+?\\?\.rs):\(?((?:\d+:\d+\|?)+)\)?: replace (.+?)(?: with.*)?", pattern)
            if not pinned or re.search(r" in \w+$", pattern):
                stale.append(f"{pattern}: not file:line:column: replace <operator or function>")
                continue
            suffix, replaced = (re.sub(r"\\(.)", r"\1", group) for group in (pinned[1], pinned[3]))
            files = [path for path in sources if path == suffix or path.endswith("/" + suffix)]
            if len(files) != 1:
                stale.append(f"{pattern}: {len(files)} files end with {suffix}")
                continue
            lines = (REPOSITORY / files[0]).read_text(encoding="utf-8").splitlines()
            function = re.fullmatch(r"(\w+) ->", replaced)
            whole = re.compile(rf"(?<![=<>!&|+\-*/%^]){re.escape(replaced)}(?![=<>!&|+\-*/%^])")
            for place in pinned[2].split("|"):
                line, column = (int(number) for number in place.split(":"))
                at = lines[line - 1] if line <= len(lines) else ""
                if not at:
                    found = False
                elif function:
                    found = (re.search(rf"\bfn {function[1]}\b", lines[line - 2])
                             and len(at) - len(at.lstrip()) == column - 1)
                else:
                    found = whole.match(at, column - 1)
                if not found:
                    stale.append(f"{pattern}: no {replaced} at {files[0]}:{line}:{column}")
        self.assertEqual(stale, [])

    def started(self, call) -> tuple:
        """`call(cwd)` — a `run_tests` or `build` call — with `subprocess.Popen`
        mocked, `cwd` a temporary directory holding the frozen-nextest
        `.cargo/mutants.toml`. Returns (the Popen mock, the proc it made,
        `cwd`, `call`'s result)."""
        tmp = tempfile.TemporaryDirectory()
        self.addCleanup(tmp.cleanup)
        cwd = Path(tmp.name)
        (cwd / ".cargo").mkdir()
        (cwd / ".cargo" / "mutants.toml").write_text(
            'test_tool = "nextest"\nadditional_cargo_args = ["--frozen"]\n',
            encoding="utf-8",
        )
        proc = mock.Mock()
        proc.communicate.return_value = ("out", None)
        proc.returncode = 0
        with mock.patch("subprocess.Popen", return_value=proc) as popen:
            result = call(cwd)
        return popen, proc, cwd, result

    def test_run_tests_starts_the_commands_list(self):
        """The extra kinds' `run_tests` builds `test_command`'s list from the run's
        copy of `.cargo/mutants.toml`, so the two runners cannot part without this
        failing."""
        popen, proc, cwd, (code, out) = self.started(
            lambda cwd: extra_mutants.run_tests("cpk", cwd, 1.0)
        )
        config = {"test_tool": "nextest", "additional_cargo_args": ["--frozen"]}
        self.assertEqual(
            popen.call_args.args[0],
            mutants.test_command(
                "cpk", config, math.ceil((os.cpu_count() or 1) / mutants.JOBS)
            ),
        )
        # In the run's copy, where the mutant is applied, not the live tree.
        self.assertEqual(popen.call_args.kwargs["cwd"], cwd)
        proc.communicate.assert_called_once_with(timeout=1.0)
        self.assertEqual((code, out), (0, "out"))

    def test_build_starts_the_commands_list_with_no_run_and_no_timeout(self):
        """The extra kinds' `build` is `run_tests`' command plus `--build-jobs`
        and `--no-run`, and waits without a timeout, as cargo-mutants does on
        its build phase."""
        popen, proc, cwd, (code, out) = self.started(
            lambda cwd: extra_mutants.build("cpk", cwd)
        )
        config = {"test_tool": "nextest", "additional_cargo_args": ["--frozen"]}
        self.assertEqual(
            popen.call_args.args[0],
            mutants.test_command(
                "cpk", config, math.ceil((os.cpu_count() or 1) / mutants.JOBS)
            ) + [
                f"--build-jobs={math.ceil((os.cpu_count() or 1) / mutants.JOBS)}",
                "--no-run",
            ],
        )
        self.assertEqual(popen.call_args.kwargs["cwd"], cwd)
        proc.communicate.assert_called_once_with(timeout=None)
        self.assertEqual((code, out), (0, "out"))

    def test_build_splits_the_machines_cpus_or_the_jobserver_cap_for_its_jobs(self):
        """Each job's build gets the run's CPUs — this machine's count, or
        `REMOTE_JOBSERVER_TASKS` when the cap is set — split `JOBS` ways,
        never under 1."""
        for cpus, expected in ((8, "--build-jobs=4"), (1, "--build-jobs=1")):
            with mock.patch("os.cpu_count", return_value=cpus):
                popen, *_ = self.started(lambda cwd: extra_mutants.build("cpk", cwd))
                self.assertIn(expected, popen.call_args.args[0])
        with (
            mock.patch.object(mutants, "REMOTE_JOBSERVER_TASKS", 6),
            mock.patch("os.cpu_count", return_value=64),
        ):
            popen, *_ = self.started(lambda cwd: extra_mutants.build("cpk", cwd))
            self.assertIn("--build-jobs=3", popen.call_args.args[0])

    def test_build_and_run_tests_split_the_cpus_among_the_jobs(self):
        """`run_crate`'s jobs share the machine as cargo-mutants' do: each
        gets `cpus / jobs` test threads rounded up (8 CPUs, 3 jobs: 3, none
        left idle), `JOBS` jobs unless the run names its count."""
        for cpus, threads in ((8, 4), (1, 1)):
            with mock.patch("os.cpu_count", return_value=cpus):
                popen, *_ = self.started(
                    lambda cwd: extra_mutants.run_tests("cpk", cwd, 1.0)
                )
                self.assertIn(
                    f"--test-threads={threads}", popen.call_args.args[0]
                )
                popen, *_ = self.started(lambda cwd: extra_mutants.build("cpk", cwd))
                self.assertIn(
                    f"--test-threads={threads}", popen.call_args.args[0]
                )
        with mock.patch("os.cpu_count", return_value=8):
            popen, *_ = self.started(
                lambda cwd: extra_mutants.run_tests("cpk", cwd, 1.0, jobs=3)
            )
            self.assertIn("--test-threads=3", popen.call_args.args[0])
            popen, *_ = self.started(lambda cwd: extra_mutants.build("cpk", cwd, 3))
            self.assertIn("--test-threads=3", popen.call_args.args[0])
            self.assertIn("--build-jobs=3", popen.call_args.args[0])

    def test_cargo_passes_no_preexec_fn_off_windows(self):
        """`_cargo` runs on the pool's worker threads, where `below_normal()`'s
        POSIX `preexec_fn` can deadlock the forked child on a lock a sibling
        holds; the remote job already runs the pass under `nice`, so no
        priority argument goes to `Popen` there."""
        tmp = tempfile.TemporaryDirectory()
        self.addCleanup(tmp.cleanup)
        cwd = Path(tmp.name)
        (cwd / ".cargo").mkdir()
        (cwd / ".cargo" / "mutants.toml").write_text(
            'test_tool = "nextest"\n', encoding="utf-8"
        )
        proc = mock.Mock()
        proc.communicate.return_value = ("out", None)
        proc.returncode = 0
        with (
            mock.patch("os.name", "posix"),
            mock.patch("subprocess.Popen", return_value=proc) as popen,
        ):
            extra_mutants.run_tests("cpk", cwd, 1.0)
        self.assertNotIn("preexec_fn", popen.call_args.kwargs)
        self.assertNotIn("creationflags", popen.call_args.kwargs)
        # Its own session, so kill_tree also reaches a process whose parent ended first.
        self.assertIs(popen.call_args.kwargs.get("start_new_session"), True)

    def test_cargo_merges_stderr_into_its_output(self):
        """A build's "could not compile" and a test binary's lost-console code
        print on stderr: merged, the outcome rules can read them."""
        popen, *_ = self.started(lambda cwd: extra_mutants.run_tests("cpk", cwd, 1.0))
        self.assertEqual(popen.call_args.kwargs["stderr"], subprocess.STDOUT)

    def test_a_timed_out_cargo_kills_its_tree_and_returns_no_code(self):
        tmp = tempfile.TemporaryDirectory()
        self.addCleanup(tmp.cleanup)
        cwd = Path(tmp.name)
        (cwd / ".cargo").mkdir()
        (cwd / ".cargo" / "mutants.toml").write_text(
            'test_tool = "nextest"\n', encoding="utf-8"
        )
        proc = mock.Mock()
        proc.communicate.side_effect = subprocess.TimeoutExpired("cargo", 1.0)
        with (
            mock.patch("subprocess.Popen", return_value=proc),
            mock.patch.object(extra_mutants, "kill_tree") as kill_tree,
        ):
            code, out = extra_mutants.run_tests("cpk", cwd, 1.0)
        kill_tree.assert_called_once_with(proc)
        self.assertEqual((code, out), (None, ""))

    def test_cargo_runs_its_temporary_files_in_the_local_tmpdir(self):
        """`TMP`, `TEMP` and `TMPDIR` point the build's and tests' temporary
        files at the one folder the antivirus exclusion covers."""
        popen, *_ = self.started(lambda cwd: extra_mutants.run_tests("cpk", cwd, 1.0))
        env = popen.call_args.kwargs["env"]
        for var in ("TMP", "TEMP", "TMPDIR"):
            self.assertEqual(env[var], str(mutants.LOCAL_TMPDIR))

    def test_baseline_times_the_test_phase_alone(self):
        """`baseline_seconds` is the test phase's wall time: the build before
        it is timed apart, so a cold build does not stretch the mutants'
        timeouts. Both phases run on the run's job share, as the mutants' do."""
        now = [0.0]
        shares = []

        def build(crate, cwd, jobs):
            shares.append(jobs)
            now[0] += 100.0
            return 0, ""

        def run_tests(crate, cwd, timeout, jobs):
            shares.append(jobs)
            now[0] += 10.0
            return 0, ""

        clock = mock.Mock(monotonic=lambda: now[0])
        with mock.patch.multiple(
            extra_mutants, build=build, run_tests=run_tests, time=clock
        ):
            self.assertEqual(extra_mutants.baseline_seconds("cpk", Path("."), 3), 10.0)
        self.assertEqual(shares, [3, 3])

    def test_baseline_a_failed_build_stops_it_before_any_test(self):
        def build(crate, cwd, jobs):
            return 101, "error: could not compile `cpk`"

        def run_tests(crate, cwd, timeout, jobs):
            raise AssertionError("the baseline tested a crate that did not build")

        with (
            mock.patch.multiple(extra_mutants, build=build, run_tests=run_tests),
            contextlib.redirect_stdout(io.StringIO()),
            self.assertRaises(SystemExit),
        ):
            extra_mutants.baseline_seconds("cpk", Path("."))

    def test_run_tests_adds_an_expressions_filter_to_the_command(self):
        """With `expression` (the coverage map's filter for the mutant's
        lines), `run_tests` adds `-E` to its `cargo nextest run`, and no
        `--no-tests=pass`: the pass filters on the VPS alone, where a filter
        matching nothing is a fault, not a platform gap. Without one the
        command is unchanged, as the tests above hold."""
        popen, *_ = self.started(
            lambda cwd: extra_mutants.run_tests("cpk", cwd, 1.0, "test(=covers)")
        )
        command = popen.call_args.args[0]
        self.assertEqual(command[-2:], ["-E", "test(=covers)"])
        self.assertNotIn("--no-tests=pass", command)

    def test_the_baseline_runs_the_full_suite(self):
        """The baseline's test phase takes no filter: a selection is a
        mutant's, and the baseline times the whole suite."""
        calls = []

        def run_tests(crate, cwd, timeout, expression=None, jobs=None):
            calls.append(expression)
            return 0, ""

        with mock.patch.multiple(
            extra_mutants,
            build=lambda crate, cwd, jobs: (0, ""),
            run_tests=run_tests,
        ):
            extra_mutants.baseline_seconds("cpk", Path("x"))
        self.assertEqual(calls, [None])


class CostCache(unittest.TestCase):
    def update(self, root: Path, crate: str = "cpk") -> dict | None:
        """The cache `update_cost_cache` over `root`'s `mutants.out` wrote for
        `crate`, or None."""
        saved = mutants.ROOT, mutants.COST_CACHE, mutants.COST_LOCK
        mutants.ROOT, mutants.COST_CACHE, mutants.COST_LOCK = (
            root, root / "cost.json", root / "mutants.cost.lock"
        )
        try:
            mutants.update_cost_cache(root / "mutants.out", crate)
            if not mutants.COST_CACHE.exists():
                return None
            return json.loads(mutants.COST_CACHE.read_text(encoding="utf-8"))
        finally:
            mutants.ROOT, mutants.COST_CACHE, mutants.COST_LOCK = saved

    def test_the_cost_lock_wraps_the_read_and_the_write(self):
        """`update_cost_cache` holds the cost lock in one take from
        `load_cost_cache`'s read through the replace that writes it: two runs'
        folds, possibly two worktrees', never interleave a read-merge-write
        into a lost update."""
        outcomes = [
            {
                "scenario": {"Mutant": {"name": "m", "file": "crates/libs/cpk/src/lib.rs"}},
                "summary": "CaughtMutant", "phase_results": [{"duration": 1.0}],
            }
        ]
        real_replace = os.replace
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp)
            write_run(root / "mutants.out", 1, outcomes)
            saved = mutants.ROOT, mutants.COST_CACHE
            mutants.ROOT, mutants.COST_CACHE = root, root / "cost.json"
            try:
                with (
                    lock_probes(root) as probe,
                    mock.patch.object(
                        mutants, "load_cost_cache",
                        lambda: probe("read") or {"mutant": {}, "baseline": {}},
                    ),
                    mock.patch.object(
                        mutants.os, "replace",
                        lambda src, dst: probe("write") or real_replace(src, dst),
                    ),
                ):
                    mutants.update_cost_cache(root / "mutants.out", "cpk")
            finally:
                mutants.ROOT, mutants.COST_CACHE = saved
        self.assertEqual(
            probe.calls, [("read", {"cost"}), ("write", {"cost"})]
        )
        self.assertEqual(probe.taken, ["mutants.cost.lock"])

    def test_a_run_with_a_killed_build_leaves_the_measured_costs(self):
        def outcomes(summary: str) -> list[dict]:
            return [
                {
                    "scenario": {"Mutant": {"name": f"m{i}", "file": "crates/libs/cpk/src/lib.rs"}},
                    "summary": summary,
                    "log_path": "log/m",
                    "phase_results": [{"duration": 1.0}],
                }
                for i in range(5)
            ]

        with tempfile.TemporaryDirectory() as tmp:
            out = Path(tmp) / "mutants.out"
            killed = "process didn't exit successfully (exit code: 0xc0000142)"
            write_run(out, 5, outcomes("Unviable"), {"log/m": killed})
            self.assertIsNone(self.update(Path(tmp)))
            write_run(out, 5, outcomes("CaughtMutant"), {"log/m": "test failed"})
            self.assertEqual(self.update(Path(tmp))["mutant"], {"cpk": 1.0})

    def test_the_mean_counts_every_outcome_and_the_baseline_is_kept(self):
        """Caught at 100 s, missed at 300, four unviable at 20 and a timeout at
        900: the mean is every outcome's, 1380 s over 7, and the baseline's
        1 s (`write_run`'s) is the crate's."""
        def outcome(i: int, summary: str, seconds: float) -> dict:
            # A real unviable mutant's build ends at 101 with "could not
            # compile" in its log: any other build failure is a killed build,
            # and its run leaves no measurements.
            build = [{"phase": "Build", "process_status": {"Failure": 101}, "duration": 0.0}]
            return {
                "scenario": {"Mutant": {"name": f"m{i}", "file": "crates/libs/cpk/src/lib.rs"}},
                "summary": summary, "log_path": "log/m",
                "phase_results": (build if summary == "Unviable" else []) + [{"duration": seconds}],
            }

        run = [("CaughtMutant", 100.0), ("MissedMutant", 300.0), *[("Unviable", 20.0)] * 4,
               ("Timeout", 900.0)]
        with tempfile.TemporaryDirectory() as tmp:
            write_run(
                Path(tmp) / "mutants.out", 7,
                [outcome(i, summary, seconds) for i, (summary, seconds) in enumerate(run)],
                {"log/m": "error: could not compile `cpk`"},
            )
            cache = self.update(Path(tmp))
        self.assertAlmostEqual(cache["mutant"]["cpk"], 1380.0 / 7)
        self.assertEqual(cache["baseline"], {"cpk": 1.0})

    def test_a_cache_with_tables_no_run_reads_loads_and_loses_them_at_the_next_write(self):
        """A cache written when it also kept `remote_mutant`, `tested` and
        `remote_tested` loads its `mutant` and `baseline` alone, and the next
        fold writes those two alone."""
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp)
            (root / "cost.json").write_text(
                json.dumps({
                    "mutant": {"fpk": 1.5}, "baseline": {"fpk": 60.0},
                    "remote_mutant": {"fpk": 3.0}, "tested": {"fpk": [2.0, 5]},
                    "remote_tested": {"fpk": [4.0, 5]},
                }),
                encoding="utf-8",
            )
            with mock.patch.object(mutants, "COST_CACHE", root / "cost.json"):
                self.assertEqual(
                    mutants.load_cost_cache(),
                    {"mutant": {"fpk": 1.5}, "baseline": {"fpk": 60.0}},
                )
            caught = [
                {
                    "scenario": {"Mutant": {"name": f"m{i}", "file": "crates/libs/cpk/src/lib.rs"}},
                    "summary": "CaughtMutant", "phase_results": [{"duration": 2.0}],
                }
                for i in range(5)
            ]
            write_run(root / "mutants.out", 5, caught)
            self.assertEqual(
                self.update(root),
                {"mutant": {"fpk": 1.5, "cpk": 2.0}, "baseline": {"fpk": 60.0, "cpk": 1.0}},
            )

    def test_a_run_that_decided_no_mutant_writes_no_baseline(self):
        """A run stopped before any mutant's outcome (the baseline ran alone)
        files nothing: its baseline, timed on a run that measured no mutant,
        is not the crate's."""
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp)
            write_run(root / "mutants.out", 1, [])
            self.assertEqual(self.update(root), {"mutant": {}, "baseline": {}})

    def test_the_costs_are_filed_under_the_job_s_crate(self):
        """`crate` is the job's own: a job for a crate the checkout names
        nothing of (a new one the job's tree adds, say) files its costs under
        the name given, never the name a walk of the checkout would give."""
        outcomes = [
            {
                "scenario": {
                    "Mutant": {"name": f"m{i}", "file": "crates/libs/newcrate/src/lib.rs"}
                },
                "summary": "CaughtMutant", "phase_results": [{"duration": 1.0}],
            }
            for i in range(5)
        ]
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp)
            write_run(root / "mutants.out", 5, outcomes)
            self.assertEqual(
                self.update(root, "newcrate"),
                {"mutant": {"newcrate": 1.0}, "baseline": {"newcrate": 1.0}},
            )


class LocalSource(unittest.TestCase):
    def test_a_run_here_runs_on_its_snapshot_not_the_working_tree(self):
        def git_out(args: list[str], text: str) -> str:
            # Bytes: text mode on Windows writes `\n` as CRLF, and `mktree` would read
            # the carriage return into the file's name.
            return mutants.git(
                *args, input=text.encode(), check=True, capture_output=True
            ).stdout.decode().strip()

        # A tree no working tree holds: only an extracted copy of it has this file.
        blob = git_out(["hash-object", "-w", "--stdin"], "the snapshot's line\n")
        tree = git_out(["mktree"], f"100644 blob {blob}\tsnapshot_only.rs\n")
        calls = []
        real_run = subprocess.run

        def run(args, **kwargs):
            if args[0] != "cargo-mutants":
                return real_run(args, **kwargs)
            source = Path(args[args.index("--dir") + 1])
            calls.append({
                "source": source,
                "cwd": kwargs["cwd"],
                "file": (source / "snapshot_only.rs").read_text(encoding="utf-8"),
                "outputs": [args[i + 1] for i, arg in enumerate(args) if arg == "--output"],
            })
            return completed(args, kwargs)

        with (
            tempfile.TemporaryDirectory() as tmp,
            mock.patch.object(mutants, "LOCAL_TMPDIR", Path(tmp)),
            mock.patch.object(mutants.subprocess, "run", run),
            # The snapshot holds no `.cargo/mutants.toml` to size.
            mock.patch.object(
                mutants, "local_config",
                lambda source: contextlib.nullcontext(Path(tmp) / "mutants.toml"),
            ),
        ):
            with mutants.snapshot_source(tree) as source:
                mutants.local_mutants(["-p", "cpk", "--output", "elsewhere"], source)
        [call] = calls
        self.assertEqual(call["file"], "the snapshot's line\n")
        self.assertEqual(call["cwd"], call["source"], "cargo starts in the copy")
        self.assertEqual(call["source"].parent, Path(tmp), "the copy is under LOCAL_TMPDIR")
        self.assertEqual(call["outputs"], ["elsewhere"], "the caller's --output, alone")
        self.assertFalse(call["source"].exists(), "the copy removed once the run ends")

    # A `CARGO` and the stand-in's variables left in the driver's own environment.
    STALE_STAND_IN = {
        "CARGO": "/elsewhere/cargo",
        "UTW_REAL_CARGO": "/elsewhere/cargo",
        "UTW_MUTANTS_SOURCE": "elsewhere",
        "UTW_MUTANTS_SELECTION": "elsewhere.json",
        "UTW_MUTANTS_NO_TESTS_PASS": "0",
    }

    def run_local_mutants(
        self, selection: Path | None, environ: dict[str, str], cargo: str | None = "/real/cargo"
    ) -> tuple[list[str], dict, Path, Path]:
        """`local_mutants` given `selection`, with `os.environ` holding `environ` too and
        `cargo` as what PATH finds for cargo. Returns the command and the env the fake
        `subprocess.run` received, the run's source and `LOCAL_TMPDIR`."""
        calls = []

        def run(args, **kwargs):
            calls.append((args, kwargs["env"]))
            return completed(args, kwargs)

        with (
            tempfile.TemporaryDirectory() as tmp,
            mock.patch.dict(os.environ, environ),
            mock.patch.object(mutants, "LOCAL_TMPDIR", Path(tmp)),
            mock.patch.object(mutants.subprocess, "run", run),
            mock.patch.object(
                mutants, "local_config",
                lambda source: contextlib.nullcontext(Path(tmp) / "mutants.toml"),
            ),
            mock.patch.object(
                mutants.shutil, "which", lambda name: cargo if name == "cargo" else None
            ),
        ):
            source = Path(tmp) / "source"
            mutants.local_mutants(["-p", "cpk", "--output", "out"], source, selection)
        [(command, env)] = calls
        return command, env, source, Path(tmp)

    def test_a_run_with_a_selection_has_the_stand_in_for_cargo(self):
        """The run's values replace inherited ones. The stand-in is this tree's, and on
        Windows the `.cmd`, since cargo-mutants cannot start a `.py` there."""
        selection = Path("queue") / "job" / "selection.json"
        command, env, source, tmpdir = self.run_local_mutants(selection, self.STALE_STAND_IN)
        self.assertEqual(command[:2], ["cargo-mutants", "mutants"])
        stand_in = mutants.ROOT / "scripts" / "mutation" / (
            "select_tests.cmd" if os.name == "nt" else "select_tests.py"
        )
        self.assertEqual(
            {name: env.get(name) for name in [
                "CARGO", "UTW_REAL_CARGO", "UTW_MUTANTS_SOURCE", "UTW_MUTANTS_SELECTION",
                "UTW_MUTANTS_NO_TESTS_PASS", "TMP",
            ]},
            {
                "CARGO": str(stand_in),
                "UTW_REAL_CARGO": "/real/cargo",
                "UTW_MUTANTS_SOURCE": str(source),
                "UTW_MUTANTS_SELECTION": str(selection),
                "UTW_MUTANTS_NO_TESTS_PASS": "1",
                "TMP": str(tmpdir),
            },
        )
        self.assertTrue(stand_in.is_file(), stand_in)

    def test_a_run_without_a_selection_drops_a_cargo_and_the_stand_in_s_variables(self):
        """Started as `cargo mutants`, cargo would set `CARGO` to itself; started
        directly, an inherited `CARGO` or `UTW_*` would wire up a stand-in nobody asked for."""
        inherited = {
            **self.STALE_STAND_IN,
            # Not the stand-in's: they reach the run as they reach any test run.
            "UTW_PRIORITY": "low",
            "CARGO_BUILD_JOBS": "4",
            "CARGO_HOME": "/home/cargo",
        }
        command, env, _, tmpdir = self.run_local_mutants(None, inherited)
        self.assertEqual(command[:2], ["cargo-mutants", "mutants"])
        # On values, not the whole env: a failure would print every variable it holds.
        self.assertIsNone(env.get("CARGO"))
        self.assertEqual(
            [
                name for name in env
                if name in (*select_tests.REQUIRED_VARS, select_tests.NO_TESTS_PASS_VAR)
            ],
            [],
        )
        self.assertEqual(
            {name: env.get(name) for name in ("UTW_PRIORITY", "CARGO_BUILD_JOBS", "CARGO_HOME")},
            {"UTW_PRIORITY": "low", "CARGO_BUILD_JOBS": "4", "CARGO_HOME": "/home/cargo"},
        )
        self.assertEqual(env["TMP"], str(tmpdir))

    def test_a_run_with_a_selection_and_no_cargo_on_path_raises(self):
        with self.assertRaisesRegex(RuntimeError, "cargo"):
            self.run_local_mutants(Path("selection.json"), {}, cargo=None)

    def test_two_copies_open_at_once_are_two_folders(self):
        """One name per process would extract both into one folder, and the inner copy's
        removal would delete it under the outer run."""
        with (
            tempfile.TemporaryDirectory() as tmp,
            mock.patch.object(mutants, "LOCAL_TMPDIR", Path(tmp)),
        ):
            with mutants.snapshot_source(EMPTY_TREE) as outer:
                with mutants.snapshot_source(EMPTY_TREE) as inner:
                    self.assertNotEqual(inner, outer)
                self.assertFalse(inner.exists())
                self.assertTrue(outer.exists(), "the inner copy's removal took the run's")
            self.assertFalse(outer.exists())

    def test_two_configs_held_at_once_are_two_files_each_gone_on_exit(self):
        """`local_config` yields each call a file of its own under
        `LOCAL_TMPDIR`, removed when its `with` ends: one fixed path would
        have two runs overwrite each other's config."""
        with tempfile.TemporaryDirectory() as tmp:
            source = Path(tmp) / "source"
            (source / ".cargo").mkdir(parents=True)
            (source / ".cargo" / "mutants.toml").write_text(
                'test_tool = "nextest"\n', encoding="utf-8"
            )
            with mock.patch.object(mutants, "LOCAL_TMPDIR", Path(tmp) / "copies"):
                with mutants.local_config(source) as first:
                    with mutants.local_config(source) as second:
                        self.assertNotEqual(first, second)
                        self.assertTrue(first.exists())
                        self.assertTrue(second.exists())
                        self.assertEqual(
                            first.read_text(encoding="utf-8"),
                            mutants.sized_config(os.cpu_count() or 2, source=source),
                        )
                    self.assertFalse(second.exists())
                    self.assertTrue(first.exists(), "the inner exit removed the outer's")
                self.assertFalse(first.exists())

    def test_a_copy_that_cannot_be_removed_warns_and_the_run_keeps_its_result(self):
        def stuck(path):
            raise PermissionError(13, "in use by another process", str(path))

        def run() -> int:
            with mutants.snapshot_source(EMPTY_TREE):
                return 2

        err = io.StringIO()
        with (
            tempfile.TemporaryDirectory() as tmp,
            mock.patch.object(mutants, "LOCAL_TMPDIR", Path(tmp)),
            mock.patch.object(mutants, "remove_tree", stuck),
            contextlib.redirect_stderr(err),
        ):
            self.assertEqual(run(), 2)
        self.assertIn("could not remove", err.getvalue())

    def test_remove_tree_removes_a_tree_holding_a_read_only_file(self):
        """A test's scratch output can hold a read-only file. On Linux a plain
        `shutil.rmtree` removes it too, from a writable folder, so only on
        Windows does this test fail on a plain `rmtree`."""
        with tempfile.TemporaryDirectory() as tmp:
            tree = Path(tmp) / "copy"
            (tree / "deep").mkdir(parents=True)
            locked = tree / "deep" / "locked.txt"
            locked.write_text("", encoding="utf-8")
            os.chmod(locked, stat.S_IREAD)
            self.assertFalse(locked.stat().st_mode & stat.S_IWRITE, "the file is read-only")
            mutants.remove_tree(tree)
            self.assertFalse(tree.exists())

    def test_the_listings_and_the_extra_pass_read_the_snapshot(self):
        """A queued run reaches its turn long after its snapshot: its listing and the extra
        pass's crate folder come from the snapshot's copy, not from the working tree."""
        cwds = {}
        real_run = subprocess.run

        def run(args, **kwargs):
            if args[:2] == ["cargo", "mutants"]:
                cwds["crate listing"] = kwargs["cwd"]
                return completed(args, kwargs)
            if args[:2] == ["cargo", "metadata"]:
                cwds["metadata"] = kwargs["cwd"]
                manifest = Path(kwargs["cwd"]) / "crates" / "libs" / "fpc" / "Cargo.toml"
                packages = [{"name": "fpc", "manifest_path": str(manifest)}]
                return completed(args, kwargs, stdout=json.dumps({"packages": packages}))
            return real_run(args, **kwargs)

        with (
            tempfile.TemporaryDirectory() as tmp,
            mock.patch.object(subprocess, "run", run),
            contextlib.redirect_stdout(io.StringIO()),
        ):
            source = Path(tmp)
            self.assertEqual(mutants.list_mutants("fpc", source / "mutants.toml", source), [])
            self.assertEqual(
                extra_mutants.crate_dir("fpc", source),
                (source / "crates" / "libs" / "fpc").resolve(),
            )
        self.assertEqual(
            cwds, {"crate listing": source, "metadata": source}
        )


class RunQueue(unittest.TestCase):
    """A run snapshots the tree when its command starts and only then waits for the run in
    progress, so nothing launched while another runs has to be held back."""

    def test_a_second_run_waits_for_the_first_to_end(self):
        child = (
            "import sys\n"
            "from pathlib import Path\n"
            "sys.path.insert(0, sys.argv[1])\n"
            "import mutants\n"
            "mutants.LOCK_POLL_SECONDS = 0.05\n"
            "Path(sys.argv[4]).touch()\n"
            "with mutants.run_lock(Path(sys.argv[2])):\n"
            "    Path(sys.argv[3]).touch()\n"
        )
        with tempfile.TemporaryDirectory() as tmp:
            lock = Path(tmp) / "mutants.lock"
            entered, ready = Path(tmp) / "entered", Path(tmp) / "ready"
            argv = [sys.executable, "-c", child, str(SCRIPTS), str(lock), str(entered), str(ready)]
            with mutants.run_lock(lock):
                second = subprocess.Popen(argv, stdout=subprocess.PIPE, stderr=subprocess.STDOUT)
                try:
                    # The child must reach the lock while it is held: one that starts after the
                    # release enters freely, and the test would pass with the lock broken.
                    deadline = time.monotonic() + 120
                    while not ready.exists() and second.poll() is None:
                        self.assertLess(time.monotonic(), deadline, "the second run never started")
                        time.sleep(0.05)
                    self.assertTrue(ready.exists(), "the second run ended before the lock")
                    with contextlib.suppress(subprocess.TimeoutExpired):
                        # waitbound: a window in which the second run must not enter
                        second.wait(timeout=1)
                    self.assertFalse(entered.exists(), "the second run started inside the first")
                except BaseException:
                    second.kill()
                    raise
            try:
                out, _ = second.communicate(timeout=120)
            finally:
                # A timed-out `communicate` leaves the child running: end it here.
                if second.poll() is None:
                    second.kill()
                    second.communicate(timeout=120)
            self.assertTrue(entered.exists(), out.decode(errors="replace"))

    def test_a_take_while_held_raises_instead_of_polling(self):
        """`run_lock_recording` fails a double take at once: the real
        `run_lock`'s poll loop would hang the test instead."""
        with tempfile.TemporaryDirectory() as tmp:
            taken = []
            lock = run_lock_recording(Path(tmp), taken)
            with lock():
                with self.assertRaises(AssertionError):
                    lock()
            self.assertEqual(taken, ["mutants.lock", "mutants.lock"])

    def test_every_lock_path_has_a_lock_names_entry(self):
        """Each lock `mutants` and `mutants_diff` define, a module's `.lock`
        path or what a `*_lock_path` function returns, has its name in
        `LOCK_NAMES`: `lock_probes` raises on a held lock missing there."""
        names = set()
        with tempfile.TemporaryDirectory() as tmp:
            with (
                mock.patch.object(mutants, "ROOT", Path(tmp)),
                mock.patch.object(mutants_diff, "ROOT", Path(tmp)),
            ):
                for module in (mutants, mutants_diff):
                    for name, value in vars(module).items():
                        if isinstance(value, Path) and value.suffix == ".lock":
                            names.add(value.name)
                        elif name.endswith("_lock_path"):
                            names.add(value().name)
        self.assertGreaterEqual(len(names), 5, f"the search found too few locks: {names}")
        self.assertEqual(sorted(names - LOCK_NAMES.keys()), [])

    def test_the_lock_is_the_users_not_one_worktrees(self):
        self.assertEqual(mutants.RUN_LOCK.name, "mutants.lock")
        self.assertEqual(mutants.REMOTE_LOCK.name, "mutants.remote.lock")
        self.assertEqual(mutants.COST_LOCK.name, "mutants.cost.lock")
        for lock in (mutants.RUN_LOCK, mutants.REMOTE_LOCK, mutants.COST_LOCK):
            self.assertFalse(lock.is_relative_to(mutants.ROOT), lock)
            self.assertEqual(lock.parent, mutants.RUN_LOCK.parent)
        # The tree lock is each worktree's own: under its `.tmp/`, resolved at
        # call time, never `target/`, which a clean deletes under a holder.
        with tempfile.TemporaryDirectory() as tmp:
            with mock.patch.object(mutants, "ROOT", Path(tmp)):
                path = mutants.tree_lock_path()
        self.assertEqual(path.parent, Path(tmp) / ".tmp")
        self.assertEqual(path.name, "mutants.tree.lock")

    def order(self, call) -> list[str]:
        """The events of `call(events)`, with the snapshot, the lock and the snapshot's
        extracted copy recorded."""
        events = []

        @contextlib.contextmanager
        def lock(path=mutants.RUN_LOCK):
            events.append(Path(path).name)
            yield
            events.append("unlock")

        @contextlib.contextmanager
        def source(tree):
            events.append("copy")
            yield Path(tree)
            events.append("uncopy")

        def snapshot():
            events.append("snapshot")
            return HEAD_TREE

        with mock.patch.object(mutants, "working_tree", snapshot), \
                mock.patch.object(mutants, "run_lock", lock), \
                mock.patch.object(mutants, "snapshot_source", source):
            call(events)
        return events

    def test_an_empty_diff_sets_the_last_results_aside_in_its_turn(self):
        """A rerun after fixes that changed nothing under its paths still leaves no results
        of an older run standing as its own, and moves them only when no run uses them."""

        def call(events):
            with mock.patch.object(mutants, "set_aside", lambda *_: events.append("set aside")), \
                    contextlib.redirect_stdout(io.StringIO()):
                self.assertEqual(
                    mutants_diff.main(["mutants_diff.py", HEAD_TREE, "scripts/mutation/mutants.py"]), 0
                )

        self.assertEqual(
            self.order(call),
            ["snapshot", "mutants.diff.lock", "mutants.tree.lock", "set aside",
             "unlock", "unlock"],
        )

    def test_an_extra_mutants_run_snapshots_before_it_waits(self):
        def call(events):
            def run_crate(*_):
                events.append("run")
                return [], Counter(), 0.0

            with mock.patch.object(extra_mutants, "run_crate", run_crate):
                extra_mutants.main(["extra_mutants.py", "fpc"])

        self.assertEqual(
            self.order(call),
            ["snapshot", "mutants.tree.lock", "mutants.lock",
             "run", "unlock", "unlock"],
        )

    def test_the_last_runs_results_are_set_aside_not_deleted(self):
        with tempfile.TemporaryDirectory() as tmp:
            results = Path(tmp) / "mutants.diff"
            results.mkdir()
            (results / "missed_all.txt").write_text("a survivor\n", encoding="utf-8")
            old = Path(tmp) / "mutants.diff.old"
            old.mkdir()
            (old / "older").write_text("", encoding="utf-8")
            mutants.set_aside(results)
            self.assertFalse(results.exists())
            self.assertEqual((old / "missed_all.txt").read_text(encoding="utf-8"), "a survivor\n")
            self.assertFalse((old / "older").exists())


class RemoteExtra(unittest.TestCase):
    """`mutants.py`'s command line, `--remote-extra` alone: a mutation driver
    job's extra shard, run in the VPS lane's unit."""

    def setUp(self):
        tmp = tempfile.TemporaryDirectory()
        self.addCleanup(tmp.cleanup)
        self.root = Path(tmp.name)
        patcher = mock.patch.object(mutants, "ROOT", self.root)
        patcher.start()
        self.addCleanup(patcher.stop)

    def test_the_output_is_utf8_whatever_the_console_takes(self):
        """A survivor's line can hold any character of the source (a `✕` button
        label), and a log opened in Windows' cp1252 cannot take it: a run's
        summary once died there, before printing its survivors."""
        console = io.TextIOWrapper(io.BytesIO(), encoding="cp1252")
        with mock.patch.object(sys, "stdout", console):
            mutants.main(["mutants.py"])
            print("✕")
        self.assertEqual(console.encoding, "utf-8")

    def test_remote_extra_records_the_pass_and_fails_on_an_untested_mutant(self):
        """The remote job's `--remote-extra` runs the extra kinds on the job's
        source and records them for the fetch, failing on an untested mutant."""
        runs = []
        with (
            mock.patch.object(
                extra_mutants, "run_crate",
                lambda *a, **k: runs.append((a, k)) or ([], Counter(caught=2), 3.5),
            ),
            mock.patch.object(
                mutants, "run_lock", lambda *a, **k: self.fail("a lock was taken")
            ),
            contextlib.redirect_stdout(io.StringIO()),
        ):
            self.assertEqual(mutants.main(["mutants.py", "--remote-extra", "cpk"]), 0)
        self.assertEqual(
            runs, [(("cpk", list(mutants.EXTRA_KINDS)), {
                "selection": None, "lines": None, "shard": None, "source": None,
                "jobs": mutants.REMOTE_EXTRA_JOBS,
            })]
        )
        record = json.loads(
            (self.root / "extra_mutants.out" / "run.json").read_text(encoding="utf-8")
        )
        self.assertEqual(
            record, {"crate": "cpk", "counts": {"caught": 2}, "seconds": 3.5}
        )
        with (
            mock.patch.object(
                extra_mutants, "run_crate", lambda *a, **k: ([], Counter(untested=1), 1.0)
            ),
            contextlib.redirect_stdout(io.StringIO()),
        ):
            self.assertEqual(mutants.main(["mutants.py", "--remote-extra", "cpk"]), 1)

    def test_remote_extra_takes_no_kinds(self):
        """An argument after the crate that is not one of the flags is
        refused: the pass always runs `EXTRA_KINDS`."""
        for argv in (
            ["mutants.py"],
            ["mutants.py", "cpk"],
            ["mutants.py", "--remote-extra"],
            ["mutants.py", "cpk", "--remote-extra"],
            ["mutants.py", "--remote-extra", "cpk", "call"],
        ):
            with self.subTest(argv=argv):
                out = io.StringIO()
                with (
                    mock.patch.object(
                        extra_mutants, "run_crate",
                        lambda *a, **k: self.fail("the pass ran on a refused line"),
                    ),
                    contextlib.redirect_stdout(out),
                ):
                    self.assertEqual(mutants.main(argv), 1)
                self.assertIn(
                    "usage: mutants.py --remote-extra <crate> "
                    "[--selection <path>] [--shard <k>/<n>] [--source <path>] [--diff <path>]",
                    out.getvalue().splitlines(),
                )

    def test_remote_extra_passes_its_selection_to_the_pass(self):
        """`--selection <path>` on `--remote-extra` names the coverage map the
        job built first; `run_crate` reads it for each mutant's filter."""
        runs = []
        with (
            mock.patch.object(
                extra_mutants, "run_crate",
                lambda *a, **k: runs.append((a, k)) or ([], Counter(caught=1), 1.0),
            ),
            contextlib.redirect_stdout(io.StringIO()),
        ):
            self.assertEqual(
                mutants.main(
                    ["mutants.py", "--remote-extra", "cpk",
                     "--selection", "../run/selection.json"]
                ),
                0,
            )
        self.assertEqual(
            runs,
            [(("cpk", list(mutants.EXTRA_KINDS)), {
                "selection": Path("../run/selection.json"),
                "lines": None, "shard": None, "source": None,
                "jobs": mutants.REMOTE_EXTRA_JOBS,
            })],
        )

    def test_remote_extra_passes_its_shard_and_source_to_the_pass(self):
        """A driver's extra shard runs `run_crate` on the job's source with
        its (k, n) share of the listing; `--selection` may come before or
        after `--shard` and `--source`."""
        runs = []
        with (
            mock.patch.object(
                extra_mutants, "run_crate",
                lambda *a, **k: runs.append((a, k)) or ([], Counter(caught=1), 1.0),
            ),
            contextlib.redirect_stdout(io.StringIO()),
        ):
            for argv in (
                ["mutants.py", "--remote-extra", "cpk",
                 "--shard", "1/2", "--source", "../job/source",
                 "--selection", "../run/selection.json"],
                ["mutants.py", "--remote-extra", "cpk",
                 "--selection", "../run/selection.json",
                 "--shard", "1/2", "--source", "../job/source"],
            ):
                self.assertEqual(mutants.main(argv), 0)
        expected = {
            "selection": Path("../run/selection.json"),
            "lines": None,
            "shard": (1, 2),
            "source": Path("../job/source"),
            "jobs": mutants.REMOTE_EXTRA_JOBS,
        }
        self.assertEqual(runs, [(("cpk", list(mutants.EXTRA_KINDS)), expected)] * 2)

    def test_remote_extra_passes_its_diff_s_changed_lines_to_the_pass(self):
        """A diff job's extra shard names the job's `in.diff`: `run_crate` gets
        the lines `diff_lines` reads from it, and with no `--diff` none (the
        tests above)."""
        diff = (
            b"diff --git a/crates/libs/cpk/src/lib.rs b/crates/libs/cpk/src/lib.rs\n"
            b"--- a/crates/libs/cpk/src/lib.rs\n"
            b"+++ b/crates/libs/cpk/src/lib.rs\n"
            b"@@ -1,1 +1,2 @@\n"
            b" context\n"
            b"+added\n"
        )
        runs = []
        with (
            tempfile.TemporaryDirectory() as tmp,
            mock.patch.object(
                extra_mutants, "run_crate",
                lambda *a, **k: runs.append(k["lines"]) or ([], Counter(caught=1), 1.0),
            ),
            contextlib.redirect_stdout(io.StringIO()),
        ):
            path = Path(tmp) / "in.diff"
            path.write_bytes(diff)
            self.assertEqual(
                mutants.main(
                    ["mutants.py", "--remote-extra", "cpk", "--shard", "0/1",
                     "--diff", str(path), "--source", "../job/source"]
                ),
                0,
            )
        self.assertEqual(runs, [{"crates/libs/cpk/src/lib.rs": {2}}])

    def test_a_malformed_remote_extra_shard_prints_the_usage(self):
        # The last case is `--shard` with no value after it.
        for bad in (["0"], ["x/2"], ["0/0"], ["2/2"], []):
            out = io.StringIO()
            with (
                mock.patch.object(
                    extra_mutants, "run_crate",
                    lambda *a, **k: self.fail("the pass ran on a bad shard"),
                ),
                contextlib.redirect_stdout(out),
            ):
                code = mutants.main(
                    ["mutants.py", "--remote-extra", "cpk", "--shard", *bad]
                )
            self.assertEqual(code, 1, bad)
            self.assertIn(
                "usage: mutants.py --remote-extra <crate> "
                "[--selection <path>] [--shard <k>/<n>] [--source <path>] [--diff <path>]",
                out.getvalue().splitlines(),
                bad,
            )


CFG_ATTR = re.compile(r"^\s*#\[(.*)\]\s*$")
# The two spellings of the Windows condition the crates use.
WINDOWS_CONDITION = r'(?:windows|target_os\s*=\s*"windows")'
CFG_WINDOWS = re.compile(rf"cfg\(\s*{WINDOWS_CONDITION}\s*\)")
INNER_CFG_WINDOWS = re.compile(rf"^\s*#!\[cfg\(\s*{WINDOWS_CONDITION}\s*\)\]")
CFG_BANG = re.compile(rf"\bcfg!\s*\(\s*{WINDOWS_CONDITION}\s*\)")
FN_ITEM = re.compile(r"\bfn\s+(\w+)\s*[(<]")
MOD_ITEM = re.compile(r"\bmod\s+(\w+)\s*([;{])")
# Item kinds that hold no mutant (cargo-mutants mutates none of them), so a
# `#[cfg(windows)]` on one asks no row: `use`, `const`, `static`, `macro_rules!`.
NO_MUTANT_ITEM = re.compile(
    r"^\s*(?:pub(?:\([^)]*\))?\s+)*(use|const|static|macro_rules!)\s"
)
ITEM_START = re.compile(
    r"^\s*(?:pub(?:\([^)]*\))?\s+)*(?:unsafe\s+|async\s+|extern\s*(?:\"[^\"]*\"\s*)?)*"
    r"(use|const|static|macro_rules!|mod|fn|impl|struct|enum|trait|type|union)[\s<]"
)


def block_end(lines: list[str], i: int) -> int | None:
    """The index of the `}` line closing the block the item at `i` opens — the
    first `}` at the item's own indentation — or None when it opens none (a `;`
    declaration, a one-line item)."""
    indent = len(lines[i]) - len(lines[i].lstrip())
    opened = None
    for j in range(i, len(lines)):
        text = lines[j].rstrip()
        stripped = text.lstrip()
        cur = len(lines[j]) - len(stripped)
        if cur < indent:
            return None
        if cur > indent:
            continue
        if stripped.startswith("//"):
            return None
        if text.endswith("{"):
            opened = j
            break
        if j > i or text.endswith((";", "}")):
            return None
    if opened is None:
        return None
    for k in range(opened + 1, len(lines)):
        stripped = lines[k].lstrip()
        if len(lines[k]) - len(stripped) == indent and stripped.startswith("}"):
            return k
    return None


def test_code_lines(lines: list[str]) -> set[int]:
    """The 0-based indexes of the lines inside the block of an item marked
    `#[cfg(test)]` or `#[test]` (the item's own line included): test code for
    `windows_only`'s purposes. A `#[cfg(test)] mod <name>;` opens no block, so
    it covers no line after it."""
    marked = set()
    pending = False
    for i, line in enumerate(lines):
        attr = CFG_ATTR.match(line)
        if attr:
            pending = pending or attr.group(1) in ("cfg(test)", "test")
            continue
        stripped = line.strip()
        if not stripped or stripped.startswith("//"):
            continue
        if pending:
            end = block_end(lines, i)
            marked.update(range(i, i + 1 if end is None else end + 1))
        pending = False
    return marked


def enclosing_item(lines: list[str], i: int, indent: int) -> tuple[str | None, bool]:
    """(function, skip) for the innermost item the line at `i` sits in: the
    nearest item line above `i` with less than `indent` leading spaces
    (rustfmt indents an item's body past its line, so that item is still open
    at `i`). A function gives its name, a
    `use`/`const`/`static`/`macro_rules!` item (None, True), since it has no
    mutant, and any other item or none (None, False)."""
    for j in range(i - 1, -1, -1):
        line = lines[j]
        if len(line) - len(line.lstrip()) >= indent:
            continue
        fn = FN_ITEM.search(line)
        item = ITEM_START.match(line)
        if not fn and not item:
            continue
        if fn:
            return fn.group(1), False
        return None, item.group(1) in ("use", "const", "static", "macro_rules!")
    return None, False


def windows_only(path: Path, text: str) -> tuple[list, list]:
    """The Windows-only code and tests of one Rust file, from its markers:
    `#[cfg(windows)]` on an item, a block or a statement, `cfg!(windows)` in an
    expression, `#![cfg(windows)]` on a file, each also spelt
    `target_os = "windows"`. (`cfg(any(...))`, `cfg(not(...))` and
    `cfg(all(...))` compile elsewhere or not on Windows.) Returns
    `(code, tests)`.

    - `code` is (line, function) per marker outside test code: `function` is
      the marked `fn` itself, else the innermost item still open around the
      marker (`enclosing_item`) when it is a function, else None (a
      `#[cfg(windows)] mod` item, or a marker outside every function).
    - `tests` is (line, key) per marker inside test code, `key` found the same
      way: the enclosing test function's name, or None when there is none. A
      `cfg!(windows)` arm in a test counts too, since an assertion inside it
      runs only on Windows.
    - Test code is a file under `tests/` or named `tests.rs`, and an item whose
      attributes hold `#[test]` or `#[cfg(test)]` (a `#[cfg(test)] mod x;`
      declaration covering no line after it).
    - `use`, `const`, `static` and `macro_rules!` items have no mutant and are
      skipped."""
    lines = text.splitlines()
    code, tests = [], []
    test_file = "tests" in path.parts or path.name == "tests.rs"
    inner = next(
        (i for i, line in enumerate(lines) if INNER_CFG_WINDOWS.match(line)),
        None,
    )
    if inner is not None:
        if test_file:
            return code, [(inner + 1, None)]
        code.append((inner + 1, None))
    test_lines = set(range(len(lines))) if test_file else test_code_lines(lines)
    pending = False
    skip_until = -1
    for i, line in enumerate(lines):
        if i <= skip_until:
            continue
        stripped = line.strip()
        attr = CFG_ATTR.match(line)
        if attr:
            pending = pending or bool(CFG_WINDOWS.fullmatch(attr.group(1)))
            continue
        if not stripped or stripped.startswith("//"):
            continue
        indent = len(line) - len(line.lstrip())
        if pending:
            pending = False
            if NO_MUTANT_ITEM.match(line):
                continue
            if i in test_lines:
                fn = FN_ITEM.search(line)
                tests.append((i + 1, fn.group(1) if fn else enclosing_item(lines, i, indent)[0]))
                continue
            m = MOD_ITEM.search(line)
            if m and m.group(2) == ";":
                code.append((i + 1, None))
            elif m and m.group(2) == "{":
                code.append((i + 1, None))
                end = block_end(lines, i)
                if end is not None:
                    skip_until = end
            else:
                fn = FN_ITEM.search(line)
                code.append((i + 1, fn.group(1) if fn else enclosing_item(lines, i, indent)[0]))
        elif CFG_BANG.search(line) and not NO_MUTANT_ITEM.match(line):
            name, skip = enclosing_item(lines, i, indent)
            if not skip:
                (tests if i in test_lines else code).append((i + 1, name))
    return code, tests


def has_return_type(source: str, function: str) -> bool:
    """Whether `fn {function}` in `source` declares a `->` return type: the
    first text after its parameter list's closing parenthesis, parentheses
    counted since a signature may wrap over lines or take a parameter
    holding them (`impl Fn(u8)`)."""
    match = re.search(rf"\bfn\s+{re.escape(function)}\s*\(", source)
    depth = 0
    i = match.end() - 1
    while True:
        if source[i] == "(":
            depth += 1
        elif source[i] == ")":
            depth -= 1
            if depth == 0:
                break
        i += 1
    return source[i + 1:].lstrip().startswith("->")


def windows_only_uncovered(
    rel: str, line: int, kind: str, name: str | None = None
) -> str:
    """The failure a Windows-only scan hit of `rel` at `line` gets when no
    table of `WindowsOnly`'s census accounts for it, naming every table that
    would cover it: `kind` "module" asks a `whole` WINDOWS_ONLY_CASES row or
    WINDOWS_ONLY_EXEMPT, "function" (a marker inside one) the row's `functions`
    or WINDOWS_ONLY_EXEMPT, "fn" (the function's own `#[cfg(windows)]` line)
    the row's `functions` and `replaced` or WINDOWS_ONLY_EXEMPT, and "test"
    WINDOWS_ONLY_CATCHERS. `name` is the function's or the test's key."""
    if kind == "module":
        return (
            f"{rel}:{line}: Windows-only module in no whole WINDOWS_ONLY_CASES "
            "row and no WINDOWS_ONLY_EXEMPT entry"
        )
    if kind == "test":
        return (
            f"{rel}:{line}: Windows-only test {name or '<file>'} in no "
            "WINDOWS_ONLY_CATCHERS entry"
        )
    tables = "WINDOWS_ONLY_CASES row's functions" + (
        " and replaced" if kind == "fn" else ""
    )
    return f"{rel}:{line}: {name} in no {tables} and no WINDOWS_ONLY_EXEMPT entry"


def exempt_failures(
    exempt, hits: set, uncovered: set, rows: dict, whole: set
) -> list[str]:
    """`exempt`'s failure lines, one per (file, function) entry at most:
    an entry claims a hit the scan did not find, one its file's row already
    covers, or one the row itself holds (its file a `whole` row, or the
    function in the row's `functions`: an exempt entry cannot waive what a
    row owes). `uncovered` is the hits no row covers."""
    failures = []
    for file, function in exempt:
        if (file, function) not in hits:
            failures.append(
                f"{file}: {function} in WINDOWS_ONLY_EXEMPT but the scan "
                "finds no hit"
            )
        elif (file, function) not in uncovered:
            failures.append(
                f"{file}: {function} in WINDOWS_ONLY_EXEMPT but a "
                "WINDOWS_ONLY_CASES row covers its hit"
            )
        elif file in whole or function in rows.get(file, ([], []))[0]:
            failures.append(
                f"{file}: {function} in WINDOWS_ONLY_EXEMPT but its file's "
                "WINDOWS_ONLY_CASES row holds it"
            )
    return failures


class RecheckWindows(unittest.TestCase):
    """The Windows recheck of a driver job's survivors: the VPS's that only a
    Windows-only test catches and, once the coverage map has come, every
    survivor of this PC's shards, whether or not that shard selected its
    tests. A mutant counts as caught here under the same rule as everywhere
    else — its nextest run failed
    tests, not merely exited nonzero (cargo-mutants files any nonzero exit in
    `caught.txt`). The extra kinds' survivors get the same recheck through
    `extra_mutants.run_crate`."""

    # (file, functions, whether any place in the file matches, the row's
    # functions whose own `replace <function>` mutant only Windows reaches: a
    # `#[cfg(windows)]` function, or one only a `cfg!(windows)` arm calls, as
    # `redact_any_spelling`).
    WINDOWS_ONLY_CASES = [
        ("crates/libs/elevation/src/windows.rs",
         ["relaunch_elevated", "is_elevated", "wide_parameters"], True, []),
        ("crates/libs/elevation/src/lib.rs", ["is_elevated"], False,
         ["is_elevated"]),
        ("crates/tools/team_compiler/src/output/deploy.rs",
         ["sweep_run", "probe_download", "promote_tree"], False,
         []),
        ("crates/studio_core/src/pes_process.rs",
         ["processes", "image_path", "probe"], False,
         ["processes", "image_path", "probe"]),
        ("crates/tools/export_upgrader/src/staging.rs",
         ["retry_while_locked"], False, []),
        ("crates/studio_core/src/updater/install.rs",
         ["remove_temp_folder"], False, []),
        ("crates/studio_core/src/redact.rs",
         ["redact_any_spelling", "redact_home"], False,
         ["redact_any_spelling"]),
        ("crates/studio_core/src/shell/taskbar.rs",
         ["set_relaunch", "set_relaunch_values"], False,
         ["set_relaunch", "set_relaunch_values"]),
        ("crates/studio_core/src/files.rs",
         ["select_command"], False, []),
        ("crates/dev/test_runner/src/job.rs",
         ["create_port", "create_job", "assign_self_to_job",
          "hit_memory_limit", "failed"], True, []),
        ("crates/dev/test_runner/src/main.rs", ["run", "run_inner"],
         False, ["run", "run_inner"]),
        ("crates/dev/test_runner/src/bin/probe.rs", ["main", "parse"], True, []),
        ("crates/libs/pipeline/src/memory.rs", ["available_memory"], False,
         ["available_memory"]),
    ]

    ELEVATION_SURVIVOR = (
        "crates/libs/elevation/src/windows.rs:64: [call] in relaunch_elevated: "
        "the push() statement is deleted | removed: parameters.push(0);"
    )
    ELEVATION_SECOND = (
        "crates/libs/elevation/src/windows.rs:70: [bool] in is_elevated: true -> false"
    )
    TEAMS_SURVIVOR = (
        "crates/libs/teams_list/src/reconcile.rs:74: [call] in appended_cells: "
        "the resize() statement is deleted | removed: "
        "cells.resize(width.max(cells.len()), String::new());"
    )

    def test_a_catch_whose_tests_never_failed_leaves_the_mutant_untested(self):
        """Nextest's 104 and a lost console are no catch: the run's
        `mutants.out` lists their mutants untested (`killed_builds`), and the
        recheck returns them so."""
        missed = [
            "crates/libs/cpk/src/lib.rs:10:5: replace pad -> usize with 0",
            "crates/libs/cpk/src/read.rs:20:9: replace read -> u8 with 0",
            "crates/libs/cpk/src/write.rs:30:1: replace write -> u16 with 0",
        ]

        def local_mutants(args, source):
            out = Path(args[args.index("--output") + 1])
            # A test binary that lost its console ran nothing: the mutant its
            # log belongs to is untested, nextest's 100 or not.
            lost_console = caught_outcome(missed[2], {"Failure": 100})
            lost_console["log_path"] = "log/lost_console.log"
            write_run(
                out / "mutants.out", len(missed),
                [
                    caught_outcome(missed[0], {"Failure": 100}),
                    # Nextest's exit when it cannot list the tests: none ran.
                    caught_outcome(missed[1], {"Failure": 104}),
                    lost_console,
                ],
                logs={
                    "log/lost_console.log":
                        "        ABORT [   0.003s] cpk tests::a_test\n"
                        "           - with code 0xc0000142: The application "
                        "failed to initialize properly.",
                },
            )
            return completed(args, {})

        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp)
            with (
                mock.patch.multiple(
                    mutants,
                    local_mutants=local_mutants,
                    snapshot_source=lambda tree: contextlib.nullcontext(root),
                ),
                contextlib.redirect_stdout(io.StringIO()),
            ):
                filing = mutants.recheck_windows(missed, "cpk", "sometree", root / "recheck")
        self.assertEqual(
            filing, {missed[0]: "caught", missed[1]: "untested", missed[2]: "untested"}
        )

    def rerun(self, missed: list[str], outcomes: list[dict], logs: dict[str, str]) -> dict:
        """`recheck_windows` over `missed`, its cargo-mutants run writing
        `outcomes` and `logs` (`write_run`) and exiting 0. Returns its filing,
        and in `self.killed` what `killed_builds` reads in the run."""

        def local_mutants(args, source):
            out = Path(args[args.index("--output") + 1])
            write_run(out / "mutants.out", len(missed), outcomes, logs=logs)
            return completed(args, {})

        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp)
            with (
                mock.patch.multiple(
                    mutants,
                    local_mutants=local_mutants,
                    snapshot_source=lambda tree: contextlib.nullcontext(root),
                ),
                contextlib.redirect_stdout(io.StringIO()),
            ):
                try:
                    return mutants.recheck_windows(missed, "cpk", "sometree", root / "recheck")
                finally:
                    self.killed = mutants.killed_builds(root / "recheck" / "mutants.out")

    def test_a_recheck_files_each_cargo_outcome_through_the_table(self):
        """One rerun line of each summary cargo-mutants writes for a mutant,
        and one with no outcome: a proved catch is caught, a miss a survivor,
        a timeout a timeout, a clean unviable build (its own compile error,
        no killed-build sign) and a `Failure` not tested, as is the line with
        no outcome. Of these, `killed_builds` lists only the `Failure`, so
        the table alone files the unviable line. An outcome of a mutant the
        recheck was not given is left out of the filing."""
        line = "crates/libs/cpk/src/lib.rs:{}:5: replace f -> u8 with 0".format
        caught, missed, timeout, unviable, failure, absent = (line(n) for n in range(10, 70, 10))
        outcomes = [
            {"scenario": mutant(line(70)), "summary": "MissedMutant"},
            caught_outcome(caught, {"Failure": 100}),
            {"scenario": mutant(missed), "summary": "MissedMutant"},
            {"scenario": mutant(timeout), "summary": "Timeout"},
            {
                "scenario": mutant(unviable), "summary": "Unviable", "log_path": "log/u.log",
                "phase_results": [{"phase": "Build", "process_status": {"Failure": 101}}],
            },
            {"scenario": mutant(failure), "summary": "Failure", "phase_results": []},
        ]
        filing = self.rerun(
            [caught, missed, timeout, unviable, failure, absent], outcomes,
            {"log/u.log": "error[E0308]: mismatched types\nerror: could not compile `cpk`\n"},
        )
        self.assertEqual(self.killed, [failure])
        self.assertEqual(filing, {
            caught: "caught", missed: "survivor", timeout: "timeout",
            unviable: "untested", failure: "untested", absent: "untested",
        })

    def test_an_outcome_nobody_filed_fails_loudly(self):
        """A cargo-mutants summary `CARGO_OUTCOMES` has no entry for, and an
        extra pass's word `RECHECK_FILING` has none for, raise rather than
        filing their line as anything."""
        line = "crates/libs/cpk/src/lib.rs:10:5: replace pad -> usize with 0"
        with self.assertRaises(KeyError):
            self.rerun([line], [{"scenario": mutant(line), "summary": "Mystery"}], {})
        with self.assertRaises(KeyError):
            self.recheck_extra({self.ELEVATION_SURVIVOR: "mystery"})

    def test_a_failed_recheck_leaves_no_stale_results(self):
        """A recheck that dies before cargo-mutants writes its own results must
        not read an earlier recheck's: `recheck_windows` clears the folder
        first, so the failed run catches nothing, lists no killed build, and
        leaves its survivor untested."""
        missed = ["crates/libs/cpk/src/lib.rs:10:5: replace pad -> usize with 0"]

        def local_mutants(args, source):
            return completed(args, {}, 1)

        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp)
            out = root / "recheck"
            # An earlier recheck's folder: a catch of this survivor and a
            # killed build, which this run must not inherit.
            write_run(
                out / "mutants.out", 2,
                [
                    caught_outcome(missed[0], {"Failure": 100}),
                    caught_outcome("killed", {"Failure": 104}),
                ],
            )
            with (
                mock.patch.multiple(
                    mutants,
                    local_mutants=local_mutants,
                    snapshot_source=lambda tree: contextlib.nullcontext(root),
                ),
                contextlib.redirect_stdout(io.StringIO()),
            ):
                filing = mutants.recheck_windows(missed, "cpk", "sometree", out)
            killed = mutants.killed_builds(out / "mutants.out")
        self.assertEqual(killed, [])
        self.assertEqual(filing, {missed[0]: "untested"})

    def test_a_recheck_that_cannot_start_files_its_lines_untested(self):
        """Windows refuses a command line past 32,767 characters, which one `--re` naming
        every survivor can pass: the launch raises, and the recheck ends as one that did
        not finish, said once."""
        missed = [
            "crates/libs/cpk/src/lib.rs:10:5: replace pad -> usize with 0",
            "crates/libs/cpk/src/read.rs:20:9: replace read -> u8 with 0",
        ]
        error = OSError(22, "The filename or extension is too long")

        def local_mutants(args, source):
            raise error

        printed = io.StringIO()
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp)
            with (
                mock.patch.multiple(
                    mutants,
                    local_mutants=local_mutants,
                    snapshot_source=lambda tree: contextlib.nullcontext(root),
                ),
                contextlib.redirect_stdout(printed),
            ):
                returned = mutants.recheck_windows(missed, "cpk", "sometree", root / "recheck")
        self.assertEqual(returned, dict.fromkeys(missed, "untested"))
        self.assertEqual(printed.getvalue().splitlines(), [
            "rechecking 2 survivors on this machine, on the full suite",
            f"the recheck could not start ({error}), so its mutants are filed untested",
        ])

    def test_the_recheck_s_command_runs_the_job_s_lines_on_the_snapshot(self):
        """The cargo-mutants command names `-p` the job's `crate` (a crate the
        checkout names nothing of still gets its own name, never the folder a
        walk of the checkout would give), `--re` matching each `missed` line
        whole, and `--output` the `out` given, and it runs while the snapshot
        of the tree given is open."""
        missed = [
            "crates/libs/newcrate/src/lib.rs:10:5: replace f -> u8 with 0",
            "crates/libs/newcrate/src/read.rs:20:9: replace g -> u8 with 0",
        ]
        entered, exited = [], []

        @contextlib.contextmanager
        def snapshot_source(tree):
            """`mutants.snapshot_source` standing in: records the tree it was
            given and whether its `with` block is open."""
            entered.append(tree)
            try:
                yield Path("the snapshot's source")
            finally:
                exited.append(tree)

        def local_mutants(args, source):
            self.assertEqual(source, Path("the snapshot's source"))
            self.assertEqual(
                (entered, exited), (["sometree"], []),
                "the run did not go on the snapshot of the tree given",
            )
            self.assertEqual(
                args,
                ["-p", "newcrate"]
                + [
                    "--re",
                    "^(" + "|".join(re.escape(line) for line in missed) + ")$",
                    "--output",
                    str(out),
                ],
            )
            write_run(
                out / "mutants.out", len(missed),
                [caught_outcome(line, {"Failure": 100}) for line in missed],
            )
            return completed(args, {})

        with tempfile.TemporaryDirectory() as tmp:
            out = Path(tmp) / "recheck"
            with (
                mock.patch.multiple(
                    mutants,
                    local_mutants=local_mutants,
                    snapshot_source=snapshot_source,
                ),
                contextlib.redirect_stdout(io.StringIO()),
            ):
                filing = mutants.recheck_windows(missed, "newcrate", "sometree", out)
        self.assertEqual(filing, dict.fromkeys(missed, "caught"))
        self.assertEqual(exited, ["sometree"], "the snapshot never closed")

    def test_a_recheck_returns_its_catches_and_the_lines_it_did_not_test(self):
        """A recheck of A and B, A's catch proved, files A caught: B is not
        tested when it has no outcome, and when `killed_builds` finds its
        build killed; when the run ended with exit 4, neither is tested,
        whatever its outcomes file holds."""
        a = "crates/libs/cpk/src/lib.rs:10:5: replace pad -> usize with 0"
        b = "crates/libs/cpk/src/read.rs:20:9: replace read -> u8 with 0"
        killed_b = {
            "scenario": mutant(b), "summary": "Unviable", "log_path": "log/b.log",
            "phase_results": [{"phase": "Build", "process_status": {"Failure": 101}}],
        }
        cases = [
            # (case, the outcomes beside A's catch, the run's exit code, returned)
            ("no outcome for B", [], 0, {a: "caught", b: "untested"}),
            ("B's build killed", [killed_b], 0, {a: "caught", b: "untested"}),
            ("exit 4", [], 4, {a: "untested", b: "untested"}),
        ]
        for case, outcomes, code, returned in cases:
            with self.subTest(case):
                def local_mutants(args, source, outcomes=outcomes, code=code):
                    out = Path(args[args.index("--output") + 1])
                    write_run(
                        out / "mutants.out", 2,
                        [caught_outcome(a, {"Failure": 100}), *outcomes],
                        logs={"log/b.log": "error: could not compile `cpk`\nsignal 9 [killed]"},
                    )
                    return completed(args, {}, code)

                printed = io.StringIO()
                with tempfile.TemporaryDirectory() as tmp:
                    root = Path(tmp)
                    with (
                        mock.patch.multiple(
                            mutants,
                            local_mutants=local_mutants,
                            snapshot_source=lambda tree: contextlib.nullcontext(root),
                        ),
                        contextlib.redirect_stdout(printed),
                    ):
                        self.assertEqual(
                            mutants.recheck_windows(
                                [a, b], "cpk", "sometree", root / "recheck"
                            ),
                            returned,
                        )
                self.assertEqual(
                    "the recheck did not finish (exit 4), so its mutants are filed untested"
                    in printed.getvalue(),
                    code == 4,
                )

    def extra_run_crate(
        self, outcomes: dict[str, str], calls: list, raises: tuple[str, ...] = ()
    ):
        """`extra_mutants.run_crate` faked: each call recorded in `calls` as
        (crate, source, only, out). The run of a crate in `raises` raises as a
        failed baseline does. Any other run writes its outcome file under
        `out` afresh, as the real one does: a row for each line of `outcomes`
        (a line to its outcome) that its `only` holds."""

        def run_crate(crate, kinds, tree=None, only=None, source=None, out=None):
            calls.append((crate, source, only, out))
            if crate in raises:
                raise SystemExit("extra_mutants: the baseline failed")
            rows = []
            for line, outcome in outcomes.items():
                if line not in only:
                    continue
                location, _, rest = line.partition(": ")
                path, number = location.rsplit(":", 1)
                kind, description = rest.removeprefix("[").split("] ", 1)
                # The row names the file from the crate's folder.
                self.assertTrue(path.startswith(f"crates/libs/{crate}/"), line)
                rel = path.split("/", 3)[3]
                rows.append(
                    "\t".join([outcome, rel, "0", "1", kind, number, "", description]) + "\n"
                )
            out.mkdir(exist_ok=True)
            extra_mutants.outcomes_path(out, kinds).write_text(
                "".join(rows), encoding="utf-8", newline="\n"
            )
            return [], Counter(), 0.5

        return run_crate

    def recheck_extra(
        self, outcomes: dict[str, str], missed: list[str] | None = None,
        windows: bool = True, raises: tuple[str, ...] = (), crate: str = "elevation",
    ) -> tuple[dict[str, str], str, list[tuple]]:
        """`recheck_remote_extra` over `missed` (the elevation survivor alone
        when None) into a temporary `out`, on a machine that is Windows or
        not, with `extra_mutants.run_crate` faked (`extra_run_crate`): its
        filing, what it printed, and each run's (crate, source, only, whether
        into `out`)."""
        calls = []
        printed = io.StringIO()
        with tempfile.TemporaryDirectory() as tmp:
            # Built before `os.name` is patched: under the patch, `Path` makes a
            # WindowsPath on Linux.
            out = Path(tmp) / "out"
            self.source = Path(tmp).resolve() / "snapshot"
            with (
                mock.patch.object(mutants.os, "name", "nt" if windows else "posix"),
                # The mutation run lock picks its OS call by `os.name`, patched above, so on
                # Linux a real lock would reach for Windows' `msvcrt`. Its own test is
                # `test_a_windows_only_extra_survivor_is_rerun_under_the_mutation_run_lock`.
                mock.patch.object(mutants, "run_lock", lambda path=None: contextlib.nullcontext()),
                # The build slot reads processes by `os.name` too.
                mock.patch.object(mutants.build_slot, "slot", lambda name: contextlib.nullcontext()),
                mock.patch.object(
                    mutants, "snapshot_source",
                    lambda tree: contextlib.nullcontext(self.source),
                ),
                mock.patch.object(
                    extra_mutants, "crate_dir",
                    lambda name, root: root.resolve() / "crates" / "libs" / name,
                ),
                mock.patch.object(
                    extra_mutants, "run_crate", self.extra_run_crate(outcomes, calls, raises)
                ),
                contextlib.redirect_stdout(printed),
            ):
                filing = mutants.recheck_remote_extra(
                    missed or [self.ELEVATION_SURVIVOR], crate, "sometree", out
                )
        calls = [
            (called, source, only, given == out)
            for called, source, only, given in calls
        ]
        return filing, printed.getvalue(), calls

    def test_an_extra_survivor_in_windows_only_code_is_rerun_alone_here(self):
        """Only the line in Windows-only code reruns, on a copy of the tree
        given and into `out`; its catch is returned and said, and the line
        not rerun is not in the filing."""
        filing, printed, calls = self.recheck_extra(
            {self.ELEVATION_SURVIVOR: "caught", self.TEAMS_SURVIVOR: "caught"},
            [self.ELEVATION_SURVIVOR, self.TEAMS_SURVIVOR],
        )
        self.assertEqual(
            calls, [("elevation", self.source, {self.ELEVATION_SURVIVOR}, True)]
        )
        self.assertEqual(filing, {self.ELEVATION_SURVIVOR: "caught"})
        self.assertIn(
            "rechecked on this machine (Windows-only extra mutants): "
            "1 caught, 0 untested, 0 timed out, 0 still missed",
            printed,
        )

    def test_off_windows_an_extra_survivor_is_listed_and_not_rerun(self):
        filing, printed, calls = self.recheck_extra(
            {}, [self.ELEVATION_SURVIVOR, self.TEAMS_SURVIVOR], windows=False
        )
        self.assertEqual((calls, filing), ([], {}))
        self.assertIn("Windows-only extra mutants, not rechecked:", printed)
        self.assertIn(f"  {self.ELEVATION_SURVIVOR}", printed)
        self.assertNotIn(f"  {self.TEAMS_SURVIVOR}", printed)

    def test_each_extra_rerun_line_is_filed_by_its_own_outcome(self):
        """Two lines of one crate rerun, the first caught: the second is filed
        by its outcome, through the same filing table as cargo-mutants'
        outcomes: caught, a survivor when missed, a timeout when timed out, and
        not tested when unviable, untested or with no row at all (the run
        never reached it). The first line's catch holds whatever the
        second's outcome."""
        first, second = self.ELEVATION_SURVIVOR, self.ELEVATION_SECOND
        self.assertEqual(mutants.windows_only_extra([first, second]), [first, second])
        cases = [
            # (the second line's outcome, None for no row; its filing;
            # the print's counts of caught, untested, timed out and missed)
            ("caught", "caught", "2 caught, 0 untested, 0 timed out, 0 still missed"),
            ("missed", "survivor", "1 caught, 0 untested, 0 timed out, 1 still missed"),
            ("timeout", "timeout", "1 caught, 0 untested, 1 timed out, 0 still missed"),
            ("unviable", "untested", "1 caught, 1 untested, 0 timed out, 0 still missed"),
            ("untested", "untested", "1 caught, 1 untested, 0 timed out, 0 still missed"),
            (None, "untested", "1 caught, 1 untested, 0 timed out, 0 still missed"),
        ]
        for outcome, filed, counts in cases:
            with self.subTest(outcome):
                outcomes = {first: "caught"}
                if outcome is not None:
                    outcomes[second] = outcome
                filing, printed, _ = self.recheck_extra(outcomes, [first, second])
                self.assertEqual(filing, {first: "caught", second: filed})
                self.assertIn(counts, printed)

    def test_a_windows_only_extra_survivor_is_rerun_under_the_mutation_run_lock(self):
        """`recheck_remote_extra` holds `run_lock` for the rerun, the mutation
        run lock, in one of the machine's build slots, both taken only once its
        early returns are past."""
        calls, taken, held, slotted = [], [], [], []
        record = None

        def run_crate(*args, **kwargs):
            held.append(set(record.held))
            slotted.append(mutants.build_slot.HELD in os.environ)
            calls.append((args, kwargs))
            return [], Counter(), 0.0

        with tempfile.TemporaryDirectory() as tmp:
            record = run_lock_recording(Path(tmp), taken)
            with (
                # Not `os.name`: the lock is taken for real, by this platform's call.
                mock.patch.object(mutants, "rechecks_here", lambda: True),
                mock.patch.object(mutants, "run_lock", record),
                mock.patch.object(mutants.build_slot, "FOLDER", Path(tmp) / "slots"),
                mock.patch.dict(os.environ),
                mock.patch.object(
                    mutants, "snapshot_source",
                    lambda tree: contextlib.nullcontext(Path(tmp) / "snapshot"),
                ),
                mock.patch.object(
                    extra_mutants, "crate_dir",
                    lambda name, root: root.resolve() / "crates" / "libs" / name,
                ),
                mock.patch.object(extra_mutants, "run_crate", run_crate),
                contextlib.redirect_stdout(io.StringIO()),
            ):
                mutants.recheck_remote_extra(
                    [self.ELEVATION_SURVIVOR], "elevation", "sometree", Path(tmp) / "out"
                )
        self.assertEqual(taken, ["mutants.lock"])
        self.assertEqual(held, [{"mutants.lock"}],
                         "the rerun ran under the mutation run lock")
        self.assertEqual(slotted, [True], "the rerun ran in a build slot")
        (args, kwargs) = calls[0]
        self.assertEqual((args[0], kwargs["only"]),
                         ("elevation", {self.ELEVATION_SURVIVOR}))

    def test_an_extra_recheck_with_nothing_windows_only_runs_and_locks_nothing(self):
        """A job's extra survivors being all ordinary (a `teams_list` line):
        the recheck runs nothing, files nothing, prints nothing and takes no
        lock: the build slot is only for a rerun that builds."""
        taken = []
        printed = io.StringIO()
        with tempfile.TemporaryDirectory() as tmp:
            with (
                mock.patch.object(mutants, "run_lock", run_lock_recording(Path(tmp), taken)),
                mock.patch.object(
                    mutants, "snapshot_source",
                    lambda tree: self.fail("the snapshot was opened"),
                ),
                mock.patch.object(
                    extra_mutants, "run_crate",
                    lambda *a, **k: self.fail("the extra pass ran"),
                ),
                contextlib.redirect_stdout(printed),
            ):
                filing = mutants.recheck_remote_extra(
                    [self.TEAMS_SURVIVOR], "teams_list", "sometree", Path(tmp) / "out"
                )
        self.assertEqual((filing, printed.getvalue(), taken), ({}, "", []))

    def test_an_extra_rerun_that_cannot_start_leaves_its_crate_s_lines_untested(self):
        """Its baseline fails or the lister does not build (both `SystemExit`):
        said, and every line of the crate is filed untested rather than
        ending the finish."""
        lines = [self.ELEVATION_SURVIVOR, self.ELEVATION_SECOND]
        filing, printed, _ = self.recheck_extra(
            {self.ELEVATION_SURVIVOR: "caught"}, lines, raises=("elevation",)
        )
        self.assertEqual(filing, dict.fromkeys(lines, "untested"))
        self.assertIn(
            "the recheck of elevation did not finish (extra_mutants: the baseline failed), "
            "so its survivors are filed untested",
            printed,
        )

    def test_the_extra_recheck_names_the_job_s_crate_not_the_tree_s_own(self):
        """`crate` is the job's own and its folder is read off the job's tree
        (the snapshot), never off `ROOT`: a job for a crate the checkout
        names nothing of still reruns its survivors under that name."""
        line = "crates/libs/newcrate/src/x.rs:9: [call] in f: x"
        calls = []
        run_crate = self.extra_run_crate({line: "caught"}, calls)
        with tempfile.TemporaryDirectory() as tmp:
            out = Path(tmp) / "out"
            with (
                mock.patch.object(
                    mutants, "snapshot_source",
                    lambda tree: contextlib.nullcontext(Path(tmp) / "snapshot"),
                ),
                mock.patch.object(
                    extra_mutants, "crate_dir",
                    lambda name, root: root.resolve() / "crates" / "libs" / name,
                ),
                mock.patch.object(extra_mutants, "run_crate", run_crate),
                contextlib.redirect_stdout(io.StringIO()),
            ):
                filing = mutants.recheck_windows_extra([line], "newcrate", "sometree", out)
        self.assertEqual([(crate, only) for crate, _, only, _ in calls],
                         [("newcrate", {line})])
        self.assertEqual(filing, {line: "caught"})

    def test_windows_only_extra_matches_its_files_untagged_lines_alone(self):
        """The line forms both tools print, tried on each row's two entries
        (`WINDOWS_ONLY_TESTS[i]` and `WINDOWS_ONLY_EXTRA[i]` for row `i`): a
        line of the row's file naming a function of the row matches both; a
        line of another file naming a row function, and a line naming a
        function of the same file the row does not name, match neither. A
        `whole` row's file is Windows-only whole (elevation's `windows.rs`,
        the test runner's `job.rs` and `probe.rs`; the probe builds on Linux
        but only `tests/runner.rs`, itself `#![cfg(windows)]`, drives it), so
        its entries match any line of the file: it gets the top-level shapes
        and expects the match. The forms only the extra pass prints match
        nothing: a `[timeout]` or `[untested]` tag before the kind (only
        missed lines are rechecked), a `[guard]` kind the run does not make.
        The `replace` forms only cargo-mutants prints are tried on the
        non-`whole` rows: for a `replaced` function, one whose own `replace
        <function>` mutant only Windows reaches, its signature's shape (`->`
        for a return type, `with ()` otherwise) matches and the opposite does
        not; for another function of the row neither shape does. Each file
        still defines its functions, and every non-test `fn` of it the row
        does not name is named by no entry of either list (the `in <fn>` line,
        both `replace` shapes, the extra `[call]` line): the lists once named
        files their functions had left, and functions whose mutants die on
        Linux, so they matched nothing."""
        cases = self.WINDOWS_ONLY_CASES
        self.assertEqual(len(mutants.WINDOWS_ONLY_EXTRA), len(cases))
        self.assertEqual(len(mutants.WINDOWS_ONLY_TESTS), len(cases))
        for tests_pattern, pattern, (file, functions, whole, replaced) in zip(
            mutants.WINDOWS_ONLY_TESTS, mutants.WINDOWS_ONLY_EXTRA, cases
        ):
            source = (REPOSITORY / file).read_text(encoding="utf-8")
            for function in replaced:
                # The `replace <fn>` line's form is the signature's: `->` for a
                # function declaring a return type, `with ()` for one returning
                # nothing. The other form is the line for the other kind of
                # signature, which the entry must not match.
                returned = has_return_type(source, function)
                for form, expected in (
                    (f"{file}:9:5: replace {function} -> bool with true", returned),
                    (f"{file}:9:5: replace {function} with ()", not returned),
                ):
                    self.assertEqual(bool(tests_pattern.search(form)), expected, form)
            for function in functions:
                # A `replace <fn>` branch is owed only for the row's
                # `replaced`: for another function of the row it matches a
                # line cargo-mutants never prints or a Linux test kills.
                if not whole and function not in replaced:
                    for form in (
                        f"{file}:9:5: replace {function} with ()",
                        f"{file}:9:5: replace {function} -> bool with true",
                    ):
                        self.assertFalse(tests_pattern.search(form), form)
                self.assertIn(f"fn {function}(", source, file)
                line = (
                    f"{file}:9: [call] in {function}: the push() statement is "
                    "deleted | removed: x.push(0);"
                )
                for tag in ("timeout", "untested"):
                    tagged = line.replace(": [call]", f": [{tag}] [call]")
                    self.assertFalse(pattern.search(tagged), tagged)
                guarded = line.replace("[call]", "[guard]")
                self.assertFalse(pattern.search(guarded), guarded)
            # The line forms both tools print, tried on each list's own entry:
            # one per function of the row, another file's line naming the
            # row's first function, and a function of the file the row does
            # not name (the top-level form for a `whole` row, whose entry
            # matches any line of its file).
            other_file = "crates/libs/cpk/src/lib.rs"
            shared = [
                *(
                    (
                        f"{file}:9:5: replace x -> bool with true in {function}",
                        f"{file}:9: [call] in {function}: x | removed: x();",
                        True,
                    )
                    for function in functions
                ),
                (
                    f"{other_file}:9:5: replace x -> bool with true "
                    f"in {functions[0]}",
                    f"{other_file}:9: [call] in {functions[0]}: x | removed: x();",
                    False,
                ),
                (
                    f"{file}:9:5: replace x -> bool with true"
                    if whole
                    else f"{file}:9:5: replace x -> bool with true "
                    "in unrelated_function",
                    f"{file}:9: [call] at top level: x | removed: x();"
                    if whole
                    else f"{file}:9: [call] in unrelated_function: x | "
                    "removed: x();",
                    whole,
                ),
            ]
            for cargo_line, extra_line, expected in shared:
                self.assertEqual(
                    bool(tests_pattern.search(cargo_line)), expected, cargo_line
                )
                self.assertEqual(
                    bool(pattern.search(extra_line)), expected, extra_line
                )
            if not whole:
                # Every `fn` of the file the row does not name (test code
                # apart) is named by no entry of either list: the lists once
                # kept functions whose mutants die on Linux.
                test_lines = test_code_lines(source.splitlines())
                others = {
                    fn.group(1)
                    for i, text in enumerate(source.splitlines())
                    if i not in test_lines
                    and (fn := FN_ITEM.search(text)) is not None
                    and fn.group(1) not in functions
                }
                for name in others:
                    for line in (
                        f"{file}:9:5: replace x -> bool with true in {name}",
                        f"{file}:9:5: replace {name} with ()",
                        f"{file}:9:5: replace {name} -> bool with true",
                    ):
                        self.assertFalse(
                            any(p.search(line) for p in mutants.WINDOWS_ONLY_TESTS),
                            line,
                        )
                    extra_line = f"{file}:9: [call] in {name}: x | removed: x();"
                    self.assertFalse(
                        any(p.search(extra_line) for p in mutants.WINDOWS_ONLY_EXTRA),
                        extra_line,
                    )

    def test_has_return_type_reads_past_a_wrapped_or_nested_parameter_list(self):
        """`has_return_type` takes the `->` after the parameter list's own
        close, which a wrapped list or a parameter holding parentheses
        (`impl Fn(u8)`) would end early."""
        cases = [
            ("fn f() -> bool {\n", True),
            ("fn f(x: u8) {\n", False),
            ("fn f(\n    x: u8,\n    y: u8,\n) -> Option<u64> {\n", True),
            ("fn f(g: impl Fn(u8)) -> bool {\n", True),
            ("fn f(g: impl Fn(u8) -> bool) {\n", False),
        ]
        for source, expected in cases:
            self.assertEqual(has_return_type(source, "f"), expected, source)


class WindowsOnly(unittest.TestCase):
    """The census holding `WINDOWS_ONLY_CASES` whole: `windows_only` scans the
    crates, and every Windows-only code hit and Windows-only test it finds is
    covered by a row, exempted with a reason or mapped to the code only its
    test catches — so a new `#[cfg(windows)]` item or test fails here instead
    of listing its mutants as survivors a rerun would file again."""

    # (file, function) of a Windows-only code hit owed no row, and why.
    WINDOWS_ONLY_EXEMPT = {
        ("crates/libs/elevation/src/lib.rs", "relaunch_elevated"):
            "cargo-mutants' `replace relaunch_elevated` line for it is excluded "
            "by .cargo/mutants.toml; its one-line body has no other mutant",
        ("crates/studio_core/src/shell/mod.rs", "run_gui"):
            "its `#[cfg(windows)]` lines are free-function calls, which the "
            "extra kinds do not mutate, and its `replace` line is excluded by "
            ".cargo/mutants.toml",
        ("crates/studio_core/src/shell/window_size/mod.rs", "window_icon"):
            "its `cfg!(windows)` picks between two constants; the tests decode "
            "the PNG each arm names, on every platform",
        ("crates/studio_core/src/shell/window_size/mod.rs", "wgpu_options"):
            "its `cfg!(windows)` is an argument to `window_backends`, whose "
            "arms the tests assert on every platform",
        ("crates/studio_core/src/shell/window_size/mod.rs", "hide_title_bar_icon"):
            "its `replace hide_title_bar_icon with ()` line is excluded by "
            ".cargo/mutants.toml; its body holds no other mutant",
        ("crates/dev/test_runner/src/main.rs", "main"):
            "its `replace main with ()` line is excluded by "
            ".cargo/mutants.toml; its one-line body holds no other mutant",
        ("crates/studio/src/main.rs", "attach_parent_console"):
            "its `replace attach_parent_console with ()` line is excluded by "
            ".cargo/mutants.toml; its body holds no other mutant",
        ("crates/studio_core/src/files.rs", "folder_command"):
            "its `cfg` picks the program's name; its one extra mutant, "
            "`command.arg(folder);`, is killed on Linux by "
            "`open_folder_runs_the_system_s_file_manager_on_the_folder`, "
            "which asserts the arguments",
    }

    # (test file, enclosing test function — None for a `#![cfg(windows)]` file
    # or a marker outside every test function) -> ((file, function), ...) the
    # code only it reaches (each needing a WINDOWS_ONLY_CASES row), or why it
    # catches nothing a Linux test does not.
    WINDOWS_ONLY_CATCHERS = {
        ("crates/libs/elevation/src/lib.rs", "is_elevated_matches_the_os_answer"):
            (("crates/libs/elevation/src/lib.rs", "is_elevated"),),
        ("crates/libs/elevation/src/lib.rs", "quoting_round_trips_through_the_os"):
            "drives only `command_line`'s quoting, which `quote_argument_cases` "
            "and `join_arguments_quotes_each_and_separates_with_one_space` "
            "reach on Linux too",
        ("crates/libs/music_export/src/resolve.rs",
         "a_drive_qualified_path_resolves_nowhere"):
            "its `#[cfg(windows)]` blocks feed `resolve_song` the drive-letter "
            "refusal the `C:` literals reach on Linux; the absolute spelling "
            "changes nothing a mutant can take",
        ("crates/studio/src/tests.rs", "the_draft_help_file_is_the_builds_help"):
            "compares the committed draft with `draft_script`'s output, which "
            "`the_draft_script_*` tests cover on Linux; only its Windows arm "
            "differs, the `exe_name!` literal, which has no mutant",
        ("crates/studio/src/gui_log.rs",
         "the_panic_hook_writes_the_panic_and_its_backtrace_to_the_log"):
            "its Windows arm asserts frame 0's module offset, which "
            "`backtrace_lines` takes from `module_base_address`, an argument "
            "holding no mutant; `frame_line`'s two arms have a test on every "
            "platform",
        ("crates/studio_core/src/repro.rs",
         "a_utf8_extra_is_written_with_the_home_folder_as_a_tilde"):
            "its `cfg!(windows)` picks the spelling of the home folder the "
            "platform writes, and the same redaction is asserted on Linux; "
            "`redact_home`'s Windows arm is mapped by `redact.rs`'s own tests",
        ("crates/studio_core/src/shell/window_size/tests.rs",
         "both_openings_carry_the_platform_icon"):
            "its `cfg!(windows)` picks the PNG `window_icon` picks, and the same "
            "comparison runs on Linux with the other PNG",
        ("crates/studio_core/src/shell/window_size/tests.rs",
         "both_openings_carry_the_picked_backends"):
            "its Windows arms check the test's premise, no Vulkan, and the "
            "`cfg!(windows)` that `wgpu_options` passes `window_backends`, "
            "whose arms have their own tests on every platform",
        ("crates/studio/tests/crash_dump.rs", "check_dump"):
            "only the expected exception code differs per OS; the monitor and "
            "dump code its tests drive is exercised on Linux too",
        ("crates/studio/tests/help_cli.rs", "no_member_visible_text_names_4cc_studio"):
            "its `cfg!(windows)` picks the executable name the usage line spells, "
            "and the same assertion runs on Linux with the other name",
        ("crates/studio/tests/launchers.rs", None):
            "drives the bundle's `.bat` launchers end to end; the code under "
            "them (`--log-file`, `export-upgrader upgrade --all`, `compiler "
            "compile`) has its own CLI tests on Linux",
        ("crates/studio/tests/subsystem.rs", None):
            "reads the built exe's PE subsystem field; drives no function a "
            "mutant lives in",
        ("crates/dev/test_runner/tests/runner.rs", None): (
            ("crates/dev/test_runner/src/bin/probe.rs", "main"),
            ("crates/dev/test_runner/src/bin/probe.rs", "parse"),
            ("crates/dev/test_runner/src/main.rs", "run"),
            ("crates/dev/test_runner/src/main.rs", "run_inner"),
            ("crates/dev/test_runner/src/job.rs", "create_port"),
            ("crates/dev/test_runner/src/job.rs", "create_job"),
            ("crates/dev/test_runner/src/job.rs", "assign_self_to_job"),
            ("crates/dev/test_runner/src/job.rs", "hit_memory_limit"),
            ("crates/dev/test_runner/src/job.rs", "failed"),
        ),
        ("crates/studio_core/src/pes_process.rs",
         "processes_lists_this_test_process"):
            (("crates/studio_core/src/pes_process.rs", "processes"),),
        ("crates/studio_core/src/pes_process.rs", "image_path_is_this_test_binary"):
            (("crates/studio_core/src/pes_process.rs", "image_path"),),
        ("crates/studio_core/src/pes_process.rs",
         "running_pes_lists_a_running_game_with_its_exe"):
            (("crates/studio_core/src/pes_process.rs", "probe"),),
        ("crates/studio_core/src/redact.rs",
         "redact_home_matches_any_spelling_of_the_home_folder_on_windows"): (
            ("crates/studio_core/src/redact.rs", "redact_home"),
            ("crates/studio_core/src/redact.rs", "redact_any_spelling"),
        ),
        ("crates/studio_core/src/redact.rs",
         "redact_home_matches_the_escaped_separator_of_a_quoted_string"): (
            ("crates/studio_core/src/redact.rs", "redact_home"),
            ("crates/studio_core/src/redact.rs", "redact_any_spelling"),
        ),
        ("crates/studio_core/src/files.rs",
         "open_folder_runs_the_system_s_file_manager_on_the_folder"):
            "its `#[cfg(windows)] let` only picks the program name the same "
            "test asserts on Linux, and `folder_command`'s `#[cfg(windows)]` "
            "line holds no mutant; the function's one extra mutant is killed "
            "by the same test's argument assertion",
        ("crates/studio_core/src/files.rs",
         "show_in_folder_runs_the_file_manager_on_the_file_s_folder_selecting_the_file"):
            (("crates/studio_core/src/files.rs", "select_command"),),
        ("crates/studio_core/src/settings/common.rs",
         "the_default_pes_folder_names_the_default_version"):
            "asserts the `#[cfg(windows)]` `DEFAULT_PES_FOLDER` const through "
            "`default`/`pes_folder`; the const has no mutant and `default`'s "
            "are caught by `the_defaults_match_the_settings_tables` on Linux too",
        ("crates/studio_core/src/settings/common.rs",
         "pes_folder_pattern_rewrites_only_the_folders_own_year"):
            "its `#[cfg(not(windows))]` twin drives `pes_folder_pattern` with "
            "`/` paths; only the separator spelling differs, and no mutant "
            "picks between them",
        ("crates/studio_core/src/settings/common.rs",
         "the_defaults_match_the_settings_tables"):
            "its `#[cfg(windows)] let` only picks the default the same test "
            "compares on Linux; the `DEFAULT_PES_FOLDER` const has no mutant",
        ("crates/studio_core/src/shell/settings_menu/tests.rs",
         "a_picked_pes_folder_stores_the_year_as_the_pattern"):
            "drives `pes_folder_pattern` and `pes_folder`, reached on Linux by "
            "`common.rs`'s own tests",
        ("crates/studio_core/src/shell/taskbar.rs", None):
            "`#[cfg(windows)] mod window` is the helper module the Windows-only "
            "tests share; no test itself",
        ("crates/studio_core/src/shell/taskbar.rs",
         "a_window_is_given_the_running_programs_relaunch_values"): (
            ("crates/studio_core/src/shell/taskbar.rs", "set_relaunch"),
            ("crates/studio_core/src/shell/taskbar.rs", "set_relaunch_values"),
        ),
        ("crates/studio_core/src/updater/install/tests.rs",
         "the_running_platform_downloads_its_own_archive"):
            "its `cfg!(windows)` picks the archive `ArchiveKind::RUNNING` names, "
            "and the same assertion runs on Linux with the other archive",
        ("crates/studio_core/src/updater/install/tests.rs", "the_bundles_program_is_utw"):
            "its `cfg!(windows)` picks the name `exe_file_name` returns, and the "
            "same assertion runs on Linux with the other name",
        ("crates/studio_core/src/updater/install/tests.rs",
         "the_succeeded_mark_stays_beside_a_backup_that_cannot_be_removed"): (
            ("crates/studio_core/src/updater/install.rs", "remove_temp_folder"),
        ),
        ("crates/tools/export_upgrader/src/staging.rs", "held_without_delete"):
            "a `#[cfg(windows)]` helper the two lock tests share; no test itself",
        ("crates/tools/export_upgrader/src/staging.rs",
         "a_locked_rename_is_retried_until_the_lock_clears"):
            (("crates/tools/export_upgrader/src/staging.rs", "retry_while_locked"),),
        ("crates/tools/export_upgrader/src/staging.rs",
         "finish_staging_aborts_when_the_lock_stays"):
            (("crates/tools/export_upgrader/src/staging.rs", "retry_while_locked"),),
        ("crates/tools/export_upgrader/tests/cli/cli.rs",
         "a_staging_folder_whose_removal_fails_aborts_the_run"):
            (("crates/tools/export_upgrader/src/staging.rs", "retry_while_locked"),),
        ("crates/tools/export_upgrader/src/upgrade/tests.rs",
         "a_publish_whose_rename_fails_reports_no_verdict_line"):
            (("crates/tools/export_upgrader/src/staging.rs", "retry_while_locked"),),
        ("crates/tools/team_compiler/src/bins/installed.rs",
         "the_check_walk_is_unknown_wherever_compile_s_would_report_or_stop"):
            "its `#[cfg(windows)]` only makes the unopenable CPK a folder where "
            "Unix uses a self-symlink; the cannot-open arm is the same on Linux",
        ("crates/tools/team_compiler/src/bins/installed.rs",
         "a_listed_cpk_that_exists_but_cannot_be_opened_is_the_error"):
            "its `#[cfg(windows)]` only makes the unopenable CPK a folder where "
            "Unix uses a self-symlink; the cannot-open arm is the same on Linux",
        ("crates/tools/team_compiler/src/output/deploy.rs",
         "a_staging_whose_lock_cannot_be_opened_is_left"):
            (("crates/tools/team_compiler/src/output/deploy.rs", "sweep_run"),),
        ("crates/tools/team_compiler/src/output/deploy.rs",
         "a_staged_tree_that_cannot_be_renamed_is_copied_into_place"):
            (("crates/tools/team_compiler/src/output/deploy.rs", "promote_tree"),),
        ("crates/tools/team_compiler/src/output/deploy.rs",
         "a_previous_tree_that_cannot_be_removed_fails_the_promotion_and_is_not_overlaid"):
            (("crates/tools/team_compiler/src/output/deploy.rs", "promote_tree"),),
        ("crates/tools/team_compiler/src/output/deploy.rs",
         "a_previous_cpk_held_open_fails_the_promotion_and_every_cpk_keeps_its_old_bytes"):
            "drives `promote_all`'s failed-rename arm, which "
            "`a_folder_where_a_later_cpk_goes_fails_the_run_and_every_cpk_keeps_its_old_bytes` "
            "reaches on Linux through a folder; `promote_all`'s mutants die in "
            "`every_staged_cpk_is_promoted_and_no_old_is_left`",
        ("crates/tools/team_compiler/src/upgrade.rs",
         "a_ticked_cpk_whose_delete_fails_is_reported_dropped_with_the_error"):
            "drives `run`'s failed-delete arm, which holds no mutant in either "
            "tool",
        ("crates/tools/team_compiler/tests/cli/compile.rs",
         "a_previous_cpk_held_open_without_delete_sharing_fails_the_commit_and_is_kept"):
            "drives `promote`'s rename-over-held failure, whose line has no "
            "mutant; `promote`'s mutants die in every successful promote on Linux",
        ("crates/tools/team_compiler/tests/cli/deploy.rs",
         "an_old_cpk_held_open_is_old_cpk_locked_and_the_cpk_is_promoted"): (
            ("crates/tools/team_compiler/src/output/deploy.rs", "probe_download"),
        ),
        ("crates/tools/team_compiler/tests/cli/multicpk.rs",
         "a_locked_teams_part_is_old_cpk_locked_and_no_cpk_of_the_run_is_installed"): (
            ("crates/tools/team_compiler/src/output/deploy.rs", "probe_download"),
        ),
        ("crates/tools/team_compiler/tests/cli/savefile.rs",
         "a_degraded_run_leaves_the_savefile_alone"):
            "holds the old CPK open for `probe_download`'s in-use arm, but with "
            "the arm's guard made `true` the run goes on without deploying, "
            "exits 1 and leaves the save, which is all it asserts; the arm's "
            "catchers are "
            "`an_old_cpk_held_open_is_old_cpk_locked_and_the_cpk_is_promoted` "
            "and "
            "`a_locked_teams_part_is_old_cpk_locked_and_no_cpk_of_the_run_is_installed`",
        ("crates/tools/team_compiler/tests/cli/upgrade.rs",
         "a_cpk_held_open_stops_the_upgrade_naming_it_and_a_second_run_finishes"):
            "drives `rename`'s failure line, which holds no mutant a Linux test "
            "does not also reach (`a_target_held_...` forces the same refusal)",
    }

    def test_every_windows_only_item_and_test_is_covered(self):
        """`windows_only` over every `crates/**/*.rs` (build scripts exempt:
        cargo-mutants lists no mutant there): each code hit is covered by a
        `WINDOWS_ONLY_CASES` row — its function in `functions`, and in
        `replaced` when the hit is the `fn` item itself, a module's file by
        a `whole` row — or has a `WINDOWS_ONLY_EXEMPT` reason; each test key is
        in `WINDOWS_ONLY_CATCHERS`, whose named functions are row-covered. And
        the other way: an EXEMPT entry exempting nothing a row misses, or one
        its file's row holds (an exempt entry cannot waive what a row owes),
        or a CATCHERS key the scan does not find, fails too, so a removed item
        leaves no stale row. Each function a non-`whole` row names is a scan
        hit or named by a CATCHERS test, so a row function the code stops
        reaching fails here."""
        cases = RecheckWindows.WINDOWS_ONLY_CASES
        whole = {file for file, _, whole, _ in cases if whole}
        rows = {file: (functions, replaced) for file, functions, _, replaced in cases}
        failures, hits, keys = [], set(), set()
        # `uncovered`: the hits no row covers, which an EXEMPT entry may
        # claim.
        uncovered = set()
        for path in sorted((REPOSITORY / "crates").rglob("*.rs")):
            if path.name == "build.rs":
                continue
            rel = path.relative_to(REPOSITORY).as_posix()
            text = path.read_text(encoding="utf-8")
            lines = text.splitlines()
            code, tests = windows_only(path, text)
            for line, function in code:
                hits.add((rel, function))
                if function is None:
                    m = MOD_ITEM.search(lines[line - 1])
                    target = rel
                    if m and m.group(2) == ";":
                        name = m.group(1)
                        for sibling in (f"{name}.rs", f"{name}/mod.rs"):
                            candidate = path.parent.joinpath(*sibling.split("/"))
                            if candidate.exists():
                                target = candidate.relative_to(REPOSITORY).as_posix()
                                break
                    if target not in whole:
                        uncovered.add((rel, None))
                        if (rel, None) not in self.WINDOWS_ONLY_EXEMPT:
                            failures.append(
                                windows_only_uncovered(rel, line, "module")
                            )
                    continue
                functions, replaced = rows.get(rel, ([], []))
                is_fn_item = bool(FN_ITEM.search(lines[line - 1]))
                if function in functions and (
                    not is_fn_item or function in replaced
                ):
                    continue
                uncovered.add((rel, function))
                if (rel, function) in self.WINDOWS_ONLY_EXEMPT:
                    continue
                failures.append(
                    windows_only_uncovered(
                        rel, line, "fn" if is_fn_item else "function", function
                    )
                )
            for line, key in tests:
                keys.add((rel, key))
                if (rel, key) not in self.WINDOWS_ONLY_CATCHERS:
                    failures.append(
                        windows_only_uncovered(rel, line, "test", key)
                    )
        failures += exempt_failures(
            self.WINDOWS_ONLY_EXEMPT, hits, uncovered, rows, whole
        )
        for (file, key), value in self.WINDOWS_ONLY_CATCHERS.items():
            if (file, key) not in keys:
                failures.append(
                    f"{file}: {key or '<file>'} in WINDOWS_ONLY_CATCHERS but the scan finds no test"
                )
            if isinstance(value, str):
                continue
            for file, function in value:
                if function not in rows.get(file, ([],))[0] and file not in whole:
                    failures.append(
                        f"{file}: {function} named by WINDOWS_ONLY_CATCHERS but in no WINDOWS_ONLY_CASES row"
                    )
        catchers = {
            (file, function)
            for value in self.WINDOWS_ONLY_CATCHERS.values()
            if not isinstance(value, str)
            for file, function in value
        }
        for file, functions, is_whole, _ in cases:
            for function in functions:
                if not is_whole and (file, function) not in hits | catchers:
                    failures.append(
                        f"{file}: {function} in WINDOWS_ONLY_CASES but neither "
                        "Windows-only code nor named by a WINDOWS_ONLY_CATCHERS "
                        "test"
                    )
        self.assertEqual(failures, [])

    def test_windows_only_uncovered_names_each_table_that_would_cover_the_hit(self):
        """`windows_only_uncovered` names every table that would cover its
        hit: a module hit a `whole` WINDOWS_ONLY_CASES row or
        WINDOWS_ONLY_EXEMPT, a function hit the row's `functions` (and
        `replaced` for the `fn` line itself) or WINDOWS_ONLY_EXEMPT, a test
        WINDOWS_ONLY_CATCHERS."""
        self.assertEqual(
            windows_only_uncovered("a/b.rs", 9, "module"),
            "a/b.rs:9: Windows-only module in no whole WINDOWS_ONLY_CASES "
            "row and no WINDOWS_ONLY_EXEMPT entry",
        )
        self.assertEqual(
            windows_only_uncovered("a/b.rs", 9, "function", "f"),
            "a/b.rs:9: f in no WINDOWS_ONLY_CASES row's functions and no "
            "WINDOWS_ONLY_EXEMPT entry",
        )
        self.assertEqual(
            windows_only_uncovered("a/b.rs", 9, "fn", "f"),
            "a/b.rs:9: f in no WINDOWS_ONLY_CASES row's functions and "
            "replaced and no WINDOWS_ONLY_EXEMPT entry",
        )
        self.assertEqual(
            windows_only_uncovered("a/b.rs", 9, "test", "t"),
            "a/b.rs:9: Windows-only test t in no WINDOWS_ONLY_CATCHERS entry",
        )
        self.assertEqual(
            windows_only_uncovered("a/b.rs", 9, "test"),
            "a/b.rs:9: Windows-only test <file> in no WINDOWS_ONLY_CATCHERS "
            "entry",
        )

    def test_exempt_failures_names_each_way_an_entry_is_wrong(self):
        """`exempt_failures` reports an entry claiming a hit the scan did not
        find, one its row already covers, and one the row itself holds (its
        file a `whole` row, or the function in the row's `functions` while
        missing from its `replaced`: an entry in `hits` and `uncovered`
        alike, since an `fn` hit of a function outside `replaced` is
        uncovered)."""
        hits = {
            ("a/b.rs", "g"),
            ("a/w.rs", "h"),
            ("a/c.rs", "f"),
            ("a/d.rs", "k"),
        }
        uncovered = {("a/w.rs", "h"), ("a/c.rs", "f"), ("a/d.rs", "k")}
        rows = {
            "a/b.rs": (["g"], ["g"]),
            "a/w.rs": (["w"], ["w"]),
            "a/c.rs": (["f", "f2"], ["f2"]),
        }
        whole = {"a/w.rs"}
        exempt = [
            ("a/x.rs", "n"),
            ("a/b.rs", "g"),
            ("a/w.rs", "h"),
            ("a/c.rs", "f"),
            ("a/d.rs", "k"),
        ]
        self.assertEqual(
            exempt_failures(exempt, hits, uncovered, rows, whole),
            [
                "a/x.rs: n in WINDOWS_ONLY_EXEMPT but the scan finds no hit",
                "a/b.rs: g in WINDOWS_ONLY_EXEMPT but a WINDOWS_ONLY_CASES "
                "row covers its hit",
                "a/w.rs: h in WINDOWS_ONLY_EXEMPT but its file's "
                "WINDOWS_ONLY_CASES row holds it",
                "a/c.rs: f in WINDOWS_ONLY_EXEMPT but its file's "
                "WINDOWS_ONLY_CASES row holds it",
            ],
        )

    def test_windows_only_a_cfg_test_mod_decl_covers_no_line_after_it(self):
        """A `#[cfg(test)] mod tests;` declaration opens no test region: the
        `#[cfg(windows)]` function after it is a code hit, not a test."""
        code, tests = windows_only(
            Path("x.rs"),
            "#[cfg(test)]\nmod tests;\n\n#[cfg(windows)]\nfn f() {}\n",
        )
        self.assertEqual((code, tests), ([(5, "f")], []))

    def test_windows_only_a_test_attr_item_is_test_code(self):
        """A `#[cfg(windows)]` inside a `#[test]`-marked or `#[cfg(test)]`-marked
        item is a test hit even outside a `#[cfg(test)]` module and a `tests/`
        file; its key is the enclosing function."""
        code, tests = windows_only(
            Path("x.rs"),
            "#[test]\nfn t() {\n    #[cfg(windows)]\n    let x = 1;\n}\n",
        )
        self.assertEqual((code, tests), ([], [(4, "t")]))
        code, tests = windows_only(
            Path("x.rs"),
            "#[cfg(test)]\nfn helper() {\n    #[cfg(windows)]\n    let x = 1;\n}\n",
        )
        self.assertEqual((code, tests), ([], [(4, "helper")]))

    def test_windows_only_an_inner_cfg_file_is_one_code_hit(self):
        """`#![cfg(windows)]` on a file that is not a test file is one module
        hit (`(line, None)`): the whole file asks a `whole` row, nothing more."""
        code, tests = windows_only(
            Path("x.rs"),
            "#![cfg(windows)]\n\nfn f() {}\n",
        )
        self.assertEqual((code, tests), ([(1, None)], []))

    def test_windows_only_an_inline_windows_mod_is_one_hit(self):
        """A `#[cfg(windows)] mod x { ... }` is one `(line, None)` hit: the
        functions inside ask no row of their own."""
        code, tests = windows_only(
            Path("x.rs"),
            "#[cfg(windows)]\nmod win {\n    fn f() {}\n}\n\n#[cfg(windows)]\nfn g() {}\n",
        )
        self.assertEqual((code, tests), ([(2, None), (7, "g")], []))

    def test_windows_only_a_tests_rs_file_is_test_code(self):
        """A file named `tests.rs` is test code throughout: a `#[cfg(windows)]`
        inside one of its unmarked helper functions is a test hit."""
        code, tests = windows_only(
            Path("tests.rs"),
            "fn helper() {\n    #[cfg(windows)]\n    let x = 1;\n}\n",
        )
        self.assertEqual((code, tests), ([], [(3, "helper")]))

    def test_windows_only_a_cfg_bang_in_a_test_and_the_target_os_spelling_are_test_hits(self):
        """A `cfg!(windows)` arm inside a test is a test hit keyed by the test,
        and `#[cfg(target_os = "windows")]` counts as `#[cfg(windows)]` does."""
        code, tests = windows_only(
            Path("x.rs"),
            "fn f() {}\n\n#[test]\nfn t() {\n    if cfg!(windows) {\n"
            "        assert!(true);\n    }\n}\n\n#[test]\nfn u() {\n"
            '    #[cfg(target_os = "windows")]\n    let x = 1;\n}\n',
        )
        self.assertEqual((code, tests), ([], [(5, "t"), (13, "u")]))

    def test_windows_only_a_generic_impl_line_is_the_enclosing_item(self):
        """A marker directly inside an `impl<T>` block is enclosed by the impl,
        not by the function that closed above it."""
        code, tests = windows_only(
            Path("x.rs"),
            "fn a() {}\n\nimpl<T> X<T> {\n    #[cfg(windows)]\n    type Y = u8;\n}\n",
        )
        self.assertEqual((code, tests), ([(5, None)], []))

    def test_windows_only_cfg_bang_skips_no_mutant_items(self):
        """`cfg!(windows)` inside a `const` has no mutant and is skipped; inside
        a function it is a code hit naming the function."""
        code, tests = windows_only(
            Path("x.rs"),
            "const RUNNING: bool = cfg!(windows);\nconst SPLIT: bool =\n    cfg!(windows);\n"
            "fn f() {\n    let x = cfg!(windows);\n}\n",
        )
        self.assertEqual((code, tests), ([(5, "f")], []))

class MoveResults(unittest.TestCase):
    """`mutants.move_results` retries a results folder's denied move for a
    while — a transient handle (the antivirus, an indexer) releases it — and
    past the bound fails naming both folders; another error is not retried. A
    move to another drive is a checked copy, each of its steps retried the same
    way."""

    def denied_rename(self, failures: int):
        """A `Path.rename` raising PermissionError its first `failures` calls,
        then moving for real; returns (the fake, the count of its calls). Past
        a thousand calls, far beyond the bound's, it fails the test: a retry
        that never ends spins on the fake clock instead of hanging."""
        real = Path.rename
        calls = [0]

        def rename(self, target):
            calls[0] += 1
            if calls[0] > 1000:
                raise AssertionError("move_results never stopped retrying")
            if calls[0] <= failures:
                raise PermissionError(5, "Access is denied", str(target))
            return real(self, target)

        return rename, calls

    def clock(self):
        """`mutants.time` faked: `monotonic` the fake now, `sleep` advancing it."""
        now = [0.0]
        clock = mock.Mock(monotonic=lambda: now[0])
        clock.sleep = mock.Mock(
            side_effect=lambda seconds: now.__setitem__(0, now[0] + seconds)
        )
        return clock

    def test_a_move_denied_twice_then_allowed_moves_the_folder(self):
        with tempfile.TemporaryDirectory() as tmp:
            folder = Path(tmp) / "mutants.out"
            folder.mkdir()
            (folder / "missed.txt").write_text("a survivor\n", encoding="utf-8")
            target = Path(tmp) / "mutants.diff"
            rename, calls = self.denied_rename(2)
            with (
                mock.patch.object(Path, "rename", rename),
                mock.patch.object(mutants, "time", self.clock()),
            ):
                mutants.move_results(folder, target)
            self.assertEqual(calls[0], 3)
            self.assertFalse(folder.exists())
            self.assertEqual(
                (target / "missed.txt").read_text(encoding="utf-8"), "a survivor\n"
            )

    def test_a_move_denied_past_the_bound_fails_naming_both_folders(self):
        with tempfile.TemporaryDirectory() as tmp:
            folder = Path(tmp) / "mutants.out"
            folder.mkdir()
            target = Path(tmp) / "mutants.diff"
            rename, _ = self.denied_rename(10**9)
            with (
                mock.patch.object(Path, "rename", rename),
                mock.patch.object(mutants, "time", self.clock()),
                self.assertRaises(RuntimeError) as raised,
            ):
                mutants.move_results(folder, target)
            self.assertIn(str(folder), str(raised.exception))
            self.assertIn(str(target), str(raised.exception))
            self.assertIsInstance(raised.exception.__cause__, PermissionError)
            self.assertTrue(folder.exists(), "the folder is still where it was")

    def test_a_move_failing_otherwise_raises_at_once(self):
        with tempfile.TemporaryDirectory() as tmp:
            folder = Path(tmp) / "mutants.out"
            folder.mkdir()
            calls = [0]

            def missing(self, target):
                calls[0] += 1
                raise FileNotFoundError(2, "no such file or directory")

            clock = self.clock()
            with (
                mock.patch.object(Path, "rename", missing),
                mock.patch.object(mutants, "time", clock),
                self.assertRaises(FileNotFoundError),
            ):
                mutants.move_results(folder, Path(tmp) / "mutants.diff")
            self.assertEqual(calls[0], 1)
            clock.sleep.assert_not_called()

    def results_on_another_drive(self, tmp: str) -> tuple[Path, Path]:
        """A results folder holding a nested file, and its target; returns (folder, target)."""
        folder = Path(tmp) / "mutants.out"
        (folder / "shard-0").mkdir(parents=True)
        (folder / "missed.txt").write_text("a survivor\n", encoding="utf-8")
        (folder / "shard-0" / "outcomes.json").write_text("{}\n", encoding="utf-8")
        return folder, Path(tmp) / "mutants.diff"

    def cross_drive_rename(self, source: Path):
        """A `Path.rename` that refuses to move `source` as Windows refuses a move to
        another drive (WinError 17, errno EXDEV) and moves anything else for real. Past
        a thousand calls it fails the test, as `denied_rename` does: a retry of the
        refused rename would otherwise spin forever."""
        real = Path.rename
        calls = [0]

        def rename(self, target):
            calls[0] += 1
            if calls[0] > 1000:
                raise AssertionError("move_results never stopped retrying")
            if self == source:
                raise OSError(errno.EXDEV, "The system cannot move the file to a different disk drive")
            return real(self, target)

        return rename

    def test_a_move_across_drives_copies_checks_and_removes_the_source(self):
        with tempfile.TemporaryDirectory() as tmp:
            folder, target = self.results_on_another_drive(tmp)
            with mock.patch.object(Path, "rename", self.cross_drive_rename(folder)):
                mutants.move_results(folder, target)
            self.assertFalse(folder.exists(), "the source removed once copied")
            self.assertEqual((target / "missed.txt").read_text(encoding="utf-8"), "a survivor\n")
            self.assertEqual((target / "shard-0" / "outcomes.json").read_text(encoding="utf-8"), "{}\n")
            self.assertFalse((Path(tmp) / "mutants.diff.partial").exists())

    def test_a_copy_a_cut_short_move_left_is_replaced(self):
        with tempfile.TemporaryDirectory() as tmp:
            folder, target = self.results_on_another_drive(tmp)
            left = Path(tmp) / "mutants.diff.partial"
            left.mkdir()
            (left / "missed.txt").write_text("half", encoding="utf-8")
            (left / "stale.txt").write_text("from the cut-short copy", encoding="utf-8")
            with mock.patch.object(Path, "rename", self.cross_drive_rename(folder)):
                mutants.move_results(folder, target)
            self.assertEqual(sorted(p.name for p in target.iterdir()), ["missed.txt", "shard-0"])
            self.assertEqual((target / "missed.txt").read_text(encoding="utf-8"), "a survivor\n")

    def test_a_copy_that_differs_from_its_source_fails_and_keeps_the_source(self):
        with tempfile.TemporaryDirectory() as tmp:
            folder, target = self.results_on_another_drive(tmp)
            real_copy = shutil.copytree

            # shutil's own recursion calls the patched name too: only the top copy is cut.
            # The file cut is a shard's, so a comparison of the root's files alone passes it.
            def short_copy(source, destination, *args, **kwargs):
                real_copy(source, destination, *args, **kwargs)
                if Path(destination).name == "mutants.diff.partial":
                    (Path(destination) / "shard-0" / "outcomes.json").write_text("{", encoding="utf-8")

            with (
                mock.patch.object(Path, "rename", self.cross_drive_rename(folder)),
                mock.patch.object(mutants.shutil, "copytree", short_copy),
                self.assertRaises(RuntimeError) as raised,
            ):
                mutants.move_results(folder, target)
            self.assertIn(str(folder), str(raised.exception))
            self.assertEqual((folder / "shard-0" / "outcomes.json").read_text(encoding="utf-8"), "{}\n")
            self.assertFalse(target.exists())
            self.assertFalse((Path(tmp) / "mutants.diff.partial").exists())

    def test_a_copy_and_a_source_removal_denied_for_a_while_still_move(self):
        with tempfile.TemporaryDirectory() as tmp:
            folder, target = self.results_on_another_drive(tmp)
            real_copy, real_remove = shutil.copytree, mutants.remove_tree
            denied = {"copy": 1, "remove": 2}

            def copy(source, destination, *args, **kwargs):
                if Path(destination).name == "mutants.diff.partial" and denied["copy"]:
                    denied["copy"] -= 1
                    (Path(destination) / "shard-0").mkdir(parents=True)
                    raise PermissionError(5, "Access is denied", str(source))
                return real_copy(source, destination, *args, **kwargs)

            def remove(path):
                if path == folder and denied["remove"]:
                    denied["remove"] -= 1
                    raise PermissionError(5, "Access is denied", str(path))
                real_remove(path)

            with (
                mock.patch.object(Path, "rename", self.cross_drive_rename(folder)),
                mock.patch.object(mutants.shutil, "copytree", copy),
                mock.patch.object(mutants, "remove_tree", remove),
                mock.patch.object(mutants, "time", self.clock()),
            ):
                mutants.move_results(folder, target)
            self.assertEqual(denied, {"copy": 0, "remove": 0}, "premise: both were denied")
            self.assertFalse(folder.exists(), "the source removed once allowed")
            self.assertEqual((target / "shard-0" / "outcomes.json").read_text(encoding="utf-8"), "{}\n")
            self.assertFalse((Path(tmp) / "mutants.diff.partial").exists())

    def test_a_source_removal_denied_past_the_bound_fails_naming_both_folders(self):
        with tempfile.TemporaryDirectory() as tmp:
            folder, target = self.results_on_another_drive(tmp)
            real_remove = mutants.remove_tree

            def remove(path):
                if path == folder:
                    raise PermissionError(5, "Access is denied", str(path))
                real_remove(path)

            with (
                mock.patch.object(Path, "rename", self.cross_drive_rename(folder)),
                mock.patch.object(mutants, "remove_tree", remove),
                mock.patch.object(mutants, "time", self.clock()),
                self.assertRaises(RuntimeError) as raised,
            ):
                mutants.move_results(folder, target)
            self.assertIn(str(folder), str(raised.exception))
            self.assertIn(str(target), str(raised.exception))
            self.assertIsInstance(raised.exception.__cause__, PermissionError)
            self.assertEqual((target / "missed.txt").read_text(encoding="utf-8"), "a survivor\n")


class DiffRun(unittest.TestCase):
    """`mutants_diff`'s output and its results folder (the run itself, its
    driver jobs: `driver_test.py`)."""

    def setUp(self):
        tmp = tempfile.TemporaryDirectory()
        self.addCleanup(tmp.cleanup)
        self.root = Path(tmp.name)
        self.results = self.root / "mutants.diff"
        for patcher in (
            mock.patch.object(mutants_diff, "ROOT", self.root),
            mock.patch.object(mutants_diff, "RESULTS", self.results),
            mock.patch.object(mutants, "mutant_crate", lambda file: file.split("/")[2]),
        ):
            patcher.start()
            self.addCleanup(patcher.stop)

    def test_the_output_is_utf8_whatever_the_console_takes(self):
        """`mutants_diff` prints survivors, which quote any character of the
        source, as `mutants.py` does (`RemoteExtra`'s test of the same)."""
        console = io.TextIOWrapper(io.BytesIO(), encoding="cp1252")
        with (
            mock.patch.object(sys, "stdout", console),
            mock.patch.object(mutants, "working_tree", lambda: HEAD_TREE),
            mock.patch.object(
                subprocess, "run",
                lambda args, **kwargs: completed(args, kwargs, 1, stderr="no"),
            ),
        ):
            self.assertEqual(mutants_diff.main(["mutants_diff.py"]), 1)
            print("✕")
        self.assertEqual(console.encoding, "utf-8")

    def test_the_plain_mode_diffs_base_against_the_working_tree_under_its_paths(self):
        """`main` diffs `base` (`HEAD` when none is given) against the working
        tree under the paths given (`crates` when none is), in the
        repository and capturing its output, hands the diff's bytes, the
        tree and what they cover to `diff_run`, and returns its code. The
        fake answers as `subprocess.run` does (`completed`), so a diff read
        as text (which would be CRLF on Windows) reaches `diff_run` as such."""
        diffed, ran = [], []

        def run(args, **kwargs):
            diffed.append((args, kwargs.get("cwd"), kwargs.get("capture_output")))
            return completed(args, kwargs, stdout="the diff")

        with (
            mock.patch.object(mutants, "working_tree", lambda: HEAD_TREE),
            mock.patch.object(subprocess, "run", run),
            mock.patch.object(mutants_diff, "diff_run", lambda *args: ran.append(args) or 3),
        ):
            self.assertEqual(mutants_diff.main(["mutants_diff.py"]), 3)
            self.assertEqual(
                mutants_diff.main(
                    ["mutants_diff.py", "HEAD~3", "crates/libs/cpk", "crates/libs/fpk"]
                ),
                3,
            )
        root = mutants_diff.ROOT
        self.assertEqual(diffed, [
            (["git", "diff", "HEAD", HEAD_TREE, "--", "crates"], root, True),
            (["git", "diff", "HEAD~3", HEAD_TREE, "--", "crates/libs/cpk", "crates/libs/fpk"],
             root, True),
        ])
        self.assertEqual(ran, [
            (b"the diff", HEAD_TREE, "under crates since HEAD"),
            (b"the diff", HEAD_TREE, "under crates/libs/cpk crates/libs/fpk since HEAD~3"),
        ])

    def keep(self, folder: Path, text: str) -> None:
        folder.mkdir()
        (folder / "missed_all.txt").write_text(text, encoding="utf-8")

    def test_a_diff_queuing_no_job_sets_the_last_results_aside_through_the_next_run(self):
        """A diff whose crates each have no mutant on its lines queues no job:
        the run exits 0 with the last results set aside, and a second such run
        leaves them there rather than replacing them with nothing."""
        self.keep(self.results, "the last run's survivor\n")
        diff = (
            b"diff --git a/crates/libs/cpk/src/lib.rs b/crates/libs/cpk/src/lib.rs\n"
            b"--- a/crates/libs/cpk/src/lib.rs\n"
            b"+++ b/crates/libs/cpk/src/lib.rs\n"
            b"@@ -1,1 +1,2 @@\n"
            b" context\n"
            b"+added\n"
        )
        queued = []
        with (
            mock.patch.object(mutants, "ROOT", self.root),
            mock.patch.object(driver, "running", lambda: True),
            mock.patch.object(driver, "queue", lambda crate, **_: queued.append(crate)),
            mock.patch.object(mutants, "run_lock", contextlib.nullcontext),
            contextlib.redirect_stdout(io.StringIO()),
        ):
            for _ in range(2):
                self.assertEqual(mutants_diff.diff_run(diff, HEAD_TREE, "a diff"), 0)
                self.assertFalse(self.results.exists())
                self.assertEqual(
                    (self.root / "mutants.diff.old" / "missed_all.txt").read_text(
                        encoding="utf-8"
                    ),
                    "the last run's survivor\n",
                )
        self.assertEqual(queued, ["cpk", "cpk"])

    def test_an_empty_folder_is_never_kept_over_the_last_results(self):
        self.results.mkdir()
        self.keep(self.root / "mutants.diff.old", "kept\n")
        mutants.set_aside(self.results)
        self.assertFalse(self.results.exists())
        self.assertEqual(
            (self.root / "mutants.diff.old" / "missed_all.txt").read_text(encoding="utf-8"),
            "kept\n",
        )


class Closure(unittest.TestCase):
    """`mutants_diff --checked <crate> [<commit>]` records the commit `crate`'s
    last triaged whole run was launched from in `.cargo/mutants_checked.toml`,
    and `mutants_diff --closure [crate ...]` runs the diff run over what
    changed in each crate since its own, a crate with none counted untested."""

    CRATES = ("cpk", "fpc", "fpk")
    COMMITS = {"cpk": "a" * 40, "fpc": "b" * 40, "fpk": "c" * 40}
    TREE = "d" * 40
    HEADER = (
        "# Each crate's commit its last triaged whole-crate run was launched from;\n"
        "# `just mutants-checked` writes it, `just mutants-closure` diffs since it.\n"
        "\n"
    )

    def setUp(self):
        tmp = tempfile.TemporaryDirectory()
        self.addCleanup(tmp.cleanup)
        self.root = Path(tmp.name)
        self.checked = self.root / ".cargo" / "mutants_checked.toml"
        self.checked.parent.mkdir(parents=True)
        self.dirs = {name: self.root / "crates" / "libs" / name for name in self.CRATES}
        for patcher in (
            mock.patch.object(mutants_diff, "ROOT", self.root),
            mock.patch.object(mutants_diff, "RESULTS", self.root / "mutants.diff"),
            mock.patch.object(mutants_diff, "CHECKED", self.checked),
            mock.patch.object(mutants_diff, "ROLLING", self.root / "mutants.rolling"),
            mock.patch.object(
                extra_mutants, "workspace_crates",
                lambda root: dict(self.dirs),
            ),
        ):
            patcher.start()
            self.addCleanup(patcher.stop)

    def test_write_checked_keeps_the_header_orders_by_crate_and_moves_ones_line(self):
        self.checked.write_text(self.HEADER + "[checked]\n", encoding="utf-8")
        # Written out of name order, the file still lists them sorted.
        mutants_diff.write_checked("fpc", self.COMMITS["fpc"], self.checked)
        mutants_diff.write_checked("cpk", self.COMMITS["cpk"], self.checked)
        self.assertEqual(
            mutants_diff.read_checked(self.checked),
            {"cpk": self.COMMITS["cpk"], "fpc": self.COMMITS["fpc"]},
        )
        written = self.checked.read_text(encoding="utf-8")
        self.assertEqual(
            written,
            self.HEADER
            + "[checked]\n"
            + f'cpk = "{self.COMMITS["cpk"]}"\n'
            + f'fpc = "{self.COMMITS["fpc"]}"\n',
        )
        # Writing a crate again changes only its line, header and order kept.
        mutants_diff.write_checked("cpk", self.COMMITS["fpk"], self.checked)
        self.assertEqual(
            self.checked.read_text(encoding="utf-8"),
            written.replace(self.COMMITS["cpk"], self.COMMITS["fpk"]),
        )
        # A missing file reads as no crate checked.
        self.assertEqual(
            mutants_diff.read_checked(self.root / "none.toml"), {}
        )

    def checked_mode(self, args, resolves=True, ancestor=True):
        """`mutants_diff.main` on `--checked args` with git stubbed: `rev-parse`
        answers the full `sha` (or fails), `merge-base` the ancestor question.
        Returns its code, the subprocess argument lists, the output and `sha`."""
        calls = []
        sha = "e" * 40

        def run(argv, **kwargs):
            calls.append(argv)
            if argv[1:3] == ["rev-parse", "--verify"]:
                return completed(
                    argv, kwargs, 0 if resolves else 1, stdout=f"{sha}\n" if resolves else ""
                )
            if argv[1:3] == ["merge-base", "--is-ancestor"]:
                return completed(argv, kwargs, 0 if ancestor else 1)
            if argv[1] == "diff":
                return completed(argv, kwargs, 1, stderr="err")
            return self.fail(f"unexpected subprocess {argv}")

        out = io.StringIO()
        with (
            mock.patch.object(subprocess, "run", run),
            mock.patch.object(mutants, "working_tree", lambda: self.TREE),
            contextlib.redirect_stdout(out),
        ):
            code = mutants_diff.main(["mutants_diff.py", "--checked", *args])
        return code, calls, out.getvalue(), sha

    def kept_run(
        self, crate: str = "cpk", commit: str = "e" * 40, *,
        code: int = 0, extra_pass: bool | None = True, result: bool = True,
    ) -> Path:
        """A kept whole-crate run of `crate` under `ROLLING`: `launched_from.txt`
        at `commit` (the `rev-parse` stub's sha by default) and, with `result`,
        a `result.json` of `code` and a `job.json` carrying
        `extra_pass` unless it is None. Without `result` the folder holds
        `launched_from.txt` alone, as a run filed before the driver does."""
        run = mutants_diff.ROLLING / crate
        run.mkdir(parents=True, exist_ok=True)
        (run / "launched_from.txt").write_text(commit + "\n", encoding="utf-8")
        if result:
            (run / "result.json").write_text(
                json.dumps({"code": code, "untested": []}), encoding="utf-8"
            )
            (run / "job.json").write_text(
                json.dumps({} if extra_pass is None else {"extra_pass": extra_pass}),
                encoding="utf-8",
            )
        return run

    def test_checked_refuses_a_commit_that_is_no_ancestor_and_an_unknown_crate(self):
        self.checked.write_text(
            self.HEADER + f'[checked]\ncpk = "{self.COMMITS["cpk"]}"\n',
            encoding="utf-8",
        )
        kept = self.checked.read_bytes()
        for args, kwargs, why in (
            (("cpk", "deadbee"), {"ancestor": False}, "not an ancestor of HEAD"),
            (("cpk", "deadbee"), {"resolves": False}, "does not resolve"),
            (("nope", "deadbee"), {}, "no workspace crate named nope"),
        ):
            code, _, out, _ = self.checked_mode(args, **kwargs)
            self.assertEqual(code, 1, args)
            self.assertIn(why, out)
            self.assertEqual(self.checked.read_bytes(), kept)

    def test_checked_writes_the_full_sha_rev_parse_gave(self):
        code, calls, out, sha = self.checked_mode(("cpk", "deadbee"))
        self.assertEqual(code, 0)
        self.assertIn(["git", "rev-parse", "--verify", "deadbee^{commit}"], calls)
        # The recorded and printed sha is the resolved one, not the argument.
        self.assertEqual(mutants_diff.read_checked(self.checked), {"cpk": sha})
        self.assertIn(f"mutants_diff: cpk checked at {sha}", out)

    def closure(self, args, diffs: dict, run_result: int = 0, failing=()):
        """`mutants_diff.main` on `--closure args` with each crate's `git diff`
        answered from `diffs` (empty when absent), `working_tree` at TREE and
        `run_jobs` stubbed to return `run_result`. Returns its code, the `git diff`
        argument lists, `run_jobs`' arguments when it ran, and the output."""
        calls = []

        def git(argv, **kwargs):
            calls.append(argv)
            if argv[1] == "diff":
                crate = argv[-1].rsplit("/", 1)[-1]
                if crate in failing:
                    return completed(argv, kwargs, 128, stderr="fatal: bad object")
                return completed(argv, kwargs, stdout=diffs.get(crate, b"").decode())
            return self.fail(f"unexpected subprocess {argv}")

        ran = {}
        out = io.StringIO()
        with (
            mock.patch.object(subprocess, "run", git),
            mock.patch.object(mutants, "working_tree", lambda: self.TREE),
            mock.patch.object(mutants, "run_lock", contextlib.nullcontext),
            mock.patch.object(
                mutants_diff, "run_jobs",
                lambda *a: ran.__setitem__("args", a) or run_result,
            ),
            contextlib.redirect_stdout(out),
        ):
            code = mutants_diff.main(["mutants_diff.py", "--closure", *args])
        return code, calls, ran.get("args"), out.getvalue()

    def test_closure_diffs_each_recorded_crate_since_its_own_commit(self):
        cpk_diff = b"diff --git a/crates/libs/cpk/src/lib.rs b/crates/libs/cpk/src/lib.rs\n"
        # cpk has a record and changed since it, fpc has one and did not, fpk
        # has none: the run's diff is cpk's alone and fpk is named unrecorded,
        # its mutants counted untested (the 1 joining the run's 0).
        for name in ("cpk", "fpc"):
            mutants_diff.write_checked(name, self.COMMITS[name], self.checked)
        code, calls, ran, out = self.closure(["cpk", "fpc", "fpk"], {"cpk": cpk_diff})
        self.assertEqual(code, 1)
        self.assertEqual(
            calls,
            [
                ["git", "diff", self.COMMITS["cpk"], self.TREE, "--", "crates/libs/cpk"],
                ["git", "diff", self.COMMITS["fpc"], self.TREE, "--", "crates/libs/fpc"],
            ],
        )
        self.assertIsNotNone(ran)
        self.assertEqual(ran, (cpk_diff, self.TREE))
        line = next(l for l in out.splitlines() if "no triaged whole run" in l)
        self.assertIn("fpk", line)
        self.assertNotIn("cpk", line)
        self.assertNotIn("fpc", line)
        # With every crate recorded the run's own code passes through.
        mutants_diff.write_checked("fpk", self.COMMITS["fpk"], self.checked)
        code, _, _, _ = self.closure(["cpk", "fpc", "fpk"], {"cpk": cpk_diff}, run_result=2)
        self.assertEqual(code, 2)

    def test_closure_leaves_out_an_excluded_crate(self):
        cpk_diff = b"diff --git a/crates/libs/cpk/src/lib.rs b/crates/libs/cpk/src/lib.rs\n"
        for name in ("cpk", "fpc"):
            mutants_diff.write_checked(name, self.COMMITS[name], self.checked)
        # fpk, unrecorded, would make the code 1 (the test above); excluded, it is named
        # and left out, and so is fpc's diff, named or not.
        with mock.patch.object(mutants, "EXCLUDED_CRATES", frozenset({"fpc", "fpk"})):
            for args in (["cpk", "fpc", "fpk"], []):
                code, calls, ran, out = self.closure(args, {"cpk": cpk_diff})
                self.assertEqual(code, 0, args)
                self.assertEqual(calls, [["git", "diff", self.COMMITS["cpk"], self.TREE, "--", "crates/libs/cpk"]])
                self.assertEqual(ran, (cpk_diff, self.TREE))
                self.assertIn("fpc, fpk left out: in mutants.EXCLUDED_CRATES", out)
                self.assertNotIn("no triaged whole run", out)

    def test_closure_refuses_an_unknown_crate_and_a_failed_diff(self):
        code, calls, ran, out = self.closure(["nope"], {})
        self.assertEqual((code, calls, ran), (1, [], None))
        self.assertIn("no workspace crate named nope", out)
        # A diff git could not take is a failure, never an empty diff.
        mutants_diff.write_checked("cpk", self.COMMITS["cpk"], self.checked)
        code, _, ran, out = self.closure(["cpk"], {"cpk": b"x"}, failing={"cpk"})
        self.assertEqual((code, ran), (1, None))
        self.assertIn("fatal: bad object", out)

    def test_checked_reads_the_rolling_runs_commit_and_refuses_another(self):
        """`--checked <crate>` alone records the commit the crate's kept
        whole-crate run was launched from; a typed commit must be that one."""
        code, _, out, _ = self.checked_mode(("cpk",))
        self.assertEqual(code, 1)
        self.assertIn("no whole-crate run of cpk", out)
        self.kept_run(commit="1" * 40)
        # rev-parse answers "e" * 40: not the kept run's commit.
        code, _, out, _ = self.checked_mode(("cpk", "HEAD"))
        self.assertEqual(code, 1)
        self.assertIn("launched from " + "1" * 40, out)
        self.assertIn("to record another run", out)
        self.assertEqual(mutants_diff.read_checked(self.checked), {})
        self.kept_run()
        code, calls, out, sha = self.checked_mode(("cpk",))
        self.assertEqual(code, 0)
        self.assertIn(["git", "rev-parse", "--verify", sha + "^{commit}"], calls)
        self.assertEqual(mutants_diff.read_checked(self.checked), {"cpk": sha})

    def test_checked_refuses_a_kept_run_that_measured_less_than_the_crate(self):
        """A kept run that failed (a run that left mutants untested ends 1)
        or ran without its extra pass is refused rather than recorded: the
        closure would otherwise diff past lines nobody measured. A folder
        holding `launched_from.txt` alone, a run filed before the driver, is
        refused too; codes 0, 2 and 3 are recorded."""
        for kwargs, why in (
            ({"result": False}, "no result.json"),
            ({"code": 1}, "exit code 1"),
            ({"code": 4}, "exit code 4"),
            ({"extra_pass": None}, "no extra pass"),
            ({"extra_pass": False}, "no extra pass"),
        ):
            with self.subTest(**kwargs):
                self.kept_run(**kwargs)
                code, _, out, _ = self.checked_mode(("cpk",))
                self.assertEqual(code, 1, out)
                self.assertIn(why, out)
                self.assertIn("just mutants cpk", out)
                self.assertEqual(mutants_diff.read_checked(self.checked), {})
        for run_code in (0, 2, 3):
            with self.subTest(run_code=run_code):
                self.checked.unlink(missing_ok=True)
                self.kept_run(code=run_code)
                self.assertEqual(mutants_diff.read_checked(self.checked), {})
                code, _, _, sha = self.checked_mode(("cpk",))
                self.assertEqual(code, 0)
                self.assertEqual(mutants_diff.read_checked(self.checked), {"cpk": sha})

    def test_closure_with_nothing_changed_and_a_crate_unrecorded_runs_nothing(self):
        mutants_diff.write_checked("cpk", self.COMMITS["cpk"], self.checked)
        code, calls, ran, out = self.closure(["cpk", "fpk"], {})
        self.assertEqual(code, 1)
        self.assertIsNone(ran)
        self.assertIn("no triaged whole run on record for fpk", out)
        self.assertEqual(calls, [["git", "diff", self.COMMITS["cpk"], self.TREE, "--", "crates/libs/cpk"]])
        # No crate named: every workspace crate, the unrecorded ones listed.
        code, calls, ran, out = self.closure([], {})
        self.assertEqual(code, 1)
        self.assertEqual(len(calls), 1)
        self.assertIn("no triaged whole run on record for fpc, fpk", out)


class FetchList(unittest.TestCase):
    """`REMOTE_FETCH_LIST`, the files a VPS shard's fetch packs, run over a
    shard's folder in a temporary directory."""

    def setUp(self):
        tmp = tempfile.TemporaryDirectory()
        self.addCleanup(tmp.cleanup)
        self.root = Path(tmp.name)

    def listed(self, outcomes: str | None) -> set[str]:
        """What `REMOTE_FETCH_LIST` prints over a `mutants.out` holding `outcomes` as its
        outcomes.json (None: no such file), three mutant logs and a summary list."""
        clone = self.root / "clone"
        logs = clone / "mutants.out" / "log"
        logs.mkdir(parents=True, exist_ok=True)
        for name in ("caught.log", "unviable.log", "missed.log", "untested.log"):
            (logs / name).write_text("log\n", encoding="utf-8")
        (clone / "mutants.out" / "caught.txt").write_text("x\n", encoding="utf-8")
        if outcomes is None:
            (clone / "mutants.out" / "outcomes.json").unlink(missing_ok=True)
        else:
            (clone / "mutants.out" / "outcomes.json").write_text(outcomes, encoding="utf-8")
        printed = subprocess.run(
            [sys.executable, "-"], input=mutants.REMOTE_FETCH_LIST, cwd=clone,
            capture_output=True, text=True, check=True,
        ).stdout
        return {Path(line).as_posix() for line in printed.splitlines()}

    def test_the_fetch_list_leaves_out_only_the_caught_mutants_logs(self):
        # Nextest's 104: it could not list the tests, so none failed and the log is kept.
        outcomes = {"outcomes": [
            caught_outcome("caught", {"Failure": 100}),
            caught_outcome("untested", {"Failure": 104}),
            {"summary": "Unviable", "log_path": "log/unviable.log"},
            {"summary": "MissedMutant", "log_path": "log/missed.log"},
        ]}
        self.assertEqual(self.listed(json.dumps(outcomes)), {
            "mutants.out/caught.txt", "mutants.out/outcomes.json",
            "mutants.out/log/unviable.log", "mutants.out/log/missed.log",
            "mutants.out/log/untested.log",
        })

    def test_the_fetch_list_brings_an_extra_shard_s_pass_home(self):
        """An extra shard's pass leaves its record under the shard's
        `extra_mutants.out/` — `run.json`, `missed_<crate>.txt`, the outcomes
        tsvs — all small, all fetched, while the caught-log filter still holds."""
        outcomes = {"outcomes": [caught_outcome("caught", {"Failure": 100})]}
        extra = self.root / "clone" / "extra_mutants.out"
        extra.mkdir(parents=True)
        (extra / "run.json").write_text("{}\n", encoding="utf-8")
        (extra / "missed_cpk.txt").write_text("x\n", encoding="utf-8")
        (extra / "outcomes_bool.tsv").write_text("caught\tx\n", encoding="utf-8")
        listed = self.listed(json.dumps(outcomes))
        self.assertIn("extra_mutants.out/run.json", listed)
        self.assertIn("extra_mutants.out/missed_cpk.txt", listed)
        self.assertIn("extra_mutants.out/outcomes_bool.tsv", listed)
        self.assertNotIn("mutants.out/log/caught.log", listed)

    def test_an_outcomes_file_it_cannot_read_keeps_every_log(self):
        logs = {
            "mutants.out/caught.txt", "mutants.out/log/caught.log",
            "mutants.out/log/unviable.log", "mutants.out/log/missed.log",
            "mutants.out/log/untested.log",
        }
        self.assertEqual(self.listed(None), logs)
        self.assertEqual(self.listed('{"outcomes": [{"summ'), logs | {"mutants.out/outcomes.json"})
        # Another shape, the first outcome's log already taken as caught before the second
        # fails: the list still keeps it.
        other_shape = json.dumps({"outcomes": [
            caught_outcome("caught", {"Failure": 100}), {"log_path": "x"},
        ]})
        self.assertEqual(self.listed(other_shape), logs | {"mutants.out/outcomes.json"})


class RemoteRefusal(unittest.TestCase):
    """`remote_refusal` through the host's states, for the remote gates and
    the checkpoint's pipeline before them."""

    def refusal(
        self, gates: int = 3, free: int = 100 * 2**30, shard: int = 3, hang: str | None = None,
        disk_fails: bool = False, lane_shard: bool = True, disk_oserror: bool = False,
    ) -> str | None:
        """The refusal, given `lane_shard`, with the host's systemd answering
        `gates` for the gates' unit and `shard` for the driver's shard unit,
        and its disk `free` bytes free. The call named `hang` (a unit's status
        call, or `"disk"` for `remote_disk_use`'s) hangs, raising
        `TimeoutExpired` when it has a timeout and failing the test when not,
        since it would never return; with `disk_fails` the disk call exits 1,
        and with `disk_oserror` it raises `OSError` instead of answering.
        Each unit probed goes to `self.probed`."""
        self.probed = []

        def ssh(host, command, **kwargs):
            if mutants.REMOTE_TMPDIR in command:
                return disk_use(host, command, kwargs)
            codes = {mutants.GATES_UNIT: gates, mutants.SHARD_UNIT: shard}
            unit = command.split()[-1]
            if unit not in codes:
                self.fail(f"an unexpected ssh call: {command}")
            self.probed.append(unit)
            if unit == hang:
                self.assertIn("timeout", kwargs, f"the {unit} call has no timeout")
                raise subprocess.TimeoutExpired(command, kwargs["timeout"])
            return completed([host, command], kwargs, codes[unit])

        def disk_use(host, command, kwargs):
            if (gates != 3 or (lane_shard and shard != 3)
                    or hang in (mutants.GATES_UNIT, mutants.SHARD_UNIT)):
                self.fail(
                    f"remote_disk_use emptied the host's tmp with the gates probe "
                    f"at {gates}, the shard probe at {shard} and {hang!r} hung"
                )
            if hang == "disk":
                self.assertIn("timeout", kwargs, "the disk call has no timeout")
                raise subprocess.TimeoutExpired(command, kwargs["timeout"])
            if disk_oserror:
                raise OSError("no ssh")
            if disk_fails:
                self.assertTrue(kwargs.get("check"), "the disk call's failure is not raised")
                return completed([host, command], kwargs, 1)
            return completed([host, command], kwargs, stdout=f"{2**20}\n{free // 1024}\n")

        with (
            mock.patch.object(mutants, "ssh", ssh),
            contextlib.redirect_stdout(io.StringIO()),
        ):
            return mutants.remote_refusal("bonfire", lane_shard=lane_shard)

    def test_a_free_host_stops_the_run_only_for_the_gates_the_link_or_its_disk(self):
        self.assertIn("gates-remote", self.refusal(gates=0))
        self.assertEqual(self.refusal(gates=255), "cannot reach bonfire")
        self.assertIsNone(self.refusal(gates=3))
        self.assertIn(
            "below the floor",
            self.refusal(gates=3, free=mutants.REMOTE_FREE_FLOOR - 1),
        )

    def test_a_shard_of_the_driver_s_vps_lane_stops_the_run(self):
        self.assertIn("VPS lane is running a shard", self.refusal(shard=0))
        self.assertEqual(self.refusal(shard=255), "cannot reach bonfire")

    def test_a_status_call_that_hangs_reads_as_an_unreachable_host(self):
        """Each status call carries a timeout, so a link that hangs stops the
        run rather than the caller."""
        for unit in (mutants.GATES_UNIT, mutants.SHARD_UNIT):
            with self.subTest(unit=unit):
                self.assertEqual(self.refusal(hang=unit), "cannot reach bonfire")

    def test_a_disk_call_that_hangs_or_fails_reads_as_an_unreachable_host(self):
        """The disk call empties the host's tmp before it reads the disk, so
        it carries a status call's timeout too. One that cannot start reads
        the same."""
        self.assertEqual(self.refusal(hang="disk"), "cannot reach bonfire")
        self.assertEqual(self.refusal(disk_fails=True), "cannot reach bonfire")
        self.assertEqual(self.refusal(disk_oserror=True), "cannot reach bonfire")

    def test_without_the_lane_s_shard_a_running_shard_refuses_nothing(self):
        """The pipeline's pre-check leaves a running shard to `just
        gates-remote`, which holds the lane and waits for it."""
        self.assertIsNone(self.refusal(shard=0, lane_shard=False))
        self.assertEqual(self.probed, [mutants.GATES_UNIT])
        self.assertIn("below the floor", self.refusal(
            shard=0, lane_shard=False, free=mutants.REMOTE_FREE_FLOOR - 1
        ))

    def test_remote_state_returns_the_clone_s_head_and_tree(self):
        """`remote_state` reads the clone's `HEAD` and its tree in one call,
        (None, None) without a clone, and raises when the call fails."""
        def ssh(host, command, **kwargs):
            return completed([host, command], kwargs, stdout="h\nt\n")

        with mock.patch.object(mutants, "ssh", ssh):
            self.assertEqual(mutants.remote_state("bonfire"), ("h", "t"))

        def empty(host, command, **kwargs):
            return completed([host, command], kwargs)

        with mock.patch.object(mutants, "ssh", empty):
            self.assertEqual(mutants.remote_state("bonfire"), (None, None))

        def failed(host, command, **kwargs):
            return completed([host, command], kwargs, 1, stderr="no such ref")

        with (
            mock.patch.object(mutants, "ssh", failed),
            self.assertRaisesRegex(RuntimeError, "probing bonfire failed"),
        ):
            mutants.remote_state("bonfire")


class GatesRemote(unittest.TestCase):
    """`just gates-remote` (`remote_gates.py`): the refusal, the snapshot's
    transfer and the unit's start under the remote lock, so a launch from
    another tree cannot race the clone; and `just remote <command>`, one
    `cargo` or `just` command sent the same way."""

    @contextlib.contextmanager
    def gate(
        self, *, refusal=None, remote_tree="t2", remote_just="just 1.0",
        run_code=0, interrupt=False, hold="made", hold_code=0, alive=True,
        takeover_code=0, busy_polls=0,
        poll_code=3, sleep=None, hang=(), release_code=0, write_code=0,
        clean_code=0, clean_stderr="",
        clean_stdout=(
            "a cargo or rustc process is building in the clone's tree; "
            "nothing done\n"
        ),
    ):
        """`remote_gates.main`'s seams stubbed: host `bonfire`, this tree `t`,
        the remote clone's `remote_tree`, `remote_refusal` answering `refusal`,
        the host's just at `remote_just`, the job file's write exiting
        `write_code` and the unit's run exiting `run_code`,
        or raising `KeyboardInterrupt` when `interrupt`. The VPS lane's hold
        call prints `hold` and exits `hold_code`; a process it names runs
        here when `alive` (each pid asked about lands in `self.pids_asked`),
        and the write that takes it over exits `takeover_code`. The shard unit's first
        `busy_polls` polls answer 0 (running), the next ones `poll_code`. The
        wait's sleep is the probe `sleep`, then `sleep(seconds)` when given.
        The hold's deletion exits `release_code`, and the cleanup call exits
        `clean_code`, printing `clean_stdout` (the script's refusal line by
        default) and `clean_stderr`. A call
        whose tag is in `hang`
        (one `probe.calls` tags, `version` for the just version probe, or
        `stop` for the unit's stop call, which no probe tags)
        hangs: it raises `TimeoutExpired` when given a timeout, and fails the
        test when not, since it would never return.
        Yields `(probe, snapshotted, calls, out)`: `calls` holds each ssh's
        remote command and stdin, in order; `probe.calls` tags the hold
        `hold`, its takeover `takeover`, a shard poll `poll` and the hold's
        deletion `release`."""
        snapshotted, calls, out = [], [], io.StringIO()
        self.pids_asked = []
        polls = []

        def hangs(tag, remote, kwargs):
            if tag in hang:
                self.assertIn("timeout", kwargs, f"the {tag} call has no timeout")
                raise subprocess.TimeoutExpired(remote, kwargs["timeout"])

        def ssh(host, remote, **kwargs):
            calls.append((remote, kwargs.get("input")))
            code = run_code if "systemd-run" in remote else 0
            stdout = remote_just if "--version" in remote else ""
            stderr = ""
            if remote.startswith(f"if [ -e {mutants.VPS_HOLD} ]"):
                probe("hold")
                hangs("hold", remote, kwargs)
                code, stdout = hold_code, f"{hold}\n"
            elif remote == f"echo {os.getpid()} > {mutants.VPS_HOLD}":
                probe("takeover")
                hangs("takeover", remote, kwargs)
                code = takeover_code
            elif remote == f"systemctl is-active --quiet {mutants.SHARD_UNIT}":
                probe("poll")
                hangs("poll", remote, kwargs)
                polls.append(remote)
                code = 0 if len(polls) <= busy_polls else poll_code
            elif remote == f"rm -f {mutants.VPS_HOLD}":
                probe("release")
                hangs("release", remote, kwargs)
                code = release_code
            elif remote.endswith("just --version"):
                hangs("version", remote, kwargs)
            elif remote.startswith("cat > "):
                code = write_code
            elif "systemd-run" in remote:
                self.assertIn(f"--unit={mutants.GATES_UNIT}", remote)
                probe("unit")
                if interrupt:
                    raise KeyboardInterrupt
            elif "systemctl stop" in remote:
                hangs("stop", remote, kwargs)
            elif "bash -s" in remote:
                probe("clean")
                code, stdout, stderr = clean_code, clean_stdout, clean_stderr
            return completed(
                [host, remote], kwargs, code, stdout=stdout, stderr=stderr
            )

        def remote_refusal(host, lane_shard=True):
            # The gates' own refusal still covers a shard the lane started
            # after the wait's last poll.
            self.assertTrue(lane_shard, "the gates' refusal leaves out the lane's shard")
            probe("refusal")
            return refusal

        with tempfile.TemporaryDirectory() as tmp:
            with (
                lock_probes(Path(tmp)) as probe,
                mock.patch.object(mutants, "remote_host", lambda: "bonfire"),
                mock.patch.object(
                    mutants, "working_tree", lambda: probe("working_tree") or "t"
                ),
                mock.patch.object(mutants, "remote_refusal", remote_refusal),
                mock.patch.object(
                    remote_gates.subprocess, "run",
                    lambda args, **kwargs: completed(args, kwargs, stdout="just 1.0"),
                ),
                mock.patch.object(mutants, "ssh", ssh),
                mock.patch.object(
                    mutants, "snapshot",
                    lambda tree: snapshotted.append(tree) or probe("snapshot") or "t",
                ),
                mock.patch.object(
                    mutants, "remote_state", lambda host: (None, remote_tree)
                ),
                mock.patch.object(mutants, "transfer", lambda *a: probe("transfer")),
                mock.patch.object(mutants, "remote_memory_max", lambda host: 2**30),
                mock.patch.object(
                    remote_gates.psutil, "pid_exists",
                    lambda pid: self.pids_asked.append(pid) or alive,
                ),
                mock.patch.object(
                    time, "sleep",
                    lambda seconds: probe(f"sleep {seconds}") or (sleep and sleep(seconds)),
                ),
                contextlib.redirect_stdout(out),
            ):
                yield probe, snapshotted, calls, out

    def test_the_launch_takes_the_remote_lock(self):
        with self.gate() as (probe, snapshotted, calls, out):
            self.assertEqual(remote_gates.main([]), 0)
        self.assertEqual(
            probe.calls,
            [
                ("working_tree", set()), ("hold", set()), ("poll", set()),
                ("refusal", {"remote"}), ("snapshot", {"remote"}),
                ("transfer", {"remote"}), ("unit", {"remote"}),
                ("clean", {"remote"}), ("release", set()),
            ],
        )
        # The snapshot is of the tree read before the lock's wait, not a
        # fresh `snapshot()` inside it.
        self.assertEqual(snapshotted, ["t"])

    def test_a_job_file_that_cannot_be_written_starts_no_unit(self):
        """The write of the unit's script fails on the host: the run raises
        before the unit starts, and the lane's hold is still deleted."""
        with self.gate(write_code=1) as (probe, snapshotted, calls, out):
            with self.assertRaises(subprocess.CalledProcessError):
                remote_gates.main([])
        tags = [tag for tag, _held in probe.calls]
        self.assertNotIn("unit", tags)
        self.assertEqual(tags[-1], "release")

    def test_a_command_keeps_the_cache_and_returns_its_code(self):
        """`just remote cargo test -p cpk` runs the command quoted for the
        host's bash (`shlex.join`: a filter with a space reaches it as typed),
        cleans no `target/` — the clone's cache is for its reruns — and its
        exit code is the run's."""
        with self.gate(run_code=7) as (probe, snapshotted, calls, out):
            code = remote_gates.main(["cargo", "test", "-p", "cpk", "a b", "--", "-x"])
        self.assertEqual(code, 7)
        self.assertNotIn("clean", [tag for tag, _held in probe.calls])
        job = next(stdin for remote, stdin in calls if "cat >" in remote)
        self.assertIn(b"cargo test -p cpk 'a b' -- -x", job)

    def test_an_up_to_date_remote_tree_is_not_sent_again(self):
        with self.gate(remote_tree="t") as (probe, snapshotted, calls, out):
            self.assertEqual(remote_gates.main([]), 0)
        self.assertNotIn("transfer", [tag for tag, _held in probe.calls])

    def test_a_command_other_than_cargo_or_just_is_refused(self):
        with self.gate() as (probe, snapshotted, calls, out):
            self.assertEqual(remote_gates.main(["rm", "-rf", "target"]), 1)
        self.assertEqual(calls, [])
        self.assertEqual(probe.calls, [])

    def test_a_recipe_that_reads_what_changed_is_refused(self):
        """`gates-changed`, `test-changed` and `commit-messages` read the diff
        or the messages since a base, which the remote's HEAD — the snapshot
        commit — empties or misreads: refused with nothing sent."""
        for recipe in ("gates-changed", "test-changed", "commit-messages"):
            with self.subTest(recipe=recipe):
                with self.gate() as (probe, snapshotted, calls, out):
                    self.assertEqual(remote_gates.main(["just", recipe]), 1)
                    self.assertEqual(calls, [])
                    self.assertIn("gates-remote", out.getvalue())

    def test_a_busy_host_or_other_gates_refuse(self):
        """Nothing is sent past the VPS lane's hold, which is deleted again."""
        with self.gate(refusal="a busy host") as (probe, snapshotted, calls, out):
            self.assertEqual(remote_gates.main([]), 1)
        self.assertEqual(
            [tag for tag, _held in probe.calls],
            ["working_tree", "hold", "poll", "refusal", "release"],
        )
        self.assertEqual(len(calls), 3, "the hold, the poll and the deletion")
        self.assertIn("a busy host", out.getvalue())

    def test_the_vps_lane_s_hold_is_made_before_the_lock_and_deleted_last(self):
        """The hold lands before the remote lock's wait, the run waits out the
        lane's running shard polling, sleeping between polls, and deletes the
        hold after the unit and the clean step."""
        with self.gate(busy_polls=2) as (probe, snapshotted, calls, out):
            self.assertEqual(remote_gates.main([]), 0)
        sleep = f"sleep {mutants.LOCK_POLL_SECONDS}"
        self.assertEqual(
            probe.calls,
            [
                ("working_tree", set()), ("hold", set()),
                ("poll", set()), (sleep, set()), ("poll", set()), (sleep, set()),
                ("poll", set()),
                ("refusal", {"remote"}), ("snapshot", {"remote"}),
                ("transfer", {"remote"}), ("unit", {"remote"}),
                ("clean", {"remote"}), ("release", set()),
            ],
        )
        self.assertEqual(out.getvalue().count("waiting for the mutation driver's VPS shard"), 1)

    def test_a_hold_that_was_there_before_stays(self):
        with self.gate(hold="kept") as (probe, snapshotted, calls, out):
            self.assertEqual(remote_gates.main([]), 0)
        self.assertIn("unit", [tag for tag, _held in probe.calls])
        self.assertNotIn("release", [tag for tag, _held in probe.calls])

    def test_the_hold_made_names_this_run_s_process(self):
        with self.gate() as (probe, snapshotted, calls, out):
            self.assertEqual(remote_gates.main([]), 0)
        # The whole command, since the fake answers it without running its shell.
        hold = mutants.VPS_HOLD
        self.assertEqual(
            calls[0][0],
            f"if [ -e {hold} ]; then echo kept $(cat {hold}); "
            f"else echo {os.getpid()} > {hold} && echo made; fi",
        )

    def test_a_stale_hold_is_taken_over_and_deleted(self):
        """A hold naming a process that no longer runs here was left by a run
        that ended without deleting it: this run writes its own process into
        it and deletes it when it ends. One made by hand (empty) or naming a
        process still running stays, with no write to it, and so does one
        whose takeover's write fails or hangs."""
        with self.gate(hold="kept 4242", alive=False) as (probe, snapshotted, calls, out):
            self.assertEqual(remote_gates.main([]), 0)
        tags = [tag for tag, _held in probe.calls]
        self.assertEqual(tags[:4], ["working_tree", "hold", "takeover", "poll"])
        self.assertEqual(tags[-1], "release")
        self.assertEqual(self.pids_asked, [4242])
        self.assertIn(
            f"{mutants.VPS_HOLD} on bonfire names process 4242, which no longer runs: "
            "this run takes it over",
            out.getvalue(),
        )
        for options in (
            {"hold": "kept", "alive": False},
            {"hold": "kept 4242", "alive": True},
        ):
            with self.subTest(**options):
                with self.gate(**options) as (probe, snapshotted, calls, out):
                    self.assertEqual(remote_gates.main([]), 0)
                tags = [tag for tag, _held in probe.calls]
                self.assertNotIn("takeover", tags)
                self.assertNotIn("release", tags)
        for options in ({"takeover_code": 1}, {"hang": ("takeover",)}):
            with self.subTest(**options):
                with self.gate(hold="kept 4242", alive=False, **options) as (
                    probe, snapshotted, calls, out
                ):
                    self.assertEqual(remote_gates.main([]), 0)
                tags = [tag for tag, _held in probe.calls]
                self.assertIn("takeover", tags)
                self.assertNotIn("release", tags)
                self.assertIn("this run could not take it over: it stays", out.getvalue())
                self.assertNotIn("this run takes it over", out.getvalue())

    def test_an_interrupt_still_deletes_the_hold_the_run_made(self):
        """Ctrl+C in the unit's run, or in the wait for the lane's shard."""
        with self.gate(interrupt=True) as (probe, snapshotted, calls, out):
            self.assertEqual(remote_gates.main([]), 130)
        tags = [tag for tag, _held in probe.calls]
        self.assertEqual(tags[-3:], ["unit", "clean", "release"])

        def interrupt(seconds):
            raise KeyboardInterrupt

        with self.gate(busy_polls=1, sleep=interrupt) as (probe, snapshotted, calls, out):
            with self.assertRaises(KeyboardInterrupt):
                remote_gates.main([])
        self.assertEqual(
            [tag for tag, _held in probe.calls],
            ["working_tree", "hold", "poll", f"sleep {mutants.LOCK_POLL_SECONDS}", "release"],
        )

    def test_an_unreachable_host_stops_the_run_at_the_hold_or_the_wait(self):
        """Exit 255 on the hold's call: nothing else runs. On a poll: the hold
        made is deleted, and nothing else runs."""
        for options, tags in (
            ({"hold_code": 255, "hold": ""}, ["working_tree", "hold"]),
            ({"poll_code": 255}, ["working_tree", "hold", "poll", "release"]),
        ):
            with self.subTest(**options):
                with self.gate(**options) as (probe, snapshotted, calls, out):
                    self.assertEqual(remote_gates.main([]), 1)
                self.assertEqual([tag for tag, _held in probe.calls], tags)
                self.assertEqual(probe.taken, [], "no lock taken")
                self.assertEqual(snapshotted, [])
                self.assertIn("cannot reach bonfire", out.getvalue())

    def test_a_hung_call_ends_as_an_unreachable_host(self):
        """The hold's call, a shard poll or the just version probe that hangs
        past its timeout stops the run as an unreachable host does; a hung
        deletion warns, and the run keeps its own exit code."""
        for hang, tags, code in (
            ("hold", ["working_tree", "hold"], 1),
            ("poll", ["working_tree", "hold", "poll", "release"], 1),
            ("version", ["working_tree", "hold", "poll", "refusal", "release"], 1),
            ("release", None, 0),
        ):
            with self.subTest(hang=hang):
                with self.gate(hang=(hang,)) as (probe, snapshotted, calls, out):
                    self.assertEqual(remote_gates.main([]), code)
                if tags is not None:
                    self.assertEqual([tag for tag, _held in probe.calls], tags)
                    self.assertIn("cannot reach bonfire", out.getvalue())
                else:
                    self.assertIn("unit", [tag for tag, _held in probe.calls])
                    self.assertIn(f"could not delete {mutants.VPS_HOLD}", out.getvalue())

    def test_a_failed_deletion_of_the_hold_is_said(self):
        with self.gate(release_code=1) as (probe, snapshotted, calls, out):
            self.assertEqual(remote_gates.main([]), 0)
        self.assertEqual([tag for tag, _held in probe.calls][-1], "release")
        self.assertIn(
            f"could not delete {mutants.VPS_HOLD} on bonfire: the VPS lane takes no new "
            "shard until it is deleted",
            out.getvalue(),
        )
        with self.gate() as (probe, snapshotted, calls, out):
            self.assertEqual(remote_gates.main([]), 0)
        self.assertNotIn("could not delete", out.getvalue())

    def test_a_command_takes_and_deletes_the_hold_too(self):
        with self.gate() as (probe, snapshotted, calls, out):
            self.assertEqual(remote_gates.main(["cargo", "test", "-p", "cpk"]), 0)
        tags = [tag for tag, _held in probe.calls]
        self.assertEqual(tags[:3], ["working_tree", "hold", "poll"])
        self.assertEqual(tags[-2:], ["unit", "release"])

    def test_a_just_version_mismatch_refuses(self):
        with self.gate(remote_just="just 2.0") as (probe, snapshotted, calls, out):
            self.assertEqual(remote_gates.main([]), 1)
        self.assertIn("versions differ", out.getvalue())
        self.assertEqual(snapshotted, [])
        self.assertNotIn("transfer", [tag for tag, _held in probe.calls])

    def test_an_interrupt_or_a_dropped_link_stops_the_unit_then_cleans(self):
        """Ctrl+C or a dropped link (ssh's 255) ends the `--wait` here while
        the unit runs on at the host, so the run stops it — once, best
        effort — before the whole gates' `target/` clean."""
        for interrupt, code in ((True, 130), (False, 255)):
            with self.subTest(interrupt=interrupt):
                with self.gate(interrupt=interrupt, run_code=code) as (
                    probe, snapshotted, calls, out
                ):
                    self.assertEqual(remote_gates.main([]), code)
                remotes = [remote for remote, _stdin in calls]
                self.assertLess(
                    remotes.index(f"sudo -n systemctl stop {mutants.GATES_UNIT}"),
                    remotes.index("bash -s -- --delete"),
                )

    def test_an_interrupted_command_stops_the_unit_but_cleans_nothing(self):
        with self.gate(interrupt=True) as (probe, snapshotted, calls, out):
            self.assertEqual(remote_gates.main(["cargo", "test", "-p", "cpk"]), 130)
        remotes = [remote for remote, _stdin in calls]
        self.assertIn(f"sudo -n systemctl stop {mutants.GATES_UNIT}", remotes)
        self.assertNotIn("bash -s -- --delete", remotes)

    def test_a_failed_cleanup_is_said_and_keeps_the_run_s_code(self):
        """The cleanup's own output is printed when it fails; the run's code
        stays the gates'."""
        with self.gate(clean_code=1) as (probe, snapshotted, calls, out):
            self.assertEqual(remote_gates.main([]), 0)
        line = next(
            line for line in out.getvalue().splitlines() if "cleanup" in line
        )
        # The whole line, so the script's output is shown as text, not as a
        # bytes object's repr.
        self.assertEqual(
            line,
            "the cleanup of the clone's build cache on bonfire failed (exit 1): "
            "a cargo or rustc process is building in the clone's tree; nothing done",
        )
        # An ssh failure (exit 255) prints nothing on stdout and the ssh error
        # on stderr, which is shown the same way.
        with self.gate(
            clean_code=255, clean_stdout="",
            clean_stderr="ssh: connect to host bonfire port 22: Connection timed out",
        ) as (probe, snapshotted, calls, out):
            self.assertEqual(remote_gates.main([]), 0)
        line = next(
            line for line in out.getvalue().splitlines() if "cleanup" in line
        )
        self.assertEqual(
            line,
            "the cleanup of the clone's build cache on bonfire failed (exit 255): "
            "ssh: connect to host bonfire port 22: Connection timed out",
        )
        with self.gate() as (probe, snapshotted, calls, out):
            self.assertEqual(remote_gates.main([]), 0)
        self.assertNotIn("cleanup", out.getvalue())

    def test_a_stop_call_that_times_out_changes_nothing(self):
        """The stop is best effort: one that hangs ends at its timeout, and
        the run keeps its code and still deletes the hold."""
        with self.gate(interrupt=True, hang=("stop",)) as (probe, snapshotted, calls, out):
            self.assertEqual(remote_gates.main([]), 130)
        remotes = [remote for remote, _stdin in calls]
        self.assertIn(f"sudo -n systemctl stop {mutants.GATES_UNIT}", remotes)
        tags = [tag for tag, _held in probe.calls]
        self.assertNotIn("stop", tags)
        self.assertEqual(tags[-1], "release")


class GatesRemoteCheck(unittest.TestCase):
    """`remote_gates.py --check`, asked before the gates are started on the
    remote beside a checkpoint: the refusal they would meet, asked under the
    remote lock, with the VPS lane's running shard left out, since the gates
    wait for that shard themselves."""

    def check(self, host="bonfire", refusal=None):
        """`remote_gates.main(["--check"])` with `host` as the remote and
        `remote_refusal` answering `refusal`: its exit code and what it
        printed. Each refusal asked lands in `self.asked` as its host and
        `lane_shard`, and the locks then held in `self.probe.calls`."""
        self.asked, out = [], io.StringIO()

        def remote_refusal(asked_host, lane_shard=True):
            self.asked.append((asked_host, lane_shard))
            self.probe("refusal")
            return refusal

        with (
            tempfile.TemporaryDirectory() as tmp,
            lock_probes(Path(tmp)) as self.probe,
            mock.patch.object(mutants, "remote_host", lambda: host),
            mock.patch.object(mutants, "remote_refusal", remote_refusal),
            mock.patch.object(mutants, "ssh", lambda *args, **kwargs: no_ssh()),
            contextlib.redirect_stdout(out),
        ):
            code = remote_gates.main(["--check"])
        return code, out.getvalue()

    def test_a_remote_that_can_take_the_gates_passes(self):
        self.assertEqual(self.check(), (0, ""))
        self.assertEqual(self.asked, [("bonfire", False)])
        self.assertEqual(self.probe.calls, [("refusal", {"remote"})])

    def test_a_refusal_is_printed_and_fails(self):
        code, printed = self.check(refusal="cannot reach bonfire")
        self.assertEqual(code, 1)
        self.assertIn("cannot reach bonfire", printed)

    def test_an_unset_remote_is_a_refusal(self):
        code, printed = self.check(host=None)
        self.assertEqual(code, 1)
        self.assertIn("STUDIO_MUTANTS_REMOTE is not set", printed)
        self.assertEqual(self.asked, [])


@unittest.skipUnless(sys.platform == "linux", "the script reads /proc")
class RemoteCleanTarget(unittest.TestCase):
    """`remote_clean_target.sh`, run against a temporary home: it refuses to
    remove the clone's `target/` while a cargo or rustc process builds in the
    clone's tree, and only then (a build elsewhere does not count: a driver
    shard's in its own copy of the tree, or one in a folder whose name starts
    with the tree's)."""

    def setUp(self):
        tmp = tempfile.TemporaryDirectory()
        self.addCleanup(tmp.cleanup)
        self.home = Path(tmp.name) / "home"
        self.target = self.home / "studio-mutants" / "tree" / "target"
        self.target.mkdir(parents=True)
        (self.target / "CACHEDIR.TAG").write_text("", encoding="utf-8")
        self.bin = Path(tmp.name) / "bin"
        self.bin.mkdir()
        # `systemctl is-active` answers 3 (inactive), so only a build in the
        # clone's tree can refuse the removal.
        (self.bin / "systemctl").write_text("#!/bin/bash\nexit 3\n", encoding="utf-8")
        (self.bin / "systemctl").chmod(0o755)

    def clean(self, *args: str) -> subprocess.CompletedProcess:
        env = {
            "HOME": str(self.home),
            "PATH": f"{self.bin}:{os.environ['PATH']}",
        }
        return subprocess.run(
            ["bash", str(remote_gates.CLEAN_TARGET), *args],
            capture_output=True, text=True, env=env,
        )

    def fake_build(self, name: str) -> Path:
        """A process named `name` that runs until killed: a script, whose
        process takes the script's name. A copy of `sleep` would not do: where
        the coreutils are one multicall binary, a copy run as `cargo` finds no
        tool of that name and exits at once."""
        path = self.bin / name
        path.write_text("#!/bin/bash\nwhile :; do sleep 0.2; done\n", encoding="utf-8")
        path.chmod(0o755)
        return path

    def test_only_a_build_in_the_clone_s_tree_refuses_the_removal(self):
        cargo = self.fake_build("cargo")
        building = subprocess.Popen(
            [str(cargo), "60"], cwd=self.home / "studio-mutants" / "tree"
        )
        try:
            refused = self.clean("--delete")
            self.assertEqual(refused.returncode, 1, refused.stdout + refused.stderr)
            self.assertIn("cargo or rustc", refused.stdout)
            self.assertTrue(self.target.exists(), "the target was kept")
        finally:
            building.kill()
            building.wait()
        # A rustc building in a subfolder of the tree refuses it too, alone:
        # the tree itself is not this process's folder.
        rustc = self.fake_build("rustc")
        crates = self.home / "studio-mutants" / "tree" / "crates" / "x"
        crates.mkdir(parents=True)
        building = subprocess.Popen([str(rustc), "60"], cwd=crates)
        try:
            refused = self.clean("--delete")
            self.assertEqual(refused.returncode, 1, refused.stdout + refused.stderr)
            self.assertIn("cargo or rustc", refused.stdout)
            self.assertTrue(self.target.exists(), "the target was kept")
        finally:
            building.kill()
            building.wait()
        # Builds outside the tree do not count: a driver shard's in its own
        # copy of the tree, and one in a folder sharing the tree's name.
        elsewhere = self.home / "studio-driver" / "tmp"
        elsewhere.mkdir(parents=True)
        tree_other = self.home / "studio-mutants" / "tree-other"
        tree_other.mkdir(parents=True)
        buildings = [
            subprocess.Popen([str(cargo), "60"], cwd=folder)
            for folder in (elsewhere, tree_other)
        ]
        try:
            cleaned = self.clean("--delete")
            self.assertEqual(cleaned.returncode, 0, cleaned.stdout + cleaned.stderr)
            self.assertFalse(self.target.exists(), "the target was removed")
        finally:
            for building in buildings:
                building.kill()
            for building in buildings:
                building.wait()


class ExtraRun(unittest.TestCase):
    """`extra_mutants.run_crate` with the lister, the copy and `cargo nextest run` stubbed:
    how each mutant's outcome is decided, and what lands in its files."""

    SOURCE = b"true " * 15
    # Per mutant, in turn: the build phase's (exit code, output), the test
    # phase's (None when the build decided it — no test runs), and the outcome
    # the pair must give.
    TESTS = [
        ((0, ""), (None, ""), "timeout"),
        ((0, ""), (0, "        PASS [   0.309s] (13/14) pes_strings "
                    "tests::an_absent_section_or_string_is_none\n"
                    "     Summary [   0.313s] 14 tests run: 14 passed, 0 skipped"),
         "missed"),
        ((101, "error[E0308]: `?` operator has incompatible types\n"
               "error: could not compile `pes_strings` (lib) due to 1 previous error"),
         None, "unviable"),
        ((0, ""), (100, "        FAIL [   0.289s] (11/14) pes_strings "
                       "tests::an_absent_section_or_string_is_none\n"
                       "     Summary [   0.411s] 14 tests run: 13 passed, 1 failed, "
                       "0 skipped\n"
                       "error: test run failed"), "caught"),
        # A test binary killed while its tests ran is caught, not untested: the
        # mutant made the test blow up (as cargo-mutants counts it).
        ((0, ""), (100, "     SIGKILL [   4.120s] ( 9/14) pes_strings "
                       "tests::an_absent_section_or_string_is_none\n"
                       "     Summary [   9.405s] 14 tests run: 13 passed, 1 failed, "
                       "0 skipped"), "caught"),
        ((101, "error: could not compile `cpk` (lib)\nCaused by:\n  process didn't exit "
               "successfully: `rustc --crate-name cpk` (signal: 9, SIGKILL: kill)"),
         None, "untested"),
        # A test binary that lost its console never ran its tests, whatever nextest says.
        ((0, ""), (100, "        ABORT [   0.003s] ( 1/14) pes_strings "
                       "tests::an_absent_section_or_string_is_none\n"
                       "           - with code 0xc0000142: The application failed to "
                       "initialize properly."), "untested"),
        ((101, "error: failed to run custom build command for `cpk v0.1.0`\nCaused by:\n  "
               "No space left on device (os error 28)"), None, "untested"),
        # A test binary that ran out of memory is a catch, as a SIGKILLed one is.
        ((0, ""), (100, "        FAIL [   0.289s] (11/14) pes_strings "
                       "tests::an_absent_section_or_string_is_none\n"
                       "memory allocation of 25769803776 bytes failed\n"
                       "error: test run failed"), "caught"),
        # A test phase that broke before or around the tests is no catch either.
        ((0, ""), (101, "error: failed to run custom build command for `cpk v0.1.0`\n"
                       "Caused by:\n  No space left on device (os error 28)"), "untested"),
        # Nor is a build that fails outside the 101 the mutant's compilation
        # takes, "could not compile" text or not.
        ((100, "error: could not compile `cpk` (lib)"), None, "untested"),
    ]

    def setUp(self):
        tmp = tempfile.TemporaryDirectory()
        self.addCleanup(tmp.cleanup)
        self.tmp = Path(tmp.name)
        self.out_dir = self.tmp / "extra_mutants.out"
        self.rows = [
            ["src/lib.rs", str(5 * i), str(5 * i + 4), "bool", "1", "false",
             f"flip {i + 1} | removed: true"]
            for i in range(len(self.TESTS))
        ]

        def extract_tree(tree, dest):
            (dest / "crates/libs/cpk/src").mkdir(parents=True)
            (dest / "crates/libs/cpk/src/lib.rs").write_bytes(self.SOURCE)
            (dest / ".cargo").mkdir()
            (dest / ".cargo" / "mutants.toml").write_text(
                "timeout_multiplier = 5.0\nminimum_test_timeout = 150\n"
                'exclude_globs = ["crates/libs/cpk/src/excluded.rs"]\n',
                encoding="utf-8",
            )

        stale = {"path": "crates/libs/cpk/src/read.rs", "kind": "bool",
                 "description": "flip 11 | removed: true", "why": "an equivalent flip"}
        for patcher in (
            mock.patch.object(mutants, "LOCAL_TMPDIR", self.tmp / "copies"),
            mock.patch.object(mutants, "extract_tree", extract_tree),
            mock.patch.object(extra_mutants, "OUT_DIR", self.out_dir),
            mock.patch.object(extra_mutants, "crate_dir",
                              lambda name, root: (root / "crates/libs/cpk").resolve()),
            mock.patch.object(extra_mutants, "list_mutants", lambda directory: self.rows),
            mock.patch.object(extra_mutants, "exclusions", lambda root: [stale]),
            mock.patch.object(extra_mutants, "baseline_seconds", lambda crate, cwd, jobs: 1.0),
        ):
            patcher.start()
            self.addCleanup(patcher.stop)

    def patched_index(self, cwd: Path) -> int:
        """The `self.rows` index of the mutant patched into the copy at `cwd`:
        the stubs learn which mutant a call is for from the patched file
        itself, two jobs calling them at once in no fixed order."""
        data = (cwd / "crates/libs/cpk/src/lib.rs").read_bytes()
        changed = [
            index for index, row in enumerate(self.rows)
            if data[int(row[1]):int(row[1]) + len(row[5])] == row[5].encode()
        ]
        assert len(changed) == 1, changed
        return changed[0]

    def run_crate(
        self, results, only=None, selection=None, lines=None, tree=HEAD_TREE, **kwargs
    ):
        """`results`: per row of `self.rows`, the mutant's (build result, test
        result) pair — the test result None when the build decides it — or an
        exception for `build` to raise; the test result may be a callable
        taking `(crate, cwd, timeout)`. `selection` is a path the run reads as
        its selection file; `self.filters` records each mutant's expression
        (None: the full suite) and `self.last_out` the run's output. `lines`
        is a diff's changed lines per file, as `diff_lines` maps them."""
        self.timeouts = []
        self.build_cwds = []
        self.built = []
        self.filters = {}
        self.jobs = set()

        def build(crate, cwd, jobs):
            self.jobs.add(jobs)
            index = self.patched_index(cwd)
            self.build_cwds.append(cwd)
            self.built.append(index)
            item = results[index]
            if isinstance(item, BaseException):
                raise item
            return item[0]

        def run_tests(crate, cwd, timeout, expression=None, jobs=None):
            self.jobs.add(jobs)
            index = self.patched_index(cwd)
            self.timeouts.append(timeout)
            self.filters[index] = expression
            test_result = results[index][1]
            if callable(test_result):
                test_result = test_result(crate, cwd, timeout)
            if test_result is None:
                raise AssertionError("a test ran on a mutant whose build decided it")
            return test_result

        out = io.StringIO()
        with (
            mock.patch.object(extra_mutants, "build", build),
            mock.patch.object(extra_mutants, "run_tests", run_tests),
            contextlib.redirect_stdout(out),
        ):
            result = extra_mutants.run_crate(
                "cpk", ["bool"], tree, only=only, selection=selection,
                lines=lines, **kwargs,
            )
        self.last_out = out.getvalue()
        return result

    def test_each_outcome_and_the_lines_triage_reads(self):
        listed, counts, _ = self.run_crate(
            [(build_result, test_result) for build_result, test_result, _ in self.TESTS]
        )
        self.assertEqual(
            counts, {"timeout": 1, "missed": 1, "unviable": 1, "caught": 3, "untested": 5}
        )
        expected = [
            "crates/libs/cpk/src/lib.rs:1: [timeout] [bool] flip 1 | removed: true",
            "crates/libs/cpk/src/lib.rs:1: [bool] flip 2 | removed: true",
            "crates/libs/cpk/src/lib.rs:1: [untested] [bool] flip 6 | removed: true",
            "crates/libs/cpk/src/lib.rs:1: [untested] [bool] flip 7 | removed: true",
            "crates/libs/cpk/src/lib.rs:1: [untested] [bool] flip 8 | removed: true",
            "crates/libs/cpk/src/lib.rs:1: [untested] [bool] flip 10 | removed: true",
            "crates/libs/cpk/src/lib.rs:1: [untested] [bool] flip 11 | removed: true",
            "crates/libs/cpk/src/read.rs: [bool] stale exclusion: flip 11 | removed: true",
        ]
        self.assertEqual(listed, expected)
        for name in ("missed_bool.txt", "missed_cpk.txt"):
            self.assertEqual(
                (self.out_dir / name).read_text(encoding="utf-8").splitlines(), expected
            )
        # Both jobs' copies of the tree are gone once the run ends.
        self.assertEqual(list((self.tmp / "copies").iterdir()), [])
        # The tsv lists each outcome as it is decided, so its order is the
        # two jobs' finish order, not the listing's.
        self.assertCountEqual(
            (self.out_dir / "outcomes_bool.tsv").read_text(encoding="utf-8").splitlines(),
            [
                outcome + "\t" + "\t".join(row)
                for row, (_, _, outcome) in zip(self.rows, self.TESTS)
            ],
        )

    def test_only_runs_the_mutants_whose_missed_line_it_holds(self):
        """`only` names the missed lines of the mutants to run (the Windows
        recheck's survivors): the rest are never patched or tested."""
        listed, counts, _ = self.run_crate(
            [((0, ""), (0, "test result: ok. 12 passed; 0 failed"))] * len(self.TESTS),
            only={"crates/libs/cpk/src/lib.rs:1: [bool] flip 2 | removed: true"},
        )
        self.assertEqual(
            listed,
            [
                "crates/libs/cpk/src/lib.rs:1: [bool] flip 2 | removed: true",
                "crates/libs/cpk/src/read.rs: [bool] stale exclusion: "
                "flip 11 | removed: true",
            ],
        )
        self.assertEqual(counts, {"missed": 1})

    def test_lines_keeps_only_the_mutants_the_diff_changed(self):
        """`lines` (a diff's changed lines per file, `diff_lines`' map) keeps
        a mutant when the lines its byte range spans meet them — the mutant
        on line 1 runs not, the ones on line 3 and spanning lines 5 and 6 do
        (the changed lines 3 and 6 each intersect one's range)."""
        self.SOURCE = b"true \n" * 15
        self.rows = [
            ["src/lib.rs", "0", "4", "bool", "1", "false",
             "flip 1 | removed: true"],
            ["src/lib.rs", "12", "16", "bool", "3", "false",
             "flip 3 | removed: true"],
            ["src/lib.rs", "24", "34", "bool", "5", "false",
             "flip 5 | removed: true true"],
        ]
        listed, counts, _ = self.run_crate(
            [((0, ""), (0, "test result: ok"))] * 3,
            lines={"crates/libs/cpk/src/lib.rs": {3, 6}},
        )
        self.assertCountEqual(self.built, [1, 2])
        self.assertEqual(
            listed,
            [
                "crates/libs/cpk/src/lib.rs:3: [bool] flip 3 | removed: true",
                "crates/libs/cpk/src/lib.rs:5: [bool] flip 5 | removed: true true",
                "crates/libs/cpk/src/read.rs: [bool] stale exclusion: "
                "flip 11 | removed: true",
            ],
        )
        self.assertEqual(counts, {"missed": 2})

    def test_lines_meeting_no_mutant_runs_no_baseline_and_writes_nothing(self):
        """A crate none of whose mutants sit on the diff's lines prints its
        0-mutants line and ends there: no baseline, no outcomes, no missed
        files."""
        with mock.patch.object(
            extra_mutants, "baseline_seconds",
            mock.Mock(side_effect=AssertionError("the baseline ran")),
        ):
            listed, counts, _ = self.run_crate(
                [], lines={"crates/libs/cpk/src/lib.rs": {99}}
            )
        # The crate's stale exclusion still reaches the triage's list: the diff
        # may be what made it stale.
        self.assertEqual(
            (listed, counts),
            (
                [
                    "crates/libs/cpk/src/read.rs: [bool] stale exclusion: "
                    "flip 11 | removed: true"
                ],
                Counter(),
            ),
        )
        self.assertEqual(self.built, [])
        self.assertIn("0 mutants", self.last_out)
        self.assertFalse(
            self.out_dir.exists(), "a crate with no kept mutant writes no files"
        )

    def test_a_run_stopped_midway_keeps_the_outcomes_it_decided(self):
        tsv = self.out_dir / "outcomes_bool.tsv"
        # `stop` is set on the main thread when a job's failure lands, while a
        # queued mutant's `decide` checks it on its worker the moment a copy
        # frees — a race the worker wins by microseconds. The probe lets the
        # second and fourth mutants hold their workers until the flag is seen
        # (`waits_for_stop`), so the fifth mutant is the one `stop` provably
        # keeps from ever building.
        stop_seen = threading.Event()
        real_stop = threading.Event()
        probe = mock.Mock()
        probe.is_set = real_stop.is_set

        def set_stop():
            stop_seen.set()
            real_stop.set()

        probe.set = set_stop

        def waits_for_stop(crate, cwd, timeout):
            if not stop_seen.wait(timeout=120):
                raise AssertionError("the run's failure was never seen")
            return 0, "test result: ok. 12 passed; 0 failed"

        only = {
            f"crates/libs/cpk/src/lib.rs:1: [bool] flip {i} | removed: true"
            for i in (1, 2, 3, 4, 5)
        }
        results = [
            ((0, ""), (None, "")),
            ((0, ""), waits_for_stop),
            RuntimeError("the PC went down"),
            ((0, ""), waits_for_stop),
            ((0, ""), (0, "")),
        ]
        with (
            mock.patch.object(
                extra_mutants, "threading", mock.Mock(Event=lambda: probe)
            ),
            self.assertRaisesRegex(RuntimeError, "the PC went down"),
        ):
            self.run_crate(results, only=only)
        self.assertNotIn(4, self.built)
        lines = tsv.read_text(encoding="utf-8").splitlines()
        self.assertEqual(lines[0], "timeout\t" + "\t".join(self.rows[0]))
        self.assertIn("missed\t" + "\t".join(self.rows[1]), lines)
        self.assertFalse(any("\t".join(self.rows[4]) in line for line in lines))
        # The copies of the tree are gone even through a failed run.
        self.assertEqual(list((self.tmp / "copies").iterdir()), [])

    def test_a_row_under_an_exclude_glob_is_not_run(self):
        """The copy's `.cargo/mutants.toml` `exclude_globs` drop listed mutants
        the way cargo-mutants drops the files they match: a row under one
        (`src/excluded.rs` here) is never patched, built or written."""
        # A range past the file's end: `patched_index` must not see it as a
        # lib.rs mutant; if the run patched it anyway, the missing file fails.
        self.rows.append(
            ["src/excluded.rs", "100", "104", "bool", "1", "false",
             "out of scope | removed: true"]
        )
        listed, counts, _ = self.run_crate(
            [(build_result, test_result) for build_result, test_result, _ in self.TESTS]
        )
        self.assertEqual(sum(counts.values()), len(self.TESTS))
        self.assertFalse(any("excluded" in line for line in listed))
        self.assertNotIn(
            "excluded.rs",
            (self.out_dir / "outcomes_bool.tsv").read_text(encoding="utf-8"),
        )

    def test_the_missed_files_keep_the_listings_order(self):
        """The second mutant's outcome is written to the tsv before the
        first's is decided; the missed files still list them in the
        listing's order."""
        tsv = self.out_dir / "outcomes_bool.tsv"

        def first_test(crate, cwd, timeout):
            for _ in range(1200):
                if tsv.exists() and tsv.read_text(encoding="utf-8").strip():
                    return 0, "test result: ok. 12 passed; 0 failed"
                time.sleep(0.1)
            raise AssertionError("the second mutant's outcome was never written")

        only = {
            f"crates/libs/cpk/src/lib.rs:1: [bool] flip {i} | removed: true"
            for i in (1, 2)
        }
        listed, counts, _ = self.run_crate(
            [((0, ""), first_test), ((0, ""), (0, ""))], only=only
        )
        self.assertEqual(counts, {"missed": 2})
        self.assertEqual(
            listed,
            [
                "crates/libs/cpk/src/lib.rs:1: [bool] flip 1 | removed: true",
                "crates/libs/cpk/src/lib.rs:1: [bool] flip 2 | removed: true",
                "crates/libs/cpk/src/read.rs: [bool] stale exclusion: "
                "flip 11 | removed: true",
            ],
        )

    def test_the_two_jobs_patch_and_build_in_two_copies(self):
        """Each job holds one copy of the tree: the two mutants' `build`s run
        in two different folders, and while both test phases run, a copy's
        patched file holds its own mutant's change only."""
        barrier = threading.Barrier(2)

        def check_isolation(crate, cwd, timeout):
            index = self.patched_index(cwd)
            barrier.wait(timeout=120)
            others = [path for path in cwd.parent.iterdir() if path != cwd]
            self.assertEqual(len(others), 1)
            data = (others[0] / "crates/libs/cpk/src/lib.rs").read_bytes()
            patched = {
                at
                for at, row in enumerate(self.rows)
                if data[int(row[1]):int(row[1]) + len(row[5])] == row[5].encode()
            }
            # Neither returns, which restores its copy, before both have read.
            barrier.wait(timeout=120)
            self.assertEqual(patched, {1 - index})
            return 0, "test result: ok. 12 passed; 0 failed"

        only = {
            f"crates/libs/cpk/src/lib.rs:1: [bool] flip {i} | removed: true"
            for i in (1, 2)
        }
        self.run_crate([((0, ""), check_isolation)] * 2, only=only)
        self.assertEqual(len(set(self.build_cwds)), 2)
        self.assertEqual(self.jobs, {mutants.JOBS})

    def test_a_run_given_its_job_count_runs_that_many_mutants_at_once(self):
        """`jobs` (the remote's extra pass passes `REMOTE_EXTRA_JOBS`) sets
        the copies, the mutants in flight and each phase's share of the CPUs."""
        barrier = threading.Barrier(3)

        def together(crate, cwd, timeout):
            # Three mutants reach their tests only when three run at once.
            barrier.wait(timeout=120)
            return 0, "test result: ok. 12 passed; 0 failed"

        only = {
            f"crates/libs/cpk/src/lib.rs:1: [bool] flip {i} | removed: true"
            for i in (1, 2, 3)
        }
        self.run_crate([((0, ""), together)] * 3, only=only, jobs=3)
        self.assertEqual(len(set(self.build_cwds)), 3)
        self.assertEqual(self.jobs, {3})

    def test_the_mutant_timeout_is_the_configs_on_both_sides_of_the_minimum(self):
        """`run_tests` gets `max(minimum_test_timeout, timeout_multiplier x
        baseline)`, both from the run's copy of `.cargo/mutants.toml`."""
        one = {"crates/libs/cpk/src/lib.rs:1: [bool] flip 1 | removed: true"}
        for baseline, expected in ((40.0, 200.0), (10.0, 150.0)):
            with mock.patch.object(
                extra_mutants, "baseline_seconds", lambda crate, cwd, jobs: baseline
            ):
                self.run_crate([((0, ""), (0, ""))], only=one)
            self.assertEqual(self.timeouts, [expected])

    def test_a_config_lacking_a_timeout_key_stops_the_run_naming_it(self):
        """A missing timeout key stops the run before the baseline's minutes —
        `baseline_seconds` must never run for it."""
        for key, config in (
            ("timeout_multiplier", {"minimum_test_timeout": 150}),
            ("minimum_test_timeout", {"timeout_multiplier": 5.0}),
        ):
            with (
                mock.patch.object(extra_mutants, "mutants_toml", lambda cwd: config),
                mock.patch.object(
                    extra_mutants, "baseline_seconds",
                    mock.Mock(side_effect=AssertionError("the baseline ran")),
                ),
                contextlib.redirect_stdout(io.StringIO()),
                self.assertRaisesRegex(SystemExit, key),
            ):
                extra_mutants.run_crate("cpk", ["bool"], HEAD_TREE)

    def test_a_selection_file_runs_each_mutants_own_tests(self):
        """With `selection`, each mutant's test phase runs the filter of the
        entries covering its lines — its byte range in the unpatched file — and
        a mutant no entry covers, or whose covering entry's filter is None,
        runs the full suite; the end line counts both."""
        self.SOURCE = b"true \n" * 15
        self.rows = [
            ["src/lib.rs", str(6 * i), str(6 * i + 4), "bool", str(i + 1),
             "false", f"flip {i + 1} | removed: true"]
            for i in range(3)
        ]
        # Bytes 24 to 34 hold lines 5 and 6, and only line 6 is covered: a lookup by
        # the first line alone, or by the lister's line column, misses the filter.
        self.rows.append(["src/lib.rs", "24", "34", "bool", "5", "false",
                          "flip both | removed: true true"])
        selection_file = self.tmp / "selection.json"
        selection_file.write_text(
            json.dumps({"mutants": [
                {"file": "crates/libs/cpk/src/lib.rs", "start": 1, "end": 1,
                 "filter": "test(=covers_one)"},
                {"file": "crates/libs/cpk/src/lib.rs", "start": 3, "end": 3,
                 "filter": None},
                {"file": "crates/libs/cpk/src/lib.rs", "start": 6, "end": 6,
                 "filter": "test(=covers_six)"},
            ]}),
            encoding="utf-8",
        )
        self.run_crate(
            [((0, ""), (0, "test result: ok. 12 passed; 0 failed"))] * 4,
            selection=selection_file,
        )
        self.assertEqual(
            self.filters,
            {0: "test(=covers_one)", 1: None, 2: None, 3: "test(=covers_six)"},
        )
        self.assertIn(
            "2 mutants ran selected tests, 2 the full suite", self.last_out
        )

    def test_a_missing_selection_file_runs_every_mutant_on_the_full_suite(self):
        only = {
            f"crates/libs/cpk/src/lib.rs:1: [bool] flip {i} | removed: true"
            for i in (1, 2)
        }
        self.run_crate(
            [((0, ""), (0, "test result: ok. 12 passed; 0 failed"))] * 2,
            only=only, selection=self.tmp / "missing.json",
        )
        missing = self.tmp / "missing.json"
        self.assertIn(
            f"extra_mutants: no selection file at {missing} (the coverage map "
            "failed): every mutant runs the full suite",
            self.last_out,
        )
        self.assertEqual(self.filters, {0: None, 1: None})
        self.assertIn(
            "0 mutants ran selected tests, 2 the full suite", self.last_out
        )

    def test_an_unreadable_selection_file_stops_the_run(self):
        bad = self.tmp / "selection.json"
        bad.write_text("not json", encoding="utf-8")
        with self.assertRaisesRegex(SystemExit, "selection.json"):
            self.run_crate(
                [((0, ""), (0, "test result: ok"))], selection=bad,
            )

    def test_a_shard_runs_its_round_robin_share_of_the_filtered_list(self):
        """`shard` (k, n) keeps the rows whose index in the filtered listing
        is k modulo n, as cargo-mutants' `--sharding round-robin` splits its
        own mutants."""
        self.rows = self.rows[:5]
        results = [((0, ""), (0, "test result: ok"))] * 5
        _, counts, _ = self.run_crate(results, shard=(0, 2))
        self.assertCountEqual(self.built, [0, 2, 4])
        self.assertEqual(sum(counts.values()), 3)
        _, counts, _ = self.run_crate(results, shard=(1, 2))
        self.assertCountEqual(self.built, [1, 3])
        self.assertEqual(sum(counts.values()), 2)

    def test_a_stale_entry_is_written_in_shard_0_alone(self):
        """Every shard lists the same stale entries; only shard 0 prints and
        files them, so the triage's list does not repeat them per shard."""
        self.rows = self.rows[:5]
        results = [((0, ""), (0, "test result: ok"))] * 5
        stale = (
            "crates/libs/cpk/src/read.rs: [bool] stale exclusion: "
            "flip 11 | removed: true"
        )
        listed, _, _ = self.run_crate(results, shard=(0, 2))
        self.assertIn(stale, listed)
        self.assertIn(stale, self.last_out)
        self.assertIn(stale, (self.out_dir / "missed_cpk.txt").read_text(encoding="utf-8"))
        listed, _, _ = self.run_crate(results, shard=(1, 2))
        self.assertNotIn(stale, listed)
        self.assertNotIn(stale, self.last_out)
        self.assertNotIn(
            stale, (self.out_dir / "missed_cpk.txt").read_text(encoding="utf-8")
        )

    def test_a_run_given_its_source_copies_it_without_target_or_its_output(self):
        """`source` is a job's extracted tree, not a git object: the copies
        are copied from it, leaving out its top-level `target/` (the map's
        build) and `extra_mutants.out/` (a pass's own results), and no git
        tree is read."""
        source = self.tmp / "source"
        (source / "crates/libs/cpk/src").mkdir(parents=True)
        (source / "crates/libs/cpk/src/lib.rs").write_bytes(self.SOURCE)
        (source / ".cargo").mkdir()
        (source / ".cargo" / "mutants.toml").write_text(
            "timeout_multiplier = 5.0\nminimum_test_timeout = 150\n", encoding="utf-8"
        )
        (source / "target" / "builds").mkdir(parents=True)
        (source / "extra_mutants.out").mkdir()
        # The copies are removed when the run ends: its contents are checked
        # inside the mutant's own test phase.
        seen = []

        def check_copy(crate, cwd, timeout):
            seen.append((
                (cwd / "crates/libs/cpk/src/lib.rs").exists(),
                (cwd / "target").exists(),
                (cwd / "extra_mutants.out").exists(),
            ))
            return 0, "test result: ok"

        only = {"crates/libs/cpk/src/lib.rs:1: [bool] flip 1 | removed: true"}
        with mock.patch.object(
            mutants, "extract_tree",
            mock.Mock(side_effect=AssertionError("a git tree was extracted")),
        ):
            self.run_crate([((0, ""), check_copy)], only=only, tree=None, source=source)
        self.assertEqual(len(set(self.build_cwds)), 1)
        self.assertEqual(seen, [(True, False, False)])

    def test_tree_and_source_together_are_refused(self):
        with self.assertRaises(ValueError):
            self.run_crate([], tree=HEAD_TREE, source=self.tmp / "source")

    def test_a_standalone_run_with_an_untested_mutant_fails(self):
        for counts, code in ((Counter(caught=3, missed=1), 0), (Counter(caught=3, untested=1), 1)):
            with (
                mock.patch.object(mutants, "working_tree", lambda: HEAD_TREE),
                mock.patch.object(mutants, "run_lock", contextlib.nullcontext),
                mock.patch.object(extra_mutants, "run_crate", lambda *_: ([], counts, 1.0)),
            ):
                self.assertEqual(extra_mutants.main(["extra_mutants.py", "cpk"]), code)


class WorkingTree(unittest.TestCase):
    def test_a_tracked_executable_keeps_its_mode_where_git_ignores_modes(self):
        """The snapshot keeps a tracked file's executable mode even where `core.fileMode`
        is off, as on Windows: the remote runs `select_tests.py` as cargo, and a 100644
        copy of it refused to start ("Permission denied")."""
        with tempfile.TemporaryDirectory() as tmp:
            repo = Path(tmp)

            def git(*args: str) -> str:
                return subprocess.run(
                    ["git", *args], cwd=repo, check=True, capture_output=True, text=True
                ).stdout

            git("init", "-q")
            git("config", "core.fileMode", "false")
            git("config", "user.name", "test")
            git("config", "user.email", "test@example.invalid")
            (repo / "stand_in.py").write_text("#!/usr/bin/env python3\n", encoding="utf-8")
            (repo / "plain.txt").write_text("x\n", encoding="utf-8")
            git("add", "-A")
            git("update-index", "--chmod=+x", "stand_in.py")
            git("commit", "-q", "-m", "first")
            # An edit and a new file: the snapshot is the working tree, not HEAD.
            (repo / "plain.txt").write_text("y\n", encoding="utf-8")
            (repo / "new.txt").write_text("z\n", encoding="utf-8")
            with mock.patch.object(mutants, "ROOT", repo):
                tree = mutants.working_tree()
            modes = {
                line.split("\t")[1]: line.split()[0]
                for line in git("ls-tree", tree).splitlines()
            }
            self.assertEqual(
                modes, {"stand_in.py": "100755", "plain.txt": "100644", "new.txt": "100644"}
            )
            self.assertEqual(git("show", f"{tree}:plain.txt"), "y\n")


class ExcludeGlobs(unittest.TestCase):
    """`extra_mutants.glob_matchers`, the extra kinds' reading of `exclude_globs`."""

    def excluded(self, globs: list[str], path: str) -> bool:
        return extra_mutants.path_excluded(path, extra_mutants.glob_matchers(globs))

    def test_an_entry_with_a_slash_matches_the_whole_path(self):
        fixtures = "crates/libs/pes_savefile/src/fixtures.rs"
        self.assertTrue(self.excluded([fixtures], fixtures))
        self.assertFalse(self.excluded([fixtures], "crates/libs/other/" + fixtures))

    def test_a_double_star_crosses_folders_and_a_star_does_not(self):
        bindings = "crates/libs/python_bindings/src/model/mesh.rs"
        self.assertTrue(self.excluded(["crates/libs/python_bindings/**"], bindings))
        self.assertFalse(self.excluded(["crates/libs/python_bindings/*"], bindings))
        self.assertFalse(self.excluded(["crates/libs/python_bindings/**"], "crates/libs/cpk/src/a.rs"))

    def test_a_bare_name_matches_a_file_or_folder_anywhere(self):
        self.assertTrue(self.excluded(["fixtures.rs"], "crates/libs/a/src/fixtures.rs"))
        self.assertTrue(self.excluded(["generated"], "crates/libs/a/src/generated/x.rs"))
        self.assertFalse(self.excluded(["fixtures.rs"], "crates/libs/a/src/my_fixtures.rs"))

    def test_an_alternation_stops_the_run_rather_than_matching_nothing(self):
        with self.assertRaisesRegex(SystemExit, "each alternative"):
            extra_mutants.glob_matchers(["crates/{a,b}/src/x.rs"])


class LeftCopies(unittest.TestCase):
    def test_every_copy_a_killed_run_leaves_is_found_and_nothing_else(self):
        """cargo-mutants names its copy after the `--dir` folder, the run's `source-*` copy
        of the snapshot: a pattern naming the repository's folder found none of them."""
        with tempfile.TemporaryDirectory() as tmp:
            folder = Path(tmp)
            left = [
                "cargo-mutants-source-47472-TFiBQg.tmp", "source-47472",
                "extra-mutants-9120-0", "extra-mutants-9120-1",
            ]
            for name in (*left, "keep"):
                (folder / name).mkdir()
            self.assertEqual(
                sorted(path.name for path in rm_mutant_copies.copies(folder)), sorted(left)
            )


class ExtraExclusions(unittest.TestCase):
    def test_an_exclusion_of_an_unknown_kind_stops_the_run(self):
        with tempfile.TemporaryDirectory() as tmp:
            (Path(tmp) / ".cargo").mkdir()
            (Path(tmp) / ".cargo" / "extra_mutants.toml").write_text(
                '[[exclude]]\npath = "crates/libs/cpk/src/lib.rs"\nkind = "booll"\n'
                'description = "flip 1 | removed: true"\nwhy = "an equivalent flip"\n',
                encoding="utf-8",
            )
            with self.assertRaisesRegex(SystemExit, "entry 1.*booll"):
                extra_mutants.exclusions(Path(tmp))

    def test_every_exclusion_of_the_repository_names_a_file_as_its_path_is_spelled(self):
        # A file moved without its entries leaves them stale, which only the
        # crate's next mutation run reports. `apply_exclusions` compares the
        # path as written, so an entry naming an existing file in another
        # spelling (a backslash, another letter case, a `..`) matches no
        # mutant either.
        root = REPOSITORY.resolve()
        stale = sorted(
            {
                entry["path"]
                for entry in extra_mutants.exclusions(REPOSITORY)
                if not (REPOSITORY / entry["path"]).is_file()
                or (REPOSITORY / entry["path"]).resolve().relative_to(root).as_posix()
                != entry["path"]
            }
        )
        self.assertEqual(stale, [])


class RemoteDiskUse(unittest.TestCase):
    def test_the_folders_size_comes_first_and_the_free_space_second(self):
        # Swapped, the guard would read the folder's size as the disk's free space.
        def ssh(host, command, **kwargs):
            self.assertLess(command.index("du -sk"), command.index("df -Pk"))
            # Bounded as the status calls before it are, or a hung link hangs the caller.
            self.assertEqual(kwargs.get("timeout"), mutants.POLL_CALL_TIMEOUT_SECONDS)
            return completed([host, command], kwargs, stdout="13631488\n34603008\n")

        with mock.patch.object(mutants, "ssh", ssh):
            self.assertEqual(
                mutants.remote_disk_use("bonfire"), (13 * 2**30, 33 * 2**30)
            )


class DiskRefusal(unittest.TestCase):
    """The disk guard at its bound, with 2026-10-22's figures as the failing case."""

    def quiet(self, used: int, free: int) -> str | None:
        with contextlib.redirect_stdout(io.StringIO()):
            return mutants.disk_refusal(used, free)

    def test_the_floor_itself_passes(self):
        self.assertIsNone(self.quiet(2**30, mutants.REMOTE_FREE_FLOOR))

    def test_what_the_folder_holds_refuses_nothing_while_the_floor_is_free(self):
        self.assertIsNone(self.quiet(50 * 2**30, mutants.REMOTE_FREE_FLOOR))

    def test_one_byte_below_the_floor_refuses_naming_the_cleanup_and_the_maintainer(self):
        refusal = self.quiet(13 * 2**30, mutants.REMOTE_FREE_FLOOR - 1)
        self.assertIn("below the floor", refusal)
        self.assertIn("13.0 GiB in", refusal)
        self.assertIn("The scratch folder", refusal)
        self.assertIn("maintainer", refusal)

    def test_the_full_disk_of_2026_10_22_refuses(self):
        # 50 GB of this project's on a disk with 2.2 GB free.
        self.assertIn("below the floor", self.quiet(50 * 2**30, 2 * 2**30))


class DiffSurvivors(unittest.TestCase):
    def test_a_sharded_crate_run_gives_every_shard_s_survivors_and_timeouts(self):
        with tempfile.TemporaryDirectory() as tmp:
            out = Path(tmp)
            # Ten shards, so a name order would put shard-10 before shard-2.
            for k in (2, 10):
                shard = out / f"shard-{k}" / "mutants.out"
                shard.mkdir(parents=True)
                (shard / "missed.txt").write_text(f"missed {k}\n", encoding="utf-8")
                (shard / "timeout.txt").write_text(f"a.rs:{k}: slow\n", encoding="utf-8")
            self.assertEqual(
                mutants_diff.missed_lines(out),
                ["missed 2", "a.rs:2: [timeout] slow", "missed 10", "a.rs:10: [timeout] slow"],
            )

    def test_diff_lines_counts_each_hunks_plus_lines_on_the_new_side(self):
        # Two hunks in one file: an added line, a changed line whose `-` and
        # `+` sit together (the `-` advances no new-side count), and context
        # lines before, between and after, which do.
        diff = (
            b"diff --git a/crates/libs/cpk/src/lib.rs b/crates/libs/cpk/src/lib.rs\n"
            b"index 1111111..2222222 100644\n"
            b"--- a/crates/libs/cpk/src/lib.rs\n"
            b"+++ b/crates/libs/cpk/src/lib.rs\n"
            b"@@ -1,5 +1,6 @@\n"
            b" fn a() {\n"
            b"+    new_call();\n"
            b"     b();\n"
            b"-    old();\n"
            b"+    replacement();\n"
            b"     c();\n"
            b" }\n"
            b"@@ -10,3 +11,4 @@\n"
            b" ctx1\n"
            b"+    added2();\n"
            b" ctx2\n"
            b" ctx3\n"
            b"\\ No newline at end of file\n"
        )
        self.assertEqual(
            extra_mutants.diff_lines(diff),
            {"crates/libs/cpk/src/lib.rs": {2, 4, 12}},
        )

    def test_diff_lines_a_new_file_a_second_file_and_a_deleted_one(self):
        # A new file (`--- /dev/null`) gives every one of its lines, a second
        # file in the same diff gets a set of its own, and a deleted file
        # (`+++ /dev/null`) is absent.
        diff = (
            b"diff --git a/crates/libs/fpc/src/new.rs b/crates/libs/fpc/src/new.rs\n"
            b"new file mode 100644\nindex 0000000..1111111\n"
            b"--- /dev/null\n"
            b"+++ b/crates/libs/fpc/src/new.rs\n"
            b"@@ -0,0 +1,3 @@\n"
            b"+one\n"
            b"+two\n"
            b"+three\n"
            b"diff --git a/crates/libs/fpc/src/lib.rs b/crates/libs/fpc/src/lib.rs\n"
            b"index 2222222..3333333 100644\n"
            b"--- a/crates/libs/fpc/src/lib.rs\n"
            b"+++ b/crates/libs/fpc/src/lib.rs\n"
            b"@@ -5,2 +5,2 @@\n"
            b"-before\n"
            b"+after\n"
            b" ctx\n"
            b"diff --git a/crates/libs/fpc/src/old.rs b/crates/libs/fpc/src/old.rs\n"
            b"deleted file mode 100644\nindex 4444444..0000000\n"
            b"--- a/crates/libs/fpc/src/old.rs\n"
            b"+++ /dev/null\n"
            b"@@ -1,2 +0,0 @@\n"
            b"-gone1\n"
            b"-gone2\n"
        )
        self.assertEqual(
            extra_mutants.diff_lines(diff),
            {
                "crates/libs/fpc/src/new.rs": {1, 2, 3},
                "crates/libs/fpc/src/lib.rs": {5},
            },
        )

    def test_in_lines_keeps_the_rows_whose_mutant_meets_the_changed_lines(self):
        """A row's lines are those of its byte range in its file: a mutant on
        a changed line is kept, one on another line of the same file and one
        in a file the diff leaves alone are dropped."""
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp)
            crate_rel = Path("crates/libs/cpk")
            (root / crate_rel / "src").mkdir(parents=True)
            # Line 1 "a", line 2 "bb" at bytes 2..4, line 3 "ccc" at bytes 5..8.
            (root / crate_rel / "src" / "lib.rs").write_bytes(b"a\nbb\nccc\n")
            (root / crate_rel / "src" / "other.rs").write_bytes(b"bb\n")
            on_line_2 = ["src/lib.rs", "2", "4", "bool", "2", "false", "on line 2"]
            on_line_3 = ["src/lib.rs", "5", "8", "bool", "3", "false", "on line 3"]
            elsewhere = ["src/other.rs", "0", "2", "bool", "1", "false", "other file"]
            self.assertEqual(
                extra_mutants.in_lines(
                    [on_line_2, on_line_3, elsewhere], crate_rel, root,
                    {"crates/libs/cpk/src/lib.rs": {2}},
                ),
                [on_line_2],
            )


if __name__ == "__main__":
    unittest.main()
