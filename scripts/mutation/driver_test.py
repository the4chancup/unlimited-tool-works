"""Tests of `driver.py`: the queue's job folders, the shard count, both
lanes taking a job's shards, resuming after a restart and waiting, a job's
sending to the VPS, this PC's side of a sent job, the VPS lane's coverage
map and its deploy, the `status`/`hold`/`release`/`stop` lane commands, and diff
jobs with the diff command that queues them and waits (`mutants_diff.diff_run`).
Every test runs on a temporary `driver.DRIVER` and cost table, with
cargo-mutants, the tree's extraction, the mutant listing, the cost fold and
the mutation run lock stubbed. The VPS lane's systemd and sudo are stubbed too.
Every ssh call reaches a fake VPS: bash run in a temporary home. Only git
commands that read reach the repository, some with commits it does not have. Run by `just test`
(`python scripts/mutation/driver_test.py`)."""

import contextlib
import io
import json
import os
import shlex
import shutil
import subprocess
import sys
import tempfile
import threading
import time
import types
import unittest
from collections.abc import Callable
from pathlib import Path
from unittest import mock

SCRIPTS = Path(__file__).resolve().parent
sys.path.insert(0, str(SCRIPTS))
import driver  # noqa: E402
import mutants  # noqa: E402
import mutants_diff  # noqa: E402
from fakes import completed  # noqa: E402

HEAD_COMMIT = subprocess.run(
    ["git", "rev-parse", "HEAD"], cwd=SCRIPTS, capture_output=True, text=True, check=True
).stdout.strip()
HEAD_TREE = subprocess.run(
    ["git", "rev-parse", f"{HEAD_COMMIT}^{{tree}}"], cwd=SCRIPTS, capture_output=True, text=True,
    check=True,
).stdout.strip()
# A tree object other than HEAD's, which `git archive` can still send: a diff
# job's working tree stands in for it.
SCRIPTS_TREE = subprocess.run(
    ["git", "rev-parse", f"{HEAD_COMMIT}:scripts"], cwd=SCRIPTS, capture_output=True, text=True,
    check=True,
).stdout.strip()
LIVE_GIT = mutants.git
# Every test but its own has it stubbed (`Driver.setUp`).
STATUS_ROLLING = driver.status_rolling


def pinned_git(*args: str, **kwargs) -> subprocess.CompletedProcess:
    """`mutants.git` with `HEAD` read as `HEAD_COMMIT`, the commit this file read at import:
    a commit made in this repository while the tests run moves the live HEAD away from the
    values the tests expect."""
    return LIVE_GIT(
        *(HEAD_COMMIT + arg[4:] if arg == "HEAD" or arg.startswith(("HEAD^", "HEAD:", "HEAD~"))
          else arg for arg in args),
        **kwargs,
    )
# A diff adding line 2 to a file of each of two real crates: `mutants.mutant_crate`
# reads the tree's own `Cargo.toml` files.
TWO_CRATES_DIFF = b"".join(
    b"diff --git a/crates/libs/%s/src/lib.rs b/crates/libs/%s/src/lib.rs\n"
    b"--- a/crates/libs/%s/src/lib.rs\n"
    b"+++ b/crates/libs/%s/src/lib.rs\n"
    b"@@ -1,1 +1,2 @@\n"
    b" context\n"
    b"+added\n" % ((crate,) * 4)
    for crate in (b"cpk", b"fpk")
)
# The real `run_lock`, before a test patches it: a test of the tree lock holds
# the real one on a file of its own.
REAL_RUN_LOCK = mutants.run_lock
# The fake VPS's shell. On Windows a bare `bash` may be WSL's, so Git Bash's.
if os.name == "nt":
    BASH = Path(os.environ.get("ProgramFiles", "C:/Program Files")) / "Git" / "bin" / "bash.exe"
    BASH = str(BASH) if BASH.exists() else None
else:
    BASH = shutil.which("bash")
VERSION = "cargo-mutants 27.1.0"


class Stop(BaseException):
    """Ends a driver loop from its patched sleep: an `Exception` could be
    caught by the loop, and the test would hang."""


def shard_of(args: list[str]) -> str:
    return args[args.index("--shard") + 1]


def option(args: list[str], name: str) -> str | None:
    return args[args.index(name) + 1] if name in args else None


def write_outcomes(out: Path, outcomes: list[dict]) -> None:
    """A shard's `outcomes` in its `mutants.out` folder `out`, with the
    `mutants.json` listing the mutant of each, as a shard that reached every
    mutant it selected leaves them."""
    (out / "outcomes.json").write_text(json.dumps({"outcomes": outcomes}), encoding="utf-8")
    selected = [
        {"name": outcome["scenario"]["Mutant"]["name"]}
        for outcome in outcomes if isinstance(outcome["scenario"], dict)
    ]
    (out / "mutants.json").write_text(json.dumps(selected), encoding="utf-8")


def cargo_line(script: str) -> str:
    """The line of a VPS unit script that starts cargo-mutants."""
    return next(line for line in script.splitlines() if line.startswith(". ~/.cargo/env"))


def catching_recheck(log_text: str):
    """A `recheck_windows` fake filing every line it is given `caught`, each
    outcome's log `log_text` written into the recheck's `mutants.out/log/`."""
    def recheck(missed, crate, tree, out=None):
        recheck_out = out / "mutants.out"
        (recheck_out / "log").mkdir(parents=True)
        (recheck_out / "log" / "recheck.log").write_text(log_text, encoding="utf-8")
        write_outcomes(recheck_out, [
            {"scenario": {"Mutant": {"name": line}}, "summary": "CaughtMutant",
             "log_path": "log/recheck.log",
             "phase_results": [{"phase": "Test", "duration": 1.0,
                                "process_status": {"Failure": 100}}]}
            for line in missed
        ])
        return dict.fromkeys(missed, "caught")

    return recheck


class Driver(unittest.TestCase):
    def setUp(self):
        tmp = tempfile.TemporaryDirectory()
        self.addCleanup(tmp.cleanup)
        self.root = Path(tmp.name)
        self.driver = self.root / "driver"
        # (crate, shard) -> exit code, 0 when absent.
        self.codes: dict[tuple[str, int], int] = {}
        # Shards whose run records no outcome, or writes no outcomes file at
        # all, as one with no mutant to test may.
        self.empty: set[tuple[str, int]] = set()
        self.unwritten: set[tuple[str, int]] = set()
        # Shards whose run files a mutant ended by a signal: it went untested.
        self.untested: set[tuple[str, int]] = set()
        # Shards whose run files a catch by a test nextest stopped at its time limit.
        self.starved: set[tuple[str, int]] = set()
        self.calls: list[list[str]] = []
        # The `source` and the `selection` each `local_mutants` call was given.
        self.sources: list[Path] = []
        self.selections: list[Path | None] = []
        self.locked_calls: list[bool] = []
        # Whether each `local_mutants` call ran in a build slot.
        self.slotted: list[bool] = []
        # Each `update_cost_cache` call's (out, crate).
        self.costed: list[tuple[Path, str]] = []
        # Each extra shard's child process on this PC (`driver.run_extra_pass`):
        # its command and folder, and whether it ran in a build slot and under
        # the run lock.
        self.extra_calls: list[dict] = []
        # (crate, shard) -> the code of an extra shard's child that ends
        # before its pass writes anything, as a failed baseline's does.
        self.extra_failed: dict[tuple[str, int], int] = {}
        self.extracted: list[str] = []
        self.locked = False
        self.held: list = []
        self.takes: list[tuple] = []
        self.vps_down = False
        self.rolled: list[bool] = []
        self.out = io.StringIO()
        self.enter([
            mock.patch.object(mutants, "git", pinned_git),
            # `main` sets both for the VPS lane: the patches put them back.
            mock.patch.object(driver, "DRIVER", self.driver),
            mock.patch.object(driver, "LANE", "pc"),
            mock.patch.object(driver, "unreachable", set()),
            mock.patch.object(driver, "NO_MUTANTS", {}),
            mock.patch.object(driver, "NOTHING_LEFT", set()),
            mock.patch.object(mutants, "remote_host", lambda: None),
            mock.patch.object(mutants, "LOCAL_TMPDIR", self.root / "local-tmp"),
            mock.patch.object(mutants, "COST_CACHE", self.root / "mutants-cost.json"),
            mock.patch.object(mutants_diff, "ROLLING", self.root / "mutants.rolling"),
            mock.patch.object(mutants_diff, "CHECKED", self.root / "mutants_checked.toml"),
            # The rolling job's crate list runs cargo: a test reaching it fails.
            mock.patch.object(
                driver.extra_mutants, "workspace_crates",
                lambda root: self.fail("a test reached cargo metadata"),
            ),
            # `status`'s last part lists the crates: its own test calls it.
            mock.patch.object(driver, "status_rolling", lambda: self.rolled.append(True)),
            mock.patch.object(mutants, "extract_tree", self.extract_tree),
            mock.patch.object(mutants, "local_mutants", self.local_mutants),
            mock.patch.object(driver, "run_extra_pass", self.run_extra_pass),
            mock.patch.object(
                mutants, "update_cost_cache",
                lambda out_dir, crate: self.costed.append((out_dir, crate)),
            ),
            mock.patch.object(mutants, "run_lock", self.run_lock),
            mock.patch.object(driver.build_slot, "FOLDER", self.root / "slots"),
            mock.patch.dict(os.environ),
            mock.patch.object(
                mutants, "local_config",
                lambda source: contextlib.nullcontext(self.root / "local.toml"),
            ),
            mock.patch.object(
                mutants, "list_mutants",
                lambda selection, config, source: [{"name": str(i)} for i in range(9)],
            ),
            contextlib.redirect_stdout(self.out),
        ])
        os.environ.pop(driver.build_slot.HELD, None)
        self.assertTrue(driver.DRIVER.is_relative_to(self.root))
        self.assertTrue(mutants.COST_CACHE.is_relative_to(self.root))
        self.assertTrue(mutants_diff.ROLLING.is_relative_to(self.root))
        self.assertTrue(mutants_diff.CHECKED.is_relative_to(self.root))

    def enter(self, patches) -> None:
        for patch in patches:
            patch.__enter__()
            self.addCleanup(patch.__exit__, None, None, None)

    def extract_tree(self, tree: str, dest: Path) -> None:
        self.extracted.append(tree)
        (dest / ".cargo").mkdir(parents=True)
        (dest / ".cargo" / "mutants.toml").write_text(
            'test_tool = "nextest"\ntimeout_multiplier = 5.0\nminimum_test_timeout = 150\n',
            encoding="utf-8",
        )

    def vps_lane(self) -> None:
        """Make this the VPS lane, on the same temporary `DRIVER`: see `vps_fakes`."""
        self.vps_fakes()
        self.enter([mock.patch.object(driver, "LANE", "vps")])

    def vps_fakes(self) -> None:
        """The VPS lane's host stubbed: systemd answers that the units in
        `self.active` run, the disk has `self.free` bytes free, `sudo` is
        recorded in `self.sudo_calls`, and `run_unit` is `self.run_unit`. A
        wait raises `Stop` unless the test patches the sleep again, so a lane
        that waits where it should not fails the test rather than hanging it."""
        self.active: set[str] = set()
        self.free = 100 * 2**30
        self.sudo_calls: list[tuple[str, ...]] = []
        # (script name, its text, what DRIVER/tmp held when the unit started)
        self.units: list[tuple[str, str, list[str]]] = []
        # Shards whose unit is killed (no `exit`), or never starts (no `log`).
        self.killed: set[int] = set()
        self.unstarted: set[int] = set()
        # How a map unit ends: "built", "failed" (exit 1, no selection),
        # "killed" (no `map-exit`) or "unstarted" (no `map.log`).
        self.map_outcome = "built"
        self.enter([
            mock.patch.object(driver, "unit_active", lambda unit: unit in self.active),
            mock.patch.object(
                driver.shutil, "disk_usage", lambda path: types.SimpleNamespace(free=self.free)
            ),
            mock.patch.object(driver, "sudo", self.sudo),
            mock.patch.object(driver, "run_unit", self.run_unit),
            mock.patch.object(driver, "memory_max", lambda: 8 * 2**30),
            mock.patch.object(driver.time, "sleep", self.unexpected_sleep),
        ])

    def unexpected_sleep(self, seconds):
        raise Stop(f"the lane waited: {self.out.getvalue().splitlines()[-1:]}")

    def sudo(self, *args):
        self.sudo_calls.append(args)
        if args[:2] == ("systemctl", "stop"):
            self.active.discard(args[2])
        return completed(["sudo", "-n", *args], {})

    def run_unit(self, script: Path, memory_max: int) -> None:
        """A map unit (`map.sh`) writes what its script would for
        `self.map_outcome`. A shard unit runs the script's cargo-mutants
        arguments through `local_mutants`, then writes the `log` and `exit`
        the script would."""
        text = script.read_text(encoding="utf-8")
        self.units.append((script.name, text, sorted(os.listdir(driver.DRIVER / "tmp"))))
        if script.name == "map.sh":
            self.map_unit(script.parent)
            return
        k = int(script.stem[len("shard-"):])
        if k in self.unstarted:
            return
        shard = script.parent / f"shard-{k}"
        (shard / "log").write_text("", encoding="utf-8")
        command = shlex.split(cargo_line(text))
        if "--remote-extra" in command:
            # An extra shard's unit: the pass's `extra_mutants.out` moved into
            # the shard's folder, with a survivor naming its crate and shard
            # and the pass's record of its run.
            crate = command[command.index("--remote-extra") + 1]
            out = shard / "extra_mutants.out"
            out.mkdir()
            (out / f"missed_{crate}.txt").write_text(
                f"extra missed in {crate} shard {k}\n", encoding="utf-8"
            )
            (out / "run.json").write_text("{}\n", encoding="utf-8")
            code = self.codes.get((crate, k), 0)
        else:
            args = command[command.index("mutants") + 1:]
            code = self.local_mutants(args, script.parent / "source").returncode
        if k not in self.killed:
            (shard / "exit").write_text(f"{code} 12\n", encoding="utf-8")

    def map_unit(self, job: Path) -> None:
        """`job`'s map unit ending as `self.map_outcome` says. A killed one
        dies after its selection is written, while it removes its build."""
        if self.map_outcome == "unstarted":
            return
        (job / "map.log").write_text("", encoding="utf-8")
        (job / "mutants.json").write_text("[]\n", encoding="utf-8")
        if self.map_outcome == "failed":
            (job / "map-exit").write_text("1\n", encoding="utf-8")
            return
        (job / "selection.json").write_text('{"mutants": []}\n', encoding="utf-8")
        if self.map_outcome == "built":
            (job / "map-exit").write_text("0\n", encoding="utf-8")

    def fake_vps(self, version: str = VERSION, fail: str | None = None) -> None:
        """`mutants.ssh` replaced by bash run in `self.home`, a temporary remote
        home whose cargo-mutants answers `version`. A command holding `fail`
        runs and then fails; while `self.vps_down` is set, every call fails
        with ssh's 255 and runs nothing. In front of each command, `sudo` logs
        its arguments to `$HOME/sudo.log` (and a `tee`'s input to
        `$HOME/tee.in`), `systemctl` answers `active` for the lane's unit while
        `$HOME/systemctl.active` exists, else 3, and `python3` is this Python,
        its printed paths with `/` and no `\\r`, as the VPS's would print them."""
        if BASH is None:
            self.skipTest("no bash for the fake VPS (Git Bash on Windows)")
        self.home = self.root / "vps-home"
        (self.home / ".cargo" / "bin").mkdir(parents=True)
        cargo_mutants = self.home / ".cargo" / "bin" / "cargo-mutants"
        cargo_mutants.write_bytes(f'#!/bin/bash\necho "{version}"\n'.encode())
        cargo_mutants.chmod(0o755)
        self.ssh_calls: list[str] = []
        # Each call's `timeout`, beside its command in `ssh_calls`: the fake drops it.
        self.ssh_timeouts: list[float | None] = []
        python = shlex.quote(Path(sys.executable).as_posix())
        functions = (
            'sudo() { echo "$*" >> "$HOME/sudo.log"; '
            'if [ "$2" = tee ]; then cat > "$HOME/tee.in"; fi; }; '
            'systemctl() { [ "$2" = studio-driver ] && '
            '[ -e "$HOME/systemctl.active" ] && echo active || return 3; }; '
            # `\134` is a backslash: a `\\` would reach Git Bash as one.
            f"python3() {{ {python} \"$@\" | tr -d '\\r' | tr '\\134' /; }}; "
        )

        def ssh(host, remote, **kwargs):
            self.ssh_calls.append(remote)
            self.ssh_timeouts.append(kwargs.get("timeout"))
            if self.vps_down:
                return completed([host, remote], kwargs, 255)
            if fail is not None and fail in remote:
                remote = f"{remote} && false"
            if "input" not in kwargs:
                kwargs.setdefault("stdin", subprocess.DEVNULL)
            # On Linux a run with a timeout waits through `time.sleep`, which the
            # lane's tests replace to stop the loop; the fake VPS never hangs.
            kwargs.pop("timeout", None)
            return subprocess.run(
                [BASH, "-c", functions + remote], cwd=self.home,
                env={**os.environ, "HOME": self.home.as_posix()}, **kwargs,
            )

        self.enter([
            mock.patch.object(mutants, "ssh", ssh),
            mock.patch.object(mutants, "remote_host", lambda: "bonfire"),
            mock.patch.object(mutants, "local_mutants_version", lambda: VERSION),
        ])

    def remote_queue(self) -> Path:
        return self.home / "studio-driver" / "queue"

    def make_remote_job(self, name: str, spec: dict, *marks: str) -> Path:
        """A job folder in the fake VPS's queue: `spec` as its `job.json` and
        `marks` touched as its markers."""
        job = self.remote_queue() / name
        job.mkdir(parents=True)
        (job / "job.json").write_text(json.dumps(spec), encoding="utf-8")
        for mark in marks:
            (job / mark).touch()
        return job

    @contextlib.contextmanager
    def run_lock(self, path=None):
        """`mutants.run_lock`: `self.locked` is True under the mutation run lock, or
        the path of any other lock, while it is the last one taken and still
        held. Each take is recorded in `self.takes` as (the lock, the set of
        locks already held)."""
        lock = True if path is None else path
        self.takes.append((lock, set(self.held)))
        self.held.append(lock)
        self.locked = lock
        try:
            yield
        finally:
            self.held.pop()
            self.locked = self.held[-1] if self.held else False

    def run_extra_pass(self, command, source):
        """An extra shard's child process on this PC, running `--remote-extra`
        from `source`: its call kept in `self.extra_calls`; for a shard in
        `self.extra_failed` nothing written and that code returned, else the
        pass's run record written in `source`'s `extra_mutants.out`, which must
        not exist yet, and for a shard in `self.untested` one mutant filed
        untested, its code then 1, as the real pass's."""
        self.extra_calls.append({
            "command": command, "source": source, "locked": self.locked,
            "slotted": driver.build_slot.HELD in os.environ,
        })
        crate = command[command.index("--remote-extra") + 1]
        j = int(command[command.index("--shard") + 1].split("/")[0])
        k = driver.cargo_shards(driver.read_job(source.parent)) + j
        if (crate, k) in self.extra_failed:
            return self.extra_failed[(crate, k)]
        out = source / "extra_mutants.out"
        out.mkdir()
        (out / "run.json").write_text("{}", encoding="utf-8")
        if (crate, k) not in self.untested:
            return 0
        (out / f"missed_{crate}.txt").write_text(
            "src/lib.rs:8:13: [untested] [bool] flip to false\n", encoding="utf-8"
        )
        return 1

    def local_mutants(self, args, source, selection=None):
        """A shard's cargo-mutants run: its outcomes (a 40-second baseline
        test phase when it runs the baseline), one survivor naming its crate
        and shard, the exit code the test chose, and its `mutants.json`
        listing each mutant it has an outcome for (none for a shard in
        `self.unwritten`)."""
        self.calls.append(args)
        self.sources.append(source)
        self.selections.append(selection)
        self.locked_calls.append(self.locked)
        self.slotted.append(driver.build_slot.HELD in os.environ)
        crate = option(args, "-p")
        k = int(shard_of(args).split("/")[0])
        out = Path(option(args, "--output")) / "mutants.out"
        out.mkdir(parents=True)
        (out / "mutants.json").write_text("[]", encoding="utf-8")
        if (crate, k) not in self.unwritten:
            outcomes = []
            if "--baseline" not in args and (crate, k) not in self.empty:
                outcomes.append({
                    "scenario": "Baseline", "summary": "Success",
                    "phase_results": [
                        {"phase": "Build", "duration": 30.0},
                        {"phase": "Test", "duration": 40.0},
                    ],
                })
            if (crate, k) in self.untested:
                outcomes.append({
                    "scenario": {"Mutant": {"name": f"killed in {crate} shard {k}"}},
                    "summary": "Failure", "phase_results": [],
                })
            if (crate, k) in self.starved:
                (out / "log").mkdir()
                (out / "log" / "starved.log").write_text(
                    "     TIMEOUT [ 180.035s] (1/1) cpk tests::starved\n", encoding="utf-8"
                )
                outcomes.append({
                    "scenario": {"Mutant": {"name": f"starved in {crate} shard {k}"}},
                    "summary": "CaughtMutant", "log_path": "log/starved.log",
                    "phase_results": [
                        {"phase": "Test", "duration": 1.0, "process_status": {"Failure": 100}}
                    ],
                })
            survivor = f"missed in {crate} shard {k}"
            outcomes.append({
                "scenario": {"Mutant": {"name": survivor}}, "summary": "MissedMutant",
                "phase_results": [],
            })
            write_outcomes(out, outcomes)
            (out / "missed.txt").write_text(f"{survivor}\n", encoding="utf-8")
        return completed(args, {}, self.codes.get((crate, k), 0))

    def workspace_crates(self, *names: str):
        """`workspace_crates` answering `names` under the tree it is asked
        about: the crates a `driver.main queue` command can name (setUp's
        patch fails the listing reaching `cargo metadata` anywhere else)."""
        return mock.patch.object(
            driver.extra_mutants, "workspace_crates",
            lambda root: {name: root / name for name in names},
        )

    def queue(
        self, crate: str = "cpk", shards: int | None = 3, stamp: str | None = None,
        extra: int | None = 0,
    ) -> Path:
        if stamp is None:
            return driver.queue(crate, shards, extra)
        moment = time.strptime(stamp, "%Y%m%dT%H%M%S")
        with mock.patch.object(driver.time, "gmtime", lambda: moment):
            return driver.queue(crate, shards, extra)

    def filed(self, job: Path) -> Path:
        """Where `finish` files `job`, a whole-crate job: under its crate in
        `mutants.rolling/`."""
        return mutants_diff.ROLLING / job.name.split("-", 1)[1]

    def result(self, job: Path) -> dict:
        return json.loads((self.filed(job) / "result.json").read_text(encoding="utf-8"))

    def test_queue_writes_the_job_its_markers_and_its_source_and_no_temp(self):
        estimated = []

        def estimate(crates):
            estimated.append(crates)
            return driver.SHARD_SECONDS * 2.5

        with mock.patch.object(mutants, "estimate_seconds", estimate):
            job = driver.queue("cpk")
        self.assertEqual(estimated, [["cpk"] * 9], "the estimate covers every listed mutant")
        self.assertEqual([p.name for p in (self.driver / "queue").iterdir()], [job.name])
        self.assertRegex(job.name, r"^\d{8}T\d{6}-cpk$")
        self.assertEqual(
            sorted(p.name for p in job.iterdir()),
            ["job.json", "shard-0.todo", "shard-1.todo", "shard-2.todo", "source"],
        )
        self.assertTrue((job / "source" / ".cargo" / "mutants.toml").exists())
        spec = json.loads((job / "job.json").read_text(encoding="utf-8"))
        self.assertEqual(
            {key: spec[key] for key in ("crate", "tree", "args", "shards")},
            {"crate": "cpk", "tree": HEAD_TREE, "args": ["-p", "cpk"], "shards": 3},
        )
        self.assertEqual(self.extracted, [HEAD_TREE])
        self.assertRegex(spec["queued"], r"^\d{4}-\d\d-\d\dT\d\d:\d\d:\d\dZ$")

    def test_queue_records_head_s_commit_and_takes_the_tree_from_it(self):
        """One resolution of `HEAD`: the tree is the recorded commit's, so a
        commit landing between two reads cannot pair one with the other."""
        asked = []
        git = mutants.git

        def recording(*args, **kwargs):
            asked.append(args)
            return git(*args, **kwargs)

        with mock.patch.object(mutants, "git", recording):
            job = driver.queue("cpk", 1)
        spec = driver.read_job(job)
        self.assertEqual((spec["commit"], spec["tree"]), (HEAD_COMMIT, HEAD_TREE))
        self.assertEqual(
            asked, [("rev-parse", "HEAD"), ("rev-parse", f"{HEAD_COMMIT}^{{tree}}")]
        )
        self.assertNotIn("rolling", spec, "a job queued by hand is no rolling job")

    def test_a_diff_job_keeps_its_diff_lists_its_mutants_and_sends_the_diff(self):
        """`in.diff` holds the diff's bytes; the job runs on the given tree, its
        commit still HEAD's; the listing names `in.diff` where the job is being
        written, and the VPS gets `in.diff` beside `job.json`."""
        self.fake_vps()
        listings = []

        def list_mutants(selection, config, source):
            listings.append(selection)
            return [{"name": "a"}]

        with mock.patch.object(mutants, "list_mutants", list_mutants):
            job = driver.queue("cpk", diff=TWO_CRATES_DIFF, tree=SCRIPTS_TREE)
        self.assertEqual((job / "in.diff").read_bytes(), TWO_CRATES_DIFF)
        spec = driver.read_job(job)
        self.assertEqual(
            (spec["diff"], spec["tree"], spec["commit"], spec["args"]),
            (True, SCRIPTS_TREE, HEAD_COMMIT, ["-p", "cpk"]),
        )
        self.assertEqual(self.extracted, [SCRIPTS_TREE])
        building = job.with_name(job.name + ".tmp")
        self.assertEqual(listings, [["-p", "cpk", "--in-diff", str(building / "in.diff")]])
        self.assertEqual(
            (self.remote_queue() / job.name / "in.diff").read_bytes(), TWO_CRATES_DIFF
        )

    def test_a_sent_rolling_job_is_marked_rolling(self):
        self.fake_vps()
        job = driver.queue("cpk", 2, 0, rolling=True)
        self.assertIs(driver.read_job(job)["rolling"], True)
        self.assertTrue((job / "sent.json").exists())
        self.assertIs(
            json.loads((self.remote_queue() / job.name / "job.json").read_text(encoding="utf-8"))
            ["rolling"],
            True,
        )

    def test_a_rolling_job_that_is_not_sent_is_not_queued(self):
        """With no host, or when the send fails, the job is dropped whole:
        a rolling job is a whole-crate run of hours, which goes to the VPS."""
        self.assertIsNone(driver.queue("cpk", 2, 0, rolling=True))
        self.assertEqual(list((self.driver / "queue").iterdir()), [], "no job and no .tmp")
        self.assertEqual(self.out.getvalue().count("cpk not queued"), 1)
        self.fake_vps(fail="tar -xf")
        self.assertIsNone(driver.queue("cpk", 2, 0, rolling=True))
        self.assertEqual(list((self.driver / "queue").iterdir()), [], "no job and no .tmp")
        self.assertEqual(list(self.remote_queue().iterdir()), [])
        self.assertEqual(self.out.getvalue().count("cpk not queued"), 2)

    def test_an_excluded_crate_gets_no_job(self):
        self.fake_vps()
        with mock.patch.object(mutants, "EXCLUDED_CRATES", frozenset({"cpk"})):
            for rolling in (False, True):
                self.assertIsNone(driver.queue("cpk", 2, 0, rolling=rolling))
        self.assertEqual(list((self.driver / "queue").glob("*")), [], "no job and no .tmp")
        self.assertEqual(list(self.remote_queue().glob("*")), [])
        self.assertEqual(self.out.getvalue().count("cpk not queued: it is in mutants.EXCLUDED_CRATES"), 2)
        # Another crate is queued as before.
        self.assertIsNotNone(driver.queue("fpk", 2, 0))

    def test_a_crate_with_no_mutant_to_run_gets_no_job(self):
        """Neither cargo-mutants nor the extra pass lists a mutant of cpk:
        with its extra pass or without, no job is queued, nothing is sent and
        the crate joins `NO_MUTANTS` with the commit it was listed at. fpk,
        whose extra pass alone lists one, is queued."""
        self.fake_vps()
        rows = {"fpk": [["src/lib.rs", "8", "13", "bool", "5", "false", "flip to false"]]}
        with (
            mock.patch.object(mutants, "list_mutants", lambda selection, config, source: []),
            mock.patch.object(
                driver.extra_mutants, "listed",
                lambda crate, root, kinds: (Path(f"crates/libs/{crate}"), rows.get(crate, []), [], 0),
            ),
        ):
            for extra in (None, 0):
                with self.subTest(extra=extra):
                    self.assertIsNone(driver.queue("cpk", extra=extra))
            self.assertEqual(list((self.driver / "queue").iterdir()), [], "no job and no .tmp")
            self.assertEqual(self.ssh_calls, [], "nothing sent")
            self.assertEqual(
                self.out.getvalue().count("driver: cpk not queued: it has no mutant to run\n"), 2
            )
            self.assertEqual(driver.NO_MUTANTS, {"cpk": HEAD_COMMIT})
            job = driver.queue("fpk", extra=None)
        self.assertIsNotNone(job, "a crate with an extra mutant alone is queued")
        spec = driver.read_job(job)
        self.assertEqual((spec["shards"], spec["extra"]), (1, 1))
        self.assertTrue((job / "sent.json").exists())
        self.assertEqual(driver.NO_MUTANTS, {"cpk": HEAD_COMMIT})

    def queued_at(self, stamp: str, crate: str = "cpk", **kwargs) -> Path | None:
        """`driver.queue(crate, 1, 0, **kwargs)` with the clock at `stamp`."""
        moment = time.strptime(stamp, "%Y%m%dT%H%M%S")
        with mock.patch.object(driver.time, "gmtime", lambda: moment):
            return driver.queue(crate, 1, 0, **kwargs)

    def test_a_whole_crate_job_is_not_queued_beside_one_of_its_crate(self):
        """Both finishes would file under `mutants.rolling/cpk/`, the later
        overwriting the earlier: beside a whole-crate job of cpk, one queued
        by hand or the rolling job's, a second cpk job is refused before
        anything is extracted. Another crate's job is queued as before. The
        queue lists a job that finished and moved before its `job.json` is
        read (a folder with none), and passes it over."""
        gone = self.driver / "queue" / "20261128T090000-cpk"
        gone.mkdir(parents=True)
        first = self.queued_at("20261128T100000")
        self.assertIsNotNone(first, "the job gone before its read is passed over")
        refusal = (
            f"driver: cpk not queued: {first.name}, a whole-crate job of cpk, "
            "is already queued\n"
        )
        self.assertIsNone(self.queued_at("20261128T100100"), "beside a hand-queued job")
        spec = driver.read_job(first)
        spec["rolling"] = True
        (first / "job.json").write_text(json.dumps(spec), encoding="utf-8")
        self.assertIsNone(self.queued_at("20261128T100100"), "beside the rolling job's")
        self.assertEqual(self.out.getvalue().count(refusal), 2)
        self.assertEqual(self.extracted, [HEAD_TREE], "nothing extracted for either")
        self.assertEqual(driver.jobs(), [gone, first])
        self.assertIsNotNone(self.queued_at("20261128T100100", "fpk"))

    def test_a_diff_job_and_a_whole_crate_job_of_one_crate_are_both_queued(self):
        """A diff job is filed in `mutants.diff/`, so it neither keeps out a
        whole-crate job of its crate nor is kept out by one."""
        diff = {"diff": TWO_CRATES_DIFF, "tree": SCRIPTS_TREE}
        self.assertIsNotNone(self.queued_at("20261128T100000", **diff))
        self.assertIsNotNone(self.queued_at("20261128T100100"))
        self.assertIsNotNone(self.queued_at("20261128T100200", **diff))
        self.assertEqual(len(driver.jobs()), 3)

    def test_a_queue_stopped_midway_leaves_no_folder_and_raises(self):
        """A Ctrl+C in the listing, after the source was extracted."""
        def interrupted(selection, config, source):
            self.assertTrue(source.exists())
            raise KeyboardInterrupt

        with (
            mock.patch.object(mutants, "list_mutants", interrupted),
            self.assertRaises(KeyboardInterrupt),
        ):
            driver.queue("cpk")
        self.assertEqual(list((self.driver / "queue").iterdir()), [], "no .tmp")

    def test_shard_count(self):
        threshold = driver.TWO_SHARD_SECONDS
        shard = driver.SHARD_SECONDS
        for estimate, expected in [
            (0.0, 1), (threshold - 1, 1), (threshold, 2),
            (2 * shard - 1, 2), (2 * shard, 2), (2 * shard + 1, 3),
        ]:
            self.assertEqual(driver.shard_count(estimate), expected, estimate)

    def test_a_job_s_first_shard_runs_the_baseline_and_the_job_is_filed(self):
        job = self.queue()
        self.codes[("cpk", 1)] = 2
        self.assertEqual(driver.run(once=True), 0)
        self.assertEqual([shard_of(args) for args in self.calls], ["0/3", "1/3", "2/3"])
        for k, args in enumerate(self.calls):
            self.assertEqual(args[:2], ["-p", "cpk"])
            self.assertEqual(option(args, "--sharding"), "round-robin")
            self.assertEqual(option(args, "--output"), str(job / f"shard-{k}"))
        self.assertEqual(self.locked_calls, [True, True, True], "every shard builds under the lock")
        self.assertEqual(self.slotted, [True, True, True], "every shard builds in a build slot")
        self.assertEqual(driver.build_slot.records(), [], "each shard's slot is freed")
        self.assertEqual(self.sources, [job / "source"] * 3, "on the job's tree, not the live one")
        self.assertNotIn("--baseline", self.calls[0])
        for args in self.calls[1:]:
            self.assertEqual(option(args, "--baseline"), "skip")
            # 5 x the first shard's 40 s test phase, above the 150 s floor.
            self.assertEqual(option(args, "--timeout"), "200")
        self.assertEqual(
            self.costed, [(job / f"shard-{k}" / "mutants.out", "cpk") for k in range(3)],
            "each shard's costs are folded in as it ends",
        )
        self.assertFalse(job.exists())
        self.assertEqual(
            self.result(job),
            {
                "code": 2,
                "missed": ["missed in cpk shard 0", "missed in cpk shard 1", "missed in cpk shard 2"],
                "untested": [],
                "rechecked": [],
                "starved": [],
            },
        )
        self.assertFalse((self.filed(job) / "source").exists())
        self.assertEqual(
            [(self.filed(job) / f"shard-{k}.done").read_text(encoding="utf-8") for k in range(3)],
            ["0", "2", "0"],
        )
        self.assertEqual(list(self.filed(job).glob("shard-*.pc")), [])
        self.assertIn("cpk", self.out.getvalue().splitlines()[-1])

    def test_a_catch_by_a_test_stopped_at_the_time_limit_is_listed_and_said(self):
        """It stays caught: the job's code and lists are a run's without it."""
        job = self.queue(shards=2)
        self.starved.add(("cpk", 1))
        self.assertEqual(driver.run(once=True), 0)
        self.assertEqual(
            self.result(job),
            {
                "code": 2,
                "missed": ["missed in cpk shard 0", "missed in cpk shard 1"],
                "untested": [],
                "rechecked": [],
                "starved": ["starved in cpk shard 1"],
            },
        )
        self.assertEqual(
            self.out.getvalue().count(
                f"driver: {job.name}: 1 caught only by a test stopped at the time limit "
                "(starved in result.json)"
            ),
            1,
        )

    def test_a_recheck_s_starved_catches_are_listed_after_the_shards(self):
        """A survivor the recheck's full-suite rerun caught by a test stopped
        at the time limit joins `starved` after the shards' own, is counted in
        the printed notice too, and is listed when the shards have no starved
        catch;
        a catch by a failed test is no starved catch."""
        starved_log = "     TIMEOUT [ 180.035s] (1/1) cpk tests::starved\n"
        failed_log = "     FAIL [   3.125s] cpk tests::failed\n"
        for i, (shard_log, log_text, expected) in enumerate([
            (starved_log, starved_log, ["starved in cpk shard 0", self.WINDOWS_ONLY]),
            (starved_log, failed_log, ["starved in cpk shard 0"]),
            (failed_log, starved_log, [self.WINDOWS_ONLY]),
        ]):
            with self.subTest(shard=shard_log, recheck=log_text):
                self.assertTrue(any(
                    p.search(self.WINDOWS_ONLY) for p in mutants.WINDOWS_ONLY_TESTS
                ))
                job = self.queue(shards=1, stamp=f"20261128T1100{i:02d}")
                self.starved_vps_shard(job, 0, shard_log)
                with (
                    mock.patch.object(mutants, "recheck_windows", catching_recheck(log_text)),
                    mock.patch.object(driver, "ON_WINDOWS", True),
                ):
                    self.assertEqual(driver.finish(job), self.filed(job))
                self.assertEqual(self.result(job)["starved"], expected)
                self.assertEqual(self.result(job)["rechecked"], [self.WINDOWS_ONLY])
        said = self.out.getvalue()
        self.assertEqual(
            said.count("2 caught only by a test stopped at the time limit "
                       "(starved in result.json)"),
            1,
        )
        self.assertEqual(
            said.count("1 caught only by a test stopped at the time limit "
                       "(starved in result.json)"),
            2,
        )

    def test_only_a_full_suite_shard_folds_its_costs_into_the_cache(self):
        """A shard that selected its tests by the coverage map timed only
        those tests, not the suite: its costs are not folded in, while a
        full-suite shard's are."""
        job = self.queue(shards=1)
        (job / "selection.json").write_text('{"mutants": []}\n', encoding="utf-8")
        self.assertEqual(driver.run_shard(*driver.claim()), 0)
        self.assertEqual(self.selections, [job / "selection.json"],
                         "the shard selected its tests")
        self.assertEqual(self.costed, [], "its costs are not the suite's")
        job = self.queue("fpk", shards=1, stamp="20261128T110100")
        self.assertEqual(driver.run_shard(*driver.claim()), 0)
        self.assertEqual(self.selections[1], None)
        self.assertEqual(self.costed, [(job / "shard-0" / "mutants.out", "fpk")])

    def test_a_shard_another_lane_claimed_is_skipped_and_waited_for(self):
        job = self.queue()
        (job / "shard-1.todo").rename(job / "shard-1.vps")
        self.assertEqual(driver.run(once=True), 0)
        self.assertEqual([shard_of(args) for args in self.calls], ["0/3", "2/3"])
        self.assertTrue(job.exists())
        self.assertIsNone(driver.finish(job))
        self.assertFalse((job / "result.json").exists())
        # The other lane ends its shard: the next start finishes the job.
        self.ended_shard(job, 1, ["missed in cpk shard 1"], 2, vps=False)
        (job / "shard-1.vps").unlink()
        self.assertEqual(driver.run(once=True), 0)
        self.assertEqual(len(self.calls), 2)
        self.assertTrue(self.filed(job).exists(), "the job finishes once its last shard is done")
        self.assertEqual(
            self.result(job)["missed"],
            ["missed in cpk shard 0", "missed in cpk shard 1", "missed in cpk shard 2"],
        )
        self.assertEqual(self.result(job)["code"], 2)

    def test_a_job_whose_finish_was_cut_short_is_finished_at_the_next_start(self):
        job = self.queue(shards=2)
        while claimed := driver.claim():
            driver.run_shard(*claimed)
        # The driver stopped inside `finish`, after it removed the source.
        mutants.remove_tree(job / "source")
        self.assertEqual(driver.run(once=True), 0)
        self.assertEqual(len(self.calls), 2)
        self.assertTrue(self.filed(job).exists(), "the next start finishes the job")
        self.assertEqual(self.result(job)["missed"],
                         ["missed in cpk shard 0", "missed in cpk shard 1"])

    def test_recover_returns_this_lane_s_claims_and_keeps_its_done_shards(self):
        job = self.queue(shards=4)
        (job / "shard-0.todo").rename(job / "shard-0.pc")
        (job / "shard-0" / "mutants.out").mkdir(parents=True)
        (job / "shard-0" / "mutants.out" / "partial").write_text("", encoding="utf-8")
        (job / "shard-1.todo").rename(job / "shard-1.pc")
        (job / "shard-1" / "mutants.out").mkdir(parents=True)
        (job / "shard-1.done").write_text("0", encoding="utf-8")
        (job / "shard-2.todo").rename(job / "shard-2.vps")
        # Claimed, and the driver stopped before the shard's folder was made.
        (job / "shard-3.todo").rename(job / "shard-3.pc")
        driver.recover()
        self.assertEqual(
            sorted(p.name for p in job.iterdir()),
            ["job.json", "shard-0.todo", "shard-1", "shard-1.done", "shard-2.vps",
             "shard-3.todo", "source"],
        )

    def test_a_restart_reruns_the_shard_its_lane_had_claimed(self):
        job = self.queue(shards=2)
        (job / "shard-0.todo").rename(job / "shard-0.pc")
        (job / "shard-0" / "mutants.out").mkdir(parents=True)
        self.assertEqual(driver.run(once=True), 0)
        self.assertEqual([shard_of(args) for args in self.calls], ["0/2", "1/2"])
        self.assertTrue(self.filed(job).exists())

    def test_a_resumed_job_with_its_baseline_skips_it_on_its_first_shard_here(self):
        job = self.queue()
        (job / "baseline-pc.json").write_text(json.dumps({"timeout": 321.0}), encoding="utf-8")
        driver.run(once=True)
        for args in self.calls:
            self.assertEqual(option(args, "--baseline"), "skip")
            self.assertEqual(option(args, "--timeout"), "321")

    def test_a_failed_shard_is_done_and_the_job_s_code_ranks_it(self):
        job = self.queue()
        self.codes[("cpk", 0)] = 1
        self.codes[("cpk", 1)] = 3
        self.assertEqual(driver.run(once=True), 0)
        self.assertEqual(len(self.calls), 3)
        self.assertFalse(job.exists())
        # `run_code`'s 1 outranks a timeout's 3, where the highest code would be 3.
        self.assertEqual(self.result(job)["code"], 1)

    def test_untested_mutants_make_the_job_s_code_1(self):
        job = self.queue()
        self.untested.add(("cpk", 2))
        driver.run(once=True)
        self.assertEqual(self.result(job)["untested"], ["killed in cpk shard 2"])
        self.assertEqual(self.result(job)["code"], 1)

    def test_the_mutants_a_killed_shard_never_reached_are_untested(self):
        """Shard 0 selected two mutants and was killed after deciding one:
        the other has no outcome, and is untested. Shard 1 was stopped before
        it listed its mutants, so it is named whole. Both shards exit 0, so
        the job's 1 comes from the untested mutants alone."""
        job = self.queue(shards=2)
        self.ended_shard(job, 0, ["missed in cpk shard 0"], 0, vps=False)
        (job / "shard-0" / "mutants.out" / "mutants.json").write_text(
            json.dumps([{"name": "missed in cpk shard 0"}, {"name": "never reached"}]),
            encoding="utf-8",
        )
        self.ended_shard(job, 1, [], 0, vps=False)
        (job / "shard-1" / "mutants.out" / "mutants.json").unlink()
        driver.finish(job)
        self.assertEqual(
            self.result(job)["untested"], ["never reached", "shard-1: never listed its mutants"]
        )
        self.assertEqual(self.result(job)["missed"], ["missed in cpk shard 0"])
        self.assertEqual(self.result(job)["code"], 1)

    def test_a_shard_killed_before_its_outcomes_file_leaves_each_listed_mutant_untested(self):
        """A shard killed after it listed its mutants and before it wrote
        `outcomes.json` (during its baseline) reached none of them."""
        job = self.queue(shards=1)
        out = job / "shard-0" / "mutants.out"
        out.mkdir(parents=True)
        (out / "mutants.json").write_text(
            json.dumps([{"name": "a"}, {"name": "b"}]), encoding="utf-8"
        )
        self.assertEqual(driver.unreached(job, driver.read_job(job)), ["a", "b"])

    def test_the_older_job_s_shards_run_first(self):
        newer = self.queue("cpk", 2, stamp="20261127T120000")
        older = self.queue("fpk", 2, stamp="20261127T110000")
        driver.run(once=True)
        self.assertEqual(
            [(option(args, "-p"), shard_of(args)) for args in self.calls],
            [("fpk", "0/2"), ("fpk", "1/2"), ("cpk", "0/2"), ("cpk", "1/2")],
        )
        self.assertTrue(self.filed(older).exists())
        self.assertTrue(self.filed(newer).exists())

    def test_a_queued_job_s_shards_come_before_an_older_rolling_job_s_on_both_lanes(self):
        for lane, (rolling, plain) in {
            "pc": ("cpk", "fpk"), "vps": ("fmdl", "ftex"),
        }.items():
            older = self.queue(rolling, 1, stamp="20261127T110000")
            spec = driver.read_job(older)
            spec["rolling"] = True
            (older / "job.json").write_text(json.dumps(spec), encoding="utf-8")
            newer = self.queue(plain, 1, stamp="20261127T120000")
            with mock.patch.object(driver, "LANE", lane):
                self.assertEqual(driver.claim(), (newer, 0), lane)
                self.assertEqual(driver.claim(), (older, 0), lane)
                self.assertIsNone(driver.claim(), lane)

    def test_a_job_removed_while_the_lane_claims_is_passed_over(self):
        """This PC's finish removes a sent job's VPS folder between the VPS
        lane's listing of the queue and its read of the job's `job.json`."""
        first = self.queue("cpk", 1, stamp="20261127T110000")
        second = self.queue("fpk", 1, stamp="20261127T120000")
        self.vps_lane()
        listed = driver.jobs

        def finished_meanwhile():
            found = listed()
            (first / "job.json").unlink()
            return found

        with mock.patch.object(driver, "jobs", finished_meanwhile):
            self.assertEqual(driver.claim(), (second, 0))

    def test_a_job_still_being_queued_is_not_claimed(self):
        job = self.queue()
        job.rename(job.with_name(job.name + ".tmp"))
        self.assertIsNone(driver.claim())

    def test_shards_are_claimed_in_number_order_past_nine(self):
        job = self.queue(shards=11)
        claimed = []
        while taken := driver.claim():
            claimed.append(taken)
        self.assertEqual(claimed, [(job, k) for k in range(11)])

    def test_a_shard_another_lane_renamed_first_is_passed_over(self):
        job = self.queue()
        rename = driver.os.rename

        def lost_race(source, target):
            if Path(source).name == "shard-0.todo":
                rename(source, job / "shard-0.vps")
                raise FileNotFoundError(source)
            rename(source, target)

        with mock.patch.object(driver.os, "rename", lost_race):
            self.assertEqual(driver.claim(), (job, 1))
        self.assertTrue((job / "shard-1.pc").exists())

    def test_a_hold_claims_nothing(self):
        job = self.queue()
        (self.driver / "hold-pc").write_text("", encoding="utf-8")
        sleeps = []

        def sleep(seconds):
            sleeps.append(seconds)
            if len(sleeps) == 2:
                raise Stop

        with mock.patch.object(driver.time, "sleep", sleep), self.assertRaises(Stop):
            driver.run(once=True)
        self.assertEqual(sleeps, [driver.POLL_SECONDS] * 2)
        self.assertEqual(self.calls, [])
        self.assertEqual(sorted(p.name for p in job.glob("shard-*")),
                         ["shard-0.todo", "shard-1.todo", "shard-2.todo"])
        self.assertEqual(self.out.getvalue().count("hold-pc"), 1, "the hold is announced once")

    def test_without_once_the_lane_waits_for_work_and_announces_each_hold(self):
        hold = self.driver / "hold-pc"
        self.driver.mkdir(parents=True)
        hold.write_text("", encoding="utf-8")
        sleeps = []
        # The builds holding a slot at each sleep: the held lane's alone.
        slots = []

        def sleep(seconds):
            sleeps.append(seconds)
            slots.append([r["name"] for r in driver.build_slot.records()])
            if len(sleeps) == 1:
                hold.unlink()  # lifted, with nothing queued: the lane waits
            elif len(sleeps) == 2:
                hold.write_text("", encoding="utf-8")
            else:
                raise Stop

        with mock.patch.object(driver.time, "sleep", sleep), self.assertRaises(Stop):
            driver.run()
        self.assertEqual(sleeps, [driver.POLL_SECONDS] * 3)
        self.assertEqual(self.out.getvalue().count("hold-pc"), 2)
        held = ["mutation lane, held"]
        self.assertEqual(slots, [held, [], held], "a held lane keeps a slot, an idle one none")
        self.assertEqual(driver.build_slot.records(), [], "the slot is freed when the lane stops")

    def test_a_held_lane_still_finishes_a_job_the_vps_ended(self):
        """The VPS ends the job's last shard while this PC's lane is held: the
        next turn fetches and finishes it, and still claims nothing."""
        job, remote = self.sent_job(shards=1)
        (remote / "shard-0.todo").rename(remote / "shard-0.vps")
        (self.driver / "hold-pc").write_text("", encoding="utf-8")
        sleeps = []

        def sleep(seconds):
            sleeps.append(seconds)
            if len(sleeps) == 1:
                self.vps_shard(remote, 0, {"log": "", "exit": "0 5\n"})
            else:
                raise Stop

        with mock.patch.object(driver.time, "sleep", sleep), self.assertRaises(Stop):
            driver.run(once=True)
        self.assertEqual(sleeps, [driver.POLL_SECONDS] * 2)
        self.assertTrue(self.filed(job).exists(), "finished while held")
        self.assertFalse(remote.exists())
        self.assertEqual(self.calls, [])
        self.assertEqual(self.out.getvalue().count("hold-pc"), 1, "the hold is announced once")

    def test_the_rechecks_and_the_cost_cache_name_the_job_s_crate(self):
        """A job for a crate the checkout names nothing of (the workspace
        moved past it): its shard's costs still fold under `spec["crate"]`,
        and its survivors' rechecks get that name, never a folder walked off
        the checkout."""
        job = self.queue("newcrate", shards=3)
        self.mark_extra(job, 1)
        self.assertEqual(driver.run_shard(*driver.claim()), 0)
        self.ended_shard(job, 1, [self.WINDOWS_ONLY], 2, vps=True)
        self.ended_extra(job, 2, [self.WINDOWS_EXTRA], 0)
        calls = []

        def recheck(missed, crate, tree, out=None):
            calls.append(("cargo", missed, crate))
            return {}

        def recheck_extra(missed, crate, tree, out=None):
            calls.append(("extra", missed, crate))
            return {}

        with (
            mock.patch.object(mutants, "recheck_windows", recheck),
            mock.patch.object(mutants, "recheck_remote_extra", recheck_extra),
            mock.patch.object(driver, "ON_WINDOWS", True),
        ):
            self.assertEqual(driver.finish(job), self.filed(job))
        self.assertEqual(
            self.costed,
            [(job / "shard-0" / "mutants.out", "newcrate")],
        )
        self.assertEqual(
            calls,
            [
                ("cargo", [self.WINDOWS_ONLY], "newcrate"),
                ("extra", [self.WINDOWS_EXTRA], "newcrate"),
            ],
        )

    def test_a_held_lane_keeps_back_a_finish_that_builds_here_and_says_so_once(self):
        """Two sent jobs ended on the VPS while this PC's lane is held. The
        one whose finish reruns a Windows-only survivor here waits, said once
        over two held turns, and the other finishes. The turn after the hold
        is deleted finishes the first, its recheck run then."""
        self.fake_vps()
        needs = self.queue(shards=1, stamp="20261127T100000")
        plain = self.queue("fpk", shards=1, stamp="20261127T100001")
        self.ended_shard(needs, 0, [self.WINDOWS_ONLY], 2, vps=True)
        self.ended_shard(plain, 0, [self.ANYWHERE], 2, vps=True)
        hold = self.driver / "hold-pc"
        hold.write_text("", encoding="utf-8")
        rechecked = []
        sleeps = []

        def sleep(seconds):
            sleeps.append(seconds)
            self.assertTrue(self.filed(plain).exists(), "finished while held")
            self.assertFalse(self.filed(needs).exists(), "kept back while held")
            self.assertEqual(rechecked, [], "nothing rerun while held")
            if len(sleeps) == 2:
                hold.unlink()

        def recheck(missed, crate, tree, out=None):
            rechecked.append(missed)
            return {}

        with (
            mock.patch.object(driver.time, "sleep", sleep),
            mock.patch.object(mutants, "recheck_windows", recheck),
            mock.patch.object(driver, "ON_WINDOWS", True),
        ):
            self.assertEqual(driver.run(once=True), 0)
        self.assertEqual(len(sleeps), 2)
        self.assertEqual(rechecked, [[self.WINDOWS_ONLY]])
        self.assertTrue(self.filed(needs).exists(), "finished once the hold went")
        self.assertEqual(self.out.getvalue().count(f"{needs.name} waits"), 1)
        self.assertNotIn(f"{plain.name} waits", self.out.getvalue())

    def test_a_hold_made_while_the_last_shard_runs_keeps_back_the_job_s_finish(self):
        """A sent job's shard 0 ended on the VPS with a Windows-only survivor,
        and this PC runs shard 1, during which the hold is made: the job is
        not finished after the shard, since its finish would rerun the
        survivor here."""
        job, remote = self.sent_job(shards=2)
        self.ended_shard(job, 0, [self.WINDOWS_ONLY], 2, vps=True)
        (remote / "shard-0.todo").unlink()
        (remote / "shard-0.fetched").touch()
        run_here = self.local_mutants

        def held_meanwhile(args, source, selection=None):
            (self.driver / "hold-pc").write_text("", encoding="utf-8")
            return run_here(args, source, selection)

        with (
            mock.patch.object(mutants, "local_mutants", held_meanwhile),
            mock.patch.object(
                mutants, "recheck_windows", lambda *a, **k: self.fail("rerun while held")
            ),
            mock.patch.object(driver, "ON_WINDOWS", True),
            mock.patch.object(driver.time, "sleep", self.unexpected_sleep),
            self.assertRaises(Stop),
        ):
            driver.run(once=True)
        self.assertEqual([shard_of(args) for args in self.calls], ["1/2"])
        self.assertTrue((job / "shard-1.done").exists())
        self.assertFalse(self.filed(job).exists())

    def test_a_held_lane_says_no_wait_for_a_job_with_a_shard_still_running(self):
        """Shard 0 ended on the VPS with a Windows-only survivor while shard 1
        still runs: the job is not finished, and not said to wait either."""
        job = self.queue(shards=2)
        self.ended_shard(job, 0, [self.WINDOWS_ONLY], 2, vps=True)
        (self.driver / "hold-pc").write_text("", encoding="utf-8")
        with mock.patch.object(driver, "ON_WINDOWS", True):
            driver.settle(set())
        self.assertNotIn("waits", self.out.getvalue())
        self.assertTrue(job.exists())

    def test_under_a_hold_only_a_finish_that_would_build_here_waits(self):
        """Each part of the check decides alone: a Windows-only survivor
        waits on Windows only, a Windows-only extra survivor only where the
        extra recheck runs here (`mutants.rechecks_here`), and survivors in
        other code never."""
        cases = [
            # (case, survivors, extra survivors, ON_WINDOWS, rechecks_here, waits)
            ("a Windows-only survivor", [self.WINDOWS_ONLY], [], True, True, True),
            ("the same off Windows", [self.WINDOWS_ONLY], [], False, True, False),
            ("a Windows-only extra survivor", [], [self.WINDOWS_EXTRA], False, True, True),
            ("the same with no extra recheck here", [], [self.WINDOWS_EXTRA], True, False, False),
            ("survivors in other code", [self.ANYWHERE], ["extra missed"], True, True, False),
        ]
        for i, (case, missed, extra, on_windows, here, waits) in enumerate(cases):
            with self.subTest(case):
                job = self.queue(shards=2, stamp=f"20261127T1000{i:02d}")
                (self.driver / "hold-pc").write_text("", encoding="utf-8")
                self.mark_extra(job, 1)
                self.ended_shard(job, 0, missed, 2 if missed else 0, vps=True)
                self.ended_extra(job, 1, extra, 0)
                with (
                    mock.patch.object(driver, "ON_WINDOWS", on_windows),
                    mock.patch.object(mutants, "rechecks_here", lambda: here),
                    mock.patch.object(
                        mutants, "recheck_windows", lambda *a, **k: self.fail("rerun while held")
                    ),
                    mock.patch.object(
                        mutants, "recheck_windows_extra",
                        lambda *a, **k: self.fail("extra rerun while held"),
                    ),
                ):
                    driver.settle(set())
                self.assertEqual(self.filed(job).exists(), not waits)
                # Every case's job is cpk's, filed in one folder.
                mutants.remove_tree(job if waits else self.filed(job))

    def test_a_hold_made_during_a_settle_keeps_back_its_next_finish_that_builds_here(self):
        """Two ended jobs whose finishes rerun a Windows-only survivor here,
        and no hold: the first finish's recheck makes the hold, so the same
        settle files the first and keeps back the second, which is said to
        wait once over two settles."""
        first = self.queue("cpk", shards=1, stamp="20261127T100000")
        second = self.queue("fpk", shards=1, stamp="20261127T100001")
        for job in (first, second):
            self.ended_shard(job, 0, [self.WINDOWS_ONLY], 2, vps=True)
        rechecked = []

        def recheck(missed, crate, tree, out=None):
            rechecked.append(out)
            (self.driver / "hold-pc").write_text("", encoding="utf-8")
            return {}

        waiting = set()
        with (
            mock.patch.object(mutants, "recheck_windows", recheck),
            mock.patch.object(driver, "ON_WINDOWS", True),
        ):
            driver.settle(waiting)
            driver.settle(waiting)
        self.assertEqual(rechecked, [first / "recheck"])
        self.assertTrue(self.filed(first).exists())
        self.assertTrue(second.exists())
        self.assertFalse(self.filed(second).exists())
        self.assertEqual(self.out.getvalue().count(f"{second.name} waits"), 1)

    def test_a_finish_with_only_ordinary_extra_survivors_takes_no_mutation_run_lock(self):
        """The extra recheck builds only where a Windows-only extra survivor
        is rerun: all-ordinary survivors still reach `recheck_remote_extra`,
        but nothing takes this machine's mutation run lock."""
        job = self.queue(shards=2)
        self.mark_extra(job, 1)
        self.ended_shard(job, 0, [], 0, vps=False)
        self.ended_extra(job, 1, ["extra missed a"], 0)
        self.assertEqual(driver.finish(job), self.filed(job))
        self.assertEqual(self.takes, [(mutants.tree_lock_path(), set())])

    def rolling_turns(self, queue=lambda: None) -> list[float]:
        """`driver.queue_rolling` replaced by `queue` for the test; each call's
        `time.monotonic()` is appended to the list returned."""
        turns = []

        def queue_rolling():
            turns.append(driver.time.monotonic())
            return queue()

        self.enter([mock.patch.object(driver, "queue_rolling", queue_rolling)])
        return turns

    def test_this_pc_s_lane_queues_the_rolling_job_on_an_empty_queue_and_claims_it(self):
        queued = []

        def queue():
            if queued:
                raise Stop
            queued.append(driver.queue("cpk", 2, 0))
            return queued[0]

        turns = self.rolling_turns(queue)
        with (
            mock.patch.object(driver.time, "sleep", self.unexpected_sleep),
            self.assertRaises(Stop),
        ):
            driver.run()
        self.assertEqual(len(turns), 2, "queued, then the next empty pass stopped")
        # Claimed at once: a wait would have raised Stop before either shard.
        self.assertEqual([shard_of(args) for args in self.calls], ["0/2", "1/2"])
        self.assertTrue(self.filed(queued[0]).exists())

    def test_a_hold_made_while_the_rolling_job_is_queued_keeps_its_first_shard(self):
        def queue():
            job = driver.queue("cpk", 2, 0)
            (self.driver / "hold-pc").touch()
            return job

        self.rolling_turns(queue)
        with (
            mock.patch.object(driver.time, "sleep", self.unexpected_sleep),
            self.assertRaises(Stop),
        ):
            driver.run()
        self.assertEqual(self.calls, [])
        self.assertIn("held by", self.out.getvalue())

    def test_with_once_the_lane_never_queues_the_rolling_job(self):
        turns = self.rolling_turns()
        self.assertEqual(driver.run(once=True), 0)
        self.assertEqual(turns, [])

    def test_the_vps_lane_never_queues_the_rolling_job(self):
        self.vps_lane()
        turns = self.rolling_turns()
        with self.assertRaises(Stop):
            driver.run()
        self.assertEqual(turns, [])

    def test_a_job_in_the_queue_keeps_the_rolling_job_out(self):
        """A sent job whose every shard runs on the VPS leaves this lane
        nothing to claim, and still no rolling job is queued beside it."""
        job, remote = self.sent_job(shards=1)
        (remote / "shard-0.todo").rename(remote / "shard-0.vps")
        turns = self.rolling_turns()
        with (
            mock.patch.object(driver.time, "sleep", self.unexpected_sleep),
            self.assertRaises(Stop),
        ):
            driver.run()
        self.assertEqual(turns, [])
        self.assertTrue(job.exists())

    def test_after_queuing_nothing_the_lane_waits_the_retry_time_before_trying_again(self):
        # Each wait moves the clock by 2/5 of the retry time: the third pass,
        # at 4/5, is inside it, and the fourth, at 6/5, past it.
        step = driver.ROLLING_RETRY_SECONDS * 2 // 5
        clock = [0]

        def sleep(seconds):
            self.assertEqual(seconds, driver.POLL_SECONDS)
            if clock[0] == 6 * step:
                raise Stop
            clock[0] += step

        turns = self.rolling_turns()
        with (
            mock.patch.object(driver.time, "monotonic", lambda: clock[0]),
            mock.patch.object(driver.time, "sleep", sleep),
            self.assertRaises(Stop),
        ):
            driver.run()
        self.assertEqual(turns, [0, 3 * step, 6 * step])

    CRATES = ("cpk", "fpc", "fpk")

    def test_pick_prefers_the_crate_checked_longest_ago(self):
        # `checked` holds commits, dated by `date`; `launched` holds the times
        # the kept runs ended.
        dates = {"cpk-checked": 300, "fpc-checked": 500}
        checked = {"cpk": "cpk-checked", "fpc": "fpc-checked"}
        launched = {"fpc": 100}
        date = dates.__getitem__
        # fpk has neither a checked commit nor a kept run, so it comes first.
        self.assertEqual(
            driver.pick(list(self.CRATES), checked, launched, date), "fpk"
        )
        # Its last check is then its kept run's: 200 < 300 < 500.
        launched = {**launched, "fpk": 200}
        self.assertEqual(
            driver.pick(list(self.CRATES), checked, launched, date), "fpk"
        )
        # A tie on the last check breaks on the name.
        same = {"cpk-checked": 400, "fpc-checked": 400}
        self.assertEqual(
            driver.pick(
                list(self.CRATES), checked, {"fpc": 400, "fpk": 400}, same.__getitem__
            ),
            "cpk",
        )

    def test_a_run_that_just_ended_goes_last_while_head_stands_still(self):
        """Every crate recorded at one commit, and cpk's run just ended,
        launched from that same commit: cpk goes to the back, not to the
        front again by its launch commit's old date and its name."""
        checked = dict.fromkeys(self.CRATES, "c" * 40)
        date = {"c" * 40: 100}.__getitem__
        self.assertEqual(
            driver.pick(list(self.CRATES), checked, {"cpk": 900}, date), "fpc"
        )
        # The kept run's time is when it ended: its file's.
        kept = mutants_diff.ROLLING / "cpk" / "launched_from.txt"
        kept.parent.mkdir(parents=True)
        kept.write_text("c" * 40 + "\n", encoding="utf-8")
        os.utime(kept, (900, 900))
        self.assertEqual(driver.launched_times(), {"cpk": 900})

    def test_commit_date_is_the_commit_s_committer_time(self):
        shown = subprocess.run(
            ["git", "show", "-s", "--format=%ct", HEAD_COMMIT],
            cwd=SCRIPTS, capture_output=True, text=True, check=True,
        ).stdout
        self.assertEqual(driver.commit_date(HEAD_COMMIT), int(shown))

    def test_status_lists_the_rolling_order_with_each_crate_s_last_run_and_the_total(self):
        """fpk, never checked, comes first and adds nothing; cpk's last check
        is its kept run's end (1600, past its commit's 700), fmdl's too
        (3900); fpc is left out, a whole-crate job of it being queued, while a
        diff job leaves cpk in. Each run lasts from its `queued` to its
        `launched_from.txt`'s time."""
        mutants_diff.write_checked("cpk", "c" * 40, mutants_diff.CHECKED)
        for crate, queued, ended in (("cpk", 100, 1600), ("fmdl", 0, 3900)):
            kept = mutants_diff.ROLLING / crate
            kept.mkdir(parents=True)
            stamp = time.strftime("%Y-%m-%dT%H:%M:%SZ", time.gmtime(queued))
            (kept / "job.json").write_text(json.dumps({"crate": crate, "queued": stamp}),
                                           encoding="utf-8")
            (kept / "launched_from.txt").write_text("d" * 40 + "\n", encoding="utf-8")
            os.utime(kept / "launched_from.txt", (ended, ended))
        for spec in ({"crate": "fpc"}, {"crate": "cpk", "diff": True}):
            job = self.driver / "queue" / f"20261213T000000-{spec['crate']}"
            job.mkdir(parents=True)
            (job / "job.json").write_text(json.dumps(spec), encoding="utf-8")
        with (
            mock.patch.object(
                driver.extra_mutants, "workspace_crates",
                lambda root: {name: root / name for name in ("cpk", "fmdl", "fpc", "fpk")},
            ),
            mock.patch.object(mutants, "LOCAL_ONLY_CRATES", frozenset()),
            mock.patch.object(mutants, "EXCLUDED_CRATES", frozenset()),
            mock.patch.object(driver, "commit_date", {"c" * 40: 700}.__getitem__),
        ):
            STATUS_ROLLING()

        def checked(moment):
            return time.strftime("%Y-%m-%d %H:%M", time.localtime(moment))

        self.assertEqual(self.out.getvalue().splitlines(), [
            "driver: rolling order, after the queued jobs:",
            "driver:   fpk: never checked, no run yet; done after 0 min",
            f"driver:   cpk: checked {checked(1600)}, last run 25 min; done after 25 min",
            f"driver:   fmdl: checked {checked(3900)}, last run 1 h 05 min; "
            "done after 1 h 30 min",
        ])

    def test_queue_rolling_queues_the_crate_pick_names_with_its_extra_pass(self):
        """Each of the three readings decides: with the checked commits left
        out cpk would come first, with the kept runs' times left out fmdl, and
        fpc, never checked, is a local-only crate."""
        commits = {"cpk": "c" * 40, "fmdl": "d" * 40, "fpk": "e" * 40}
        dates = {"c" * 40: 700, "d" * 40: 300, "e" * 40: 650}
        for crate, commit in commits.items():
            mutants_diff.write_checked(crate, commit, mutants_diff.CHECKED)
        for crate, ended in {"cpk": 400, "fmdl": 800, "fpk": 650}.items():
            kept = mutants_diff.ROLLING / crate / "launched_from.txt"
            kept.parent.mkdir(parents=True)
            kept.write_text(commits[crate] + "\n", encoding="utf-8")
            os.utime(kept, (ended, ended))
        queued = []
        job = self.root / "a job"
        with (
            mock.patch.object(mutants, "remote_host", lambda: "bonfire"),
            mock.patch.object(
                driver.extra_mutants, "workspace_crates",
                lambda root: {name: root / name for name in ("cpk", "fmdl", "fpc", "fpk")},
            ),
            mock.patch.object(mutants, "LOCAL_ONLY_CRATES", frozenset({"fpc"})),
            mock.patch.object(driver, "commit_date", dates.__getitem__),
            mock.patch.object(
                driver, "queue", lambda *args, **kwargs: queued.append((args, kwargs)) or job
            ),
        ):
            self.assertEqual(driver.queue_rolling(), job)
        self.assertEqual(queued, [(("fpk",), {"extra": None, "rolling": True})])

    def test_queue_rolling_passes_over_an_excluded_crate_and_one_with_no_mutant(self):
        """fpk, the crate `pick` names in the test above, is excluded, or this
        driver has found it has no mutant to run at HEAD's commit
        (`NO_MUTANTS`): cpk, the next one checked longest ago, is queued
        instead. cpk's queue returning None for another reason ends the call,
        fmdl untried, cpk's own entry at another commit included."""
        commits = {"cpk": "c" * 40, "fmdl": "d" * 40}
        dates = {"c" * 40: 700, "d" * 40: 800}
        for crate, commit in commits.items():
            mutants_diff.write_checked(crate, commit, mutants_diff.CHECKED)
        for excluded, no_mutants in (
            (frozenset({"fpk"}), {}), (frozenset(), {"fpk": HEAD_COMMIT}),
            (frozenset(), {"fpk": HEAD_COMMIT, "cpk": "0" * 40}),
        ):
            with self.subTest(excluded=excluded, no_mutants=no_mutants):
                queued = []

                def queue(*args, **kwargs):
                    if queued:
                        self.fail(f"{args} tried after {queued}")
                    queued.append((args, kwargs))

                with (
                    mock.patch.object(mutants, "remote_host", lambda: "bonfire"),
                    mock.patch.object(
                        driver.extra_mutants, "workspace_crates",
                        lambda root: {name: root / name for name in ("cpk", "fmdl", "fpk")},
                    ),
                    mock.patch.object(mutants, "EXCLUDED_CRATES", excluded),
                    mock.patch.object(driver, "NO_MUTANTS", no_mutants),
                    mock.patch.object(driver, "commit_date", dates.__getitem__),
                    mock.patch.object(driver, "queue", queue),
                ):
                    self.assertIsNone(driver.queue_rolling())
                self.assertEqual(queued, [(("cpk",), {"extra": None, "rolling": True})])

    def test_queue_rolling_picks_again_past_a_crate_with_no_mutant_until_none_is_left(self):
        """cpk, never checked, comes first. With both crates listing no
        mutant, each is tried once and nothing is queued; with cpk's alone,
        fpk is queued in the same call."""
        self.fake_vps()
        for empty, queued in (({"cpk", "fpk"}, None), ({"cpk"}, "fpk")):
            with self.subTest(empty=empty):
                listed = []

                def list_mutants(selection, config, source):
                    crate = option(selection, "-p")
                    if crate in listed:
                        self.fail(f"{crate} listed again, after it listed no mutant")
                    listed.append(crate)
                    return [] if crate in empty else [{"name": "0"}]

                with (
                    mock.patch.object(driver, "NO_MUTANTS", {}),
                    mock.patch.object(driver, "NOTHING_LEFT", set()),
                    mock.patch.object(
                        driver.extra_mutants, "workspace_crates",
                        lambda root: {name: root / name for name in ("cpk", "fpk")},
                    ),
                    mock.patch.object(mutants, "list_mutants", list_mutants),
                    mock.patch.object(
                        driver.extra_mutants, "listed",
                        lambda crate, root, kinds: (Path(f"crates/libs/{crate}"), [], [], 0),
                    ),
                ):
                    job = driver.queue_rolling()
                    self.assertEqual(driver.NO_MUTANTS, dict.fromkeys(empty, HEAD_COMMIT))
                self.assertEqual(listed, ["cpk", "fpk"])
                if queued is None:
                    self.assertIsNone(job)
                    self.assertEqual(driver.jobs(), [])
                else:
                    self.assertEqual(driver.read_job(job)["crate"], queued)
                    self.assertTrue((job / "sent.json").exists())

    def test_a_crate_with_no_mutant_at_one_commit_is_listed_again_at_another(self):
        """cpk lists no mutant at HEAD's first commit, so a second call at that
        commit lists nothing and queues nothing. Once HEAD names another
        commit, at which cpk lists one, cpk is listed again and queued."""
        self.fake_vps()
        first, second = "a" * 40, "b" * 40
        head = [first]
        listed = []
        git = mutants.git

        def at_head(*args, **kwargs):
            # Both commits name HEAD's real tree, which the send archives.
            if args == ("rev-parse", "HEAD"):
                return completed(["git", *args], kwargs, 0, stdout=f"{head[0]}\n")
            if args == ("rev-parse", f"{head[0]}^{{tree}}"):
                return completed(["git", *args], kwargs, 0, stdout=f"{HEAD_TREE}\n")
            return git(*args, **kwargs)

        def list_mutants(selection, config, source):
            listed.append(head[0])
            return [] if head[0] == first else [{"name": "0"}]

        with (
            mock.patch.object(mutants, "git", at_head),
            mock.patch.object(
                driver.extra_mutants, "workspace_crates", lambda root: {"cpk": root / "cpk"}
            ),
            mock.patch.object(mutants, "list_mutants", list_mutants),
            mock.patch.object(
                driver.extra_mutants, "listed",
                lambda crate, root, kinds: (Path(f"crates/libs/{crate}"), [], [], 0),
            ),
        ):
            self.assertIsNone(driver.queue_rolling())
            self.assertIsNone(driver.queue_rolling())
            self.assertEqual(listed, [first], "listed once at the first commit")
            head[0] = second
            job = driver.queue_rolling()
        self.assertEqual(listed, [first, second])
        self.assertEqual(driver.read_job(job)["commit"], second)

    def crate_repo(self) -> Callable[[str], str]:
        """A repository `repo` of two crates, cpk and fpk, that `mutants.git`
        then reads. Returns a function that adds a line of code, or the text
        it is given, to the `src/lib.rs` of the folder it is given, commits it
        and returns the commit."""
        repo = self.root / "repo"
        repo.mkdir()

        def git(*args, **kwargs):
            return subprocess.run(
                ["git", "-c", "user.name=t", "-c", "user.email=t@t", "-c", "commit.gpgsign=false",
                 *args],
                cwd=repo, **kwargs,
            )

        def commit(folder, text="const A: u8 = 1;\n", file="src/lib.rs"):
            source = repo / folder / file
            source.parent.mkdir(parents=True, exist_ok=True)
            with open(source, "a", encoding="utf-8", newline="\n") as handle:
                handle.write(text)
            git("add", "-A", check=True, capture_output=True)
            git("commit", "-m", folder, check=True, capture_output=True)
            return git(
                "rev-parse", "HEAD", check=True, capture_output=True, text=True
            ).stdout.strip()

        git("init", check=True, capture_output=True)
        self.enter([
            mock.patch.object(mutants, "git", git),
            mock.patch.object(mutants, "remote_host", lambda: "bonfire"),
            mock.patch.object(
                driver.extra_mutants, "workspace_crates",
                lambda root: {name: root / "crates" / name for name in ("cpk", "fpk")},
            ),
        ])
        return commit

    def ran(self, crate: str, commit: str) -> None:
        """`crate`'s kept whole-crate run, launched from `commit`."""
        record = mutants_diff.ROLLING / crate / "launched_from.txt"
        record.parent.mkdir(parents=True, exist_ok=True)
        record.write_text(commit + "\n", encoding="utf-8")

    def test_queue_rolling_queues_only_a_crate_changed_since_its_last_run(self):
        """Both crates ran at one commit. A commit of a document queues
        nothing, with cpk's file deleted but not committed, and the next try at
        that commit extracts no tree. Once fpk changes it is queued, though cpk's
        run is the older one, and once it ran there, nothing is again. With
        both changed at one commit, each is queued in turn."""
        commit = self.crate_repo()
        commit("crates/cpk")
        both = commit("crates/fpk")
        self.ran("cpk", both)
        self.ran("fpk", both)
        os.utime(mutants_diff.ROLLING / "cpk" / "launched_from.txt", (100, 100))
        commit("docs")
        source = self.root / "repo" / "crates" / "cpk" / "src" / "lib.rs"
        committed = source.read_bytes()
        source.unlink()
        queued, trees = [], []
        job = self.root / "a job"
        snapshot = contextlib.nullcontext(self.root / "head-copy")
        with (
            mock.patch.object(mutants, "snapshot_source",
                              lambda tree: trees.append(tree) or snapshot),
            mock.patch.object(
                driver, "queue", lambda crate, **kwargs: queued.append(crate) or job
            ),
        ):
            self.assertIsNone(driver.queue_rolling())
            self.assertIsNone(driver.queue_rolling())
            self.assertEqual(len(trees), 1, "one look at the commit")
            self.assertEqual(queued, [])
            source.write_bytes(committed)
            changed = commit("crates/fpk")
            self.assertEqual(driver.queue_rolling(), job)
            self.assertEqual(queued, ["fpk"])
            self.ran("fpk", changed)
            self.assertIsNone(driver.queue_rolling())
            self.assertEqual(queued, ["fpk"])
            commit("crates/cpk")
            changed = commit("crates/fpk")
            for crate in ("cpk", "fpk"):
                self.assertEqual(driver.queue_rolling(), job)
                self.ran(crate, changed)
            self.assertIsNone(driver.queue_rolling())
            self.assertEqual(queued, ["fpk", "cpk", "fpk"])

    def test_a_failed_send_is_tried_again_at_the_same_commit(self):
        """`queue` returning None for cpk, its send failed, says nothing about
        the crates left: the next try queues it."""
        commit = self.crate_repo()
        commit("crates/cpk")
        answers = [None, self.root / "a job"]
        tried = []
        snapshot = contextlib.nullcontext(self.root / "head-copy")
        with (
            mock.patch.object(mutants, "snapshot_source", lambda tree: snapshot),
            mock.patch.object(
                driver, "queue", lambda crate, **kwargs: tried.append(crate) or answers.pop(0)
            ),
        ):
            self.assertIsNone(driver.queue_rolling())
            self.assertEqual(driver.queue_rolling(), self.root / "a job")
        self.assertEqual(tried, ["cpk", "cpk"])

    def test_unmeasured_reads_the_kept_run_s_commit_and_the_checked_one(self):
        """cpk is measured when either commit's folder is the one at `head`.
        With neither commit, or one git does not have, it is unmeasured."""
        commit = self.crate_repo()
        old = commit("crates/cpk")
        new = commit("crates/cpk")
        gone = "0" * 39 + "1"
        crates = {"cpk": "crates/cpk"}
        for launched, checked, expected in (
            (None, None, {"cpk"}), (old, None, {"cpk"}), (new, None, set()),
            (None, new, set()), (None, old, {"cpk"}), (old, new, set()), (new, old, set()),
            (gone, None, {"cpk"}), (gone, new, set()),
        ):
            with self.subTest(launched=launched, checked=checked):
                shutil.rmtree(mutants_diff.ROLLING, ignore_errors=True)
                if launched:
                    self.ran("cpk", launched)
                record = {"cpk": checked} if checked else {}
                self.assertEqual(driver.unmeasured(crates, record, new), expected)

    def test_same_code_passes_over_comments_and_whitespace_in_rust_files_alone(self):
        commit = self.crate_repo()
        commit("crates/cpk")
        commit("crates/cpk", "# a\n", "Cargo.toml")
        for text, file, same in (
            ("\n    // a comment\n/* another */\n", "src/lib.rs", True),
            ("const B: u8 = 2;\n", "src/lib.rs", False),
            ("\n", "Cargo.toml", False),
            ("// a comment\n", "src/new.rs", False),
            # Once unreadable, the file counts as changed by any difference.
            ("/* a /* nested */ comment */\n", "src/lib.rs", False),
            ("// a comment\n", "src/lib.rs", False),
        ):
            with self.subTest(text=text, file=file):
                before = mutants.git(
                    "rev-parse", "HEAD", check=True, capture_output=True, text=True
                ).stdout.strip()
                after = commit("crates/cpk", text, file)
                self.assertEqual(driver.same_code(before, after, "crates/cpk"), same)

    def test_same_code_reads_every_file_a_commit_changed(self):
        commit = self.crate_repo()
        commit("crates/cpk", file="src/a.rs")
        before = commit("crates/cpk", file="src/b.rs")
        commit("crates/cpk", "// a comment\n", "src/a.rs")
        after = commit("crates/cpk", file="src/b.rs")
        self.assertFalse(driver.same_code(before, after, "crates/cpk"))

    def test_code_tokens_differ_where_the_code_does(self):
        """Each pair is one source before and after an edit."""
        for before, after, same in (
            ("f(a,b)", "f(\n    a, // why\n    b)", True),
            ("/// Doc.\nfn f() {}", "/// Other.\nfn f() {}", True),
            # clap prints a doc comment as help; a plain comment it never sees.
            ("use clap::Args;\n/// Doc.\n", "use clap::Args;\n/// Other.\n", False),
            ("use clap::Args;\n", "use clap::Args;\n// Why.\n", True),
            # What looks like a comment inside a string, and a quote that opens none.
            ('"http://a"', '"http://b"', False),
            ('r#"a" // b"#', 'r#"a" // c"#', False),
            (r'"\" // a"', r'"\" // b"', False),
            ("('\"', \"// a\")", "('\"', \"// b\")", False),
            (r"('\'', '/', '/', a)", r"('\'', '/', '/', b)", False),
            ("&'a str // x", "&'a str // y", True),
            ('"a b"', '"a  b"', False),
            # Whitespace that parts two tokens.
            ("a & &b", "a && b", False),
            ("let ab", "let a b", False),
            ("a / b", "a /b", True),
            ("entry?.path()", "entry?\n    .path()", True),
        ):
            with self.subTest(before=before, after=after):
                tokens = driver.code_tokens(before), driver.code_tokens(after)
                self.assertNotIn(None, tokens)
                self.assertEqual(tokens[0] == tokens[1], same)
        for unread in ("/* a /* b */ c */", "/* a", 'f("a'):
            with self.subTest(unread=unread):
                self.assertIsNone(driver.code_tokens(unread))

    def test_status_leaves_out_the_crates_unchanged_since_their_last_run(self):
        commit = self.crate_repo()
        commit("crates/cpk")
        both = commit("crates/fpk")
        self.ran("cpk", both)
        self.ran("fpk", both)
        with mock.patch.object(mutants_diff, "ROOT", self.root / "repo"):
            STATUS_ROLLING()
            self.assertEqual(
                self.out.getvalue(),
                "driver: rolling order: nothing to run until a crate changes\n",
            )
            commit("crates/fpk")
            STATUS_ROLLING()
        order = self.out.getvalue().splitlines()[1:]
        self.assertEqual(order[0], "driver: rolling order, after the queued jobs:")
        self.assertEqual([line.split()[1] for line in order[1:]], ["fpk:"])

    def test_queue_rolling_without_a_host_queues_nothing(self):
        with mock.patch.object(driver, "queue", lambda *a, **k: self.fail("a job was queued")):
            self.assertIsNone(driver.queue_rolling())
        self.assertIn("STUDIO_MUTANTS_REMOTE", self.out.getvalue())

    def test_queue_rolling_lists_crates_on_a_copy_of_heads_tree(self):
        """`workspace_crates` answering by the `root` it is given: a crate it
        names only for the working tree is never queued; one it names for
        `HEAD`'s copy is. The list the job's runs measure is the commit's
        tree, so a merge or an edit in the checkout neither renames nor
        breaks it."""
        snapshot = self.root / "head-copy"
        roots = []

        def crates(root):
            roots.append(root)
            return (
                {"cpk": root / "cpk"} if root == snapshot else {"fpk": root / "fpk"}
            )

        queued, trees = [], []
        job = self.root / "a job"
        with (
            mock.patch.object(mutants, "remote_host", lambda: "bonfire"),
            mock.patch.object(
                mutants, "snapshot_source",
                lambda tree: trees.append(tree) or contextlib.nullcontext(snapshot),
            ),
            mock.patch.object(driver.extra_mutants, "workspace_crates", crates),
            mock.patch.object(
                driver, "queue", lambda *args, **kwargs: queued.append((args, kwargs)) or job
            ),
        ):
            self.assertEqual(driver.queue_rolling(), job)
        self.assertEqual(trees, [f"{HEAD_COMMIT}^{{tree}}"], "the copy is HEAD's tree")
        self.assertEqual(roots, [snapshot], "the listing read HEAD's tree alone")
        self.assertEqual(queued, [(("cpk",), {"extra": None, "rolling": True})])

    def test_a_second_driver_leaves_the_queue_alone(self):
        job = self.queue()
        # A claim a running driver would recover at its start.
        (job / "shard-0.todo").rename(job / "shard-0.pc")
        before = sorted(p.name for p in job.iterdir())
        with open(self.driver / "guard.lock", "a+b") as held:
            self.assertTrue(mutants.try_lock(held))
            try:
                self.assertEqual(driver.run(once=True), 1)
            finally:
                mutants.unlock(held)
        self.assertEqual(sorted(p.name for p in job.iterdir()), before)
        self.assertEqual(self.calls, [])

    def test_running_is_whether_another_handle_holds_the_guard(self):
        self.assertFalse(driver.running(), "no guard file")
        guard = self.driver / "guard.lock"
        self.driver.mkdir(parents=True)
        guard.touch()
        self.assertFalse(driver.running(), "a guard nobody holds")
        with open(guard, "a+b") as held:
            self.assertTrue(mutants.try_lock(held))
            try:
                self.assertTrue(driver.running())
            finally:
                mutants.unlock(held)
        self.assertFalse(driver.running(), "released by its holder")

    def diff_run_setup(self) -> tuple[Path, Path]:
        """`mutants_diff.diff_run` on this temporary driver: a driver runs,
        `RESULTS`, the tree lock and the diff lock are under the test's
        folder, both locks are the real ones (other locks keep
        `self.run_lock`), each crate's estimate is one shard's and its extra
        pass lists no mutant. Each take and release of the two locks is
        noted in `self.lock_events` (`note_event`). Returns the tree lock's
        path and the diff lock's."""
        tree_lock = self.root / ".tmp" / "mutants.tree.lock"
        diff_lock = self.root / ".tmp" / "mutants.diff.lock"
        fake = mutants.run_lock
        self.lock_events: list[str] = []

        @contextlib.contextmanager
        def noted(path):
            with REAL_RUN_LOCK(path):
                self.note_event(f"take {path.name}")
                try:
                    yield
                finally:
                    self.note_event(f"free {path.name}")

        def run_lock(path=None):
            if path in (tree_lock, diff_lock):
                return noted(path)
            return fake() if path is None else fake(path)

        self.enter([
            mock.patch.object(driver, "running", lambda: True),
            mock.patch.object(mutants_diff, "ROOT", self.root),
            mock.patch.object(mutants_diff, "RESULTS", self.root / "mutants.diff"),
            mock.patch.object(mutants, "tree_lock_path", lambda: tree_lock),
            mock.patch.object(mutants, "run_lock", run_lock),
            mock.patch.object(mutants, "estimate_seconds", lambda crates: 0.0),
            mock.patch.object(
                driver.extra_mutants, "listed",
                lambda crate, root, kinds: (Path(f"crates/libs/{crate}"), [], [], 0),
            ),
        ])
        return tree_lock, diff_lock

    def note_event(self, event: str) -> None:
        """Append `event` to `self.lock_events`, after a "missed_all.txt
        written" the first time the diff run's list is found written, so the
        write shows between the events it came between."""
        written = "missed_all.txt written"
        if written not in self.lock_events and (mutants_diff.RESULTS / "missed_all.txt").exists():
            self.lock_events.append(written)
        self.lock_events.append(event)

    def test_a_diff_run_holds_its_lock_throughout_and_the_tree_lock_for_each_write(self):
        """The diff lock is taken first and held to the end. The tree lock is
        taken around the last results' set-aside, each job's move into
        `mutants.diff/` and the final `missed_all.txt` write, and is free
        while the run waits for the driver."""
        self.diff_run_setup()
        set_aside, move_results = mutants.set_aside, mutants.move_results

        def noted_set_aside(results):
            self.note_event(f"set aside {results.name}")
            set_aside(results)

        def noted_move(folder, target):
            if target.parent == mutants_diff.RESULTS:
                self.note_event(f"move {target.name}")
            move_results(folder, target)

        sleeps = []

        def sleep(seconds):
            sleeps.append(seconds)
            if len(sleeps) > 1:
                raise Stop("waited again after the jobs ran")
            self.note_event("wait")
            driver.run(once=True)

        with (
            mock.patch.object(mutants, "set_aside", noted_set_aside),
            mock.patch.object(mutants, "move_results", noted_move),
            mock.patch.object(mutants_diff.time, "sleep", sleep),
        ):
            self.assertEqual(mutants_diff.diff_run(TWO_CRATES_DIFF, HEAD_TREE, "a diff"), 2)
        self.note_event("returned")
        tree, diff = "mutants.tree.lock", "mutants.diff.lock"
        self.assertEqual(self.lock_events, [
            f"take {diff}",
            f"take {tree}", "set aside mutants.diff", f"free {tree}",
            "wait",
            f"take {tree}", "move cpk", f"free {tree}",
            f"take {tree}", "move fpk", f"free {tree}",
            f"take {tree}", "missed_all.txt written", f"free {tree}",
            f"free {diff}",
            "returned",
        ])

    def test_a_diff_run_queues_a_job_per_crate_and_files_their_results(self):
        """The two crates' jobs run on this PC's lane while the command waits;
        each lands in `mutants.diff/<crate>/`, their survivors crate by crate
        in `missed_all.txt`, and the code combines the jobs' (2 and 3). The
        last run's results are set aside to `mutants.diff.old`."""
        self.diff_run_setup()
        results = mutants_diff.RESULTS
        results.mkdir()
        (results / "missed_all.txt").write_text("the last run's survivor\n", encoding="utf-8")
        self.codes[("fpk", 0)] = 3
        sleeps = []

        def sleep(seconds):
            sleeps.append(seconds)
            if len(sleeps) > 1:
                raise Stop("waited again after the jobs ran")
            driver.run(once=True)

        with mock.patch.object(mutants_diff.time, "sleep", sleep):
            code = mutants_diff.diff_run(TWO_CRATES_DIFF, HEAD_TREE, "a diff")
        self.assertEqual(code, 3)
        self.assertEqual(sleeps, [driver.POLL_SECONDS])
        self.assertEqual([option(args, "-p") for args in self.calls], ["cpk", "fpk"])
        for crate, crate_code in (("cpk", 2), ("fpk", 3)):
            self.assertEqual(
                json.loads((results / crate / "result.json").read_text(encoding="utf-8"))["code"],
                crate_code,
            )
        self.assertEqual(
            (results / "missed_all.txt").read_text(encoding="utf-8"),
            "missed in cpk shard 0\nmissed in fpk shard 0\n",
        )
        self.assertEqual(list((self.driver / "done").iterdir()), [])
        self.assertEqual(self.out.getvalue().count("waiting for the driver's jobs"), 1)
        self.assertEqual(
            (results.with_name("mutants.diff.old") / "missed_all.txt").read_text(encoding="utf-8"),
            "the last run's survivor\n",
        )

    def test_a_diff_run_queues_its_diff_and_tree_with_the_extra_pass_and_ranks_untested_first(
        self,
    ):
        """Each job carries the diff and runs on the tree it was taken
        against, its extra pass sized from the extra mutants on the changed
        lines: cpk has one of those and no cargo-mutants mutant, so its only
        shard is the extra pass's, run here on the diff's changed lines with
        no VPS set — its job ends 1 for the mutant it files untested — while
        fpk's job ends 2 for its survivor. The run's code is 1: an untested
        mutant outranks a survivor."""
        self.diff_run_setup()
        self.untested.add(("cpk", 0))

        def list_mutants(selection, config, source):
            return [] if selection[1] == "cpk" else [{"name": "a"}]

        def listed(crate, root, kinds):
            # One extra mutant, on the line the diff adds to cpk's file.
            crate_rel = Path(f"crates/libs/{crate}")
            if crate != "cpk":
                return crate_rel, [], [], 0
            (root / crate_rel / "src").mkdir(parents=True)
            (root / crate_rel / "src" / "lib.rs").write_bytes(b"context\nadded\n")
            return crate_rel, [["src/lib.rs", "8", "13", "bool", "2", "false", "flip to false"]], [], 0

        sleeps = []

        def sleep(seconds):
            sleeps.append(seconds)
            if len(sleeps) > 1:
                raise Stop("waited again after the jobs ran")
            driver.run(once=True)

        with (
            mock.patch.object(mutants, "list_mutants", list_mutants),
            mock.patch.object(driver.extra_mutants, "listed", listed),
            mock.patch.object(mutants_diff.time, "sleep", sleep),
        ):
            code = mutants_diff.diff_run(TWO_CRATES_DIFF, SCRIPTS_TREE, "a diff")
        self.assertEqual(code, 1)
        results = mutants_diff.RESULTS
        [call] = self.extra_calls
        job_folder = call["source"].parent
        self.assertEqual(call["command"][1:], [
            "scripts/mutation/mutants.py", "--remote-extra", "cpk", "--shard", "0/1",
            "--source", str(job_folder / "source"), "--diff", str(job_folder / "in.diff"),
        ])
        for crate, crate_code, shards, untested in (
            ("cpk", 1, 1, ["src/lib.rs:8:13: [untested] [bool] flip to false"]),
            ("fpk", 2, 1, []),
        ):
            job = results / crate
            spec = json.loads((job / "job.json").read_text(encoding="utf-8"))
            self.assertEqual(spec["tree"], SCRIPTS_TREE, crate)
            self.assertEqual(spec["shards"], shards, crate)
            self.assertEqual((job / "in.diff").read_bytes(), TWO_CRATES_DIFF, crate)
            result = json.loads((job / "result.json").read_text(encoding="utf-8"))
            self.assertEqual(result["code"], crate_code)
            self.assertEqual(result["untested"], untested, crate)

    def test_a_diff_run_files_each_job_as_it_lands(self):
        """A run stopped after one job landed leaves that job in
        `mutants.diff/`, the other still queued with the driver."""
        self.diff_run_setup()
        sleeps = []

        def sleep(seconds):
            sleeps.append(seconds)
            if len(sleeps) > 1:
                raise Stop("stopped on the next wait")
            job, k = driver.claim()
            driver.run_shard(job, k)
            driver.finish(job)

        with mock.patch.object(mutants_diff.time, "sleep", sleep), self.assertRaises(Stop):
            mutants_diff.diff_run(TWO_CRATES_DIFF, HEAD_TREE, "a diff")
        results = mutants_diff.RESULTS
        self.assertTrue((results / "cpk" / "result.json").exists(), "cpk's job not filed")
        self.assertEqual(sorted(p.name for p in results.iterdir()), ["cpk"])
        self.assertEqual([job.name.split("-")[-1] for job in driver.jobs()], ["fpk"])

    def test_a_wait_says_once_per_stop_that_no_driver_runs(self):
        """The driver may stop after the command's first check: each time a
        poll finds none running after one that did, the wait says so once and
        goes on, since a restarted driver resumes the jobs."""
        self.diff_run_setup()
        readings = iter([False, False, True, False])
        done = self.driver / "done"
        job = done / "20261127T101500-cpk"
        message = "no mutation driver runs on this machine"
        sleeps = []
        # The keywords of each print of the message: a detached run's stdout
        # is a file, which shows it only once flushed.
        flushes = []

        def recorded_print(*args, **kwargs):
            if message in " ".join(map(str, args)):
                flushes.append(kwargs)
            print(*args, **kwargs)

        def sleep(seconds):
            sleeps.append(seconds)
            if len(sleeps) == 3:
                self.assertEqual(self.out.getvalue().count(message), 1, "said once for two polls")
            if len(sleeps) == 4:
                job.mkdir(parents=True)
                (job / "result.json").write_text('{"code": 0, "missed": []}', encoding="utf-8")
            if len(sleeps) > 4:
                raise Stop("the result written at the fourth poll was never collected")

        with (
            mock.patch.object(driver, "running", lambda: next(readings, True)),
            mock.patch.object(mutants_diff.time, "sleep", sleep),
            mock.patch.object(mutants_diff, "print", recorded_print, create=True),
        ):
            results = mutants_diff.wait_for({"cpk": job.name}, done, driver.POLL_SECONDS)
        self.assertEqual(results, {"cpk": {"code": 0, "missed": []}})
        self.assertEqual(len(sleeps), 4)
        self.assertEqual(self.out.getvalue().count(message), 2, "said again once it stopped again")
        self.assertEqual(flushes, [{"flush": True}] * 2)
        self.assertIn("just driver run", self.out.getvalue())

    def test_a_wait_leaves_the_file_a_pipeline_names_and_none_otherwise(self):
        """A pipeline that builds nothing more here names a file in
        `BONSAI_PIPELINE_WAITING`; the wait creates it, and without the name
        creates nothing."""
        self.diff_run_setup()
        done = self.driver / "done"
        job = done / "20261127T101500-cpk"
        marker = self.root / "pipeline.waiting"

        def wait(environ) -> list[bool]:
            """Whether the file stood at each poll: the job finishes during the first sleep,
            so the file must stand while the wait waits, not only once it ends."""
            job.mkdir(parents=True)
            seen = []

            def sleep(seconds):
                seen.append(marker.exists())
                (job / "result.json").write_text('{"code": 0, "missed": []}', encoding="utf-8")

            with mock.patch.dict(os.environ, environ, clear=True), \
                    mock.patch.object(mutants_diff.time, "sleep", sleep):
                mutants_diff.wait_for({"cpk": job.name}, done, driver.POLL_SECONDS)
            return seen

        others = {k: v for k, v in os.environ.items() if k != "BONSAI_PIPELINE_WAITING"}
        self.assertEqual(wait({**others, "BONSAI_PIPELINE_WAITING": str(marker)}), [True])
        marker.unlink()
        shutil.rmtree(mutants_diff.RESULTS)
        self.assertEqual(wait(others), [False])
        self.assertFalse(marker.exists())

    def test_a_wait_says_once_per_hold_that_this_pc_s_lane_is_held(self):
        """Four polls find this PC's lane held, held, free, then held again:
        the wait says it is held once for the first two polls and once more
        when the hold comes back."""
        self.diff_run_setup()
        hold = self.driver / "hold-pc"
        self.driver.mkdir(parents=True)
        hold.write_text("", encoding="utf-8")
        done = self.driver / "done"
        job = done / "20261127T101500-cpk"
        message = "this PC's mutation lane is held"
        sleeps = []

        def sleep(seconds):
            sleeps.append(seconds)
            if len(sleeps) == 2:
                self.assertEqual(self.out.getvalue().count(message), 1, "said once for two polls")
                hold.unlink()
            elif len(sleeps) == 3:
                hold.write_text("", encoding="utf-8")
            elif len(sleeps) == 4:
                job.mkdir(parents=True)
                (job / "result.json").write_text('{"code": 0, "missed": []}', encoding="utf-8")
            elif len(sleeps) > 4:
                raise Stop("the result written at the fourth poll was never collected")

        with mock.patch.object(mutants_diff.time, "sleep", sleep):
            mutants_diff.wait_for({"cpk": job.name}, done, driver.POLL_SECONDS)
        self.assertEqual(len(sleeps), 4)
        self.assertEqual(self.out.getvalue().count(message), 2, "said again once it came back")

    def test_a_second_diff_run_in_the_tree_waits_for_the_first(self):
        """A diff run started in the tree while another waits for its jobs says
        it waits, and queues nothing until the first has filed its results;
        it then sets them aside and files its own, so two runs never mix in
        `mutants.diff/`."""
        self.diff_run_setup()
        real_sleep, real_queue = time.sleep, driver.queue
        queued = []
        lock_polled = threading.Event()
        ended = threading.Event()
        codes = []
        first_sleeps = []

        def queue(crate, **kwargs):
            queued.append((threading.current_thread().name, crate))
            return real_queue(crate, **kwargs)

        def second_run():
            codes.append(mutants_diff.diff_run(TWO_CRATES_DIFF, HEAD_TREE, "a diff"))

        second = threading.Thread(target=second_run, name="second", daemon=True)

        def second_queued() -> list[str]:
            return [crate for name, crate in queued if name == "second"]

        def sleep(seconds):
            if threading.current_thread() is second:
                if ended.is_set():
                    raise Stop("the test ended")
                if seconds == mutants.LOCK_POLL_SECONDS:
                    lock_polled.set()
                    real_sleep(0.01)
                else:
                    driver.run(once=True)
                return
            first_sleeps.append(seconds)
            if len(first_sleeps) > 1:
                raise Stop("the first run waited again after its jobs ran")
            second.start()
            deadline = time.monotonic() + 120
            while not lock_polled.is_set() and second.is_alive() and not second_queued():
                self.assertLess(time.monotonic(), deadline, "the second run never got going")
                real_sleep(0.01)
            self.assertEqual(second_queued(), [], "the second run queued inside the first's wait")
            self.assertTrue(lock_polled.is_set(), "the second run did not wait")
            self.assertEqual(
                self.out.getvalue().count("holds mutants.diff.lock"), 1,
                "the second run did not say it waits, while it waits",
            )
            driver.run(once=True)

        self.enter([
            mock.patch.object(driver, "queue", queue),
            mock.patch.object(mutants_diff.time, "sleep", sleep),
        ])

        def end_second():
            ended.set()
            if second.is_alive():
                second.join(timeout=120)

        # Run before the patches end: a second run left going by a failure
        # would otherwise go on in the next test's driver folder.
        self.addCleanup(end_second)
        first = mutants_diff.diff_run(TWO_CRATES_DIFF, HEAD_TREE, "a diff")
        second.join(timeout=120)
        self.assertFalse(second.is_alive(), "the second run never ended")
        self.assertEqual((first, codes), (2, [2]))
        self.assertEqual(
            queued,
            [("MainThread", "cpk"), ("MainThread", "fpk"), ("second", "cpk"), ("second", "fpk")],
        )
        self.assertEqual(self.out.getvalue().count("holds mutants.diff.lock"), 1)
        results = mutants_diff.RESULTS
        for folder in (results, results.with_name("mutants.diff.old")):
            self.assertEqual(
                sorted(p.name for p in folder.iterdir()), ["cpk", "fpk", "missed_all.txt"]
            )

    def test_a_diff_run_with_no_driver_refuses_and_queues_nothing(self):
        self.diff_run_setup()
        results = mutants_diff.RESULTS
        results.mkdir()
        (results / "missed_all.txt").write_text("the last run's survivor\n", encoding="utf-8")
        with (
            mock.patch.object(driver, "running", lambda: False),
            mock.patch.object(driver, "queue", lambda *a, **k: self.fail("a job was queued")),
        ):
            self.assertEqual(mutants_diff.diff_run(TWO_CRATES_DIFF, HEAD_TREE, "a diff"), 1)
        self.assertIn("just driver run", self.out.getvalue())
        self.assertEqual(
            (results / "missed_all.txt").read_text(encoding="utf-8"), "the last run's survivor\n"
        )
        self.assertFalse(results.with_name("mutants.diff.old").exists())

    def test_a_diff_run_waits_holding_its_diff_lock_and_not_the_tree_lock(self):
        """This PC's driver takes the tree lock of the tree it runs from to
        file a rolling job: a diff run waiting with it held would stop it.
        The diff lock, which keeps a second diff run out, stays held."""
        tree_lock, diff_lock = self.diff_run_setup()
        free = []

        def sleep(seconds):
            for lock in (tree_lock, diff_lock):
                with open(lock, "a+b") as handle:
                    taken = mutants.try_lock(handle)
                    if taken:
                        mutants.unlock(handle)
                free.append((lock.name, taken))
            driver.run(once=True)

        with mock.patch.object(mutants_diff.time, "sleep", sleep):
            mutants_diff.diff_run(TWO_CRATES_DIFF, HEAD_TREE, "a diff")
        self.assertEqual(free, [("mutants.tree.lock", True), ("mutants.diff.lock", False)])

    def test_a_failed_baseline_leaves_the_next_shard_to_run_it(self):
        job = self.queue()
        self.codes[("cpk", 0)] = 4
        driver.run(once=True)
        self.assertNotIn("--baseline", self.calls[0])
        self.assertNotIn("--baseline", self.calls[1], "shard 0's baseline failed: shard 1 runs it")
        self.assertEqual(option(self.calls[2], "--timeout"), "200")
        self.assertEqual(self.result(job)["code"], 4)

    def test_a_shard_with_no_baseline_outcome_leaves_the_next_shard_to_run_it(self):
        self.queue(shards=4)
        self.unwritten.add(("cpk", 0))
        self.empty.add(("cpk", 1))
        driver.run(once=True)
        self.assertNotIn("--baseline", self.calls[1], "shard 0 wrote no outcomes")
        self.assertNotIn("--baseline", self.calls[2], "shard 1 recorded no baseline")
        self.assertEqual(option(self.calls[3], "--timeout"), "200")

    def test_main_queues_and_runs(self):
        with self.workspace_crates("cpk", "fpk"):
            self.assertEqual(driver.main(["driver.py", "queue", "cpk", "--shards", "2"]), 0)
            self.assertEqual(driver.main(["driver.py", "run", "--once"]), 0)
            self.assertEqual([shard_of(args) for args in self.calls], ["0/2", "1/2"])
            with contextlib.redirect_stderr(io.StringIO()), self.assertRaises(SystemExit):
                driver.main(["driver.py", "queue", "cpk", "--shards", "0"])
        self.assertEqual(list((self.driver / "queue").iterdir()), [])

    def test_main_s_queue_refuses_a_name_that_is_no_workspace_crate(self):
        """`crates/libs/cpk` is refused before `queue` builds a job for it:
        its slashes would leave a nested folder in `queue/` that no lane's
        claim or finish can read. `queue` called with one directly fails
        loudly, on the parent its unflattened name's `.tmp` needs."""
        with self.workspace_crates("cpk", "fpk"):
            self.assertEqual(
                driver.main(["driver.py", "queue", "crates/libs/cpk", "--shards", "2"]), 1
            )
        self.assertIn("driver: no workspace crate named crates/libs/cpk\n",
                      self.out.getvalue())
        self.assertEqual(list((self.driver / "queue").glob("*")), [])
        with self.assertRaises(FileNotFoundError):
            driver.queue("crates/libs/cpk", 1, 0)
        self.assertEqual(list((self.driver / "queue").iterdir()), [])

    def test_main_s_queue_exits_1_when_nothing_was_queued(self):
        """`queue` returns None for an excluded crate: the command fails, while
        a crate it queues exits 0."""
        with (
            self.workspace_crates("cpk", "fpk"),
            mock.patch.object(mutants, "EXCLUDED_CRATES", frozenset({"cpk"})),
        ):
            self.assertEqual(driver.main(["driver.py", "queue", "cpk", "--shards", "2"]), 1)
            self.assertEqual(driver.main(["driver.py", "queue", "fpk", "--shards", "2"]), 0)
        self.assertEqual([job.name.split("-")[-1] for job in driver.jobs()], ["fpk"])

    def test_main_queues_an_extra_pass_and_deploys_to_the_host(self):
        queued, deployed = [], []
        with (
            self.workspace_crates("cpk", "fpk"),
            mock.patch.object(driver, "queue", lambda *args: queued.append(args) or self.root),
            mock.patch.object(driver, "deploy", deployed.append),
        ):
            self.assertEqual(driver.main(["driver.py", "queue", "cpk", "--extra"]), 0)
            self.assertEqual(driver.main(["driver.py", "queue", "fpk", "--shards", "2"]), 0)
            with contextlib.redirect_stderr(io.StringIO()), self.assertRaises(SystemExit):
                driver.main(["driver.py", "deploy"])
            with mock.patch.object(mutants, "remote_host", lambda: "bonfire"):
                self.assertEqual(driver.main(["driver.py", "deploy"]), 0)
        self.assertEqual(queued, [("cpk", None, None), ("fpk", 2, 0)])
        self.assertEqual(deployed, ["bonfire"], "no deploy without a host")

    def assert_local_job(self, job: Path, shards: int) -> None:
        """`job` stayed this PC's: every `.todo` here, no `sent.json`."""
        self.assertEqual(
            sorted(p.name for p in job.iterdir()),
            ["job.json", *(f"shard-{k}.todo" for k in range(shards)), "source"],
        )

    def test_a_queued_job_is_sent_to_the_vps_with_its_markers_there_alone(self):
        self.fake_vps()
        job = self.queue(shards=2)
        remote = self.remote_queue() / job.name
        self.assertEqual([p.name for p in self.remote_queue().iterdir()], [job.name], "no .tmp")
        self.assertEqual(
            sorted(p.name for p in remote.iterdir()),
            ["job.json", "shard-0.todo", "shard-1.todo", "source"],
        )
        self.assertTrue((remote / "source" / "scripts" / "mutation" / "driver.py").is_file())
        self.assertEqual((remote / "job.json").read_bytes(), (job / "job.json").read_bytes())
        self.assertEqual(
            sorted(p.name for p in job.iterdir()), ["job.json", "sent.json", "source"]
        )
        self.assertEqual(
            json.loads((job / "sent.json").read_text(encoding="utf-8")), {"host": "bonfire"}
        )
        self.assertIn("sent to bonfire", self.out.getvalue())

    def test_a_job_stays_here_when_the_vps_s_cargo_mutants_differs(self):
        self.fake_vps(version="cargo-mutants 26.0.0")
        job = self.queue(shards=2)
        self.assert_local_job(job, 2)
        self.assertFalse((self.home / "studio-driver").exists())
        self.assertIn("cargo-mutants differs, cargo-mutants 27.1.0 here, cargo-mutants 26.0.0 "
                      "on bonfire", self.out.getvalue())

    def test_a_job_stays_here_when_the_vps_cannot_be_asked_its_version(self):
        self.fake_vps(fail="--version")
        job = self.queue(shards=2)
        self.assert_local_job(job, 2)
        self.assertFalse((self.home / "studio-driver").exists())
        self.assertIn("cannot ask bonfire for its cargo-mutants version", self.out.getvalue())

    def test_a_job_stays_here_when_the_version_probe_times_out(self):
        self.fake_vps()
        ssh = mutants.ssh

        def hung_probe(host, remote, **kwargs):
            if "--version" in remote:
                self.assertIn("timeout", kwargs, "the version probe has no timeout")
                raise subprocess.TimeoutExpired(remote, kwargs["timeout"])
            return ssh(host, remote, **kwargs)

        with mock.patch.object(mutants, "ssh", hung_probe):
            job = self.queue(shards=2)
        self.assert_local_job(job, 2)
        self.assertFalse((self.home / "studio-driver").exists())
        self.assertIn(f"{job.name} stays on this PC: cannot reach bonfire", self.out.getvalue())

    def test_a_removal_that_times_out_is_printed_and_raises_nothing(self):
        def hung(host, remote, **kwargs):
            self.assertIn("timeout", kwargs, "the removal has no timeout")
            raise subprocess.TimeoutExpired(remote, kwargs["timeout"])

        with mock.patch.object(mutants, "ssh", hung):
            self.assertIs(driver.remove_remote("bonfire", "~/studio-driver/queue/a-job"), False)
        self.assertEqual(
            self.out.getvalue(), "driver: could not remove ~/studio-driver/queue/a-job on bonfire\n"
        )

    def test_a_send_failing_midway_leaves_the_job_here_and_nothing_on_the_vps(self):
        self.fake_vps(fail="tar -xf")
        job = self.queue(shards=2)
        self.assert_local_job(job, 2)
        self.assertEqual(list(self.remote_queue().iterdir()), [], "the half-sent job is removed")
        self.assertIn("sending it to bonfire failed", self.out.getvalue())

    def failed_move(self) -> None:
        """Queue a job whose last step, the move from its `.tmp` name, fails:
        the error reaches the caller."""
        def move(folder, target):
            raise OSError("the move failed")

        with (
            mock.patch.object(mutants, "move_results", move),
            self.assertRaisesRegex(OSError, "the move failed"),
        ):
            self.queue(shards=2)

    def test_a_queue_failing_after_its_send_leaves_nothing_on_either_side(self):
        self.fake_vps()
        self.failed_move()
        self.assertEqual(list((self.driver / "queue").iterdir()), [])
        self.assertEqual(list(self.remote_queue().iterdir()), [], "the VPS's copy is removed")

    def test_a_queue_failing_with_its_job_not_sent_touches_nothing_on_the_vps(self):
        """The VPS is set but its cargo-mutants differs, so the job was never
        sent: its failure removes nothing there."""
        self.fake_vps(version="cargo-mutants 1.0.0")
        self.failed_move()
        self.assertEqual(list((self.driver / "queue").iterdir()), [])
        self.assertEqual([call for call in self.ssh_calls if call.startswith("rm ")], [])

    def test_a_timed_out_upload_leaves_the_job_here_and_nothing_on_the_vps(self):
        """The source's copy hangs after it wrote part of the job there."""
        self.fake_vps()
        ssh = mutants.ssh

        def hangs_in_the_copy(host, remote, **kwargs):
            called = ssh(host, remote, **kwargs)
            if "tar -xf" in remote:
                raise subprocess.TimeoutExpired(remote, kwargs.get("timeout"))
            return called

        with mock.patch.object(mutants, "ssh", hangs_in_the_copy):
            job = self.queue(shards=2)
        self.assert_local_job(job, 2)
        self.assertEqual(list(self.remote_queue().iterdir()), [], "the half-sent job is removed")
        self.assertIn("sending it to bonfire failed", self.out.getvalue())

    def test_a_timed_out_control_call_fails_and_is_said_once(self):
        def hung(host, remote, **kwargs):
            raise subprocess.TimeoutExpired([host, remote], kwargs.get("timeout"))

        with mock.patch.object(mutants, "ssh", hung):
            self.assertIsNone(driver.call_remote("bonfire", "ls"))
            self.assertIsNone(driver.call_remote("bonfire", "ls"))
        self.assertEqual(
            self.out.getvalue(),
            f"driver: a call to bonfire failed (timed out after "
            f"{mutants.POLL_CALL_TIMEOUT_SECONDS} s): its jobs wait until it answers\n",
        )

    def test_every_ssh_call_is_bounded_by_its_kind_s_timeout(self):
        """A control call by `mutants.POLL_CALL_TIMEOUT_SECONDS`, a transfer by
        `mutants.TRANSFER_TIMEOUT_SECONDS`: each call site, told apart by a
        phrase of its command, reached once at least and with its bound."""
        self.fake_vps()
        calls = []
        ssh = mutants.ssh

        def recording(host, remote, **kwargs):
            calls.append((remote, kwargs.get("timeout")))
            return ssh(host, remote, **kwargs)

        self.enter([mock.patch.object(mutants, "ssh", recording)])
        job = self.queue(shards=2)
        remote = self.remote_queue() / job.name
        driver.recover()
        self.assertEqual(driver.claim(), (job, 0))
        driver.run_shard(job, 0)
        self.vps_shard(remote, 1, {"log": "", "exit": "0 5\n"})
        self.vps_map(remote, "0")
        driver.sync(job)
        # The finish's `rm -rf` of the VPS's folder is a control call; the
        # recheck it then reaches is this test's only survivor print.
        with mock.patch.object(driver, "ON_WINDOWS", False):
            driver.finish(job)
        driver.deploy("bonfire")
        folder = f"~/{driver.REMOTE_DRIVER}/queue/{job.name}"
        control, transfer = mutants.POLL_CALL_TIMEOUT_SECONDS, mutants.TRANSFER_TIMEOUT_SECONDS
        self.assertNotEqual(control, transfer)
        sites = [
            ("cargo-mutants mutants --version", control),  # send's version probe
            (f"mkdir -p {folder}.tmp/source", transfer),  # upload's source
            (f"cat > {folder}.tmp/job.json", transfer),  # upload's job.json
            (f"&& mv {folder}.tmp {folder}", transfer),  # upload's markers and rename
            ("for todo in", control),  # claim_remote
            (f"rm -rf {folder}/shard-0.pc", control),  # remove_remote
            (f"cd ~/{driver.REMOTE_DRIVER}/queue ", control),  # recover's orphan listing
            (f"ls -1 {folder}", control),  # sync's listing
            (f"cat {folder}/map-exit", control),  # fetch_map's exit read
            (f"gzip -c {folder}/selection.json", transfer),  # fetch_map's selection
            ("tar -cf -", transfer),  # fetch_shard
            ("shard-1.fetched", control),  # sync's mark
            (f"rm -rf {folder}", control),  # finish's remote removal
            ("bin.new", transfer),  # deploy's scripts
            ("id -un", transfer),  # deploy's user
            ("tee /etc/systemd", transfer),  # deploy's unit
            ("daemon-reload", transfer),  # deploy's restart
        ]
        bounds: dict[str, set] = {}
        for command, timeout in calls:
            # The finish's `rm -rf {folder}` is a prefix of other sites' commands
            # (the sync's mark, remove_remote's): it is matched whole, every other
            # site by the one phrase the command contains.
            if command == f"rm -rf {folder}":
                site = command
            else:
                (site,) = [
                    phrase for phrase, _ in sites
                    if phrase != f"rm -rf {folder}" and phrase in command
                ]
            bounds.setdefault(site, set()).add(timeout)
        self.assertEqual(bounds, {phrase: {bound} for phrase, bound in sites})

    def test_a_local_only_crate_or_no_host_sends_nothing(self):
        def no_call(*args, **kwargs):
            self.fail("the VPS was asked")

        with (
            mock.patch.object(mutants, "ssh", no_call),
            mock.patch.object(mutants, "local_mutants_version", no_call),
        ):
            with (
                mock.patch.object(mutants, "remote_host", lambda: "bonfire"),
                mock.patch.object(mutants, "LOCAL_ONLY_CRATES", frozenset({"cpk"})),
            ):
                local_only = self.queue("cpk", 2)
            no_host = self.queue("fpk", 2)
        self.assert_local_job(local_only, 2)
        self.assert_local_job(no_host, 2)

    def test_a_job_queued_with_extra_sends_every_shard_s_marker_to_the_vps(self):
        self.fake_vps()
        job = self.queue(shards=2, extra=2)
        remote = self.remote_queue() / job.name
        self.assertEqual(
            sorted(p.name for p in remote.glob("shard-*.todo")),
            [f"shard-{k}.todo" for k in range(4)],
        )
        spec = driver.read_job(job)
        self.assertEqual((spec["shards"], spec["extra"]), (4, 2))
        self.assertEqual(
            sorted(p.name for p in job.iterdir()), ["job.json", "sent.json", "source"]
        )
        self.assertIn("queued in 2 shards and 2 extra shards", self.out.getvalue())

    def test_a_job_not_sent_keeps_its_extra_shards(self):
        job = self.queue(shards=2, extra=2)
        spec = driver.read_job(job)
        self.assertEqual((spec["shards"], spec["extra"]), (4, 2))
        self.assert_local_job(job, 4)
        self.assertIn("queued in 2 shards and 2 extra shards", self.out.getvalue())

    def test_a_job_queued_with_its_extra_pass_marks_its_job_json(self):
        """A job queued with `extra=None`, which lists the pass (`just
        mutants`, the rolling job, a diff job), writes `"extra_pass": true`,
        sent or not. One queued with
        `extra=0` (`just driver queue <crate>` without `--extra`) writes no
        such key."""
        sent = self.queue_listing(self.ON_LINE_2)
        self.assertIs(driver.read_job(sent)["extra_pass"], True)
        self.assertNotIn("extra_pass", driver.read_job(self.queue("fpk", 1)))
        with (
            mock.patch.object(mutants, "remote_host", lambda: None),
            mock.patch.object(
                driver.extra_mutants, "listed",
                lambda crate, root, kinds: (Path("crates/libs/fpc"), self.ON_LINE_2, [], 0),
            ),
        ):
            local = self.queue("fpc", 1, extra=None)
        spec = driver.read_job(local)
        self.assertIs(spec["extra_pass"], True)
        self.assertEqual((spec["shards"], spec["extra"]), (2, 1))

    def test_this_pc_s_lane_runs_a_local_job_s_extra_shards_in_a_child_on_the_full_suite(self):
        """Each extra shard runs its share of the extra pass through the job's
        own `mutants.py` in a child process from the job's source, in a build
        slot and under the run lock, with no `--selection` though the job's
        coverage map is here, its output moved into its own shard folder. The
        job finishes as one run: an untested mutant of the pass ends it 1."""
        job = self.queue("cpk", shards=1, extra=2)
        (job / "selection.json").write_text("{}", encoding="utf-8")
        self.unwritten.add(("cpk", 0))
        self.untested.add(("cpk", 2))
        self.assertEqual(driver.run(once=True), 0)
        self.assertEqual(len(self.calls), 1, "one cargo-mutants shard")
        self.assertEqual(
            [(call["command"], call["source"]) for call in self.extra_calls],
            [([sys.executable, "scripts/mutation/mutants.py", "--remote-extra", "cpk",
               "--shard", f"{j}/2", "--source", str(job / "source")], job / "source")
             for j in range(2)],
        )
        for call in self.extra_calls:
            self.assertTrue(call["slotted"] and call["locked"], call)
        self.assertEqual(
            (self.result(job)["code"], self.result(job)["untested"]),
            (1, ["src/lib.rs:8:13: [untested] [bool] flip to false"]),
        )

    def test_this_pc_s_lane_runs_a_sent_job_s_extra_shard_and_marks_it_done_on_both(self):
        """A sent job's extra shard claimed here runs its child while its
        marker on the VPS is refreshed. The pass's output left by an earlier
        run is removed before the child starts, and the child's output is
        moved into the shard's folder. The shard's `.done` holds the child's
        code, and its marker on the VPS is removed."""
        job, remote = self.sent_job(shards=1, extra=1)
        stale = job / "source" / "extra_mutants.out"
        stale.mkdir()
        (stale / "missed_cpk.txt").write_text("left by a killed run\n", encoding="utf-8")
        self.assertEqual(driver.claim(), (job, 0))
        driver.run_shard(job, 0)
        self.assertEqual(driver.claim(), (job, 1))
        beat = threading.Event()

        def refresh(job, k):
            beat.set()

        def run_extra_pass(command, source):
            self.assertTrue(beat.wait(120), "refreshed while the child runs")
            return self.run_extra_pass(command, source)

        with (
            mock.patch.object(driver, "REFRESH_SECONDS", 0),
            mock.patch.object(driver, "refresh", refresh),
            mock.patch.object(driver, "run_extra_pass", run_extra_pass),
        ):
            self.assertEqual(driver.run_shard(job, 1), 0)
        [call] = self.extra_calls
        self.assertEqual(call["command"][1:6],
                         ["scripts/mutation/mutants.py", "--remote-extra", "cpk", "--shard", "0/1"])
        self.assertTrue(call["slotted"] and call["locked"], call)
        out = job / "shard-1" / "extra_mutants.out"
        self.assertEqual(sorted(p.name for p in out.iterdir()), ["run.json"])
        self.assertFalse(stale.exists())
        self.assertEqual((job / "shard-1.done").read_text(encoding="utf-8"), "0")
        self.assertEqual(sorted(p.name for p in remote.glob("shard-1*")), [])

    def test_an_extra_shard_whose_child_fails_ends_with_its_code_and_is_named_untested(self):
        """A child that ends before its pass writes anything (its baseline
        failed on Windows, say) gives the shard its code, the shard is still
        marked done, and the job's finish names the shard untested."""
        job = self.queue("cpk", shards=1, extra=1)
        self.extra_failed[("cpk", 1)] = 7
        for k in range(2):
            self.assertEqual(driver.claim(), (job, k))
            driver.run_shard(job, k)
        self.assertEqual((job / "shard-1.done").read_text(encoding="utf-8"), "7")
        self.assertFalse((job / "shard-1" / "extra_mutants.out").exists())
        driver.finish(job)
        self.assertEqual(self.result(job)["untested"], ["shard-1: never finished its extra pass"])

    def test_extra_none_sizes_the_pass_from_the_extracted_source_s_listing(self):
        calls = []
        rows = [
            ["src/lib.rs", str(5 * i), str(5 * i + 4), "bool", "1", "false",
             f"flip {i} | removed: true"]
            for i in range(5)
        ]

        def listed(crate, root, kinds):
            calls.append((crate, root.name, kinds))
            return Path("crates/libs/cpk"), rows, [], 0

        estimates = []
        self.fake_vps()
        with (
            mock.patch.object(driver.extra_mutants, "listed", listed),
            mock.patch.object(
                mutants, "estimate_seconds",
                lambda crates: estimates.append(crates)
                or driver.SHARD_SECONDS * 2.5,
            ),
        ):
            job = self.queue(shards=2, extra=None)
        spec = driver.read_job(job)
        self.assertEqual((spec["shards"], spec["extra"]), (5, 3))
        self.assertEqual(calls, [("cpk", "source", list(mutants.EXTRA_KINDS))])
        self.assertEqual(estimates, [["cpk"] * 5])
        remote = self.remote_queue() / job.name
        self.assertEqual(
            sorted(p.name for p in remote.glob("shard-*.todo")),
            [f"shard-{k}.todo" for k in range(5)],
        )

    def queue_listing(self, rows: list[list[str]], estimate: float = 0.0) -> Path:
        """cpk queued in 2 shards and sent, with `extra=None`: the extra pass
        lists `rows`, and its estimate is `estimate` seconds."""
        self.fake_vps()
        with (
            mock.patch.object(
                driver.extra_mutants, "listed",
                lambda crate, root, kinds: (Path("crates/libs/cpk"), rows, [], 0),
            ),
            mock.patch.object(mutants, "estimate_seconds", lambda crates: estimate),
        ):
            return self.queue(shards=2, extra=None)

    def test_a_crate_with_no_extra_mutant_gets_no_extra_shard(self):
        job = self.queue_listing([])
        spec = driver.read_job(job)
        self.assertEqual((spec["shards"], spec["extra"]), (2, 0))
        self.assertEqual(sorted(p.name for p in (self.remote_queue() / job.name).glob("shard-*.todo")),
                         ["shard-0.todo", "shard-1.todo"])

    def test_a_crate_gets_no_more_extra_shards_than_extra_mutants(self):
        """An estimate past `TWO_SHARD_SECONDS` asks for two shards; one
        mutant fills one."""
        self.assertEqual(driver.shard_count(driver.TWO_SHARD_SECONDS + 1), 2)
        row = ["src/lib.rs", "0", "4", "bool", "1", "false", "flip 0 | removed: true"]
        job = self.queue_listing([row], driver.TWO_SHARD_SECONDS + 1)
        spec = driver.read_job(job)
        self.assertEqual((spec["shards"], spec["extra"]), (3, 1))
        self.assertEqual(
            sorted(p.name for p in (self.remote_queue() / job.name).glob("shard-*.todo")),
            ["shard-0.todo", "shard-1.todo", "shard-2.todo"],
        )

    def queue_diff_listing(
        self, listed: int, rows: list[list[str]], estimate: float = 0.0
    ) -> Path | None:
        """cpk queued as a sent diff job of `TWO_CRATES_DIFF` (which adds
        cpk's line 2), with `extra=None`: cargo-mutants lists `listed`
        mutants, the extra pass lists `rows` in `src/lib.rs`, which reads
        "a\\nbb\\nccc\\n", and each estimate is `estimate` seconds. Records
        each estimate's crate list in `self.estimates`."""
        self.fake_vps()
        self.estimates = []

        def extract_tree(tree, dest):
            self.extract_tree(tree, dest)
            (dest / "crates" / "libs" / "cpk" / "src").mkdir(parents=True)
            (dest / "crates" / "libs" / "cpk" / "src" / "lib.rs").write_bytes(b"a\nbb\nccc\n")

        with (
            mock.patch.object(mutants, "extract_tree", extract_tree),
            mock.patch.object(
                mutants, "list_mutants",
                lambda selection, config, source: [{"name": str(i)} for i in range(listed)],
            ),
            mock.patch.object(
                driver.extra_mutants, "listed",
                lambda crate, root, kinds: (Path("crates/libs/cpk"), rows, [], 0),
            ),
            mock.patch.object(
                mutants, "estimate_seconds",
                lambda crates: self.estimates.append(crates) or estimate,
            ),
        ):
            return driver.queue("cpk", extra=None, diff=TWO_CRATES_DIFF, tree=HEAD_TREE)

    # Extra mutants of cpk's `src/lib.rs`: two on line 2, which the diff
    # changes, one on line 3, which it does not.
    ON_LINE_2 = [["src/lib.rs", "2", "4", "bool", "2", "false", f"on line 2, {i}"]
                 for i in range(2)]
    ON_LINE_3 = ["src/lib.rs", "5", "8", "bool", "3", "false", "on line 3"]

    def test_a_job_gets_no_more_shards_than_listed_mutants(self):
        job = self.queue_diff_listing(1, [], estimate=driver.SHARD_SECONDS * 2.5)
        spec = driver.read_job(job)
        self.assertEqual((spec["shards"], spec["extra"]), (1, 0))
        self.assertEqual(self.estimates, [["cpk"]], "an estimate worth three shards")
        # A whole-crate job is capped the same way; `--shards N` keeps N.
        with (
            mock.patch.object(
                mutants, "list_mutants", lambda selection, config, source: [{"name": "0"}]
            ),
            mock.patch.object(
                mutants, "estimate_seconds", lambda crates: driver.SHARD_SECONDS * 2.5
            ),
        ):
            whole = driver.queue("fpk")
            kept = driver.queue("ftex", 3)
        self.assertEqual(driver.read_job(whole)["shards"], 1)
        self.assertEqual(driver.read_job(kept)["shards"], 3)

    def test_a_diff_job_s_extra_shards_count_the_mutants_on_its_lines_alone(self):
        job = self.queue_diff_listing(0, [*self.ON_LINE_2, self.ON_LINE_3])
        spec = driver.read_job(job)
        self.assertEqual((spec["shards"], spec["extra"]), (1, 1))
        self.assertTrue((job / "sent.json").exists())
        self.assertEqual(self.estimates, [[], ["cpk"] * 2], "line 3's mutant is not counted")
        self.assertIn("queued in 0 shards and 1 extra shards", self.out.getvalue())

    def test_a_diff_job_with_no_mutant_on_its_lines_is_not_queued(self):
        self.assertIsNone(self.queue_diff_listing(0, [self.ON_LINE_3]))
        self.assertEqual(list((self.driver / "queue").iterdir()), [], "no job and no .tmp")
        self.assertFalse((self.home / "studio-driver").exists(), "nothing sent")
        self.assertEqual(self.out.getvalue().count("cpk not queued: no mutant in the diff"), 1)

    def sent_job(
        self, shards: int = 2, stamp: str | None = None, extra: int | None = 0
    ) -> tuple[Path, Path]:
        """A job queued and sent to the fake VPS: its folder here and the VPS's."""
        self.fake_vps()
        job = self.queue(shards=shards, stamp=stamp, extra=extra)
        return job, self.remote_queue() / job.name

    def vps_shard(self, remote: Path, k: int, files: dict[str, str]) -> None:
        """Shard `k` of the VPS's job `remote` ended there: `files` (paths
        relative to its folder) written, its marker gone, its `.done` last.
        When `files` name no output folder, the shard reached every mutant it
        selected, none of them: an empty `mutants.out` (`write_outcomes`)."""
        shard = remote / f"shard-{k}"
        if not any(name.startswith(("mutants.out/", "extra_mutants.out/")) for name in files):
            (shard / "mutants.out").mkdir(parents=True, exist_ok=True)
            write_outcomes(shard / "mutants.out", [])
        for name, text in files.items():
            (shard / name).parent.mkdir(parents=True, exist_ok=True)
            (shard / name).write_text(text, encoding="utf-8")
        for marker in ("todo", "vps"):
            (remote / f"shard-{k}.{marker}").unlink(missing_ok=True)
        (remote / f"shard-{k}.done").write_text("0", encoding="utf-8")

    def ended_shard(self, job: Path, k: int, missed: list[str], code: int, vps: bool) -> None:
        """Shard `k` of `job` ended with `missed` and `code`, its outcomes
        those of its survivors (`write_outcomes`): fetched from the VPS when
        `vps`, else run here. A fetched shard has its `log` beside and here
        no `exit`, as a VPS shard killed before its end has: only the `log`
        tells it from this PC's."""
        out = job / f"shard-{k}" / "mutants.out"
        out.mkdir(parents=True)
        write_outcomes(out, [
            {"scenario": {"Mutant": {"name": line}}, "summary": "MissedMutant"}
            for line in missed
        ])
        (out / "missed.txt").write_text("".join(f"{line}\n" for line in missed), encoding="utf-8")
        if vps:
            (job / f"shard-{k}" / "log").write_text("console\n", encoding="utf-8")
        (job / f"shard-{k}.done").write_text(str(code), encoding="utf-8")

    def ended_extra(self, job: Path, k: int, missed: list[str] | None, code: int) -> None:
        """Extra shard `k` of `job` ended, as `ended_shard` ends a
        cargo-mutants one: its `extra_mutants.out` holds the pass's
        `run.json` and `missed_<crate>.txt` (none when `missed` is None, as a
        diff job's share with no mutant on its lines leaves it), its `.done`
        last."""
        crate = driver.read_job(job)["crate"]
        out = job / f"shard-{k}" / "extra_mutants.out"
        out.mkdir(parents=True)
        (out / "run.json").write_text("{}\n", encoding="utf-8")
        if missed is not None:
            (out / f"missed_{crate}.txt").write_text(
                "".join(f"{line}\n" for line in missed), encoding="utf-8"
            )
        (job / f"shard-{k}.done").write_text(str(code), encoding="utf-8")

    def starved_vps_shard(self, job: Path, k: int, log_text: str) -> None:
        """Shard `k` of `job` ended on the VPS (`ended_shard` with `WINDOWS_ONLY`
        missed and code 2), its `mutants.out` also holding a caught mutant
        whose log is `log_text`: a starved catch only when the log shows no
        failed test."""
        self.ended_shard(job, k, [self.WINDOWS_ONLY], 2, vps=True)
        out = job / f"shard-{k}" / "mutants.out"
        (out / "log").mkdir(parents=True)
        (out / "log" / "starved.log").write_text(log_text, encoding="utf-8")
        write_outcomes(out, [
            {"scenario": {"Mutant": {"name": f"starved in cpk shard {k}"}},
             "summary": "CaughtMutant", "log_path": "log/starved.log",
             "phase_results": [{"phase": "Test", "duration": 1.0,
                                "process_status": {"Failure": 100}}]},
            {"scenario": {"Mutant": {"name": self.WINDOWS_ONLY}},
             "summary": "MissedMutant"},
        ])

    def mark_extra(self, job: Path, extra: int) -> None:
        """Give `job`'s job.json `extra` extra shards: its last `extra` shard
        numbers, from shards `queue` made without them."""
        spec = driver.read_job(job)
        spec["extra"] = extra
        (job / "job.json").write_text(json.dumps(spec), encoding="utf-8")

    def test_a_sent_job_s_shards_run_on_both_lanes_and_finish_here_as_one_run(self):
        """The VPS lane builds the map before its shard; this PC's shard
        selects its tests by it, so the finish reruns its survivor."""
        job, remote = self.sent_job(shards=2)
        self.codes[("cpk", 0)] = 3
        self.vps_fakes()
        vps_claims = iter([driver.claim])
        with (
            mock.patch.object(driver, "DRIVER", self.home / "studio-driver"),
            mock.patch.object(driver, "LANE", "vps"),
            # One shard, then none: shard 1 is left for this PC.
            mock.patch.object(driver, "claim", lambda: next(vps_claims, lambda: None)()),
        ):
            self.assertEqual(driver.run(once=True), 0)
        self.assertTrue((remote / "shard-0.done").exists())
        self.assertTrue((remote / "shard-1.todo").exists())
        rechecks = []

        def recheck(missed, crate, tree, out=None):
            rechecks.append(missed)
            return {}

        with (
            mock.patch.object(mutants, "recheck_windows", recheck),
            mock.patch.object(driver, "ON_WINDOWS", True),
        ):
            self.assertEqual(driver.run(once=True), 0)
        self.assertEqual([shard_of(args) for args in self.calls], ["0/2", "1/2"])
        self.assertEqual(self.selections, [None, job / "selection.json"],
                         "the VPS's shard through its script, this PC's by the map")
        self.assertEqual(rechecks, [["missed in cpk shard 1"]])
        self.assertFalse(remote.exists(), "the VPS's copy goes with the finish")
        self.assertEqual(self.map_files_here(self.filed(job)), {"map-exit": "0"})
        self.assertEqual(
            self.result(job),
            {
                "code": 3,
                "missed": ["missed in cpk shard 0", "missed in cpk shard 1"],
                "untested": [],
                "rechecked": [],
                "starved": [],
            },
        )
        fetched = self.filed(job) / "shard-0"
        self.assertTrue((fetched / "mutants.out" / "outcomes.json").is_file())
        self.assertEqual((fetched / "exit").read_text(encoding="utf-8"), "3 12\n")
        self.assertEqual((self.filed(job) / "shard-0.done").read_text(encoding="utf-8"), "3")

    def test_a_fetch_leaves_a_tested_caught_mutant_s_log_there_and_copies_the_rest(self):
        job, remote = self.sent_job()
        tested = [{"phase": "Test", "duration": 1.0, "process_status": {"Failure": 100}}]
        outcomes = {"outcomes": [
            {"scenario": {"Mutant": {"name": "caught"}}, "summary": "CaughtMutant",
             "log_path": "log/caught.log", "phase_results": tested},
            {"scenario": {"Mutant": {"name": "missed"}}, "summary": "MissedMutant",
             "log_path": "log/missed.log",
             "phase_results": [{"phase": "Test", "duration": 1.0, "process_status": "Success"}]},
        ]}
        self.vps_shard(remote, 0, {
            "mutants.out/outcomes.json": json.dumps(outcomes),
            "mutants.out/missed.txt": "missed\n",
            "mutants.out/log/caught.log": "caught\n",
            "mutants.out/log/missed.log": "missed\n",
            "log": "console\n",
            "exit": "2 12\n",
            "memory_peak": "123\n",
            "memory_events": "oom 0\noom_kill 0\n",
        })
        # A partial fetch from before: removed first.
        (job / "shard-0").mkdir()
        (job / "shard-0" / "stale").write_text("", encoding="utf-8")
        self.assertTrue(driver.fetch_shard(job, 0))
        shard = job / "shard-0"
        self.assertEqual(
            sorted(p.relative_to(shard).as_posix() for p in shard.rglob("*") if p.is_file()),
            ["exit", "log", "memory_events", "memory_peak", "mutants.out/log/missed.log",
             "mutants.out/missed.txt", "mutants.out/outcomes.json"],
        )
        self.assertEqual((shard / "mutants.out" / "outcomes.json").read_text(encoding="utf-8"),
                         json.dumps(outcomes))
        self.assertEqual((job / "shard-0.done").read_text(encoding="utf-8"), "2")
        self.assertTrue((remote / "shard-0" / "mutants.out" / "log" / "caught.log").exists())

    def test_an_extra_shard_s_fetch_copies_its_extra_mutants_out_log_and_exit(self):
        job, remote = self.sent_job(shards=1, extra=1)
        self.vps_shard(remote, 1, {
            "extra_mutants.out/missed_cpk.txt": "extra missed\n",
            "extra_mutants.out/run.json": "{}\n",
            "extra_mutants.out/outcomes_bool.tsv": "missed\trow\n",
            "log": "console\n",
            "exit": "2 9\n",
        })
        self.assertTrue(driver.fetch_shard(job, 1))
        shard = job / "shard-1"
        self.assertEqual(
            sorted(p.relative_to(shard).as_posix() for p in shard.rglob("*") if p.is_file()),
            ["exit", "extra_mutants.out/missed_cpk.txt",
             "extra_mutants.out/outcomes_bool.tsv", "extra_mutants.out/run.json", "log"],
        )
        self.assertEqual((job / "shard-1.done").read_text(encoding="utf-8"), "2")

    def test_a_vps_shard_with_no_exit_is_done_with_code_1_and_an_oom_kill_is_kept(self):
        job, remote = self.sent_job()
        self.vps_shard(remote, 0, {"log": "", "memory_events": "oom 3\noom_kill 2\n"})
        self.vps_shard(remote, 1, {"log": "", "exit": "0 5\n", "memory_events": "oom_kill 0\n"})
        self.assertTrue(driver.fetch_shard(job, 0))
        self.assertTrue(driver.fetch_shard(job, 1))
        self.assertEqual(
            [(job / f"shard-{k}.done").read_text(encoding="utf-8") for k in range(2)], ["1", "0"]
        )
        warning = ("the kernel killed processes in the remote run (oom_kill 2), so its caught "
                   "counts may include mutants a kill ended")
        self.assertEqual((job / "shard-0" / "oom_kills.txt").read_text(encoding="utf-8"),
                         warning + "\n")
        self.assertFalse((job / "shard-1" / "oom_kills.txt").exists())
        out = self.out.getvalue()
        self.assertIn(warning, out)
        self.assertIn("shard 1 was killed before it ended: untested", out)

    def test_a_sent_job_s_claim_takes_the_vps_s_lowest_shard_and_skips_it_while_unreachable(self):
        job, remote = self.sent_job(shards=11, stamp="20261127T110000")
        for k in range(9):
            (remote / f"shard-{k}.todo").unlink()
        with mock.patch.object(mutants, "remote_host", lambda: None):
            local = self.queue("fpk", 2, stamp="20261127T120000")
        self.assertEqual(driver.claim(), (job, 9), "9 before 10")
        self.assertTrue((job / "shard-9.pc").exists())
        self.assertTrue((remote / "shard-9.pc").exists())
        driver.run_shard(job, 9)
        self.assertEqual(sorted(p.name for p in job.glob("shard-9*")), ["shard-9", "shard-9.done"])
        self.assertFalse((remote / "shard-9.pc").exists(), "the VPS's marker goes with the run")
        self.vps_down = True
        self.assertEqual(driver.claim(), (local, 0))
        self.assertEqual(driver.claim(), (local, 1))
        outage = "a call to bonfire failed"
        self.assertEqual(self.out.getvalue().count(outage), 1, "printed once over two turns")
        self.vps_down = False
        self.assertEqual(driver.claim(), (job, 10))
        self.assertTrue((remote / "shard-10.pc").exists())
        self.assertIsNone(driver.claim(), "none left anywhere")
        self.vps_down = True
        self.assertIsNone(driver.claim())
        self.assertEqual(self.out.getvalue().count(outage), 2, "a new outage is printed again")

    def test_this_pc_s_remote_claim_takes_the_next_shard_after_a_lost_race(self):
        """On the fake VPS the VPS lane renames the first marker each claim
        tries, just before its `mv`: the claim takes the next `.todo`, or
        none when none is left."""
        job, remote = self.sent_job(shards=3)
        ssh = mutants.ssh
        race = (
            'raced=; mv() { if [ -z "$raced" ]; then raced=1; '
            'command mv "$1" "${1%.todo}.vps"; return 1; fi; command mv "$@"; }; '
        )
        with mock.patch.object(
            mutants, "ssh", lambda host, command, **kwargs: ssh(host, race + command, **kwargs)
        ):
            self.assertEqual(driver.claim(), (job, 1))
            self.assertIsNone(driver.claim(), "shard 2 lost too, and none is left")
        self.assertEqual(sorted(p.name for p in remote.glob("shard-*")),
                         ["shard-0.vps", "shard-1.pc", "shard-2.vps"])
        self.assertEqual(sorted(p.name for p in job.glob("shard-*")), ["shard-1.pc"])

    def test_this_pc_s_claim_script_takes_a_sent_job_s_extra_shards_too(self):
        job, remote = self.sent_job(shards=2, extra=2)
        for k in range(4):
            self.assertEqual(driver.claim(), (job, k))
        self.assertIsNone(driver.claim())
        self.assertEqual(
            sorted(p.name for p in remote.glob("shard-*")),
            ["shard-0.pc", "shard-1.pc", "shard-2.pc", "shard-3.pc"],
        )

    def test_this_pc_s_claim_stamps_its_vps_marker_with_the_claim_s_time(self):
        """A `.todo` keeps its send's time, and a `.pc` renamed from it as it
        is would look left to the VPS lane at once (`claim_stale`)."""
        job, remote = self.sent_job(shards=1)
        sent = 1_000_000_000  # long before any claim
        os.utime(remote / "shard-0.todo", (sent, sent))
        self.assertEqual(driver.claim(), (job, 0))
        self.assertGreater((remote / "shard-0.pc").stat().st_mtime, sent + 60)

    def test_the_vps_lane_takes_back_a_claim_left_untouched_once_no_todo_is_left(self):
        job, remote = self.sent_job(shards=4)
        self.vps_fakes()
        now = time.time()
        for k, age in ((0, driver.STALE_CLAIM_SECONDS + 60), (1, driver.STALE_CLAIM_SECONDS - 60),
                       (2, driver.STALE_CLAIM_SECONDS + 60)):
            (remote / f"shard-{k}.todo").rename(remote / f"shard-{k}.pc")
            os.utime(remote / f"shard-{k}.pc", (now - age, now - age))
        with (
            mock.patch.object(driver, "DRIVER", self.home / "studio-driver"),
            mock.patch.object(driver, "LANE", "vps"),
        ):
            self.assertEqual(driver.claim(), (remote, 3), "a `.todo` first")
            self.assertEqual(driver.claim(), (remote, 0))
            self.assertEqual(driver.claim(), (remote, 2))
            self.assertIsNone(driver.claim(), "a claim touched within the bound stays the PC's")
        self.assertEqual(sorted(p.name for p in remote.glob("shard-*")),
                         ["shard-0.vps", "shard-1.pc", "shard-2.vps", "shard-3.vps"])
        self.assertIn("took back", self.out.getvalue())

    def test_a_refresh_touches_this_pc_s_vps_marker_and_makes_none_the_vps_took_back(self):
        job, remote = self.sent_job(shards=2)
        self.assertEqual(driver.claim(), (job, 0))
        self.assertEqual(driver.claim(), (job, 1))
        old = 1_000_000_000  # long before any refresh
        os.utime(remote / "shard-0.pc", (old, old))
        driver.refresh(job, 0)
        self.assertGreater((remote / "shard-0.pc").stat().st_mtime, old + 60)
        (remote / "shard-1.pc").rename(remote / "shard-1.vps")
        driver.refresh(job, 1)
        self.assertEqual(sorted(p.name for p in remote.glob("shard-1*")), ["shard-1.vps"])

    def test_this_pc_s_lane_refreshes_a_sent_shard_s_claim_while_it_runs_and_no_local_one(self):
        job, _ = self.sent_job(shards=1, stamp="20261127T110000")
        with mock.patch.object(mutants, "remote_host", lambda: None):
            local = self.queue("fpk", 1, stamp="20261127T120000")
        beat = threading.Event()
        beats = []

        def refresh(job, k):
            beats.append((job, k))
            beat.set()

        real = mutants.local_mutants
        real_slot = driver.build_slot.slot
        expect_beat = True

        @contextlib.contextmanager
        def slot(name):
            # A slot taken only after a refresh: one started inside the slot never comes.
            if expect_beat:
                self.assertTrue(beat.wait(120), "refreshed while the shard waits for its slot")
                beat.clear()
            with real_slot(name):
                yield

        def local_mutants(args, source, selection=None):
            if expect_beat:
                # Cleared at the slot: a refresh made only once never sets it again.
                self.assertTrue(beat.wait(120), "refreshed again while the shard runs")
            else:
                beat.clear()
                # waitbound: a window in which a refresh of the local job must not show.
                self.assertFalse(beat.wait(0.5), "a local job has no marker on the VPS")
            return real(args, source, selection)

        with (
            mock.patch.object(driver, "REFRESH_SECONDS", 0),
            mock.patch.object(driver, "refresh", refresh),
            mock.patch.object(driver.build_slot, "slot", slot),
            mock.patch.object(mutants, "local_mutants", local_mutants),
        ):
            self.assertEqual(driver.claim(), (job, 0))
            driver.run_shard(job, 0)
            expect_beat = False
            self.assertEqual(driver.claim(), (local, 0))
            driver.run_shard(local, 0)
        self.assertEqual(set(beats), {(job, 0)})

    def test_this_pc_s_lane_claims_a_local_job_s_extra_shards_too(self):
        job = self.queue(shards=3)
        self.mark_extra(job, 1)
        for k in range(3):
            self.assertEqual(driver.claim(), (job, k))
        self.assertIsNone(driver.claim())

    def test_the_vps_lane_claims_a_job_s_extra_shards_too(self):
        job, remote = self.sent_job(shards=2, extra=2)
        self.vps_fakes()
        claimed = []
        with (
            mock.patch.object(driver, "DRIVER", self.home / "studio-driver"),
            mock.patch.object(driver, "LANE", "vps"),
        ):
            while taken := driver.claim():
                claimed.append(taken)
        self.assertEqual(claimed, [(remote, k) for k in range(4)])

    def test_a_job_without_an_extra_key_claims_runs_and_finishes(self):
        """A job queued before `extra` existed has none: every shard is a
        cargo-mutants shard."""
        job = self.queue(shards=2)
        spec = driver.read_job(job)
        del spec["extra"]
        (job / "job.json").write_text(json.dumps(spec), encoding="utf-8")
        self.assertEqual(driver.run(once=True), 0)
        self.assertEqual([shard_of(args) for args in self.calls], ["0/2", "1/2"])
        self.assertTrue(self.filed(job).exists())

    def test_sync_puts_back_a_lost_claim_and_marks_a_fetched_shard_without_a_second_fetch(self):
        job, remote = self.sent_job(shards=3)
        # A claim this PC lost.
        (remote / "shard-0.todo").rename(remote / "shard-0.pc")
        # Run here, and the VPS's marker not removed.
        (remote / "shard-1.todo").rename(remote / "shard-1.pc")
        (job / "shard-1.done").write_text("0", encoding="utf-8")
        # Fetched before a crash, and not yet marked fetched there.
        self.vps_shard(remote, 2, {"log": "", "exit": "0 5\n"})
        self.ended_shard(job, 2, [], 0, vps=True)
        before = sorted(p.name for p in remote.iterdir())
        self.vps_down = True
        driver.sync(job)
        self.assertEqual(sorted(p.name for p in remote.iterdir()), before)
        self.vps_down = False

        def fetch_shard(job, k):
            self.fail(f"shard {k} fetched again")

        with mock.patch.object(driver, "fetch_shard", fetch_shard):
            driver.sync(job)
        self.assertEqual(sorted(p.name for p in remote.glob("shard-*")),
                         ["shard-0.todo", "shard-2.done", "shard-2.fetched"])

    def test_a_mark_cut_after_the_removal_leaves_no_fetched_and_the_next_sync_writes_it(self):
        """The first sync's marking call stops once the shard's results are
        removed there (its `touch` fails), or the removal itself fails while
        the `touch` would succeed: either way the shard is not marked fetched
        before its results are gone, and the next sync, which finds it done
        here, removes what is left and marks it without fetching it again."""
        cases = [
            # (the command part that fails, the job's crate, what the VPS keeps of shard 0)
            ("touch", "cpk", ["shard-0.done"]),
            ("rm", "fpk", ["shard-0", "shard-0.done"]),
        ]
        self.fake_vps()
        for failing, crate, kept in cases:
            with self.subTest(failing=failing):
                job = self.queue(crate, shards=1)
                remote = self.remote_queue() / job.name
                self.vps_shard(remote, 0, {"log": "", "exit": "0 5\n"})
                folder = f"~/{driver.REMOTE_DRIVER}/queue/{job.name}"
                part = {
                    "touch": f"touch {folder}/shard-0.fetched",
                    "rm": f"rm -rf {folder}/shard-0 ",
                }[failing]
                ssh = mutants.ssh

                def cut_mark(host, command, part=part, **kwargs):
                    return ssh(host, command.replace(part, "false "), **kwargs)

                with mock.patch.object(mutants, "ssh", cut_mark):
                    driver.sync(job)
                self.assertTrue((job / "shard-0.done").exists())
                self.assertEqual(sorted(p.name for p in remote.glob("shard-0*")), kept)

                def fetch_shard(job, k):
                    self.fail(f"shard {k} fetched again")

                with mock.patch.object(driver, "fetch_shard", fetch_shard):
                    driver.sync(job)
                self.assertEqual(sorted(p.name for p in remote.glob("shard-0*")),
                                 ["shard-0.done", "shard-0.fetched"])

    def test_a_failed_fetch_marks_nothing_and_sync_leaves_the_vps_shard(self):
        job, remote = self.sent_job(shards=1)
        self.vps_shard(remote, 0, {"log": "", "exit": "0 5\n"})
        ssh = mutants.ssh

        def failing_copy(host, command, **kwargs):
            if "tar -cf" in command:
                command += " && false"
            return ssh(host, command, **kwargs)

        with mock.patch.object(mutants, "ssh", failing_copy):
            self.assertFalse(driver.fetch_shard(job, 0))
            self.assertFalse((job / "shard-0.done").exists())
            driver.sync(job)
        self.assertFalse((job / "shard-0.done").exists())
        self.assertEqual(sorted(p.name for p in remote.glob("shard-0*")),
                         ["shard-0", "shard-0.done"])
        self.assertTrue((remote / "shard-0" / "exit").exists())

    SELECTION = json.dumps({"mutants": [
        {"file": "crates/libs/cpk/src/lib.rs", "start": 10, "end": 12,
         "filter": "(binary_id(=cpk) & test(=tests::pads))"},
    ]})

    def vps_map(self, remote: Path, code: str | None, selection: str | None = SELECTION) -> None:
        """The VPS's map of the job `remote`: a `selection.json` holding
        `selection` (none when None) and a `map-exit` holding `code` (none when
        None, as while the map is built)."""
        if selection is not None:
            (remote / "selection.json").write_text(selection, encoding="utf-8")
        if code is not None:
            (remote / "map-exit").write_text(f"{code}\n", encoding="utf-8")

    def map_files_here(self, job: Path) -> dict[str, str]:
        """The map's files in `job` here, with their text."""
        return {
            name: (job / name).read_text(encoding="utf-8")
            for name in ("map-exit", "selection.json", "selection.json.tmp")
            if (job / name).exists()
        }

    def test_sync_fetches_a_built_map_and_writes_its_exit_last(self):
        job, remote = self.sent_job()
        self.vps_map(remote, "0")
        driver.sync(job)
        self.assertEqual(self.map_files_here(job),
                         {"map-exit": "0", "selection.json": self.SELECTION})
        self.assertIn(f"driver: {job.name} coverage map fetched: this PC's next shards of the "
                      "job select their tests\n", self.out.getvalue())
        # Compressed, as a crate's map can pass 100 MB, and bounded as a transfer.
        self.assertEqual(
            [timeout for call, timeout in zip(self.ssh_calls, self.ssh_timeouts)
             if "gzip -c" in call],
            [mutants.TRANSFER_TIMEOUT_SECONDS],
        )

    def test_the_map_s_exit_is_written_after_its_selection(self):
        """A fetch stopped between the two writes (a restart of this PC
        mid-fetch; here the `map-exit` write raising) leaves the selection
        without its exit, so the next sync fetches again and writes it. In the
        other order the same stop would leave the exit without the map, and
        the job's PC shards would run the full suite to its end."""
        job, remote = self.sent_job()
        self.vps_map(remote, "0")
        real = mutants_diff.replace_text

        def failing(path: Path, text: str) -> None:
            if path.name == "map-exit":
                raise OSError("map-exit write failed")
            real(path, text)

        with (
            mock.patch.object(mutants_diff, "replace_text", failing),
            self.assertRaises(OSError),
        ):
            driver.sync(job)
        self.assertEqual(self.map_files_here(job), {"selection.json": self.SELECTION})
        driver.sync(job)
        self.assertEqual(
            self.map_files_here(job),
            {"map-exit": "0", "selection.json": self.SELECTION},
        )

    def test_a_fetch_cut_short_in_its_decompression_leaves_no_map_here(self):
        """A decompression stopped partway (here by a stream cut short; on a real run by a
        restart of this PC mid-fetch) leaves only `selection.json.tmp`, which the next
        fetch replaces."""
        job, remote = self.sent_job()
        selection = json.dumps({"mutants": [
            {"file": "crates/libs/cpk/src/lib.rs", "start": line, "end": line,
             "filter": f"(binary_id(=cpk) & test(=tests::case_{line}))"}
            for line in range(1, 2001)
        ]})
        self.vps_map(remote, "0", selection)
        fake = mutants.ssh

        def cut_short(host, remote, **kwargs):
            called = fake(host, remote, **kwargs)
            if "gzip -c" in remote:
                archive = kwargs["stdout"]
                archive.truncate(os.fstat(archive.fileno()).st_size // 2)
            return called

        with mock.patch.object(mutants, "ssh", cut_short), self.assertRaises(EOFError):
            driver.sync(job)
        self.assertEqual(set(self.map_files_here(job)), {"selection.json.tmp"})
        driver.sync(job)
        self.assertEqual(self.map_files_here(job), {"map-exit": "0", "selection.json": selection})

    def test_a_sync_whose_read_of_the_map_s_exit_fails_fetches_nothing_that_turn(self):
        job, remote = self.sent_job()
        self.vps_map(remote, "0")
        self.vps_shard(remote, 0, {"log": "", "exit": "0 5\n"})
        fake = mutants.ssh

        def refusing(host, remote, **kwargs):
            if remote.startswith("cat ") and remote.endswith("/map-exit"):
                return completed([host, remote], kwargs, 255)
            return fake(host, remote, **kwargs)

        with mock.patch.object(mutants, "ssh", refusing):
            driver.sync(job)
        self.assertEqual(self.map_files_here(job), {})
        self.assertFalse((job / "shard-0.done").exists())
        driver.sync(job)
        self.assertEqual(self.map_files_here(job),
                         {"map-exit": "0", "selection.json": self.SELECTION})
        self.assertTrue((job / "shard-0.done").exists())

    def test_sync_fetches_no_map_that_failed_on_the_vps(self):
        """A failed map's `selection.json` may still be there: the VPS lane
        removes it after the map's script has written `map-exit`."""
        job, remote = self.sent_job()
        self.vps_map(remote, "1")
        driver.sync(job)
        self.assertEqual(self.map_files_here(job), {"map-exit": "1"})
        self.assertEqual([call for call in self.ssh_calls if "gzip" in call], [])
        self.assertIn(f"driver: {job.name} coverage map failed on the VPS (exit 1): this PC's "
                      "shards of the job run the full suite\n", self.out.getvalue())

    def test_a_map_that_exited_0_with_no_selection_is_not_fetched(self):
        job, remote = self.sent_job()
        self.vps_map(remote, "0", selection=None)
        driver.sync(job)
        self.assertEqual(self.map_files_here(job), {"map-exit": "0"})
        self.assertEqual([call for call in self.ssh_calls if "gzip" in call], [])
        self.assertIn(f"driver: {job.name} coverage map failed on the VPS (exit 0, no "
                      "selection.json): this PC's shards of the job run the full suite\n",
                      self.out.getvalue())

    def test_sync_waits_for_the_map_s_exit_then_fetches_it(self):
        """Meanwhile the sync goes on: the shard the VPS ended is fetched."""
        job, remote = self.sent_job()
        self.vps_map(remote, None)
        self.vps_shard(remote, 0, {"log": "", "exit": "0 5\n"})
        driver.sync(job)
        self.assertEqual(self.map_files_here(job), {})
        self.assertTrue((job / "shard-0.done").exists())
        (remote / "map-exit").write_text("0\n", encoding="utf-8")
        driver.sync(job)
        self.assertEqual(self.map_files_here(job),
                         {"map-exit": "0", "selection.json": self.SELECTION})

    def test_a_map_here_is_not_fetched_again(self):
        job, remote = self.sent_job()
        self.vps_map(remote, "0")
        driver.sync(job)
        calls = len(self.ssh_calls)
        driver.sync(job)
        self.assertEqual(len(self.ssh_calls) - calls, 1, self.ssh_calls[calls:])
        self.assertTrue(self.ssh_calls[-1].startswith("ls -1 "), self.ssh_calls[-1])

    def test_a_failed_map_fetch_leaves_no_map_here_and_ends_the_sync(self):
        """The fake VPS's `selection.json` is a folder, so `gzip -c` exits
        nonzero; the shard the VPS ended is not fetched this turn."""
        job, remote = self.sent_job()
        self.vps_map(remote, "0", selection=None)
        (remote / "selection.json").mkdir()
        self.vps_shard(remote, 0, {"log": "", "exit": "0 5\n"})
        driver.sync(job)
        self.assertEqual(len([call for call in self.ssh_calls if "gzip" in call]), 1)
        self.assertEqual(self.map_files_here(job), {})
        self.assertFalse((job / "shard-0.done").exists())
        self.assertFalse((remote / "shard-0.fetched").exists())

    def test_this_pc_s_shard_selects_its_tests_while_the_map_is_here(self):
        job = self.queue(shards=2)
        (job / "selection.json").write_text(self.SELECTION, encoding="utf-8")
        self.assertEqual(driver.claim(), (job, 0))
        driver.run_shard(job, 0)
        (job / "selection.json").unlink()
        self.assertEqual(driver.claim(), (job, 1))
        driver.run_shard(job, 1)
        self.assertEqual(self.selections, [job / "selection.json", None])
        out = self.out.getvalue()
        self.assertIn(f"driver: {job.name} shard 1 of 2, its tests selected by the coverage map: "
                      "cargo-mutants mutants ", out)
        self.assertIn(f"driver: {job.name} shard 2 of 2: cargo-mutants mutants ", out)
        self.assertEqual(out.count("coverage map"), 1, out)

    def test_a_sent_job_whose_last_shard_ends_on_the_vps_is_finished_by_the_waiting_lane(self):
        job, remote = self.sent_job(shards=1)
        (remote / "shard-0.todo").rename(remote / "shard-0.vps")
        sleeps = []

        def sleep(seconds):
            sleeps.append(seconds)
            if len(sleeps) == 1:
                self.vps_shard(remote, 0, {"log": "", "exit": "0 5\n"})
            else:
                raise Stop

        # The finish empties the queue, so the lane's next pass turns to the rolling job.
        turns = self.rolling_turns()
        with mock.patch.object(driver.time, "sleep", sleep), self.assertRaises(Stop):
            driver.run()
        self.assertEqual(len(sleeps), 2)
        self.assertEqual(len(turns), 1)
        self.assertTrue(self.filed(job).exists(), "finished between the two waits")
        self.assertFalse(remote.exists())

    def test_a_finish_whose_vps_removal_fails_files_nothing_and_is_tried_again(self):
        """The VPS refuses every call when the job's last shard is done: the
        finish reruns nothing and files nothing, so the job stays queued.
        Once the VPS answers, the next finish removes the job's folder there
        before it reruns the survivor, and files the job."""
        job, remote = self.sent_job(shards=1)
        self.ended_shard(job, 0, [self.WINDOWS_ONLY], 2, vps=True)
        rechecks = []

        def recheck(missed, crate, tree, out=None):
            rechecks.append(remote.exists())
            return {}

        with (
            mock.patch.object(mutants, "recheck_windows", recheck),
            mock.patch.object(driver, "ON_WINDOWS", True),
        ):
            self.vps_down = True
            self.assertIsNone(driver.finish(job))
            self.assertEqual(rechecks, [])
            self.assertFalse((job / "result.json").exists())
            self.assertFalse(self.filed(job).exists())
            self.assertEqual(driver.jobs(), [job])
            self.assertTrue(remote.exists())
            self.vps_down = False
            self.assertEqual(driver.finish(job), self.filed(job))
        self.assertEqual(rechecks, [False], "the VPS's copy removed before the recheck")
        self.assertFalse(remote.exists())

    def test_recover_leaves_a_sent_job_s_claims_to_the_vps(self):
        job, _ = self.sent_job(shards=2)
        (job / "shard-0.pc").touch()
        (job / "shard-0" / "mutants.out").mkdir(parents=True)
        (job / "shard-1.pc").touch()
        (job / "shard-1.done").write_text("0", encoding="utf-8")
        driver.recover()
        self.assertEqual(sorted(p.name for p in job.iterdir()),
                         ["job.json", "sent.json", "shard-1.done", "source"])

    WINDOWS_ONLY = ("crates/studio_core/src/redact.rs:10:5: replace redact_any_spelling -> "
                    "String with String::new()")
    WINDOWS_ONLY_HERE = "crates/studio_core/src/pes_process.rs:20:9: replace probe -> bool with true"
    ANYWHERE = "crates/libs/cpk/src/lib.rs:10:5: replace pad -> usize with 0"
    ANYWHERE_HERE = "crates/libs/cpk/src/read.rs:20:9: replace read -> u8 with 0"

    def finish_with_recheck(
        self, vps_missed: list[str], on_windows: bool, caught: set[str],
        here_missed: tuple[str, ...] = (WINDOWS_ONLY_HERE,), vps_code: int = 2,
        untested: tuple[str, ...] = (), map_exit: str | None = None,
        timed_out: tuple[str, ...] = (),
    ) -> tuple[Path, list[tuple]]:
        """A sent job finished after shard 0 ended on the VPS with
        `vps_missed` and `vps_code`, and shard 1 here with `here_missed`,
        `on_windows` or not, the patched recheck catching `caught`, leaving
        `untested` untested, filing `timed_out` as timeouts and every other
        line it reran a survivor. A `map_exit` is the job's `map-exit`
        here, beside a fetched `selection.json` and a cut-short fetch's
        `.tmp`. Returns the job and the recheck's calls: (lines, crate, tree,
        out, whether under the mutation run lock and in a build slot)."""
        for line, windows in [(self.WINDOWS_ONLY, True), (self.WINDOWS_ONLY_HERE, True),
                              (self.ANYWHERE, False), (self.ANYWHERE_HERE, False)]:
            self.assertEqual(
                any(p.search(line) for p in mutants.WINDOWS_ONLY_TESTS), windows, line
            )
        job, remote = self.sent_job(shards=2)
        self.ended_shard(job, 0, vps_missed, vps_code, vps=True)
        self.ended_shard(job, 1, list(here_missed), 2 if here_missed else 0, vps=False)
        if map_exit is not None:
            (job / "map-exit").write_text(map_exit, encoding="utf-8")
            (job / "selection.json").write_text(self.SELECTION, encoding="utf-8")
            (job / "selection.json.tmp").write_text("", encoding="utf-8")
        calls = []

        def recheck(missed, crate, tree, out=None):
            calls.append((missed, crate, tree, out,
                          self.locked is True and driver.build_slot.HELD in os.environ))
            return {
                line: "caught" if line in caught else "untested" if line in untested
                else "timeout" if line in timed_out else "survivor"
                for line in missed
            }

        with (
            mock.patch.object(mutants, "recheck_windows", recheck),
            mock.patch.object(driver, "ON_WINDOWS", on_windows),
        ):
            self.assertEqual(driver.finish(job), self.filed(job))
        self.assertFalse(remote.exists())
        return job, calls

    def test_finish_rechecks_here_the_vps_shards_windows_only_survivors(self):
        job, calls = self.finish_with_recheck(
            [self.WINDOWS_ONLY, self.ANYWHERE], True, {self.WINDOWS_ONLY}
        )
        self.assertEqual(
            calls,
            [([self.WINDOWS_ONLY], "cpk", HEAD_TREE, job / "recheck", True)],
        )
        self.assertEqual(self.result(job)["missed"], [self.ANYWHERE, self.WINDOWS_ONLY_HERE])
        self.assertEqual(self.result(job)["rechecked"], [self.WINDOWS_ONLY])
        self.assertEqual(self.result(job)["code"], 2)

    def test_the_vps_shards_survivors_in_the_new_windows_only_files_recheck(self):
        """The whole-file entries (`windows.rs`, `job.rs`, `probe.rs`) and
        `main.rs`'s `run_inner` `replace` and `run`'s `replace -> i32` reach
        `recheck_survivors`; `cap_bytes`'s line does not: it has a test on
        every platform."""
        lines = [
            "crates/libs/elevation/src/windows.rs:43:5: replace is_elevated -> bool with false",
            "crates/dev/test_runner/src/job.rs:30:16: "
            "replace create_job -> Result<HANDLE, String> with Ok(HANDLE(0))",
            "crates/dev/test_runner/src/main.rs:52:4: "
            "replace run_inner -> Result<i32, String> with Err(String::new())",
            "crates/dev/test_runner/src/main.rs:38:1: replace run -> i32 with 0",
            "crates/dev/test_runner/src/bin/probe.rs:10:4: "
            "replace parse -> (usize, i32) with (0, 0)",
            "crates/dev/test_runner/src/main.rs:100:4: "
            "replace cap_bytes -> Option<u64> with None",
        ]
        job = self.queue(shards=1)
        self.ended_shard(job, 0, lines, 2, vps=True)
        self.assertEqual(
            driver.recheck_survivors(job, driver.read_job(job)), lines[:5]
        )

    def test_off_windows_the_vps_shards_windows_only_survivors_are_printed_not_rechecked(self):
        job, calls = self.finish_with_recheck([self.WINDOWS_ONLY, self.ANYWHERE], False, set())
        self.assertEqual(calls, [])
        self.assertEqual(self.result(job)["missed"],
                         [self.WINDOWS_ONLY, self.ANYWHERE, self.WINDOWS_ONLY_HERE])
        self.assertEqual(self.result(job)["rechecked"], [])
        self.assertIn(f"survivors a full run on Windows may catch, not rechecked:\n"
                      f"  {self.WINDOWS_ONLY}\n",
                      self.out.getvalue())

    def test_with_the_map_here_the_finish_reruns_this_pc_s_survivors_too(self):
        """X survived a shard here that selected its tests by the map, Y a
        VPS shard where only a Windows-only test catches it, Z a VPS shard
        where any test would: X and Y rerun, in shard order."""
        x, y, z = self.ANYWHERE_HERE, self.WINDOWS_ONLY, self.ANYWHERE
        job, calls = self.finish_with_recheck([y, z], True, {x}, here_missed=(x,), map_exit="0")
        self.assertEqual(calls, [([y, x], "cpk", HEAD_TREE, job / "recheck", True)])
        self.assertEqual(self.result(job)["rechecked"], [x])
        self.assertEqual(self.result(job)["missed"], [y, z])
        self.assertEqual(self.map_files_here(self.filed(job)), {"map-exit": "0"})

    def assert_no_survivor_of_this_pc_reruns(self, map_exit: str | None) -> None:
        x, y, z = self.ANYWHERE_HERE, self.WINDOWS_ONLY, self.ANYWHERE
        job, calls = self.finish_with_recheck(
            [y, z], True, set(), here_missed=(x,), map_exit=map_exit
        )
        self.assertEqual(calls, [([y], "cpk", HEAD_TREE, job / "recheck", True)])
        self.assertEqual(self.result(job)["missed"], [y, z, x])

    def test_with_no_map_here_the_finish_reruns_no_survivor_of_this_pc(self):
        self.assert_no_survivor_of_this_pc_reruns(None)

    def test_with_a_failed_map_the_finish_reruns_no_survivor_of_this_pc(self):
        self.assert_no_survivor_of_this_pc_reruns("1")

    def test_only_a_survivor_of_this_pc_s_shard_and_the_map_here_build_here(self):
        job, _ = self.sent_job(shards=2)
        self.ended_shard(job, 0, [self.ANYWHERE], 2, vps=True)
        self.ended_shard(job, 1, [self.ANYWHERE_HERE], 2, vps=False)
        spec = driver.read_job(job)
        with mock.patch.object(driver, "ON_WINDOWS", True):
            self.assertFalse(driver.builds_here(job, spec), "no map here")
            (job / "map-exit").write_text("0", encoding="utf-8")
            self.assertTrue(driver.builds_here(job, spec))
            (job / "shard-1" / "mutants.out" / "missed.txt").write_text("", encoding="utf-8")
            self.assertFalse(driver.builds_here(job, spec), "the VPS's survivor alone")

    def test_a_job_whose_every_survivor_the_recheck_caught_exits_clean(self):
        job, calls = self.finish_with_recheck(
            [self.WINDOWS_ONLY], True, {self.WINDOWS_ONLY}, here_missed=()
        )
        self.assertEqual(len(calls), 1)
        self.assertEqual(self.result(job)["missed"], [])
        self.assertEqual(self.result(job)["code"], 0, "cargo-mutants' 2 no longer holds")

    def test_a_recheck_that_caught_every_survivor_clears_only_a_2(self):
        """A shard that timed out (3) beside its survivor keeps the job's 3
        once the recheck caught the survivor: only cargo-mutants' 2 says
        mutants were missed."""
        job, _calls = self.finish_with_recheck(
            [self.WINDOWS_ONLY], True, {self.WINDOWS_ONLY}, here_missed=(), vps_code=3
        )
        self.assertEqual(self.result(job)["rechecked"], [self.WINDOWS_ONLY])
        self.assertEqual(self.result(job)["code"], 3)

    def test_a_survivor_the_windows_recheck_left_untested_is_untested_not_missed(self):
        """The recheck's rerun of a VPS survivor lost its console: no test ran,
        so the mutant moves from the survivors to the untested ones, and the
        job ends 1 rather than 2."""
        job, _calls = self.finish_with_recheck(
            [self.WINDOWS_ONLY, self.ANYWHERE], True, set(), untested=(self.WINDOWS_ONLY,)
        )
        self.assertEqual(self.result(job)["missed"], [self.ANYWHERE, self.WINDOWS_ONLY_HERE])
        self.assertEqual(self.result(job)["untested"], [self.WINDOWS_ONLY])
        self.assertEqual(self.result(job)["code"], 1)

    def test_a_survivor_the_windows_recheck_did_not_test_moves_to_untested(self):
        """The recheck of A, B and C caught A and did not test B: B moves from
        the survivors to the untested mutants, C stays a survivor, the job
        ends 1, and the print says so."""
        a, b, c = self.WINDOWS_ONLY, self.WINDOWS_ONLY_HERE, self.ANYWHERE_HERE
        job, calls = self.finish_with_recheck(
            [a, b], True, {a}, here_missed=(c,), untested=(b,), map_exit="0"
        )
        self.assertEqual([call[0] for call in calls], [[a, b, c]])
        self.assertEqual(self.result(job)["rechecked"], [a])
        self.assertEqual(self.result(job)["untested"], [b])
        self.assertEqual(self.result(job)["missed"], [c])
        self.assertEqual(self.result(job)["code"], 1)
        self.assertIn(
            "rechecked on this machine on the full suite: 1 caught, 1 untested, 0 timed out, "
            "1 still missed",
            self.out.getvalue(),
        )

    def test_a_survivor_the_windows_recheck_timed_out_stays_tagged_and_ranks_3(self):
        """The recheck of A and B, both survivors of a VPS shard ending 2,
        timed A out and left B a survivor: A stays among the survivors,
        tagged `[timeout]` after its location, B as it was, and the job ends
        3, as a cargo-mutants timeout does. The print counts the timeout."""
        a, b = self.WINDOWS_ONLY, self.WINDOWS_ONLY_HERE
        job, _calls = self.finish_with_recheck(
            [a, b], True, set(), here_missed=(), timed_out=(a,)
        )
        self.assertEqual(self.result(job)["missed"], [mutants.timeout_tagged(a), b])
        self.assertEqual(
            mutants.timeout_tagged(a),
            "crates/studio_core/src/redact.rs:10:5: [timeout] replace redact_any_spelling -> "
            "String with String::new()",
        )
        self.assertEqual(self.result(job)["code"], 3)
        self.assertIn(
            "rechecked on this machine on the full suite: 0 caught, 0 untested, 1 timed out, "
            "1 still missed",
            self.out.getvalue(),
        )

    def test_a_code_2_with_no_survivor_and_nothing_rechecked_stays_2(self):
        """Only a recheck that caught every survivor clears cargo-mutants' 2:
        a shard ending 2 with empty survivor lists keeps it."""
        job = self.queue(shards=2)
        self.ended_shard(job, 0, [], 2, vps=False)
        self.ended_shard(job, 1, [], 0, vps=False)
        self.assertEqual(driver.finish(job), self.filed(job))
        self.assertEqual(
            self.result(job),
            {"code": 2, "missed": [], "untested": [], "rechecked": [], "starved": []},
        )

    WINDOWS_EXTRA = "crates/libs/elevation/src/windows.rs:10: [bool] flip to false"

    def test_finish_lists_the_extra_survivors_after_the_cargo_mutants_ones(self):
        """The extra shards' `missed_<crate>.txt` files join the job's
        survivors after the cargo-mutants ones, in shard order; nothing else
        in an extra shard's folder is read (its decoy mutants.out-shaped
        files included)."""
        self.assertTrue(
            any(p.search(self.WINDOWS_EXTRA) for p in mutants.WINDOWS_ONLY_EXTRA)
        )
        # Three shards, the last an extra one.
        job = self.queue(shards=3)
        self.mark_extra(job, 1)
        self.ended_shard(job, 0, ["cargo missed 0"], 2, vps=False)
        self.ended_shard(job, 1, ["cargo missed 1"], 2, vps=False)
        self.ended_extra(job, 2, ["extra missed a"], 2)
        # A decoy: a reader confusing the extra shard for a cargo-mutants one
        # (`missed_lines`, `killed_builds` read `shard-<k>/mutants.out`) would
        # pick it up.
        (job / "shard-2" / "extra_mutants.out" / "missed.txt").write_text(
            "decoy\n", encoding="utf-8"
        )
        calls = []

        def recheck_extra(lines, crate, tree, out=None):
            calls.append((lines, crate, tree, self.locked))
            return {}

        with mock.patch.object(mutants, "recheck_remote_extra", recheck_extra):
            self.assertEqual(driver.finish(job), self.filed(job))
        self.assertEqual(
            calls,
            [(["extra missed a"], "cpk", HEAD_TREE, False)],
            "the extra survivors reach the recheck, which takes the lock itself",
        )
        self.assertEqual(
            self.result(job)["missed"],
            ["cargo missed 0", "cargo missed 1", "extra missed a"],
        )
        self.assertEqual(self.result(job)["untested"], [])

    def test_an_extra_survivor_alone_makes_the_job_s_code_2(self):
        # An extra shard exits 0 with survivors (the pass's 1 is for untested
        # mutants alone), so the survivor itself must make the code 2.
        job = self.queue(shards=2)
        self.mark_extra(job, 1)
        self.ended_shard(job, 0, [], 0, vps=False)
        self.ended_extra(job, 1, ["extra missed a"], 0)
        with mock.patch.object(
            mutants, "recheck_remote_extra", lambda lines, crate, tree, out=None: {}
        ):
            driver.finish(job)
        self.assertEqual(self.result(job)["missed"], ["extra missed a"])
        self.assertEqual(self.result(job)["code"], 2)

    def test_an_extra_pass_s_timeout_ranks_as_a_timeout(self):
        """An extra survivor tagged `[timeout]` stays among the survivors and
        makes the job's code 3, as a cargo-mutants timeout does, beside a
        plain extra survivor or alone."""
        timed_out = "crates/libs/cpk/src/lib.rs:10: [timeout] [literal] in pad: x removed"
        plain = "crates/libs/cpk/src/lib.rs:20: [literal] in pad: y removed"
        for i, lines in enumerate([[timed_out, plain], [timed_out]]):
            with self.subTest(lines=lines):
                job = self.queue(shards=2, stamp=f"20261127T1000{i:02d}")
                self.mark_extra(job, 1)
                self.ended_shard(job, 0, [], 0, vps=False)
                self.ended_extra(job, 1, lines, 0)
                driver.finish(job)
                self.assertEqual(self.result(job)["missed"], lines)
                self.assertEqual(self.result(job)["code"], 3)
                # Each case's job is cpk's, filed in one folder.
                mutants.remove_tree(self.filed(job))

    def test_finish_moves_a_windows_only_extra_survivor_the_recheck_caught(self):
        job = self.queue(shards=2)
        self.mark_extra(job, 1)
        self.ended_shard(job, 0, [], 0, vps=False)
        self.ended_extra(job, 1, [self.WINDOWS_EXTRA, "extra missed elsewhere"], 2)
        calls = []

        def recheck_extra(lines, crate, tree, out=None):
            calls.append((lines, crate, tree, self.locked))
            return {self.WINDOWS_EXTRA: "caught"}

        with mock.patch.object(mutants, "recheck_remote_extra", recheck_extra):
            self.assertEqual(driver.finish(job), self.filed(job))
        self.assertEqual(calls[0][:3], ([self.WINDOWS_EXTRA, "extra missed elsewhere"],
                                        "cpk", HEAD_TREE))
        self.assertFalse(calls[0][3], "the recheck takes the lock itself")
        self.assertEqual(self.result(job)["missed"], ["extra missed elsewhere"])
        self.assertEqual(self.result(job)["rechecked"], [self.WINDOWS_EXTRA])

    def test_an_untested_extra_recheck_mutant_makes_the_job_s_code_1(self):
        """The extra recheck caught X and did not test Y: Y moves from the
        survivors to the untested mutants, Z stays a survivor, and the job
        ends 1."""
        job = self.queue(shards=2)
        self.mark_extra(job, 1)
        self.ended_shard(job, 0, [], 0, vps=False)
        self.ended_extra(job, 1, ["extra x", "extra y", "extra z"], 0)
        with mock.patch.object(
            mutants, "recheck_remote_extra",
            lambda lines, crate, tree, out=None: {
                "extra x": "caught", "extra y": "untested", "extra z": "survivor"
            },
        ):
            driver.finish(job)
        self.assertEqual(self.result(job)["rechecked"], ["extra x"])
        self.assertEqual(self.result(job)["untested"], ["extra y"])
        self.assertEqual(self.result(job)["missed"], ["extra z"])
        self.assertEqual(self.result(job)["code"], 1)

    def test_an_extra_pass_s_untested_lines_are_untested_not_missed(self):
        """An extra shard's survivors file holds a line tagged `[untested]`
        (its build was killed on the VPS) beside a plain survivor: the tagged
        one is untested and never reaches the recheck, and the finish counts
        it as untested."""
        untested = self.WINDOWS_EXTRA.replace(": [bool]", ": [untested] [bool]")
        job = self.queue(shards=2)
        self.mark_extra(job, 1)
        self.ended_shard(job, 0, [], 0, vps=False)
        self.ended_extra(job, 1, [untested, "extra missed a"], 0)
        calls = []

        def recheck_extra(lines, crate, tree, out=None):
            calls.append(lines)
            return {}

        with mock.patch.object(mutants, "recheck_remote_extra", recheck_extra):
            driver.finish(job)
        self.assertEqual(calls, [["extra missed a"]])
        self.assertEqual(self.result(job)["missed"], ["extra missed a"])
        self.assertEqual(self.result(job)["untested"], [untested])
        self.assertEqual(self.result(job)["code"], 1)
        self.assertIn("cpk done, exit 1: 1 missed or timed out, 1 untested", self.out.getvalue())

    def test_an_extra_shard_that_never_finished_its_pass_is_named_untested(self):
        """A diff job's four extra shards, each given exit 0 so that only
        their files can make the job end 1: shard 1 finished its pass with a
        survivor; shard 2 left no `extra_mutants.out`; shard 3 finished it
        with no mutant on the diff's lines in its share, so with no missed
        file, which only a diff job's share can leave; shard 4 left its missed
        file but no `run.json`, as when the pass is stopped after writing the
        one and before the other. Shards 2 and 4 are named untested, shard
        4's lines still filed, and the job ends 1."""
        job = driver.queue("cpk", 5, 0, diff=TWO_CRATES_DIFF, tree=SCRIPTS_TREE)
        self.mark_extra(job, 4)
        self.ended_shard(job, 0, [], 0, vps=False)
        self.ended_extra(job, 1, ["extra missed a"], 0)
        (job / "shard-2.done").write_text("0", encoding="utf-8")
        self.ended_extra(job, 3, None, 0)
        self.ended_extra(job, 4, ["extra missed b"], 0)
        (job / "shard-4" / "extra_mutants.out" / "run.json").unlink()
        result = json.loads((driver.finish(job) / "result.json").read_text(encoding="utf-8"))
        self.assertEqual(result["missed"], ["extra missed a", "extra missed b"])
        self.assertEqual(
            result["untested"],
            ["shard-2: never finished its extra pass", "shard-4: never finished its extra pass"],
        )
        self.assertEqual(result["code"], 1)

    def test_an_extra_recheck_writes_into_the_job_s_folder_not_the_tree_s(self):
        """The finish reruns a Windows-only extra survivor through the real
        `run_crate`, its mutant listing and baseline stubbed: everything it
        writes lands in the job's `recheck-extra/`, and the tree's
        `extra_mutants.out/` is never made."""
        tree_out = self.root / "extra_mutants.out"
        job = self.queue("elevation", shards=2)
        self.mark_extra(job, 1)
        self.ended_shard(job, 0, [], 0, vps=False)
        self.ended_extra(job, 1, [self.WINDOWS_EXTRA], 0)
        with (
            mock.patch.object(driver.extra_mutants, "OUT_DIR", tree_out),
            mock.patch.object(mutants, "rechecks_here", lambda: True),
            mock.patch.object(
                driver.extra_mutants, "crate_dir",
                lambda crate, root: root.resolve() / "crates" / "libs" / crate,
            ),
            mock.patch.object(
                driver.extra_mutants, "listed",
                lambda crate, root, kinds: (Path(f"crates/libs/{crate}"), [], [], 0),
            ),
            mock.patch.object(
                driver.extra_mutants, "baseline_seconds", lambda crate, cwd, jobs: 1.0
            ),
        ):
            driver.finish(job)
        self.assertFalse(tree_out.exists())
        self.assertEqual(
            sorted(p.name for p in (self.filed(job) / "recheck-extra").iterdir()),
            [f"missed_{'_'.join(mutants.EXTRA_KINDS)}.txt", "missed_elevation.txt",
             f"outcomes_{'_'.join(mutants.EXTRA_KINDS)}.tsv", "starved_elevation.txt"],
        )

    def test_the_extra_recheck_s_starved_catches_are_listed_last(self):
        """A Windows-only extra survivor the recheck's rerun caught by a
        test stopped at the time limit is counted as rechecked and joins
        `starved` after the shards' and the cargo-mutants recheck's, its
        test output kept in `recheck-extra/log/<crate>_<index>.log` (`index`
        its place among the mutants the run ran). One
        whose output also names a failed test, or that shows no stopped
        test, lands in `rechecked` alone, its `starved_<crate>.txt` written
        empty. The `recheck-extra/` an earlier finish left is removed first:
        a stale file is not kept, and a rerun that writes nothing (its
        listing raised, the survivors filed untested) leaves none."""
        starved_out = "     TIMEOUT [ 180.035s] (1/1) cpk tests::slow\n"
        failed_out = starved_out + "     FAIL [   3.125s] cpk tests::failed\n"
        # (rerun's test output, a starved catch in a shard and in the
        # cargo-mutants recheck too, a stale `starved_<crate>.txt` and log
        # left over, the mutant listing raising, the expected `starved`
        # list, the mutant a starved catch)
        cases = [
            (starved_out, False, False, False, [self.WINDOWS_EXTRA], True),
            (failed_out, False, False, False, [], False),
            ("     SIGKILL [   4.120s] ( 9/14) cpk tests::killed\n",
             False, False, False, [], False),
            (starved_out, True, False, False,
             ["starved in cpk shard 0", self.WINDOWS_ONLY, self.WINDOWS_EXTRA], True),
            (failed_out, False, True, False, [], False),
            (starved_out, False, True, True, [], False),
        ]
        for i, (test_out, all_starved, stale_file, listed_raises, expected,
                catch) in enumerate(cases):
            with self.subTest(test_out=test_out):
                job = self.queue("elevation", shards=2, stamp=f"20261128T1200{i:02d}")
                self.mark_extra(job, 1)
                if all_starved:
                    self.starved_vps_shard(job, 0, starved_out)
                else:
                    self.ended_shard(job, 0, [], 0, vps=False)
                self.ended_extra(job, 1, [self.WINDOWS_EXTRA], 0)
                if stale_file:
                    recheck_extra = job / "recheck-extra"
                    (recheck_extra / "log").mkdir(parents=True)
                    (recheck_extra / "starved_elevation.txt").write_text(
                        "crates/libs/elevation/src/windows.rs:99: [bool] left over\n",
                        encoding="utf-8",
                    )
                    (recheck_extra / "log" / "elevation_0.log").write_text(
                        "left over\n", encoding="utf-8"
                    )
                extract = self.extract_tree

                def extract_tree(tree, dest):
                    extract(tree, dest)
                    target = dest / "crates/libs/elevation/src/windows.rs"
                    target.parent.mkdir(parents=True, exist_ok=True)
                    target.write_bytes(b"flip to false\n")

                def listed(crate, root, kinds, raises=listed_raises):
                    if raises and crate == "elevation":
                        raise RuntimeError("the lister failed")
                    rows = [["src/windows.rs", "0", "13", "bool", "10", "false",
                             "flip to false"]]
                    return (Path(f"crates/libs/{crate}"),
                            rows if crate == "elevation" else [], [], 0)

                with (
                    mock.patch.object(mutants, "extract_tree", extract_tree),
                    mock.patch.object(
                        driver.extra_mutants, "crate_dir",
                        lambda crate, root: root.resolve() / "crates" / "libs" / crate,
                    ),
                    mock.patch.object(driver.extra_mutants, "listed", listed),
                    mock.patch.object(
                        driver.extra_mutants, "baseline_seconds",
                        lambda crate, cwd, jobs: 1.0,
                    ),
                    mock.patch.object(
                        driver.extra_mutants, "build", lambda crate, cwd, jobs: (0, "")
                    ),
                    mock.patch.object(
                        driver.extra_mutants, "run_tests",
                        lambda crate, cwd, timeout, expression=None, jobs=None:
                            (mutants.TEST_RUN_FAILED, test_out),
                    ),
                    mock.patch.object(mutants, "rechecks_here", lambda: True),
                    mock.patch.object(
                        mutants, "recheck_windows", catching_recheck(starved_out)
                    ),
                    mock.patch.object(driver, "ON_WINDOWS", True),
                ):
                    self.assertEqual(driver.finish(job), self.filed(job))
                result = self.result(job)
                self.assertEqual(result["starved"], expected)
                self.assertEqual(
                    result["rechecked"],
                    ([self.WINDOWS_ONLY] if all_starved else [])
                    + ([] if listed_raises else [self.WINDOWS_EXTRA]),
                )
                if listed_raises:
                    self.assertIn(self.WINDOWS_EXTRA, result["untested"])
                recheck_extra = self.filed(job) / "recheck-extra"
                starved_file = recheck_extra / "starved_elevation.txt"
                if listed_raises:
                    self.assertFalse(starved_file.exists(), "the stale file went with it")
                else:
                    self.assertEqual(
                        starved_file.read_text(encoding="utf-8"),
                        self.WINDOWS_EXTRA + "\n" if catch else "",
                    )
                log = recheck_extra / "log" / "elevation_0.log"
                if catch:
                    self.assertEqual(log.read_text(encoding="utf-8"), test_out)
                else:
                    self.assertFalse(log.exists())

    def two_extra_survivors_rechecked(self, run_tests):
        """An `elevation` job with two extra survivors in Windows-only code,
        finished while the extra recheck's rerun answers `run_tests`. Returns
        (`first`, `second`), the survivors' lines; the filed run's
        `result.json`; and its `recheck-extra/` folder."""
        first = "crates/libs/elevation/src/windows.rs:10: [bool] flip to false"
        second = "crates/libs/elevation/src/windows.rs:11: [bool] flip to true"
        for line in (first, second):
            self.assertTrue(
                any(p.search(line) for p in mutants.WINDOWS_ONLY_EXTRA), line
            )
        source_text = b"flip to false\nflip to true\n"
        self.assertEqual(source_text[0:13], b"flip to false")
        self.assertEqual(source_text[14:26], b"flip to true")
        job = self.queue("elevation", shards=2)
        self.mark_extra(job, 1)
        self.ended_shard(job, 0, [], 0, vps=False)
        self.ended_extra(job, 1, [first, second], 0)
        extract = self.extract_tree

        def extract_tree(tree, dest):
            extract(tree, dest)
            target = dest / "crates/libs/elevation/src/windows.rs"
            target.parent.mkdir(parents=True, exist_ok=True)
            target.write_bytes(source_text)

        def listed(crate, root, kinds):
            rows = [
                ["src/windows.rs", "0", "13", "bool", "10", "false", "flip to false"],
                ["src/windows.rs", "14", "26", "bool", "11", "true", "flip to true"],
            ]
            return (Path(f"crates/libs/{crate}"),
                    rows if crate == "elevation" else [], [], 0)

        with (
            mock.patch.object(mutants, "extract_tree", extract_tree),
            mock.patch.object(
                driver.extra_mutants, "crate_dir",
                lambda crate, root: root.resolve() / "crates" / "libs" / crate,
            ),
            mock.patch.object(driver.extra_mutants, "listed", listed),
            mock.patch.object(
                driver.extra_mutants, "baseline_seconds", lambda crate, cwd, jobs: 1.0
            ),
            mock.patch.object(
                driver.extra_mutants, "build", lambda crate, cwd, jobs: (0, "")
            ),
            mock.patch.object(driver.extra_mutants, "run_tests", run_tests),
            mock.patch.object(mutants, "rechecks_here", lambda: True),
            mock.patch.object(driver, "ON_WINDOWS", True),
        ):
            self.assertEqual(driver.finish(job), self.filed(job))
        return (first, second), self.result(job), self.filed(job) / "recheck-extra"

    def test_each_extra_recheck_starved_catch_keeps_its_own_log(self):
        """Two Windows-only extra survivors of one crate, both caught by a
        test stopped at the time limit: each gets its `log/<crate>_<index>.log`
        (`index` the outcome's index among the mutants the run ran) and its
        line in `starved_<crate>.txt` and `starved`."""
        def run_tests(crate, cwd, timeout, expression=None, jobs=None):
            mutated = (cwd / "crates/libs/elevation/src/windows.rs").read_text(
                encoding="utf-8"
            ).splitlines()[0]
            return mutants.TEST_RUN_FAILED, (
                "     TIMEOUT [ 180.035s] (1/1) elevation tests::slow\n"
                f"{mutated}\n"
            )

        (first, second), result, recheck_extra = self.two_extra_survivors_rechecked(
            run_tests
        )
        self.assertEqual(result["starved"], [first, second])
        self.assertEqual(result["rechecked"], [first, second])
        self.assertEqual(
            (recheck_extra / "starved_elevation.txt").read_text(encoding="utf-8"),
            first + "\n" + second + "\n",
        )
        for index, applied in enumerate(("false", "flip to false")):
            self.assertEqual(
                (recheck_extra / "log" / f"elevation_{index}.log").read_text(
                    encoding="utf-8"
                ),
                "     TIMEOUT [ 180.035s] (1/1) elevation tests::slow\n"
                f"{applied}\n",
            )

    def test_a_starved_catch_s_log_is_named_by_its_index_among_the_mutants_run(self):
        """The listing's first mutant caught normally and its second a starved
        catch: the log is `elevation_1.log`, the outcome's index among the
        mutants the run ran, not the starved list's; `elevation_0.log` does
        not exist."""
        starved_out = "     TIMEOUT [ 180.035s] (1/1) elevation tests::slow\n"

        def run_tests(crate, cwd, timeout, expression=None, jobs=None):
            mutated = (cwd / "crates/libs/elevation/src/windows.rs").read_text(
                encoding="utf-8"
            ).splitlines()[0]
            if mutated == "false":
                return (
                    mutants.TEST_RUN_FAILED,
                    "     FAIL [   3.125s] elevation tests::failed\n",
                )
            return mutants.TEST_RUN_FAILED, f"{starved_out}{mutated}\n"

        (first, second), result, recheck_extra = self.two_extra_survivors_rechecked(
            run_tests
        )
        self.assertEqual(result["starved"], [second])
        self.assertEqual(result["rechecked"], [first, second])
        self.assertEqual(
            (recheck_extra / "log" / "elevation_1.log").read_text(encoding="utf-8"),
            f"{starved_out}flip to false\n",
        )
        self.assertFalse((recheck_extra / "log" / "elevation_0.log").exists())

    def test_a_finish_s_move_denied_once_is_retried(self):
        """A handle on the job's folder (the antivirus) denies its move to
        `mutants.rolling/` once: the move is tried again and the job lands."""
        job = self.queue(shards=1)
        self.ended_shard(job, 0, [], 0, vps=False)
        rename = Path.rename
        denied = []

        def deny_once(path, target):
            if Path(target) == self.filed(job) and not denied:
                denied.append(target)
                raise PermissionError("held by another process")
            return rename(path, target)

        with (
            mock.patch.object(Path, "rename", deny_once),
            mock.patch.object(mutants.time, "sleep", lambda seconds: None),
        ):
            self.assertEqual(driver.finish(job), self.filed(job))
        self.assertEqual(denied, [self.filed(job)])
        self.assertTrue((self.filed(job) / "result.json").exists())

    def test_a_rolling_job_s_finish_files_it_under_its_crate(self):
        """A rolling job ends in `mutants.rolling/<crate>/`, where the triage
        and `mutants-checked` read it: the crate's earlier one set aside as
        `<crate>.old`, and `launched_from.txt` holding the job's commit."""
        filed = mutants_diff.ROLLING / "cpk"
        filed.mkdir(parents=True)
        (filed / "result.json").write_text("earlier\n", encoding="utf-8")
        (filed / "launched_from.txt").write_text("c" * 40 + "\n", encoding="utf-8")
        self.fake_vps()
        job = driver.queue("cpk", 2, 0, rolling=True)
        remote = self.remote_queue() / job.name
        self.ended_shard(job, 0, ["missed in cpk shard 0"], 2, vps=True)
        self.ended_shard(job, 1, [], 0, vps=False)
        moved_under = []
        move_results = mutants.move_results

        def recording(folder, target):
            moved_under.append(self.locked)
            move_results(folder, target)

        with mock.patch.object(mutants, "move_results", recording):
            self.assertEqual(driver.finish(job), filed)
        self.assertEqual(
            moved_under, [mutants.tree_lock_path()] * 2,
            "the earlier folder's move aside and the job's, both under the tree lock",
        )
        self.assertFalse(job.exists())
        self.assertEqual(list(self.driver.glob("done/*")), [])
        self.assertFalse(remote.exists(), "the VPS's copy goes with the finish")
        self.assertEqual(
            sorted(p.name for p in filed.iterdir()),
            ["job.json", "launched_from.txt", "result.json", "sent.json",
             "shard-0", "shard-0.done", "shard-1", "shard-1.done"],
        )
        self.assertEqual(
            json.loads((filed / "result.json").read_text(encoding="utf-8")),
            {
                "code": 2, "missed": ["missed in cpk shard 0"], "untested": [], "rechecked": [],
                "starved": [],
            },
        )
        self.assertEqual(
            (filed / "shard-0" / "mutants.out" / "missed.txt").read_text(encoding="utf-8"),
            "missed in cpk shard 0\n",
        )
        self.assertEqual(
            (filed / "launched_from.txt").read_text(encoding="utf-8"), HEAD_COMMIT + "\n"
        )
        old = mutants_diff.ROLLING / "cpk.old"
        self.assertEqual((old / "result.json").read_text(encoding="utf-8"), "earlier\n")
        self.assertEqual((old / "launched_from.txt").read_text(encoding="utf-8"), "c" * 40 + "\n")
        self.assertIn(str(filed), self.out.getvalue().splitlines()[-1])

    def test_a_finish_takes_the_tree_lock_with_the_mutation_run_lock_released(self):
        """A whole-crate finish with a recheck takes the mutation run lock for the
        rerun, then the tree lock to file the job, never one under the
        other."""
        job = self.queue(shards=1)
        self.ended_shard(job, 0, [self.WINDOWS_ONLY], 2, vps=True)
        with (
            mock.patch.object(
                mutants, "recheck_windows", lambda missed, crate, tree, out=None: {}
            ),
            mock.patch.object(driver, "ON_WINDOWS", True),
        ):
            self.assertEqual(driver.finish(job), self.filed(job))
        self.assertEqual(self.takes, [(True, set()), (mutants.tree_lock_path(), set())])

    def test_a_whole_crate_job_that_is_not_rolling_is_filed_as_a_rolling_one_is(self):
        """A job `just mutants <crate>` queues is no rolling job, and ends in
        `mutants.rolling/<crate>/` all the same: the crate's earlier one set
        aside as `<crate>.old`, `launched_from.txt` holding the job's commit,
        and nothing in `done/`."""
        filed = mutants_diff.ROLLING / "cpk"
        filed.mkdir(parents=True)
        (filed / "launched_from.txt").write_text("c" * 40 + "\n", encoding="utf-8")
        job = driver.queue("cpk", 2, extra=0)
        self.assertNotIn("rolling", driver.read_job(job))
        self.ended_shard(job, 0, ["missed in cpk shard 0"], 2, vps=False)
        self.ended_shard(job, 1, [], 0, vps=False)
        self.assertEqual(driver.finish(job), filed)
        self.assertFalse(job.exists())
        self.assertEqual(list(self.driver.glob("done/*")), [])
        self.assertEqual(
            json.loads((filed / "result.json").read_text(encoding="utf-8"))["missed"],
            ["missed in cpk shard 0"],
        )
        self.assertEqual(
            (filed / "launched_from.txt").read_text(encoding="utf-8"), HEAD_COMMIT + "\n"
        )
        self.assertEqual(
            (mutants_diff.ROLLING / "cpk.old" / "launched_from.txt").read_text(encoding="utf-8"),
            "c" * 40 + "\n",
        )

    def test_a_diff_job_s_finish_files_it_in_done(self):
        """`done/` keeps the diff jobs, which their diff command moves on;
        `mutants.rolling/` is left alone."""
        with mock.patch.object(
            mutants, "list_mutants", lambda selection, config, source: [{"name": "a"}]
        ):
            job = driver.queue("cpk", diff=TWO_CRATES_DIFF, tree=SCRIPTS_TREE)
        self.ended_shard(job, 0, ["missed in cpk shard 0"], 2, vps=False)
        self.assertEqual(driver.finish(job), self.driver / "done" / job.name)
        self.assertTrue((self.driver / "done" / job.name / "result.json").exists())
        self.assertFalse(mutants_diff.ROLLING.exists())

    def test_the_vps_lane_runs_a_job_s_shards_and_finishes_nothing(self):
        job = self.queue(shards=2)
        self.codes[("cpk", 1)] = 2
        self.vps_lane()
        sized = []
        sized_config = mutants.sized_config

        def sizing(cpus, *, source):
            sized.append(source)
            return sized_config(cpus, source=source)

        with mock.patch.object(mutants, "sized_config", sizing):
            self.assertEqual(driver.run(once=True), 0)
        self.assertEqual([unit[0] for unit in self.units], ["map.sh", "shard-0.sh", "shard-1.sh"])
        self.assertEqual([shard_of(args) for args in self.calls], ["0/2", "1/2"])
        self.assertNotIn("--baseline", self.calls[0])
        self.assertEqual(option(self.calls[1], "--baseline"), "skip")
        self.assertEqual(option(self.calls[1], "--timeout"), "200")
        self.assertTrue((job / "baseline-vps.json").exists())
        self.assertEqual(
            [(job / f"shard-{k}.done").read_text(encoding="utf-8") for k in range(2)], ["0", "2"]
        )
        self.assertEqual(list(job.glob("shard-*.vps")), [])
        self.assertTrue(job.exists(), "the job stays queued: this PC finishes it")
        self.assertFalse(self.filed(job).exists())
        self.assertEqual(sized, [job / "source"], "the job's config is written once")
        self.assertEqual(
            (job / "mutants-vps.toml").read_text(encoding="utf-8"),
            sized_config(os.cpu_count() or 2, source=job / "source"),
        )
        self.assertEqual(self.costed, [], "another machine's timings are not folded in")

    def test_the_vps_lane_runs_a_job_s_extra_shards_through_their_own_script(self):
        job, remote = self.sent_job(shards=2, extra=2)
        self.vps_fakes()
        with (
            mock.patch.object(driver, "DRIVER", self.home / "studio-driver"),
            mock.patch.object(driver, "LANE", "vps"),
        ):
            self.assertEqual(driver.run(once=True), 0)
        self.assertEqual(
            [unit[0] for unit in self.units],
            ["map.sh", "shard-0.sh", "shard-1.sh", "shard-2.sh", "shard-3.sh"],
        )
        # cargo-mutants' `--shard` divides by the cargo-mutants count alone.
        self.assertEqual([shard_of(args) for args in self.calls], ["0/2", "1/2"])
        out = self.out.getvalue()
        self.assertIn("shard 1 of 2: cargo-mutants mutants", out)
        self.assertIn("extra shard 1 of 2", out)
        for k in range(4):
            self.assertEqual((remote / f"shard-{k}.done").read_text(encoding="utf-8"), "0")
        for k in (2, 3):
            shard = remote / f"shard-{k}"
            self.assertTrue((shard / "extra_mutants.out" / "missed_cpk.txt").is_file())
            self.assertFalse((shard / "mutants.out").exists())
        self.assertTrue(job.exists(), "this PC finishes the job")

    def test_a_vps_extra_shard_records_no_baseline(self):
        """The lane's baseline comes from a cargo-mutants shard's
        `mutants.out/outcomes.json`, which an extra shard never writes, so
        its run records none."""
        job, remote = self.sent_job(shards=1, extra=1)
        self.vps_fakes()
        with (
            mock.patch.object(driver, "DRIVER", self.home / "studio-driver"),
            mock.patch.object(driver, "LANE", "vps"),
        ):
            self.assertEqual(driver.claim(), (remote, 0))
            self.assertEqual(driver.claim(), (remote, 1))
            driver.run_shard(remote, 1)
        self.assertTrue((remote / "shard-1.done").exists())
        self.assertTrue((remote / "shard-1" / "extra_mutants.out" /
                         "missed_cpk.txt").is_file())
        self.assertFalse((remote / "baseline-vps.json").exists())

    def test_a_job_finished_on_the_vps_lane_s_start_is_left_for_this_pc(self):
        job = self.queue(shards=1)
        (job / "shard-0.todo").unlink()
        (job / "shard-0.done").write_text("0", encoding="utf-8")
        self.vps_lane()
        self.assertEqual(driver.run(once=True), 0)
        self.assertTrue(job.exists())

    def stand_in(self, job: Path) -> str:
        """The words a VPS shard script puts before `nice` when `job` has a selection."""
        source = job / "source"
        return (
            f"CARGO={shlex.quote(str(source / 'scripts' / 'mutation' / 'select_tests.py'))} "
            "UTW_REAL_CARGO=$(command -v cargo) "
            f"UTW_MUTANTS_SOURCE={shlex.quote(str(source))} "
            f"UTW_MUTANTS_SELECTION={shlex.quote(str(job / 'selection.json'))} "
        )

    def assert_full_suite(self, job: Path, reason: str) -> None:
        """`job`'s map ran once, before its two shards, and failed for
        `reason`, printed once: both shards run with no stand-in for cargo."""
        self.assertEqual([unit[0] for unit in self.units], ["map.sh", "shard-0.sh", "shard-1.sh"])
        for name, text, _ in self.units[1:]:
            self.assertNotIn("CARGO=", text, name)
            self.assertNotIn("UTW_", text, name)
        self.assertFalse((job / "selection.json").exists())
        out = self.out.getvalue()
        self.assertEqual(out.count("coverage map failed"), 1, out)
        self.assertIn(f"driver: {job.name} coverage map failed ({reason}): its shards run the "
                      f"full suite, log {job / 'map.log'}\n", out)
        self.assertEqual(
            [(job / f"shard-{k}.done").read_text(encoding="utf-8") for k in range(2)], ["0", "0"]
        )

    def test_the_vps_lane_builds_a_job_s_map_once_and_its_shards_select_their_tests(self):
        job = self.queue(shards=2)
        self.vps_lane()
        self.assertEqual(driver.run(once=True), 0)
        self.assertEqual([unit[0] for unit in self.units], ["map.sh", "shard-0.sh", "shard-1.sh"])
        for name, text, _ in self.units[1:]:
            self.assertTrue(
                cargo_line(text).startswith(
                    f". ~/.cargo/env && {self.stand_in(job)}"
                    "nice -n 19 ionice -c3 cargo-mutants mutants "
                ),
                cargo_line(text),
            )
        script = (job / "map.sh").read_bytes()
        self.assertNotIn(b"\r", script)
        lines = script.decode("utf-8").splitlines()
        self.assertEqual(lines[1], f"exec > {shlex.quote(str(job / 'map.log'))} 2>&1")
        self.assertIn(f"export TMPDIR={shlex.quote(str(self.driver / 'tmp'))}", lines)
        self.assertIn(f"--data={mutants.REMOTE_TEST_MEMORY} --", script.decode("utf-8"))
        listing = shlex.split(cargo_line(script.decode("utf-8")))
        self.assertEqual(listing[:5], [".", "~/.cargo/env", "&&", "cargo-mutants", "mutants"])
        self.assertEqual(option(listing, "-p"), "cpk")
        self.assertNotIn("--shard", listing)
        self.assertEqual(option(listing, "--config"), str(job / "mutants-vps.toml"))
        self.assertEqual(option(listing, "--dir"), str(job / "source"))
        self.assertIn("--list", listing)
        self.assertIn("--json", listing)
        self.assertEqual(listing[-2:], [">", str(job / "mutants.json")])
        (mapped,) = [i for i, line in enumerate(lines) if "coverage_map.py" in line]
        self.assertEqual(
            shlex.split(lines[mapped]),
            ["nice", "-n", "19", "ionice", "-c3", "python3", "scripts/mutation/coverage_map.py",
             "cpk", str(job / "selection.json"), "--mutants", str(job / "mutants.json")],
        )
        self.assertGreater(lines.index("rm -rf target/llvm-cov-target"), mapped)
        self.assertEqual(lines[-1], f'echo "$code" > {shlex.quote(str(job / "map-exit"))}')

    def test_the_map_script_covers_the_extra_kinds_for_a_job_with_extra_shards(self):
        """`--extra` makes the map list the extra kinds' mutants too, so the
        job's extra shards get the selection like its cargo-mutants ones."""
        self.fake_vps()
        job = self.queue(shards=1, extra=1)
        script = driver.map_script(job, self.driver / "tmp").decode("utf-8")
        mapped = next(line for line in script.splitlines() if "coverage_map.py" in line)
        self.assertIn("--extra", shlex.split(mapped))
        plain = self.queue("fpk", shards=1)
        self.assertNotIn(
            "--extra",
            driver.map_script(plain, self.driver / "tmp").decode("utf-8"),
        )

    def stub_home(self, name: str, programs: dict[str, str]) -> Path:
        """A home, `self.root / name`, for a VPS unit script run in bash: its
        `.cargo/env` puts `bin/` first on PATH, where each of `programs` (name
        to bash body) is a program, beside a `nice` and an `ionice` that run
        their command."""
        if BASH is None:
            self.skipTest("no bash to run a unit script (Git Bash on Windows)")
        home = self.root / name
        stubs = home / "bin"
        stubs.mkdir(parents=True)
        (home / ".cargo").mkdir()
        (home / ".cargo" / "env").write_bytes(f'export PATH="{stubs.as_posix()}:$PATH"\n'.encode())
        programs = {**programs, "nice": 'shift 2; exec "$@"', "ionice": 'shift; exec "$@"'}
        for program, body in programs.items():
            (stubs / program).write_bytes(f"#!/bin/bash\n{body}\n".encode())
            (stubs / program).chmod(0o755)
        return home

    def run_in_bash(self, script: Path, home: Path) -> None:
        """Run the unit script `script` of a job as its unit would, from the
        job's source, with `home` (`stub_home`) as its home."""
        subprocess.run(
            [BASH, str(script)], cwd=script.parent / "source",
            env={**os.environ, "HOME": home.as_posix()}, check=True,
        )

    def run_map_script(
        self, crate: str, listing_code: int, map_code: int
    ) -> tuple[str, list[str]]:
        """Run the `map.sh` of a job of `crate` in bash, with cargo-mutants exiting
        `listing_code`, `coverage_map.py` `map_code`, and `nice` and `ionice`
        passing their command through. Returns its `map-exit` and the
        arguments `python3` was called with; checks the build is removed."""
        job = self.queue(crate, shards=1)
        home = self.stub_home(f"map-home-{crate}", {
            "cargo-mutants": f"echo '[]'; exit {listing_code}",
            "python3": f'echo "$*" >> "$HOME/python3.calls"; exit {map_code}',
        })
        (job / "source" / "target" / "llvm-cov-target").mkdir(parents=True)
        (job / "map.sh").write_bytes(driver.map_script(job, self.root / "map-tmp"))
        self.run_in_bash(job / "map.sh", home)
        self.assertFalse((job / "source" / "target" / "llvm-cov-target").exists())
        calls = home / "python3.calls"
        called = calls.read_text(encoding="utf-8").splitlines() if calls.exists() else []
        return (job / "map-exit").read_text(encoding="utf-8").strip(), called

    def test_the_map_script_s_exit_is_the_listing_s_when_it_failed_else_the_map_s(self):
        self.assertEqual(self.run_map_script("cpk", 0, 0)[0], "0")
        exit_code, called = self.run_map_script("fpk", 0, 1)
        self.assertEqual(exit_code, "1")
        self.assertEqual(len(called), 1)
        self.assertTrue(called[0].startswith("scripts/mutation/coverage_map.py fpk "), called)
        self.assertEqual(
            self.run_map_script("ftex", 3, 1), ("3", []), "no map after a failed listing"
        )

    def test_a_shard_s_and_an_extra_shard_s_scripts_record_their_command_s_code(self):
        """Run in bash, each script's `exit` starts with its command's code,
        and the command sees the test runner and the tmp as bash expands them;
        the extra pass's output is moved into its shard."""
        tmp = self.root / "unit-tmp"
        seen = 'printf "%s\\n" "$CARGO_TARGET_X86_64_UNKNOWN_LINUX_GNU_RUNNER" "$TMPDIR" > "$HOME/seen"'
        job = self.queue(shards=2)
        self.mark_extra(job, 1)
        for k, program, body, code in [
            (0, "cargo-mutants", seen, 3),
            (1, "python3", f"{seen}; mkdir extra_mutants.out", 2),
        ]:
            home = self.stub_home(f"unit-home-{k}", {program: f"{body}; exit {code}"})
            (job / f"shard-{k}").mkdir()
            script = job / f"shard-{k}.sh"
            if k == 0:
                script.write_bytes(driver.shard_script(job, 0, ["-p", "cpk"], tmp))
            else:
                script.write_bytes(driver.extra_script(job, 1, tmp))
            self.run_in_bash(script, home)
            exit_line = (job / f"shard-{k}" / "exit").read_text(encoding="utf-8")
            self.assertEqual(exit_line.split()[0], str(code), program)
            self.assertEqual(
                (home / "seen").read_text(encoding="utf-8").splitlines(),
                [f"prlimit --data={mutants.REMOTE_TEST_MEMORY} --", str(tmp)],
                program,
            )
        self.assertTrue((job / "shard-1" / "extra_mutants.out").is_dir())

    def test_a_failed_coverage_map_leaves_its_shards_the_full_suite(self):
        job = self.queue(shards=2)
        self.vps_lane()
        self.map_outcome = "failed"
        self.assertEqual(driver.run(once=True), 0)
        self.assert_full_suite(job, "exit 1")
        self.assertEqual((job / "map-exit").read_text(encoding="utf-8"), "1\n")

    def test_a_killed_coverage_map_is_marked_killed_and_leaves_its_shards_the_full_suite(self):
        job = self.queue(shards=2)
        self.vps_lane()
        self.map_outcome = "killed"
        # Killed before its script removed the instrumented build.
        build = job / "source" / "target" / "llvm-cov-target"
        (build / "debug").mkdir(parents=True)
        self.assertEqual(driver.run(once=True), 0)
        self.assert_full_suite(job, "killed")
        self.assertEqual((job / "map-exit").read_text(encoding="utf-8"), "killed")
        self.assertFalse(build.exists())

    def test_a_map_unit_that_never_started_ends_the_driver_and_marks_nothing_done(self):
        job = self.queue(shards=2)
        self.vps_lane()
        self.map_outcome = "unstarted"
        with self.assertRaisesRegex(RuntimeError, "did not start .*map.sh"):
            driver.run(once=True)
        self.assertEqual([unit[0] for unit in self.units], ["map.sh"])
        self.assertEqual(list(job.glob("shard-*.done")), [])
        self.assertFalse((job / "map-exit").exists(), "the next start builds the map again")
        self.assertTrue((job / "shard-0.vps").exists(), "the next start puts it back")

    def test_the_vps_lane_s_recover_removes_a_half_built_map_and_keeps_a_finished_one(self):
        half = self.queue("cpk", shards=1)
        built = self.queue("fpk", shards=1)
        self.vps_lane()
        files = ["map.log", "mutants.json", "selection.json"]
        for job in (half, built):
            for name in files:
                (job / name).write_text("", encoding="utf-8")
        (built / "map-exit").write_text("0\n", encoding="utf-8")
        build = half / "source" / "target" / "llvm-cov-target"
        (build / "debug").mkdir(parents=True)
        driver.recover()
        self.assertEqual([name for name in [*files, "map-exit"] if (half / name).exists()], [])
        self.assertFalse(build.exists(), "the half-built map's instrumented build goes too")
        self.assertEqual([name for name in [*files, "map-exit"] if (built / name).exists()],
                         [*files, "map-exit"])
        self.assertTrue((half / "shard-0.todo").exists())

    def test_this_pc_s_lane_runs_no_coverage_map_for_a_sent_job(self):
        job, _ = self.sent_job(shards=1)
        self.vps_fakes()
        self.assertEqual(driver.run(once=True), 0)
        self.assertEqual(self.units, [], "no unit started here")
        self.assertEqual(
            self.calls,
            [["-p", "cpk", "--shard", "0/1", "--sharding", "round-robin",
              "--output", str(job / "shard-0")]],
        )
        self.assertEqual(self.selections, [None], "no map reached this PC")
        self.assertEqual(list(self.filed(job).glob("map*")), [])
        self.assertFalse((self.filed(job) / "selection.json").exists())

    def assert_memory_copies(self, script: str, shard: Path) -> None:
        """`script` copies its unit cgroup's memory figures into `shard` under
        the names `fetch_shard` takes and a whole run keeps."""
        folder = shlex.quote(str(shard))
        self.assertIn(f'cp "$cgroup/memory.peak" {folder}/memory_peak\n', script)
        self.assertIn(f'cp "$cgroup/memory.events" {folder}/memory_events\n', script)

    def test_the_vps_lane_s_shard_script(self):
        job = self.queue(shards=1)
        self.vps_lane()
        driver.run(once=True)
        script = (job / "shard-0.sh").read_bytes()
        self.assertNotIn(b"\r", script)
        lines = script.decode("utf-8").splitlines()
        command = shlex.split(cargo_line(script.decode("utf-8")))
        self.assertEqual(option(command, "--output"), str(job / "shard-0"))
        self.assertEqual(option(command, "--config"), str(job / "mutants-vps.toml"))
        self.assertEqual(option(command, "--dir"), str(job / "source"))
        self.assertEqual(option(command, "--jobs"), str(mutants.JOBS))
        # The build cap: the constant when set, else the host's CPU count, else 2.
        for tasks, cpus, expected in [(5, 7, "5"), (None, 7, "7"), (None, None, "2")]:
            with (
                mock.patch.object(mutants, "REMOTE_JOBSERVER_TASKS", tasks),
                mock.patch.object(driver.os, "cpu_count", lambda: cpus),
            ):
                written = driver.shard_script(job, 0, ["-p", "cpk"], self.driver / "tmp")
            self.assertEqual(
                option(shlex.split(cargo_line(written.decode("utf-8"))), "--jobserver-tasks"),
                expected,
            )
        cargo = command.index("cargo-mutants")
        self.assertEqual(command[cargo - 5:cargo + 2],
                         ["nice", "-n", "19", "ionice", "-c3", "cargo-mutants", "mutants"])
        self.assertIn(f"export TMPDIR={shlex.quote(str(self.driver / 'tmp'))}", lines)
        self.assertIn(f"exec > {shlex.quote(str(job / 'shard-0' / 'log'))} 2>&1", lines)
        self.assertIn(f"--data={mutants.REMOTE_TEST_MEMORY} --", script.decode("utf-8"))
        self.assert_memory_copies(script.decode("utf-8"), job / "shard-0")
        self.assertEqual(
            lines[-1],
            f'echo "$code $(( $(date +%s) - start ))" > {shlex.quote(str(job / "shard-0" / "exit"))}',
        )
        # The stand-in is set when the script is written with a selection, and only then.
        args = ["-p", "cpk", "--shard", "0/1"]
        with_selection = driver.shard_script(job, 0, args, self.driver / "tmp").decode("utf-8")
        (job / "selection.json").unlink()
        without = driver.shard_script(job, 0, args, self.driver / "tmp").decode("utf-8")
        self.assertNotIn("CARGO=", without)
        self.assertNotIn("UTW_", without)
        self.assertTrue(cargo_line(without).startswith(
            ". ~/.cargo/env && nice -n 19 ionice -c3 cargo-mutants mutants -p cpk "
        ))
        self.assertEqual(
            with_selection,
            without.replace(". ~/.cargo/env && ", f". ~/.cargo/env && {self.stand_in(job)}"),
        )
        # `--no-tests=pass` is this PC's alone: a VPS filter that matches
        # nothing is a selection or wiring fault, which the flag would hide.
        self.assertNotIn("UTW_MUTANTS_NO_TESTS_PASS", with_selection)

    def test_the_vps_lane_s_extra_script(self):
        """An extra shard's script runs `--remote-extra` on the job's source
        with the shard's own (j, m) of the extra count: `rm` of the pass's
        output before it, its move into `shard-<k>/` after, `exit` last;
        `--selection` names `selection.json` only when the map left one."""
        job, _ = self.sent_job(shards=2, extra=2)
        shard = job / "shard-3"
        script = driver.extra_script(job, 3, self.driver / "tmp")
        self.assertNotIn(b"\r", script)
        lines = script.decode("utf-8").splitlines()
        self.assertEqual(lines[1], f"exec > {shlex.quote(str(shard / 'log'))} 2>&1")
        rm = lines.index("rm -rf extra_mutants.out")
        run = next(i for i, line in enumerate(lines) if "--remote-extra" in line)
        self.assertLess(rm, run)
        command = shlex.split(lines[run])
        self.assertEqual(option(command, "--shard"), "1/2")
        self.assertEqual(option(command, "--source"), str(job / "source"))
        self.assertIsNone(option(command, "--selection"))
        self.assertIn(f"export TMPDIR={shlex.quote(str(self.driver / 'tmp'))}", lines)
        self.assertIn(f"--data={mutants.REMOTE_TEST_MEMORY} --", script.decode("utf-8"))
        moved = next(
            i for i, line in enumerate(lines) if line.startswith("mv extra_mutants.out")
        )
        self.assertGreater(moved, run)
        self.assert_memory_copies(script.decode("utf-8"), shard)
        self.assertEqual(
            lines[-1],
            f'echo "$code $(( $(date +%s) - start ))" > '
            f'{shlex.quote(str(shard / "exit"))}',
        )
        (job / "selection.json").write_text('{"mutants": []}\n', encoding="utf-8")
        lines = driver.extra_script(job, 3, self.driver / "tmp").decode("utf-8").splitlines()
        command = shlex.split(next(
            line for line in lines if "--remote-extra" in line
        ))
        self.assertEqual(option(command, "--selection"), str(job / "selection.json"))

    def test_a_diff_job_s_diff_reaches_its_shards_its_map_and_its_extra_pass(self):
        """`--in-diff <job>/in.diff` on this PC's shard and in the map's
        listing, `--diff <job>/in.diff` on the extra pass, each for the diff
        job alone: the whole-crate job beside it gets neither."""
        diffed = driver.queue("cpk", 1, 0, diff=TWO_CRATES_DIFF, tree=HEAD_TREE)
        whole = self.queue("fpk", 1)
        tmp = self.driver / "tmp"
        for job, expected in ((diffed, str(diffed / "in.diff")), (whole, None)):
            listing = shlex.split(cargo_line(driver.map_script(job, tmp).decode("utf-8")))
            self.assertEqual(option(listing, "--in-diff"), expected, job.name)
            extra = shlex.split(next(
                line for line in driver.extra_script(job, 1, tmp).decode("utf-8").splitlines()
                if "--remote-extra" in line
            ))
            self.assertEqual(option(extra, "--diff"), expected, job.name)
        self.assertEqual(driver.run(once=True), 0)
        self.assertEqual(
            {option(args, "-p"): option(args, "--in-diff") for args in self.calls},
            {"cpk": str(diffed / "in.diff"), "fpk": None},
        )

    def test_a_shard_with_no_exit_file_is_done_with_code_1(self):
        job = self.queue(shards=2)
        self.vps_lane()
        self.killed.add(0)
        driver.run(once=True)
        self.assertEqual(
            [(job / f"shard-{k}.done").read_text(encoding="utf-8") for k in range(2)], ["1", "0"]
        )
        self.assertIn("shard 1 was killed before it ended: untested", self.out.getvalue())

    def test_a_shard_unit_that_never_started_ends_the_driver_and_marks_nothing_done(self):
        job = self.queue(shards=2)
        self.vps_lane()
        self.unstarted.add(0)
        with self.assertRaisesRegex(RuntimeError, "did not start"):
            driver.run(once=True)
        self.assertEqual(list(job.glob("shard-*.done")), [])
        self.assertTrue((job / "shard-0.vps").exists(), "the next start puts it back")

    def assert_waits(self, job: Path, sleep=None) -> None:
        """Run the lane until its second sleep, and check it claimed nothing."""
        sleeps = []

        def stop_at_second(seconds):
            sleeps.append(seconds)
            if sleep is not None:
                sleep(len(sleeps))
            if len(sleeps) == 2:
                raise Stop

        with mock.patch.object(driver.time, "sleep", stop_at_second), self.assertRaises(Stop):
            driver.run(once=True)
        self.assertEqual(self.units, [])
        self.assertEqual(sorted(p.name for p in job.glob("shard-*")), ["shard-0.todo"])

    def test_the_vps_lane_waits_under_its_hold(self):
        job = self.queue(shards=1)
        self.vps_lane()
        (self.driver / "hold-vps").write_text("", encoding="utf-8")
        self.assert_waits(job)
        self.assertEqual(self.out.getvalue().count("hold-vps"), 1)

    def test_the_vps_lane_waits_for_the_gates_unit_and_says_it_once(self):
        job = self.queue(shards=1)
        self.vps_lane()
        self.active = {mutants.GATES_UNIT}
        self.assert_waits(job)
        self.assertEqual(self.out.getvalue().count(f"{mutants.GATES_UNIT} is running"), 1)

    def test_the_vps_lane_waits_while_its_disk_is_below_the_floor(self):
        job = self.queue(shards=1)
        self.vps_lane()
        self.free = mutants.REMOTE_FREE_FLOOR - 1
        self.assert_waits(job)
        self.assertEqual(self.out.getvalue().count("free on the disk"), 1)

    def test_the_vps_lane_claims_with_nothing_in_its_way(self):
        job = self.queue(shards=1)
        self.vps_lane()
        self.active = {"fluxer"}
        self.free = mutants.REMOTE_FREE_FLOOR
        self.assertEqual(driver.run(once=True), 0)
        self.assertEqual([unit[0] for unit in self.units], ["map.sh", "shard-0.sh"])
        self.assertTrue((job / "shard-0.done").exists())

    def test_this_pc_s_lane_asks_neither_systemd_nor_the_disk(self):
        self.queue(shards=1)
        self.vps_fakes()

        def asked(*args):
            self.fail("this PC's lane asked the VPS lane's question")

        with (
            mock.patch.object(driver, "unit_active", asked),
            mock.patch.object(driver.shutil, "disk_usage", asked),
        ):
            self.assertEqual(driver.run(once=True), 0)
        self.assertEqual(len(self.calls), 1)
        self.assertEqual(self.units, [])

    def test_the_vps_lane_s_recover_stops_a_running_shard_unit_first(self):
        job = self.queue(shards=2)
        self.vps_lane()
        (job / "shard-0.todo").rename(job / "shard-0.vps")
        (job / "shard-0" / "mutants.out").mkdir(parents=True)
        self.active = {driver.SHARD_UNIT}
        partial_at_stop = []
        sudo = self.sudo

        def recorded(*args):
            partial_at_stop.append((job / "shard-0").exists())
            return sudo(*args)

        with mock.patch.object(driver, "sudo", recorded):
            driver.recover()
        self.assertEqual(self.sudo_calls, [("systemctl", "stop", driver.SHARD_UNIT)])
        self.assertEqual(partial_at_stop, [True], "stopped before its results are removed")
        self.assertEqual(sorted(p.name for p in job.glob("shard-*")),
                         ["shard-0.todo", "shard-1.todo"])
        driver.recover()
        self.assertEqual(len(self.sudo_calls), 1, "no unit running: no stop")

    def test_the_vps_lane_empties_its_tmp_before_a_shard(self):
        """The shard is run directly, with no lane start (`recover`) to empty
        the folder first."""
        self.queue(shards=1)
        self.vps_lane()
        job, k = driver.claim()
        (self.driver / "tmp" / "left" / "deep").mkdir(parents=True)
        (self.driver / "tmp" / "left" / "deep" / "file").write_text("", encoding="utf-8")
        (self.driver / "tmp" / "stray.txt").write_text("", encoding="utf-8")
        args = [
            *driver.mutant_args(job, driver.read_job(job)), "--shard", f"{k}/1",
            "--sharding", "round-robin", "--output", str(job / f"shard-{k}"),
        ]
        self.assertEqual(driver.run_vps_shard(job, k, args), 0)
        self.assertEqual(
            [(unit[0], unit[2]) for unit in self.units], [("map.sh", []), ("shard-0.sh", [])],
            "the map's unit, then the shard's",
        )

    def test_the_vps_lane_empties_its_tmp_after_a_shard(self):
        self.queue(shards=1)
        self.vps_lane()
        run_unit = self.run_unit

        def leaves_scratch(script, memory_max):
            run_unit(script, memory_max)
            (self.driver / "tmp" / f"{script.stem}-left").mkdir()

        with mock.patch.object(driver, "run_unit", leaves_scratch):
            self.assertEqual(driver.run(once=True), 0)
        self.assertEqual(list((self.driver / "tmp").iterdir()), [])
        # The map's unit runs tests in the tmp too: its scratch is gone when
        # the shard's unit starts.
        self.assertEqual(
            [(unit[0], unit[2]) for unit in self.units], [("map.sh", []), ("shard-0.sh", [])]
        )

    def test_the_vps_lane_s_leftovers_in_its_tmp_do_not_keep_it_under_its_floor(self):
        """The disk is under the floor while the tmp holds anything: the
        lane's start empties it, and the lane claims its shard."""
        job = self.queue(shards=1)
        self.vps_lane()
        tmp = self.driver / "tmp"
        (tmp / "left").mkdir(parents=True)
        (tmp / "left" / "file").write_text("", encoding="utf-8")

        def disk_usage(path):
            held = tmp.exists() and any(tmp.iterdir())
            return types.SimpleNamespace(free=mutants.REMOTE_FREE_FLOOR - (1 if held else 0))

        with mock.patch.object(driver.shutil, "disk_usage", disk_usage):
            self.assertEqual(driver.run(once=True), 0)
        self.assertTrue((job / "shard-0.done").exists())

    def assert_the_start_removes_a_day_old_tmp_job(self) -> None:
        """The lane's start (`run --once`) with two `.tmp` jobs in the queue,
        one past `STALE_SEND_SECONDS`, the other fresh: only the fresh one is
        left."""
        queue = self.driver / "queue"
        old, fresh = queue / "20261125T100000-cpk.tmp", queue / "20261127T100000-fpk.tmp"
        for building in (old, fresh):
            (building / "source").mkdir(parents=True)
        now = time.time()
        os.utime(old, (now - driver.STALE_SEND_SECONDS - 3600,) * 2)
        # An hour short of the bound: only the past-due one is removed.
        os.utime(fresh, (now - driver.STALE_SEND_SECONDS + 3600,) * 2)
        self.assertEqual(driver.run(once=True), 0)
        self.assertEqual([p.name for p in queue.iterdir()], [fresh.name])

    def test_the_vps_lane_s_recover_removes_a_send_left_unfinished_for_a_day(self):
        self.vps_lane()
        self.assert_the_start_removes_a_day_old_tmp_job()

    def test_this_pc_s_lane_removes_a_queue_cut_off_a_day_ago(self):
        self.assert_the_start_removes_a_day_old_tmp_job()

    def stamped(self, age: float, crate: str) -> str:
        """A job name queued `age` seconds ago, as `driver.queue` names one."""
        return f"{time.strftime('%Y%m%dT%H%M%S', time.gmtime(time.time() - age))}-{crate}"

    def test_this_pc_s_start_removes_the_vps_jobs_no_job_here_will_fetch(self):
        """The VPS's queue holds a job an hour past `STALE_SEND_SECONDS` old
        with no folder here, and one as old whose folder here has no
        `sent.json` (the send's last reply was lost): both are removed. Kept
        are a job an hour short of that age, which may be one being queued
        now; a job whose folder here holds `sent.json`, however old; a send
        in progress (`.tmp`), the VPS lane's to remove; and a name with no
        stamp."""
        self.fake_vps()
        old, young = driver.STALE_SEND_SECONDS + 3600, driver.STALE_SEND_SECONDS - 3600
        orphan, lost_reply = self.stamped(old, "cpk"), self.stamped(old, "fpk")
        kept = [
            self.stamped(young, "fpc"), self.stamped(10 * old, "pes_model"),
            self.stamped(old, "vtree") + ".tmp", "lost+found",
        ]
        for name in [orphan, lost_reply, *kept]:
            (self.remote_queue() / name).mkdir(parents=True)
            (self.remote_queue() / name / "shard-0.todo").touch()
        (self.driver / "queue" / lost_reply).mkdir(parents=True)
        (self.driver / "queue" / kept[1]).mkdir(parents=True)
        (self.driver / "queue" / kept[1] / "sent.json").write_text(
            json.dumps({"host": "bonfire"}), encoding="utf-8"
        )
        driver.recover()
        self.assertEqual(sorted(p.name for p in self.remote_queue().iterdir()), sorted(kept))
        self.assertEqual(
            [line for line in self.out.getvalue().splitlines() if "removed" in line],
            [f"driver: removed {name} on bonfire: no job here will fetch it"
             for name in sorted([orphan, lost_reply])],
        )
        # Only the VPS's copies go: this PC still runs the unsent job, and
        # fetches and finishes the sent one.
        self.assertEqual(sorted(p.name for p in (self.driver / "queue").iterdir()),
                         sorted([lost_reply, kept[1]]))
        self.assertEqual(driver.sent_host(self.driver / "queue" / kept[1]), "bonfire")

    def test_a_vps_queue_this_pc_cannot_list_is_said_and_the_start_goes_on(self):
        """Unreachable (ssh's 255), hung past its bound, or no ssh to start
        (an `OSError`): the listing is printed as failed, and the lane still
        runs a job of its own."""
        orphan = self.stamped(driver.STALE_SEND_SECONDS + 3600, "fpk")

        def hung(host, remote, **kwargs):
            self.assertIn("timeout", kwargs, "the listing has no timeout")
            raise subprocess.TimeoutExpired(remote, kwargs["timeout"])

        def no_ssh(host, remote, **kwargs):
            raise OSError("no ssh")

        self.fake_vps()
        (self.remote_queue() / orphan).mkdir(parents=True)
        for ssh, down, failure in (
            (mutants.ssh, True, "exit 255"),
            (hung, False, f"timed out after {mutants.POLL_CALL_TIMEOUT_SECONDS} s"),
            (no_ssh, False, "no ssh"),
        ):
            with self.subTest(failure=failure):
                self.calls.clear()
                with mock.patch.object(mutants, "remote_host", lambda: None):
                    self.queue(shards=1)
                self.vps_down = down
                with mock.patch.object(mutants, "ssh", ssh):
                    self.assertEqual(driver.run(once=True), 0)
                self.assertIn(f"driver: could not list bonfire's queue: {failure}\n",
                              self.out.getvalue())
                self.assertEqual(len(self.calls), 1, "the lane ran its job's shard")
                self.assertTrue((self.remote_queue() / orphan).exists())

    def test_this_pc_s_start_deletes_the_copies_killed_runs_left(self):
        copy = mutants.LOCAL_TMPDIR / "cargo-mutants-source-1YSupV.tmp"
        (copy / "target").mkdir(parents=True)
        driver.recover()
        self.assertFalse(copy.exists())
        self.assertEqual(self.takes, [(True, set())], "under the mutation run lock")

    def test_a_vps_with_no_queue_yet_has_nothing_to_sweep(self):
        """A fresh VPS, which no job was ever sent to, has no queue folder:
        the listing finds nothing there and says nothing."""
        self.fake_vps()
        self.assertFalse((self.home / driver.REMOTE_DRIVER).exists())
        driver.recover()
        self.assertEqual(len(self.ssh_calls), 1, "the listing ran")
        self.assertEqual(self.out.getvalue(), "")

    def test_an_orphan_whose_removal_fails_is_not_said_removed(self):
        self.fake_vps()
        orphan = self.stamped(driver.STALE_SEND_SECONDS + 3600, "cpk")
        (self.remote_queue() / orphan).mkdir(parents=True)
        ssh = mutants.ssh

        def refusing(host, remote, **kwargs):
            if remote.startswith("rm -rf"):
                return completed([host, remote], kwargs, 1)
            return ssh(host, remote, **kwargs)

        with mock.patch.object(mutants, "ssh", refusing):
            driver.recover()
        self.assertTrue((self.remote_queue() / orphan).exists())
        self.assertEqual(
            self.out.getvalue(),
            f"driver: could not remove ~/studio-driver/queue/{orphan} on bonfire\n",
        )

    def test_the_vps_lane_s_start_lists_no_vps_queue(self):
        self.vps_lane()
        self.fake_vps()
        orphan = self.stamped(driver.STALE_SEND_SECONDS + 3600, "cpk")
        (self.remote_queue() / orphan).mkdir(parents=True)
        driver.recover()
        self.assertEqual(self.ssh_calls, [])
        self.assertTrue((self.remote_queue() / orphan).exists())

    def test_the_vps_lane_s_recover_raises_before_touching_anything_when_the_stop_fails(self):
        job = self.queue(shards=1)
        self.vps_lane()
        (job / "shard-0.todo").rename(job / "shard-0.vps")
        (job / "shard-0" / "mutants.out").mkdir(parents=True)
        (job / "map.log").write_text("", encoding="utf-8")
        (self.driver / "tmp").mkdir()
        (self.driver / "tmp" / "left").write_text("", encoding="utf-8")
        self.active = {driver.SHARD_UNIT}
        with (
            mock.patch.object(
                driver, "sudo", lambda *args: completed(["sudo", "-n", *args], {}, 1)
            ),
            self.assertRaisesRegex(RuntimeError, f"could not stop {driver.SHARD_UNIT}"),
        ):
            driver.recover()
        self.assertEqual(sorted(p.name for p in job.glob("shard-0*")), ["shard-0", "shard-0.vps"])
        self.assertTrue((job / "shard-0" / "mutants.out").exists())
        self.assertTrue((job / "map.log").exists())
        self.assertEqual(os.listdir(self.driver / "tmp"), ["left"])

    def test_run_unit_starts_the_shard_unit_capped_and_waits(self):
        self.sudo_calls = []
        self.active = set()
        script = self.root / "job" / "shard-3.sh"
        with (
            mock.patch.object(driver, "sudo", self.sudo),
            mock.patch.object(driver.getpass, "getuser", lambda: "debian"),
        ):
            driver.run_unit(script, 123)
        (args,) = self.sudo_calls
        self.assertEqual(args[:5], ("systemd-run", "--wait", "--collect", "--quiet",
                                    f"--unit={driver.SHARD_UNIT}"))
        self.assertIn("--uid=debian", args)
        for setting in ("MemoryMax=123", "MemorySwapMax=0", "OOMPolicy=continue",
                        "CPUWeight=idle"):
            self.assertEqual(args[args.index(setting) - 1], "-p")
        self.assertIn(f"--working-directory={self.root / 'job' / 'source'}", args)
        self.assertEqual(args[-2:], ("/bin/bash", str(script)))

    def test_memory_max_is_the_available_memory_less_the_reserve(self):
        meminfo = self.root / "meminfo"
        meminfo.write_text("MemTotal: 16777216 kB\nMemAvailable:    8388608 kB\n",
                           encoding="utf-8")
        self.assertEqual(driver.memory_max(meminfo), 8 * 2**30 - mutants.REMOTE_MEMORY_RESERVE)
        meminfo.write_text(f"MemAvailable: {mutants.REMOTE_MEMORY_RESERVE // 1024} kB\n",
                           encoding="utf-8")
        with self.assertRaisesRegex(RuntimeError, "no memory cap"):
            driver.memory_max(meminfo)

    def test_deploy_installs_the_lane_from_head_and_restarts_it(self):
        self.fake_vps()
        (self.home / "studio-driver" / "bin" / "old").mkdir(parents=True)
        driver.deploy("bonfire")
        installed = self.home / "studio-driver" / "bin"
        self.assertTrue((installed / "scripts" / "mutation" / "driver.py").is_file())
        self.assertFalse((installed / "old").exists(), "the old install is replaced")
        self.assertFalse((self.home / "studio-driver" / "bin.new").exists())
        self.assertEqual(
            (self.home / "sudo.log").read_text(encoding="utf-8").splitlines(),
            [
                "-n tee /etc/systemd/system/studio-driver.service",
                "-n systemctl daemon-reload",
                "-n systemctl enable studio-driver",
                "-n systemctl restart studio-driver",
            ],
        )
        user, home = mutants.ssh(
            "bonfire", 'id -un; echo "$HOME"', capture_output=True, text=True
        ).stdout.splitlines()
        self.assertEqual(
            (self.home / "tee.in").read_bytes(), driver.service_unit(user, home).encode("utf-8")
        )

    def test_the_lane_deploy_installs_starts_from_what_it_installed(self):
        """The installed tree alone runs the lane's script, as the service starts it, so a
        module the scripts import from outside `scripts/mutation/` is installed too."""
        self.fake_vps()
        driver.deploy("bonfire")
        script = self.home / "studio-driver" / "bin" / "scripts" / "mutation" / "driver.py"
        env = {name: value for name, value in os.environ.items() if name != "PYTHONPATH"}
        started = subprocess.run(
            [sys.executable, "-B", str(script), "--help"],
            capture_output=True, text=True, env=env, timeout=120,
        )
        self.assertEqual(started.returncode, 0, started.stderr)

    def test_the_service_unit(self):
        unit = driver.service_unit("debian", "/home/debian").splitlines()
        for line in (
            "User=debian",
            "ExecStart=/usr/bin/python3 -u "
            "/home/debian/studio-driver/bin/scripts/mutation/driver.py run --lane vps",
            "Restart=always",
            "RestartSec=60",
            "StandardOutput=append:/home/debian/studio-driver/driver.log",
            "StandardError=append:/home/debian/studio-driver/driver.log",
            "Nice=10",
            "CPUWeight=idle",
            "WantedBy=multi-user.target",
        ):
            self.assertIn(line, unit)

    def test_main_runs_the_vps_lane_on_its_folder(self):
        vps = self.root / "vps"
        with mock.patch.object(driver, "DRIVER", vps):
            job = self.queue(shards=1)
        self.vps_fakes()
        with mock.patch.object(driver, "VPS_DRIVER", vps):
            self.assertEqual(driver.main(["driver.py", "run", "--lane", "vps", "--once"]), 0)
        self.assertEqual([unit[0] for unit in self.units], ["map.sh", "shard-0.sh"])
        self.assertTrue((job / "shard-0.done").exists())
        self.assertTrue((job / "baseline-vps.json").exists())
        with contextlib.redirect_stderr(io.StringIO()), self.assertRaises(SystemExit):
            driver.main(["driver.py", "run", "--lane", "wsl", "--once"])

    def test_status_lists_each_lane_s_state_and_jobs(self):
        job = self.queue(shards=3)  # no host yet: the job stays here
        (job / "shard-1.todo").rename(job / "shard-1.pc")
        # A finished shard leaves only its `.done`: its lane marker is gone.
        (job / "shard-2.todo").unlink()
        (job / "shard-2.done").touch()
        self.fake_vps()
        remote = self.make_remote_job(
            "20260101T000000-fpk", {"crate": "fpk", "diff": True},
            "shard-0.todo", "shard-1.vps", "shard-1.sh",
            "shard-2.done", "shard-2.fetched",
        )
        (remote / "shard-1").mkdir()  # a claimed shard's results folder
        self.make_remote_job(
            "20260102T000000-ftex", {"crate": "ftex"},
            "shard-0.vps", "shard-1.vps", "shard-2.done", "shard-3.todo",
        )
        # A `.tmp` folder a send is still filling, `job.json` and all, is not a job.
        sending = self.remote_queue() / "20260103T000000-dds_convert.tmp"
        sending.mkdir()
        (sending / "job.json").write_text("{}", encoding="utf-8")
        (self.home / "studio-driver" / "hold-vps").touch()
        self.assertEqual(driver.main(["driver.py", "status"]), 0)
        out = self.out.getvalue()
        self.assertLess(out.index("driver: pc:"), out.index("driver: vps ("))
        self.assertIn("driver: pc: not running, not held", out)
        self.assertIn(f"{job.name}: 1 waiting, 1 running, 1 done", out)
        self.assertIn("driver: vps (bonfire): service inactive, held", out)
        self.assertIn("20260101T000000-fpk diff: 1 waiting, 1 running, 1 done", out)
        self.assertIn("20260102T000000-ftex: 1 waiting, 2 running, 1 done", out)
        self.assertNotIn("20260103T000000-dds_convert", out)
        self.assertEqual(self.rolled, [True], "the rolling order follows the lanes")
        (self.home / "systemctl.active").touch()
        self.out.seek(0)
        self.out.truncate(0)
        self.assertEqual(driver.main(["driver.py", "status"]), 0)
        self.assertIn("service active", self.out.getvalue())
        self.assertEqual(len(self.ssh_calls), 2, "each status asks the VPS once")

    def test_status_names_a_vps_hold_whose_process_no_longer_runs(self):
        """Only a hold naming a process this PC no longer runs gets the line: one made by
        hand (empty) or by a run still going does not."""
        self.fake_vps()
        hold = self.home / "studio-driver" / "hold-vps"
        hold.parent.mkdir(parents=True, exist_ok=True)
        stale = driver.STALE_HOLD.format(hold=mutants.VPS_HOLD, pid=4704)
        for text, running, named in (("4704\n", False, True), ("4704\n", True, False),
                                     ("", False, False)):
            with self.subTest(text=text, running=running):
                hold.write_text(text, encoding="utf-8")
                self.out.seek(0)
                self.out.truncate(0)
                with mock.patch("psutil.pid_exists", return_value=running) as exists:
                    self.assertEqual(driver.main(["driver.py", "status", "--lane", "vps"]), 0)
                out = self.out.getvalue()
                self.assertIn("driver: vps (bonfire): service inactive, held", out)
                self.assertEqual(stale in out, named)
                if text:
                    exists.assert_called_once_with(4704)

    def test_a_sent_job_s_pc_line_says_where_its_counts_live(self):
        self.fake_vps()
        job = self.queue(shards=2)
        self.assertTrue((job / "sent.json").exists())
        self.out.seek(0)
        self.out.truncate(0)
        self.assertEqual(driver.main(["driver.py", "status", "--lane", "pc"]), 0)
        lines = [line for line in self.out.getvalue().splitlines() if job.name in line]
        self.assertEqual(
            lines, [f"driver:   {job.name}, sent to bonfire: counted under vps"]
        )

    def test_status_lane_asks_only_the_named_lanes(self):
        job = self.queue(shards=1)
        self.fake_vps()
        self.assertEqual(driver.main(["driver.py", "status", "--lane", "pc"]), 0)
        self.assertEqual(self.ssh_calls, [], "the PC part makes no ssh call")
        self.assertIn(f"{job.name}:", self.out.getvalue())
        self.out.seek(0)
        self.out.truncate(0)
        self.assertEqual(driver.main(["driver.py", "status", "--lane", "vps"]), 0)
        self.assertNotEqual(self.ssh_calls, [])
        self.assertNotIn(job.name, self.out.getvalue())
        self.assertIn(", not held\n", self.out.getvalue(), "no hold file on the VPS")
        self.assertNotIn("held by", self.out.getvalue())

    def test_hold_then_release_each_lane(self):
        self.fake_vps()
        hold_pc = self.driver / "hold-pc"
        hold_vps = self.home / "studio-driver" / "hold-vps"
        self.assertEqual(driver.main(["driver.py", "hold"]), 0)
        self.assertEqual(hold_pc.read_bytes(), b"")
        self.assertTrue(hold_vps.exists())
        self.assertIn(f"driver: pc: {hold_pc} made:", self.out.getvalue())
        self.assertIn(f"driver: vps: {mutants.VPS_HOLD} made on bonfire:", self.out.getvalue())
        hold_pc.write_bytes(b"1234\n")
        self.out.seek(0)
        self.out.truncate(0)
        # A hold of the PC lane alone makes no ssh call, and keeps a hold it finds.
        self.assertEqual(driver.main(["driver.py", "hold", "--lane", "pc"]), 0)
        self.assertIn("driver: pc: already held", self.out.getvalue())
        self.assertEqual(hold_pc.read_bytes(), b"1234\n")
        self.assertEqual(len(self.ssh_calls), 1, "a PC-lane hold makes no ssh call")
        self.out.seek(0)
        self.out.truncate(0)
        # Releasing the PC lane alone leaves the VPS's hold in place.
        self.assertEqual(driver.main(["driver.py", "release", "--lane", "pc"]), 0)
        self.assertIn(f"driver: pc: {hold_pc} deleted:", self.out.getvalue())
        self.assertFalse(hold_pc.exists())
        self.assertTrue(hold_vps.exists())
        self.out.seek(0)
        self.out.truncate(0)
        # A hold of the VPS lane alone makes no hold-pc, and a hold it finds
        # reads "already held".
        self.assertEqual(driver.main(["driver.py", "hold", "--lane", "vps"]), 0)
        self.assertIn("driver: vps: already held", self.out.getvalue())
        self.assertFalse(hold_pc.exists())
        self.out.seek(0)
        self.out.truncate(0)
        self.assertEqual(driver.main(["driver.py", "release", "--lane", "vps"]), 0)
        self.assertIn(f"driver: vps: {mutants.VPS_HOLD} deleted on bonfire:", self.out.getvalue())
        self.assertFalse(hold_vps.exists())
        self.out.seek(0)
        self.out.truncate(0)
        self.assertEqual(driver.main(["driver.py", "release", "--lane", "vps"]), 0)
        self.assertIn("driver: vps: not held on bonfire", self.out.getvalue())
        self.assertEqual(driver.main(["driver.py", "release", "--lane", "pc"]), 0)
        self.assertIn("driver: pc: not held", self.out.getvalue())

    def test_a_command_with_no_vps_host_acts_on_the_pc_lane_alone(self):
        hold_pc = self.driver / "hold-pc"
        self.assertEqual(driver.main(["driver.py", "status"]), 1)
        self.assertEqual(driver.main(["driver.py", "hold"]), 1)
        self.assertTrue(hold_pc.exists(), "the PC lane is held")
        self.assertEqual(driver.main(["driver.py", "release"]), 1)
        self.assertFalse(hold_pc.exists())
        self.assertEqual(
            self.out.getvalue().count("driver: vps: STUDIO_MUTANTS_REMOTE names no host"),
            3, "each command's VPS part prints the no-host line",
        )
        for command in ("status", "hold", "release"):
            self.out.seek(0)
            self.out.truncate(0)
            self.assertEqual(driver.main(["driver.py", command, "--lane", "pc"]), 0)
            self.assertNotIn("driver: vps", self.out.getvalue())
        self.assertFalse(hold_pc.exists(), "the hold made by `--lane pc` was released")

    def test_a_vps_command_reports_an_unreachable_lane_and_fails(self):
        self.fake_vps()
        self.vps_down = True
        self.assertEqual(driver.main(["driver.py", "hold"]), 1)
        self.assertTrue((self.driver / "hold-pc").exists())
        out = self.out.getvalue()
        named = [line for line in out.splitlines() if "bonfire" in line]
        self.assertEqual(len(named), 1, "one line names the failed call")
        self.assertIn("the call to bonfire failed", named[0])
        self.assertNotIn("its jobs wait", out)
        self.assertEqual(driver.main(["driver.py", "status"]), 1)
        self.assertEqual(driver.main(["driver.py", "release"]), 1)
        self.assertEqual(driver.main(["driver.py", "status", "--lane", "pc"]), 0)

    def stop_with(self, processes: dict[int, list[str] | None], frees: str | None = "kill"):
        """`driver stop` over a fake process list (pid -> arguments, None for a
        process whose arguments cannot be read), with `guard.lock` held as a
        running driver holds it. The lock is freed by the first `taskkill`
        (`frees="kill"`), at the first wait after the kills, each `taskkill`
        answering as for a process already gone (`"wait"`), or never (None).
        Returns the exit code and each `taskkill`'s pid."""
        self.driver.mkdir(parents=True, exist_ok=True)
        guard = open(self.driver / "guard.lock", "a+b")
        self.addCleanup(guard.close)
        self.assertTrue(mutants.try_lock(guard))
        killed: list[str] = []

        def taskkill(command, **kwargs):
            self.assertEqual(command[:4], ["taskkill", "/F", "/T", "/PID"])
            killed.append(command[4])
            if frees == "kill" and len(killed) == 1:
                mutants.unlock(guard)
            return completed(command, kwargs, 128 if frees == "wait" else 0)

        def wait(_seconds):
            if frees == "wait":
                mutants.unlock(guard)

        listed = [types.SimpleNamespace(pid=pid, info={"cmdline": arguments})
                  for pid, arguments in processes.items()]
        with (
            mock.patch("psutil.process_iter", return_value=listed) as process_iter,
            mock.patch.object(driver.subprocess, "run", side_effect=taskkill),
            mock.patch.object(driver, "STOP_WAIT", 0 if frees is None else driver.STOP_WAIT),
            mock.patch.object(driver.time, "sleep", side_effect=wait),
        ):
            code = driver.main(["driver.py", "stop"])
        # Real psutil sets `info` only on the attributes the call names.
        process_iter.assert_called_once_with(["cmdline"])
        return code, killed

    def test_stop_kills_the_driver_itself_and_not_the_shells_above_it(self):
        start = "python C:/Data/4cc-studio/scripts/mutation/driver.py run"
        code, killed = self.stop_with({
            10: ["powershell.exe", "-NoLogo", "-NoProfile", "-Command",
                 "python scripts/mutation/driver.py run"],
            11: ["bash.exe", "-c", f"cd C:/Data/4cc-studio && {{ {start} ; }} > log 2>&1"],
            12: ["just.exe", "driver", "run"],
            13: None,
            14: ["python.exe", "scripts/mutation/driver.py", "status"],
            15: ["C:\\Python\\python.exe", "C:\\Data\\4cc-studio\\scripts\\mutation\\driver.py",
                 "run"],
            16: ["python.exe", "scripts/mutation/driver.py", "run", "--once"],
            17: ["python.exe", "C:/Data/other/driver.py", "run"],
        })
        self.assertEqual(code, 0)
        self.assertEqual(killed, ["15", "16"], "each process running `driver.py run` itself")
        self.assertIn(f"driver: pc: process 15, 16 stopped, {self.driver / 'guard.lock'} free",
                      self.out.getvalue())
        self.assertFalse(driver.running())

    def test_stop_waits_for_a_lock_freed_after_the_kill(self):
        code, killed = self.stop_with({15: ["python", "scripts/mutation/driver.py", "run"]},
                                      frees="wait")
        self.assertEqual((code, killed), (0, ["15"]))
        self.assertIn("process 15 stopped", self.out.getvalue())

    def test_stop_fails_when_the_lock_outlives_the_kill(self):
        code, killed = self.stop_with({15: ["python", "scripts/mutation/driver.py", "run"]},
                                      frees=None)
        self.assertEqual(code, 1)
        self.assertEqual(killed, ["15"])
        self.assertIn("is still held 0 s after process 15 was killed", self.out.getvalue())

    def test_stop_with_no_driver_kills_nothing_and_fails_only_when_the_lock_is_held(self):
        code, killed = self.stop_with({12: ["just.exe", "driver", "run"]})
        self.assertEqual((code, killed), (1, []), "the lock is held, yet no driver runs")
        self.assertIn("is held, but no process runs driver.py run", self.out.getvalue())

    def test_stop_with_no_driver_and_a_free_lock_says_not_running(self):
        with (
            mock.patch("psutil.process_iter", return_value=[]),
            mock.patch.object(driver.subprocess, "run") as run,
        ):
            self.assertEqual(driver.main(["driver.py", "stop"]), 0)
        run.assert_not_called()
        self.assertIn("driver: pc: not running", self.out.getvalue())

    def test_the_vps_lane_s_hold_is_the_one_gates_remote_makes(self):
        """`mutants.VPS_HOLD` is the path an ssh command makes and deletes; the
        VPS lane, run from `VPS_DRIVER`, must look for that same file."""
        self.vps_fakes()
        looked = []
        with (
            mock.patch.object(driver, "DRIVER", driver.VPS_DRIVER),
            mock.patch.object(driver, "LANE", "vps"),
            mock.patch.object(Path, "exists", lambda path: looked.append(path) or True),
        ):
            self.assertIsNotNone(driver.blocked())
        self.assertEqual(looked, [Path.home() / mutants.VPS_HOLD.removeprefix("~/")])


class RunExtraPass(unittest.TestCase):
    """`run_extra_pass`, which `Driver` replaces, run for real on a stand-in
    for a job's `mutants.py`."""

    def test_the_child_runs_from_the_job_s_source_and_its_code_is_returned(self):
        """The job's script path is relative, so it resolves only from the
        source; the stand-in writes the folder it ran in and ends 3."""
        with tempfile.TemporaryDirectory() as tmp:
            source = Path(tmp) / "source"
            (source / "scripts" / "mutation").mkdir(parents=True)
            (source / "scripts" / "mutation" / "mutants.py").write_text(
                "import os, sys\n"
                "open('ran_in.txt', 'w').write(os.getcwd())\n"
                "sys.exit(3)\n",
                encoding="utf-8",
            )
            code = driver.run_extra_pass(
                [sys.executable, "scripts/mutation/mutants.py", "--remote-extra", "cpk"], source
            )
            self.assertEqual(code, 3)
            ran_in = Path((source / "ran_in.txt").read_text(encoding="utf-8"))
            self.assertEqual(ran_in.resolve(), source.resolve())


if __name__ == "__main__":
    unittest.main()
