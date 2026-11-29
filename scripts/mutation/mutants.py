"""What the mutation runs share, and the extra pass of a VPS shard.

Every mutation run is a job of the mutation driver (`driver.py`): `just
mutants <crate>`, the diff runs (`mutants_diff.py`) and the rolling job.
This module holds what the driver, the diff runs, `just extra-mutants` and
`just gates-remote` share:

- the snapshot a run measures (`working_tree`, `snapshot_source`) and the
  locks it takes (`run_lock`);
- cargo-mutants on this machine (`local_mutants`) and the config it reads
  (`sized_config`);
- the readings of a finished run's files (`killed_builds`,
  `starved_catches`, `timeout_lines`, `run_code`);
- the reruns on Windows, on the full suite, of a driver job's survivors
  (`recheck_windows`, `recheck_remote_extra`);
- the cost table that sizes a job's shards (`estimate_seconds`);
- the ssh calls, units and limits of the host `STUDIO_MUTANTS_REMOTE` names
  (e.g. `bonfire`), and the refusal `just gates-remote` checks there
  (`remote_refusal`).

Its one command, `--remote-extra` (`main`), runs the extra pass of a driver
job's extra shard, inside the VPS lane's unit.

The remote needs: git, a C toolchain, rustup, cargo-mutants, cargo-nextest,
cargo-llvm-cov and `just` (for `just gates-remote`) at the local versions,
installed with `cargo install` run inside `~/studio-mutants/tree` where the
pinned toolchain applies (the host has no default toolchain; the toolchain
itself installs on first use there), rustup's `llvm-tools-preview` component
added inside that tree so it lands on the pinned toolchain too (a driver
job's coverage map needs both it and cargo-llvm-cov), `sudo -n systemd-run`
for the ssh user, `ionice`,
`tar`, `gzip`, `awk`, cgroup v2 (the unit's `memory.peak`) and `python3` 3.13 or later (`just gates`'
scripts; the extra kinds' `glob.translate` came in 3.13).
"""

import contextlib
import io
import json
import os
import re
import shutil
import stat
import statistics
import subprocess
import sys
import tarfile
import tempfile
import time
import tomllib
from collections.abc import Iterable
from pathlib import Path

import select_tests

ROOT = Path(__file__).resolve().parents[2]
REMOTE_BASE = "~/studio-mutants"
REMOTE_REF = "refs/mutants/remote"
# The extra_mutants kinds a mutation driver job runs as its extra shards on the
# VPS, so a run's survivors of both kinds are triaged together: `just mutants
# <crate>`'s job over the whole crate, a diff run's over the lines its diff
# changed. A kind is
# listed when about half its survivors are real gaps, since each equivalent
# survivor costs a ruling every phase. `bool` joined once
# `.cargo/extra_mutants.toml` gave its ruled equivalents a home.
EXTRA_KINDS = ("bool", "call", "literal", "normalize", "order")
# missed.txt lines whose only catching tests are #[cfg(windows)]: they survive on
# the VPS, which runs Linux, so a driver job's finish reruns them on this machine
# when it is Windows (`recheck_windows`). The seed is deploy.rs's match guards
# (deploy.rs:180, :409 and :565 survived on bonfire and were caught on rerun
# here): sweep_run's lock arm is caught by
# a_staging_whose_lock_cannot_be_opened_is_left (a lock path that is a folder
# cannot be opened on Windows; Linux opens and locks folders), probe_download's
# access-denied arm by the held-open CLI tests
# an_old_cpk_held_open_is_old_cpk_locked_and_the_cpk_is_promoted and
# a_cpk_held_open_stops_the_upgrade_naming_it_and_the_list_stays (a share-mode
# violation is not ErrorKind::PermissionDenied, and nothing holds a file open on
# Linux), promote_tree's removal arm by
# a_previous_tree_that_cannot_be_removed_fails_the_promotion_and_is_not_overlaid
# (FILE_SHARE_READ denies the delete on Windows). Matched by file and function,
# never by line number, which drifts. studio_core's running-PES probe has a
# `#[cfg(windows)]` arm (processes, image_path, probe) the VPS never
# compiles, so its mutants all came back missed there; `probe` also names
# the Linux and other-platform arms, which a rerun here leaves missed, as they are.
# studio_core's log redaction matches the home folder in any letter case and with
# either slash on Windows alone, and its test is `#[cfg(windows)]`.
# studio_core's update temp-folder removal is caught only by
# the_succeeded_mark_stays_beside_a_backup_that_cannot_be_removed, which is
# `#[cfg(windows)]`: on Linux every test's backup deletes whole, so
# remove_temp's mark write and remove_temp_folder's not-found arm have no
# other catcher.
# taskbar's set_relaunch and set_relaunch_values are `#[cfg(windows)]`, and so
# is every test that reaches them: the VPS compiles neither, so their
# mutants all come back missed there.
# elevation's windows.rs (`#[cfg(windows)] mod windows;`), the test runner's
# job.rs (`#[cfg(windows)] mod job;`) and its probe bin are Windows-only whole
# (the probe compiles on Linux but `tests/runner.rs`, its only test, is
# `#![cfg(windows)]`), so they match by file alone; the runner's `main`, `run`
# and `run_inner` are `#[cfg(windows)]`, its `cap_bytes` is not (its test runs
# on every platform).
# elevation's `is_elevated` wrapper in lib.rs is `#[cfg(windows)]` — the unix
# and other-platform arms share its name, so their lines match too and a rerun
# here leaves them missed, as they are. pipeline's `available_memory` is the
# same shape as `pes_process`'s probe: one arm per platform, the Windows arm's
# mutants missed in the VPS's shards and rerun here.
# deploy's install_all, preflight's probe loop and compile's deploy_failed and
# promote arm are reached only when a deployment fails — a rename or write over
# a held CPK, which only the `#[cfg(windows)]` CLI tests can make — so mutants
# on those arms come back missed from the VPS; no Linux test calls
# `deploy_failed` at all, so its `replace` line is Windows-only too.
# team_compiler's upgrade `run` pushes the error of a delete that fails, which
# a file held open makes only on Windows.
# `run_gui`'s two `#[cfg(windows)]` calls (the `call` kind drops each),
# `hide_title_bar_icon`'s in-function mutants (its `replace` is excluded),
# files.rs's `folder_command`/`select_command` Windows arms, `is_elevated`'s
# Windows arm and studio's `attach_parent_console` are `#[cfg(windows)]` code
# the VPS never compiles. `windows_only`'s census in mutants_test.py scans the
# crates and fails on a Windows-only item or test no entry here covers.
WINDOWS_ONLY_TESTS = [
    re.compile(r"crates/libs/elevation/src/windows\.rs:\d+:\d+: "),
    re.compile(
        r"crates/libs/elevation/src/lib\.rs:\d+:\d+: "
        r"(replace is_elevated -> |.* in is_elevated$)"
    ),
    re.compile(
        r"crates/tools/team_compiler/src/output/deploy\.rs:\d+:\d+: .* in "
        r"(sweep_run|probe_download|promote_tree|install_all|preflight)$"
    ),
    re.compile(r"crates/tools/team_compiler/src/upgrade\.rs:\d+:\d+: .* in run$"),
    re.compile(
        r"crates/tools/team_compiler/src/compile\.rs:\d+:\d+: "
        r"(replace deploy_failed -> |.* in (deploy_failed|promote)$)"
    ),
    re.compile(
        r"crates/studio_core/src/pes_process\.rs:\d+:\d+: "
        r"(replace (processes|image_path|probe) -> |.* in (processes|image_path|probe)$)"
    ),
    re.compile(r"crates/tools/export_upgrader/src/staging\.rs:\d+:\d+: .* in retry_while_locked$"),
    re.compile(
        r"crates/studio_core/src/updater/install\.rs:\d+:\d+: "
        r"(replace (remove_temp|remove_temp_folder) -> "
        r"|.* in (remove_temp|remove_temp_folder)$)"
    ),
    re.compile(
        r"crates/studio_core/src/redact\.rs:\d+:\d+: "
        r"(replace redact_any_spelling -> |.* in redact_(any_spelling|home)$)"
    ),
    re.compile(
        r"crates/studio_core/src/shell/taskbar\.rs:\d+:\d+: "
        r"(replace set_relaunch with \(\)|replace set_relaunch_values -> "
        r"|.* in (set_relaunch|set_relaunch_values)$)"
    ),
    re.compile(r"crates/studio_core/src/shell/mod\.rs:\d+:\d+: .* in run_gui$"),
    re.compile(
        r"crates/studio_core/src/shell/window_size/mod\.rs:\d+:\d+: "
        r".* in hide_title_bar_icon$"
    ),
    re.compile(
        r"crates/studio_core/src/files\.rs:\d+:\d+: "
        r".* in (folder_command|select_command)$"
    ),
    re.compile(r"crates/dev/test_runner/src/job\.rs:\d+:\d+: "),
    re.compile(
        r"crates/dev/test_runner/src/main\.rs:\d+:\d+: "
        r"(replace (run|run_inner) -> |replace main with \(\)"
        r"|.* in (main|run|run_inner)$)"
    ),
    re.compile(r"crates/dev/test_runner/src/bin/probe\.rs:\d+:\d+: "),
    re.compile(
        r"crates/libs/pipeline/src/memory\.rs:\d+:\d+: "
        r"(replace available_memory -> |.* in available_memory$)"
    ),
    re.compile(
        r"crates/studio/src/main\.rs:\d+:\d+: "
        r"(replace attach_parent_console with \(\)|.* in attach_parent_console$)"
    ),
]
# The extra kinds' missed lines (`path:line: [kind] in <fn>: ...`) in
# Windows-only code get the same recheck as the cargo-mutants lines above:
# matched in the extra pass's line shape, where a [timeout]/[untested] tag
# before the kind does not match (only missed lines are rechecked).
# elevation's windows.rs and the test runner's job.rs are `#[cfg(windows)]`
# whole; the probe's file matches whole too, since only `tests/runner.rs`
# (itself `#![cfg(windows)]`) drives it; the other entries give each
# WINDOWS_ONLY_TESTS entry the same file and functions. An entry added to
# either list gets its twin in the other.
_EXTRA_KIND = "(?:" + "|".join(EXTRA_KINDS) + ")"
WINDOWS_ONLY_EXTRA = [
    re.compile(rf"crates/libs/elevation/src/windows\.rs:\d+: \[{_EXTRA_KIND}\] "),
    re.compile(
        rf"crates/libs/elevation/src/lib\.rs:\d+: "
        rf"\[{_EXTRA_KIND}\] in is_elevated:"
    ),
    re.compile(
        rf"crates/tools/team_compiler/src/output/deploy\.rs:\d+: "
        rf"\[{_EXTRA_KIND}\] in (sweep_run|probe_download|promote_tree"
        rf"|install_all|preflight):"
    ),
    re.compile(
        rf"crates/tools/team_compiler/src/upgrade\.rs:\d+: "
        rf"\[{_EXTRA_KIND}\] in run:"
    ),
    re.compile(
        rf"crates/tools/team_compiler/src/compile\.rs:\d+: "
        rf"\[{_EXTRA_KIND}\] in (deploy_failed|promote):"
    ),
    re.compile(
        rf"crates/studio_core/src/pes_process\.rs:\d+: "
        rf"\[{_EXTRA_KIND}\] in (processes|image_path|probe):"
    ),
    re.compile(
        rf"crates/tools/export_upgrader/src/staging\.rs:\d+: "
        rf"\[{_EXTRA_KIND}\] in retry_while_locked:"
    ),
    re.compile(
        rf"crates/studio_core/src/updater/install\.rs:\d+: "
        rf"\[{_EXTRA_KIND}\] in (remove_temp|remove_temp_folder):"
    ),
    re.compile(
        rf"crates/studio_core/src/redact\.rs:\d+: "
        rf"\[{_EXTRA_KIND}\] in (redact_any_spelling|redact_home):"
    ),
    re.compile(
        rf"crates/studio_core/src/shell/taskbar\.rs:\d+: "
        rf"\[{_EXTRA_KIND}\] in (set_relaunch|set_relaunch_values):"
    ),
    re.compile(
        rf"crates/studio_core/src/shell/mod\.rs:\d+: \[{_EXTRA_KIND}\] in run_gui:"
    ),
    re.compile(
        rf"crates/studio_core/src/shell/window_size/mod\.rs:\d+: "
        rf"\[{_EXTRA_KIND}\] in hide_title_bar_icon:"
    ),
    re.compile(
        rf"crates/studio_core/src/files\.rs:\d+: "
        rf"\[{_EXTRA_KIND}\] in (folder_command|select_command):"
    ),
    re.compile(rf"crates/dev/test_runner/src/job\.rs:\d+: \[{_EXTRA_KIND}\] "),
    re.compile(
        rf"crates/dev/test_runner/src/main\.rs:\d+: "
        rf"\[{_EXTRA_KIND}\] in (main|run|run_inner):"
    ),
    re.compile(rf"crates/dev/test_runner/src/bin/probe\.rs:\d+: \[{_EXTRA_KIND}\] "),
    re.compile(
        rf"crates/libs/pipeline/src/memory\.rs:\d+: "
        rf"\[{_EXTRA_KIND}\] in available_memory:"
    ),
    re.compile(
        rf"crates/studio/src/main\.rs:\d+: "
        rf"\[{_EXTRA_KIND}\] in attach_parent_console:"
    ),
]
# `just gates-remote`'s unit (`remote_gates.py`), which the driver's VPS lane
# waits for: both would build on the host at once.
GATES_UNIT = "studio-gates"
# The mutation driver's VPS lane runs each shard in this unit (`driver.py`),
# which `just gates-remote` waits for, for the same reason.
SHARD_UNIT = "studio-shard"
# The driver's folder on the VPS, relative to the remote home.
REMOTE_DRIVER = "studio-driver"
# The VPS lane's hold in an ssh command: while it exists, the lane takes no new shard.
VPS_HOLD = f"~/{REMOTE_DRIVER}/hold-vps"
# What a unit's MemoryMax (with MemorySwapMax=0) leaves the host: the cap is the
# host's available memory when the unit starts, less this, so at the cap the
# kernel OOM-kills inside the unit only, never in Fluxer's. Measured at launch,
# not fixed: the host's free memory changes as its services do, and a fixed cap
# either wasted what was free or squeezed the host. A service that grows during
# a run eats into this margin, so it is not cut finer.
REMOTE_MEMORY_RESERVE = 2**30
# The cap each remote run's test binaries get, the per-process figure
# Windows' runner gives them (`.cargo/config.toml`): a test allocating past
# it aborts alone (a failed test, the mutant caught) instead of the cgroup's
# OOM kill taking the unit's other workers with it. `prlimit --data`, not
# `--as`: glibc reserves address space per thread arena that a test never
# touches.
REMOTE_TEST_MEMORY = 6 * 2**30
# The build cap of a VPS shard (`--jobserver-tasks`) and of the extra pass
# there, since under cargo-mutants 27.1.0's jobserver cargo ignores
# `-j`/`--build-jobs`. `None` is the host's CPU count, the default every
# remote run built under; a number lowers it when builds are killed at the
# unit's memory cap.
REMOTE_JOBSERVER_TASKS: int | None = None
# Crates whose mutants never go to the remote because their builds outgrow the
# cap even at one jobserver task. The rolling job passes such a crate over; a
# job of one queued otherwise stays on this PC and drops its extra shards, if
# it had any, which its finish counts untested. Empty now: team_compiler
# was listed after two of its builds were killed at 9 GiB, until the cause
# turned out to be the host's tmpfs `/tmp`, where cargo-mutants put its two build copies
# (`REMOTE_TMPDIR` below). If a crate's builds are killed again with the
# copies on disk, list it here.
LOCAL_ONLY_CRATES: frozenset[str] = frozenset()
# Crates in no driver job: the driver queues none for one (the rolling job
# passes it over, a diff run skips its changes, `just mutants` fails saying
# so); `just extra-mutants <crate>` still runs one by hand. save_editor's
# whole run takes hours, which held up the work on the runs themselves; it
# comes back once they and its tests are optimized.
EXCLUDED_CRATES: frozenset[str] = frozenset({"save_editor"})
# The TMPDIR of `just gates-remote`'s unit, on the host's disk. The host's
# `/tmp` is a 7.8 GiB tmpfs (checked 2026-10-09), so what a unit writes there
# lives in RAM and counts against the unit's MemoryMax: the team_compiler kills
# of a mutation run were per-mutant rebuilds of 1-2 GiB on top of the two
# copies of the tree cargo-mutants made there (4 GiB of `target/` each with
# egui linked), not the egui build itself.
REMOTE_TMPDIR = "$HOME/studio-mutants/tmp"
# The least free space the host's disk must have when `just gates-remote`
# starts or the driver's VPS lane claims a shard, whatever this project holds. A
# whole `save_editor` run on the VPS took more than 33 GiB of it: one that started
# with 35.4 GiB free filled the disk on 2026-11-22 and lost a
# mutant, where on 2026-11-12 one had peaked at 23.6 GiB in `REMOTE_TMPDIR` (its
# tests' leftovers grow with each caught mutant; no other crate's is measured). So
# the floor is that failure's start plus a third; 2 of it stay for the host's own
# system (its logs, its other services, idle since 2026-10-29). Each earlier floor
# failed the same way: at 12, a half that started with 19.5 GiB free; at 26, set from
# the 23.6 measurement, the 2026-11-22 one. Nothing bounds what `REMOTE_BASE` itself holds:
# the host can spare its whole disk but those 2, so only the free space is guarded.
# On 2026-10-22 the folder held 50 GB (28.6 of them tests' leftovers in
# `REMOTE_TMPDIR`, 22 the clone's build cache), the disk was at 99%, and a half
# lost five mutants to it (RUNBOOK "The scratch folder").
REMOTE_FREE_FLOOR = 48 * 2**30
# Where a mutation run on this machine (a driver shard, a recheck, `just
# extra-mutants`) makes its copies of the tree, and its builds and tests their
# temporary files: one fixed folder, so a single antivirus exclusion covers
# every run's randomly named copy, whose tests write a sandbox export per CLI
# test.
LOCAL_TMPDIR = Path(tempfile.gettempdir()) / "studio-mutants"
# What `local_mutants` names as cargo for a run that selects its tests by a
# coverage map, from this tree, never the job's source: a job queued before the
# stand-in existed has none. cargo-mutants cannot start a `.py` on Windows.
STAND_IN = ROOT / "scripts" / "mutation" / (
    "select_tests.cmd" if os.name == "nt" else "select_tests.py"
)
# What a run costs on this machine, measured per crate from every shard this
# PC's lane runs on the full suite: the mean seconds of one mutant and the unmutated baseline's
# seconds. Kept per user, not in a tree's `target/`: the numbers are this
# machine's, so the main tree and the mutants worktree share one table instead
# of drifting apart, and deleting a `target/` to free disk loses none of it.
COST_CACHE = (
    Path(os.environ.get("LOCALAPPDATA") or Path.home() / ".cache") / "4cc-studio" / "mutants-cost.json"
)
# This machine's build slots: one mutation run building here at a time for
# this user, whichever worktree launches it (`run_lock`; a run launched
# meanwhile polls for it).
RUN_LOCK = COST_CACHE.with_name("mutants.lock")
# The VPS's clone (`REMOTE_BASE`), the gates unit and `REMOTE_REF`, the
# snapshot ref the gates' launch moves: `just gates-remote` holds it from its
# refusal through its unit's run, and the checkpoint's pipeline for its own
# refusal (`remote_refusal`).
REMOTE_LOCK = COST_CACHE.with_name("mutants.remote.lock")
# `COST_CACHE`'s read, merge and write in `update_cost_cache`, innermost and
# nowhere else: two runs' folds interleaving would lose one. Its other
# readers go unlocked — the write is a temp file moved over the old, so they
# never read a torn table.
COST_LOCK = COST_CACHE.with_name("mutants.cost.lock")
LOCK_POLL_SECONDS = 30
# Mutants a run tests at once, each in its own copy of the tree and given
# `cpus // JOBS` test threads (`sized_config` sizes cargo-mutants' jobs,
# `extra_mutants` its own): a mutant's incremental build uses few cores, so a
# second job keeps the rest busy.
JOBS = 2
# Mutants the remote's extra pass (`--remote-extra`) tests at once, its jobs
# sharing the CPUs the same way. That pass runs only the tests covering each
# mutant, so a mutant's time is mostly its build, which runs nearly serially
# (the crate's rustc, then its links), and at two jobs the remote's CPUs sit
# partly idle. Not three: each job builds in a copy of its own, and on
# `save_editor`, the heaviest crate, three copies' build folders beside the
# coverage map's filled the host's disk.
REMOTE_EXTRA_JOBS = 2
# The baseline (a cold build and test of the mutated packages in a fresh copy
# of the tree) of a crate no local run has measured yet: one measured run's
# 56 s + 8 s for team_compiler, studio_core and studio, rounded.
DEFAULT_BASELINE_SECONDS = 60.0
# One poll's ssh call is a status line; past this it counts as a failed poll.
POLL_CALL_TIMEOUT_SECONDS = 120
# The bound on an ssh call that moves data (a job, a shard's results, the VPS
# lane's scripts, the gates' snapshot) or removes a build tree. It stops a call
# that hangs with the link up, which ssh's keepalives never notice; it is no
# measure of how long a copy takes. A short call is bounded by
# `POLL_CALL_TIMEOUT_SECONDS`.
TRANSFER_TIMEOUT_SECONDS = 3600
# Keepalives let a dead link fail a call in about a minute instead of hanging it.
SSH_OPTIONS = [
    "-o", "BatchMode=yes",
    "-o", "ConnectTimeout=20",
    "-o", "ServerAliveInterval=15",
    "-o", "ServerAliveCountMax=4",
]
# A results folder's move retries a PermissionError this long before failing:
# a transient handle (the antivirus, an indexer) holds the folder briefly after
# a run writes it, and the retry outlives it.
MOVE_RETRY_SECONDS = 60


def ssh_binary() -> str:
    # Windows' own OpenSSH client shares the Windows ssh-agent that holds the
    # maintainer's key; Git Bash's /usr/bin/ssh comes first on PATH under bash
    # and fails with "Permission denied (publickey)".
    if os.name == "nt":
        candidate = Path(os.environ["SystemRoot"]) / "System32" / "OpenSSH" / "ssh.exe"
        if candidate.exists():
            return str(candidate)
    return "ssh"


def ssh(host: str, remote: str, **kwargs) -> subprocess.CompletedProcess:
    # A call that sends nothing gets an empty stdin (what `ssh -n` does). Without
    # it, two calls of a detached run once hung for good with the link up, the likely
    # cause being Windows' ssh.exe waiting on the inherited hidden console.
    if "input" not in kwargs:
        kwargs.setdefault("stdin", subprocess.DEVNULL)
    return subprocess.run([ssh_binary(), *SSH_OPTIONS, host, remote], **kwargs)


def git(*args: str, **kwargs) -> subprocess.CompletedProcess:
    return subprocess.run(["git", *args], cwd=ROOT, **kwargs)


def working_tree() -> str:
    """Write the whole working tree (tracked edits and untracked non-ignored
    files: a run measures the tree under review) as a git tree object, through
    a private index so the real one is not touched: one per process, since a
    `mutants-diff` and a `gates-remote` may snapshot at once. Returns the
    tree's id."""
    index = git(
        "rev-parse", "--git-path", f"mutants-remote-{os.getpid()}.index",
        check=True, capture_output=True, text=True,
    ).stdout.strip()
    index_path = Path(index)
    if not index_path.is_absolute():
        index_path = ROOT / index_path
    env = dict(os.environ, GIT_INDEX_FILE=str(index_path))
    try:
        # Seeded from HEAD, so a tracked file keeps the mode git records: where
        # `core.fileMode` is off (Windows), a fresh index adds every file as
        # 100644, and the remote could not run the executable stand-in for
        # cargo (`select_tests.py`).
        seeded = git("read-tree", "HEAD", env=env, capture_output=True, text=True)
        if seeded.returncode != 0:
            raise RuntimeError(f"git read-tree HEAD failed:\n{seeded.stderr}")
        # A fresh index re-adds every file, flooding stderr with CRLF warnings;
        # silence it on success only.
        added = subprocess.run(
            ["git", "add", "-A"], cwd=ROOT, env=env, capture_output=True, text=True
        )
        if added.returncode != 0:
            raise RuntimeError(f"git add -A failed:\n{added.stderr}")
        written = git("write-tree", env=env, capture_output=True, text=True)
        if written.returncode != 0:
            raise RuntimeError(f"git write-tree failed:\n{written.stderr}")
        return written.stdout.strip()
    finally:
        index_path.unlink(missing_ok=True)


def extract_tree(tree: str, dest: Path) -> None:
    """Extract git tree `tree` into `dest`, an empty folder (created if absent)."""
    dest.mkdir(parents=True, exist_ok=True)
    # The whole archive is read before extracting: streamed through a pipe, `git archive`
    # twice sat unexited after writing every member (once for 35 minutes, not reproduced
    # since).
    archived = subprocess.run(
        ["git", "archive", "--format=tar", tree],
        cwd=ROOT,
        capture_output=True,
    )
    if archived.returncode != 0:
        raise RuntimeError(
            f"git archive {tree} failed: {archived.stderr.decode(errors='replace')}"
        )
    with tarfile.open(fileobj=io.BytesIO(archived.stdout), mode="r|") as archive:
        archive.extractall(dest, filter="data")


def remove_tree(path: Path) -> None:
    """`shutil.rmtree`, clearing the read-only bit of a file it cannot delete: a test's
    scratch output can hold one (`team_compiler`'s unwritable-deploy test), which left a
    whole copy, `target/` included, behind on Windows."""

    def make_writable(function, failed, _error):
        os.chmod(failed, stat.S_IWRITE)
        function(failed)

    shutil.rmtree(path, onexc=make_writable)


@contextlib.contextmanager
def snapshot_source(tree: str):
    """Extract git `tree`, the run's snapshot, to a fresh folder under `LOCAL_TMPDIR` for the
    run's length and yield its path. Everything the run reads from the tree comes from there,
    so it measures the tree it was given (the job's tree a recheck reruns,
    `HEAD`'s for the rolling job's listing), whatever an
    edit or a merge changed in the live tree since. A fresh name per call, not one per process,
    so two copies open at once never share a folder. The folder is removed at the end; a
    removal that fails is a warning, never an error that would replace the finished run's
    result."""
    LOCAL_TMPDIR.mkdir(parents=True, exist_ok=True)
    source = Path(tempfile.mkdtemp(dir=LOCAL_TMPDIR, prefix="source-"))
    try:
        extract_tree(tree, source)
        yield source
    finally:
        try:
            remove_tree(source)
        except OSError as error:
            print(f"warning: could not remove the run's copy {source}: {error}",
                  file=sys.stderr, flush=True)


def try_lock(handle) -> bool:
    """Take the OS lock on `handle`'s first byte without waiting; False when another
    process holds it."""
    handle.seek(0)
    try:
        if os.name == "nt":
            import msvcrt

            msvcrt.locking(handle.fileno(), msvcrt.LK_NBLCK, 1)
        else:
            import fcntl

            fcntl.flock(handle, fcntl.LOCK_EX | fcntl.LOCK_NB)
    except OSError:
        return False
    return True


def unlock(handle) -> None:
    handle.seek(0)
    if os.name == "nt":
        import msvcrt

        msvcrt.locking(handle.fileno(), msvcrt.LK_UNLCK, 1)
    else:
        import fcntl

        fcntl.flock(handle, fcntl.LOCK_UN)


def tree_lock_path() -> Path:
    """`.tmp/mutants.tree.lock`, serializing this tree's result folders
    between the runs that write them (`mutants.diff/`, `extra_mutants.out/`,
    `mutants.rolling/` and their `.old` siblings): each worktree's own, so a
    run in one never waits on another's. Resolved under `ROOT` at call time,
    so a patched `ROOT` gets its own; under `.tmp`, never `target/`, which a
    clean deletes under a holder."""
    path = ROOT / ".tmp" / "mutants.tree.lock"
    path.parent.mkdir(parents=True, exist_ok=True)
    return path


@contextlib.contextmanager
def run_lock(path: Path | None = None):
    """Hold the file lock `path` names: a run that needs it while another run
    holds it waits rather than racing for what it guards. There are five,
    always taken in this order where a run needs more than one —
    `mutants_diff.diff_lock_path()` for the whole of a diff run,
    `tree_lock_path()` for this tree's result folders, `RUN_LOCK` for this
    machine's build slots, `REMOTE_LOCK` for the VPS's clone and `REMOTE_REF`,
    and `COST_LOCK` innermost around the cost table's fold. `RUN_LOCK` is the
    default and is resolved at the call, not when the module loads, so a test
    patching it holds the patched file. A diff run takes a lock of its own,
    never the tree lock for its
    wait, because it holds its lock while it waits for this machine's
    driver, which takes the tree lock to file a whole-crate job. A lock is
    never taken twice at once by one process: a second handle on the same
    file waits forever on Windows, so a caller must not hold a lock its
    callee takes. Every entry point snapshots
    the tree first, so a waiting run measures the tree as it stood when its
    command started, whatever is edited or merged while it waits; a chain of
    commands would snapshot each run only when the one before ends. The lock
    is the OS's, released with the process, so a killed run leaves none
    behind."""
    path = RUN_LOCK if path is None else path
    path.parent.mkdir(parents=True, exist_ok=True)
    with open(path, "a+b") as handle:
        if not try_lock(handle):
            print(f"another mutation run holds {path.name}: this one waits, its snapshot taken",
                  flush=True)
            while not try_lock(handle):
                time.sleep(LOCK_POLL_SECONDS)
        try:
            yield
        finally:
            unlock(handle)


def snapshot(tree: str | None = None) -> str:
    """Commit `tree`, else the whole working tree (`working_tree`), to
    `refs/mutants/remote`. Returns the tree. A caller that already wrote the
    tree passes it, so what the remote runs is what it measured, not a
    second read of a tree the maintainer may have edited since."""
    tree = tree or working_tree()
    commit = git(
        "commit-tree", tree, "-p", "HEAD", "-m", "mutants remote snapshot",
        check=True, capture_output=True, text=True,
    ).stdout.strip()
    git("update-ref", REMOTE_REF, commit, check=True)
    return tree


def remote_state(host: str) -> tuple[str | None, str | None]:
    """The remote clone's HEAD and tree (None without a clone), in one call.
    Raises when the call fails or runs past `POLL_CALL_TIMEOUT_SECONDS`."""
    out = ssh(
        host,
        f"git -C {REMOTE_BASE}/tree rev-parse HEAD 'HEAD^{{tree}}' 2>/dev/null || true",
        capture_output=True, text=True, timeout=POLL_CALL_TIMEOUT_SECONDS,
    )
    if out.returncode != 0:
        raise RuntimeError(f"probing {host} failed:\n{out.stderr}")
    out = out.stdout.splitlines()
    head, tree = (out[0], out[1]) if len(out) == 2 else (None, None)
    return head, tree


def transfer(host: str, remote_head: str | None) -> None:
    """Send the snapshot as a bundle and check it out remotely. Raises when the
    call fails or runs past `TRANSFER_TIMEOUT_SECONDS`."""
    incremental = remote_head is not None and git(
        "cat-file", "-e", f"{remote_head}^{{commit}}"
    ).returncode == 0
    bundle = tempfile.NamedTemporaryFile(suffix=".bundle", delete=False)
    bundle.close()
    try:
        if incremental:
            git("bundle", "create", bundle.name, REMOTE_REF, f"^{remote_head}",
                check=True)
            print(f"sending incremental bundle (past remote HEAD {remote_head[:12]})",
                  flush=True)
        else:
            git("bundle", "create", bundle.name, REMOTE_REF, check=True)
            print("sending full bundle", flush=True)
        remote = (
            f"mkdir -p {REMOTE_BASE} && cd {REMOTE_BASE} && "
            "(test -d tree/.git || git init -q tree) && cat > snapshot.bundle && "
            "cd tree && git fetch -q ../snapshot.bundle refs/mutants/remote && "
            "git checkout -q --force --detach FETCH_HEAD && git clean -fdq"
        )
        with open(bundle.name, "rb") as data:
            ssh(host, remote, stdin=data, check=True, timeout=TRANSFER_TIMEOUT_SECONDS)
    finally:
        Path(bundle.name).unlink(missing_ok=True)


def test_threads_arg(test_threads: int) -> str:
    """The `--test-threads` argument nextest takes directly, without libtest's `--`."""
    return f"--test-threads={test_threads}"


# The `.cargo/mutants.toml` keys `check_test_config` accepts: those that pick which
# mutants run, their timeouts, and the test command's parts `test_command` builds.
# cargo-mutants honors all of them; the extra kinds' pass reads `exclude_globs`
# (which files its mutants land in), the timeout keys and the test command's parts.
# `exclude_re` it ignores without diverging — its mutants' names never match a
# cargo-mutants spelling, and `.cargo/extra_mutants.toml` holds its own exclusions —
# and `gitignore` it cannot see, its snapshot copies holding no gitignored file.
# `examine_globs` is not accepted: it would narrow cargo-mutants' run alone.
TEST_CONFIG_KEYS = {
    "test_tool", "additional_cargo_args", "additional_cargo_test_args", "timeout_multiplier",
    "minimum_test_timeout", "gitignore", "exclude_globs", "exclude_re", "profile",
}
# Nextest's exit codes the runs read: tests ran and one failed, or the build failed.
TEST_RUN_FAILED = 100
BUILD_FAILED = 101


def check_test_config(config: dict) -> None:
    """Raises `ValueError` for a parsed `.cargo/mutants.toml` the two runners would not
    test alike: a `test_tool` other than nextest; a key outside `TEST_CONFIG_KEYS`
    (`features`, `examine_globs`); or an `additional_cargo_test_args` entry
    other than `--test-threads=`, which `sized_config` overwrites and
    `test_command` drops. Both `sized_config` and `test_command` call it, so such
    an edit stops both runners until the key is handled in both."""
    tool = config.get("test_tool", "cargo")
    if tool != "nextest":
        raise ValueError(f"mutants.toml: unsupported test_tool {tool!r}")
    unknown = sorted(set(config) - TEST_CONFIG_KEYS)
    if unknown:
        raise ValueError(f"mutants.toml: keys the extra kinds' pass does not honor: {unknown}")
    dropped = [
        arg for arg in config.get("additional_cargo_test_args", [])
        if not arg.startswith("--test-threads=")
    ]
    if dropped:
        raise ValueError(
            "mutants.toml: additional_cargo_test_args entries the runs would "
            f"drop (only --test-threads= is kept): {dropped}"
        )


def test_command(crate: str, config: dict, test_threads: int) -> list[str]:
    """The command that tests `crate` the way a mutation run does: `cargo nextest run -p
    <crate>` plus `config`'s `profile` (nextest's `--cargo-profile`, cargo-mutants'
    `--profile`), its `additional_cargo_args` and `test_threads` threads,
    `config` being a parsed `.cargo/mutants.toml` that `check_test_config` accepts. The
    file's own `additional_cargo_test_args` is dropped, the same swap `sized_config`
    makes for cargo-mutants."""
    check_test_config(config)
    profile = ["--cargo-profile", config["profile"]] if "profile" in config else []
    return [
        "cargo", "nextest", "run", "-p", crate, *profile,
        *config.get("additional_cargo_args", []),
        test_threads_arg(test_threads),
    ]


def sized_config(cpus: int, *, source: Path) -> str:
    """`source`'s `.cargo/mutants.toml` (the run's copy of its tree) as text,
    with each of the `JOBS` cargo processes (`--jobs`) given `cpus // JOBS`
    logical CPUs for test threads, so together they
    use every CPU without oversubscribing it. The scripts run cargo-mutants at a low
    priority instead of holding CPUs back (`below_normal`), so the machine
    stays usable. The VPS's build cap (`--jobserver-tasks`) is
    cargo-mutants' own option, so a VPS shard's script puts it on the command
    line: in `additional_cargo_args` it would reach `cargo nextest run`."""
    config = tomllib.loads((source / ".cargo/mutants.toml").read_text(encoding="utf-8"))
    check_test_config(config)
    half = max(1, cpus // JOBS)
    # The file's `test_tool` is nextest, which takes `--test-threads`
    # directly, without libtest's `--`.
    config["additional_cargo_test_args"] = [test_threads_arg(half)]
    lines = []
    for key, value in config.items():
        # A float (`timeout_multiplier`) dumps as a TOML float: `3.0`, never `3`.
        serializable = isinstance(value, (str, int, float, bool)) or (
            isinstance(value, list) and all(isinstance(item, str) for item in value)
        )
        if not serializable:
            raise TypeError(f"cannot write mutants.toml key {key!r}: {value!r}")
        # JSON escapes are valid TOML basic-string escapes.
        lines.append(f"{key} = {json.dumps(value)}")
    return "\n".join(lines) + "\n"


@contextlib.contextmanager
def local_config(source: Path):
    """`source`'s `.cargo/mutants.toml` (the run's copy of its tree) sized
    for this machine's CPUs by `sized_config`, written to a file of its own
    under `LOCAL_TMPDIR`, removed when the `with` ends: each run's `--config`
    names its own file, so two runs never share one. A run killed while it
    holds the file leaves it: one small file under `LOCAL_TMPDIR` that
    nothing reads again."""
    LOCAL_TMPDIR.mkdir(parents=True, exist_ok=True)
    handle, path = tempfile.mkstemp(
        dir=LOCAL_TMPDIR, prefix="mutants.local.", suffix=".toml"
    )
    try:
        with os.fdopen(handle, "w", encoding="utf-8", newline="\n") as file:
            file.write(sized_config(os.cpu_count() or 2, source=source))
        yield Path(path)
    finally:
        Path(path).unlink(missing_ok=True)


def below_normal() -> dict:
    """`subprocess` keyword arguments that start cargo-mutants at a below-normal
    priority, which every process it starts inherits (cargo, rustc, the
    linker, the test binaries): the run takes every CPU cycle the user's own
    work leaves idle, and yields the rest. On Windows the class is inherited
    by children by definition; on Linux the nice value is."""
    if os.name == "nt":
        return {"creationflags": subprocess.BELOW_NORMAL_PRIORITY_CLASS}
    return {"preexec_fn": lambda: os.nice(10)}


def tmpdir_env() -> dict:
    """`os.environ` with `TMP`, `TEMP` and `TMPDIR` pointed at `LOCAL_TMPDIR`:
    Rust's `temp_dir` reads `TMP` then `TEMP` on Windows and `TMPDIR`
    elsewhere, so a run's copies of the tree and every cargo child's
    temporary files share the one folder the antivirus exclusion covers."""
    folder = str(LOCAL_TMPDIR)
    return {**os.environ, "TMP": folder, "TEMP": folder, "TMPDIR": folder}


def local_mutants(
    args: list[str], source: Path, selection: Path | None = None
) -> subprocess.CompletedProcess:
    """Runs `cargo-mutants mutants <args> --jobs <JOBS>` here on `source`, the
    run's copy of its snapshot, sized by `local_config` and at `below_normal`
    priority, its copies of the tree in `LOCAL_TMPDIR` (`tmpdir_env`). `args`
    names the run's `--output`. With a `selection` (a coverage map's
    `selection.json`), cargo-mutants runs cargo through `STAND_IN`, so each
    mutant runs the tests covering its lines; the stand-in's
    `select_tests.NO_TESTS_PASS_VAR` is set too, since the Linux-built map can
    name tests this platform does not build.
    Without one, the run's env holds no `CARGO` and none of the stand-in's
    variables (`select_tests.REQUIRED_VARS` and `select_tests.NO_TESTS_PASS_VAR`),
    whatever this process's holds. Raises `RuntimeError` when a selection is
    given and PATH has no cargo."""
    LOCAL_TMPDIR.mkdir(parents=True, exist_ok=True)
    env = {
        name: value
        for name, value in tmpdir_env().items()
        if name != "CARGO"
        and name not in (*select_tests.REQUIRED_VARS, select_tests.NO_TESTS_PASS_VAR)
    }
    if selection is not None:
        cargo = shutil.which("cargo")
        if cargo is None:
            raise RuntimeError("no cargo on PATH for the coverage map's stand-in to run")
        env |= {
            "CARGO": str(STAND_IN),
            "UTW_REAL_CARGO": cargo,
            "UTW_MUTANTS_SOURCE": str(source),
            "UTW_MUTANTS_SELECTION": str(selection),
            select_tests.NO_TESTS_PASS_VAR: "1",
        }
    # cargo-mutants itself, not `cargo mutants`: cargo sets `CARGO` to itself
    # for a subcommand, which would replace the stand-in.
    with local_config(source) as config:
        return subprocess.run(
            [
                "cargo-mutants", "mutants", *args, "--dir", str(source),
                "--jobs", str(JOBS), "--config", str(config),
            ],
            cwd=source,
            env=env,
            **below_normal(),
        )


# The Windows status of a process that lost its console: it never starts.
# A killed-build sign (`KILLED_BUILD_SIGNS`), and in a test phase's output the
# mark of a test binary that ran nothing.
LOST_CONSOLE = "0xc0000142"
# What a build killed or starved for reasons outside the mutant leaves in its log, lowercase:
# rustc killed by the OOM killer, the linker killed by it (gcc's `collect2`), LLVM or rustc
# out of memory, a Windows process that lost its console, a link that failed (a mutant
# changes Rust code, which compiled; a Windows SDK update had removed the system libraries),
# and a full disk on Linux or Windows.
KILLED_BUILD_SIGNS = (
    "sigkill", "signal 9 [killed]", "llvm error: out of memory", "memory allocation of",
    LOST_CONSOLE, "error: linking with",
    "no space left on device", "there is not enough space on the disk",
)


def unviable_build(code: int | None, out: str) -> bool:
    """Whether a failed build is the mutant's own: `True` only when cargo reported
    a crate that could not compile — exit `BUILD_FAILED` with "could not compile"
    in the output — and the log shows no sign the build was killed or starved for
    reasons outside the mutant (`KILLED_BUILD_SIGNS`: a killed rustc, a full
    disk). Anything else — another code, a build script's failure, cargo itself
    dying — is `False`, meaning the mutant went untested."""
    lowered = out.lower()
    return (
        code == BUILD_FAILED
        and "could not compile" in lowered
        and not any(sign in lowered for sign in KILLED_BUILD_SIGNS)
    )


def caught_by_tests(outcome: dict, out_dir: Path) -> bool:
    """Whether a mutant's `CaughtMutant` outcome is a catch: its test phase ended
    as nextest ends a run in which tests failed (exit code 100,
    `{"Failure": 100}` in outcomes.json), and its log, when it is here, shows no
    test binary that lost its console (`LOST_CONSOLE`) — one ran nothing, so it
    caught nothing. `out_dir` is the `mutants.out` the outcome's `log_path` is
    read under; a caught mutant's log is not always there (`REMOTE_FETCH_LIST`
    leaves them behind), and a missing log cannot clear the catch."""
    if not any(
        phase["phase"] == "Test"
        and phase.get("process_status") == {"Failure": TEST_RUN_FAILED}
        for phase in outcome.get("phase_results", [])
    ):
        return False
    log_path = outcome.get("log_path")
    return not (
        log_path
        and (out_dir / log_path).exists()
        and LOST_CONSOLE
        in (out_dir / log_path).read_text(encoding="utf-8", errors="replace").lower()
    )


# Nextest's status lines for a test it stopped at its time limit and for a
# failed test. The status word opens the line after spaces, followed by ` [`
# and the test's duration, so a test name holding the word does not match.
TIMEOUT_STATUS = re.compile(r"^ *TIMEOUT \[", re.MULTILINE)
FAIL_STATUS = re.compile(r"^ *FAIL \[", re.MULTILINE)


def starved_catches(out_dir: Path) -> list[str]:
    """The names of the `CaughtMutant` outcomes under `out_dir` (a
    `mutants.out`) whose log shows a test nextest stopped at its time limit
    (`TIMEOUT_STATUS`) and no failed test (`FAIL_STATUS`). Such a mutant stays
    caught. But on a machine running other work beside the shard, that work
    rather than the mutant may have slowed the test past the limit, so its log
    is worth a look. A caught mutant whose log is not here is not listed
    (`REMOTE_FETCH_LIST` leaves those behind).

    A sharded run's `out_dir` holds a `mutants.out` per shard (`shard_outputs`):
    the list is theirs, in shard order."""
    if shards := shard_outputs(out_dir):
        return [name for shard in shards for name in starved_catches(shard)]
    path = out_dir / "outcomes.json"
    if not path.exists():
        return []
    starved = []
    for outcome in json.loads(path.read_text(encoding="utf-8"))["outcomes"]:
        log_path = outcome.get("log_path")
        if (
            outcome["summary"] != "CaughtMutant"
            or not log_path
            or not (out_dir / log_path).exists()
        ):
            continue
        log = (out_dir / log_path).read_text(encoding="utf-8", errors="replace")
        if TIMEOUT_STATUS.search(log) and not FAIL_STATUS.search(log):
            starved.append(outcome["scenario"]["Mutant"]["name"])
    return starved


def killed_builds(out_dir: Path) -> list[str]:
    """The mutants under `out_dir` (a `mutants.out`) that went untested: those
    cargo-mutants reported unviable although their build failed outside the
    mutant's own compilation — killed or starved for reasons outside it, or
    failed another way (`unviable_build` rules it) — and those it filed as a
    `Failure` (a cargo process that ended without an exit code, by a signal or
    a status cargo-mutants does not classify), which no list holds, so
    the counts would come up short without a word. A test killed for memory is
    a caught mutant, as intended: the mutant made the test blow up. A VPS
    unit's memory cap kills a rustc that outgrows it, and cargo-mutants files
    the failed build as unviable, so the mutant goes untested without a miss or
    an error: 18 of a VPS run's 19 mutants went that way once, eframe's dependency
    tree outgrowing 6 GiB. Windows has no OOM killer: a rustc out of memory
    there aborts with "memory allocation of N bytes failed". A build that lost
    its console fails to start with 0xC0000142 (273 of 274 mutants
    filed unviable that way once), and a full disk's write fails either OS.

    Also those it filed as caught although nothing proves the tests caught it
    (`caught_by_tests` reads the outcome and the log the same way here):
    cargo-mutants counts any nonzero exit of the test phase as a catch, and
    nextest exits 100 only when tests failed; any other code means its run
    broke before or around the tests, as a process that lost its console
    would. A catch by that code is untested too when the log shows a test
    binary that never started (`LOST_CONSOLE`): it ran nothing, so it caught
    nothing.

    A sharded run's `out_dir` holds a `mutants.out` per shard (`shard_outputs`):
    the list is theirs, in shard order."""
    if shards := shard_outputs(out_dir):
        return [name for shard in shards for name in killed_builds(shard)]
    path = out_dir / "outcomes.json"
    if not path.exists():
        return []
    killed = []
    for outcome in json.loads(path.read_text(encoding="utf-8"))["outcomes"]:
        if outcome["summary"] == "Failure" and isinstance(outcome["scenario"], dict):
            killed.append(outcome["scenario"]["Mutant"]["name"])
            continue
        if outcome["summary"] == "CaughtMutant":
            if not caught_by_tests(outcome, out_dir):
                killed.append(outcome["scenario"]["Mutant"]["name"])
            continue
        if outcome["summary"] != "Unviable" or not outcome.get("log_path"):
            continue
        log = (out_dir / outcome["log_path"]).read_text(encoding="utf-8", errors="replace")
        build = next(
            (
                phase.get("process_status")
                for phase in outcome.get("phase_results", [])
                if phase["phase"] == "Build"
            ),
            None,
        )
        code = build.get("Failure") if isinstance(build, dict) else None
        if not unviable_build(code, log):
            killed.append(outcome["scenario"]["Mutant"]["name"])
    return killed


def shard_outputs(out_dir: Path) -> list[Path]:
    """The `mutants.out` of each shard under `out_dir`, a mutation driver
    job's results (`shard-<k>/mutants.out`), in shard order; empty for any
    other run's."""
    shards = [path for path in out_dir.glob("shard-*") if path.name[6:].isdigit()]
    return [path / "mutants.out" for path in sorted(shards, key=lambda p: int(p.name[6:]))]


def local_mutants_version() -> str:
    return subprocess.run(
        ["cargo", "mutants", "--version"],
        cwd=ROOT, check=True, capture_output=True, text=True,
    ).stdout.strip()


def remote_refusal(host: str, lane_shard: bool = True) -> str | None:
    """Why `just gates-remote`, or the checkpoint's pipeline before it, cannot
    use the remote now, or None. The caller holds `REMOTE_LOCK`:
    `remote_disk_use` empties `REMOTE_TMPDIR`, which is safe only while the
    lock keeps the gates from placing work there. It refuses:

    - while the host cannot be reached, which includes a status call or the
      disk call stopped after `POLL_CALL_TIMEOUT_SECONDS`, and the disk call
      failing;
    - while `just gates-remote` runs there, since it rewrites the remote
      clone;
    - with `lane_shard`, while the mutation driver's VPS lane runs a shard
      there (`SHARD_UNIT`), since both would build on the host at once;
    - below the disk's free floor (`disk_refusal`).

    The pipeline's pre-check passes `lane_shard` False: `just gates-remote`,
    which runs after the checkpoint, holds the lane and waits for its shard."""
    try:
        gates = ssh(
            host, f"systemctl is-active --quiet {GATES_UNIT}", timeout=POLL_CALL_TIMEOUT_SECONDS
        ).returncode
        if gates == 255:
            return f"cannot reach {host}"
        if gates == 0:
            return f"`just gates-remote` is running on {host}: start the new run when it ends"
        if lane_shard:
            shard = ssh(
                host, f"systemctl is-active --quiet {SHARD_UNIT}",
                timeout=POLL_CALL_TIMEOUT_SECONDS,
            ).returncode
            if shard == 255:
                return f"cannot reach {host}"
            if shard == 0:
                return (
                    f"the mutation driver's VPS lane is running a shard on {host}: start the "
                    f"new run when it ends, after creating {VPS_HOLD} there, or the lane "
                    "takes its next shard first"
                )
    except subprocess.TimeoutExpired:
        return f"cannot reach {host}"
    try:
        used, free = remote_disk_use(host)
    except (OSError, subprocess.CalledProcessError, subprocess.TimeoutExpired):
        return f"cannot reach {host}"
    return disk_refusal(used, free)


def remote_disk_use(host: str) -> tuple[int, int]:
    """Empties `REMOTE_TMPDIR`, then returns the bytes `REMOTE_BASE` holds and the
    bytes free on its disk. Called only once `remote_refusal` knows no gates run
    there, so all the folder holds is leftovers: the scratch folders of tests
    that remove theirs at their end, which a failing test skips (16,786 of
    them on 2026-10-22, when the mutation runs' caught mutants shared the
    folder). Raises when the call fails or runs past
    `POLL_CALL_TIMEOUT_SECONDS`, a status call's bound: a removal cut off
    there keeps what it removed, and the next call goes on from there."""
    out = ssh(
        host,
        f'd="{REMOTE_TMPDIR}"; mkdir -p "$d" && '
        'find "$d" -mindepth 1 -maxdepth 1 -exec rm -rf -- {} + && '
        f"du -sk {REMOTE_BASE} | cut -f1 && "
        f"df -Pk {REMOTE_BASE} | awk 'NR == 2 {{print $4}}'",
        capture_output=True, text=True, check=True, timeout=POLL_CALL_TIMEOUT_SECONDS,
    ).stdout
    used, free = out.split()
    return int(used) * 1024, int(free) * 1024


def disk_refusal(used: int, free: int) -> str | None:
    """A refusal when `REMOTE_BASE`'s disk has less than `REMOTE_FREE_FLOOR` free
    (`used`, what the folder holds, and `free` in bytes, `remote_disk_use`), naming
    the cleanup and who to ask when it is not enough; None, after printing both
    figures, otherwise."""
    figures = (
        f"{used / 2**30:.1f} GiB in {REMOTE_BASE}, {free / 2**30:.1f} GiB free "
        f"(floor {REMOTE_FREE_FLOOR / 2**30:.0f} GiB)"
    )
    if free < REMOTE_FREE_FLOOR:
        return (
            f"remote disk: {figures}: below the floor. RUNBOOK \"The scratch folder\"'s remote "
            "cleanup frees the clone's build cache; if that cannot lift the floor, ask the "
            "maintainer before starting the run"
        )
    print(f"remote disk: {figures}", flush=True)
    return None


def remote_memory_max(host: str) -> int:
    """The MemoryMax, in bytes, of a unit started on `host` now: its available
    memory less `REMOTE_MEMORY_RESERVE`. Printed, since it is the figure a
    build killed at the cap is read against. Raises when the call fails or
    runs past `POLL_CALL_TIMEOUT_SECONDS`."""
    meminfo = ssh(
        host, "awk '/^MemAvailable:/ {print $2}' /proc/meminfo",
        capture_output=True, text=True, check=True, timeout=POLL_CALL_TIMEOUT_SECONDS,
    ).stdout
    available = int(meminfo) * 1024
    cap = available - REMOTE_MEMORY_RESERVE
    if cap <= 0:
        raise RuntimeError(
            f"only {available / 2**30:.2f} GiB available on {host}: no memory cap to start under"
        )
    print(
        f"remote memory cap: {cap / 2**30:.2f} GiB ({available / 2**30:.2f} GiB available "
        f"on {host}, less {REMOTE_MEMORY_RESERVE / 2**30:.0f} GiB for the host)",
        flush=True,
    )
    return cap


# Run by the host's python3 in a VPS shard's folder, its stdout the list the shard's
# fetch packs (`driver.fetch_shard`): every file of a cargo-mutants shard's `mutants.out`
# but a caught mutant's log, and every file of an extra shard's `extra_mutants.out` (the
# extra pass's `run.json`, `missed_<crate>.txt` and outcome tsvs are all small). Those
# logs are never read here (`killed_builds` reads the unviable ones', the triage the
# survivors'), and a test that fails by printing big values fills them: pes_savefile's
# 900 caught logs came to 6.1 GB of a whole run's 6.1, which the link fetched at 41 KB/s.
# An outcomes.json this cannot read (missing, cut short by a shard killed mid-write,
# another cargo-mutants' shape) keeps every log: a program that failed would fail every
# retry of the fetch, and the job would wait on that shard for good.
REMOTE_FETCH_LIST = """\
import json, os
caught = set()
try:
    with open("mutants.out/outcomes.json", encoding="utf-8") as f:
        for outcome in json.load(f)["outcomes"]:
            # caught_by_tests' exit-code half: a catch whose tests never
            # failed keeps its log (its lost-console half is Windows-only).
            tested = any(
                phase["phase"] == "Test" and phase.get("process_status") == {"Failure": 100}
                for phase in outcome.get("phase_results", [])
            )
            if outcome["summary"] == "CaughtMutant" and outcome.get("log_path") and tested:
                caught.add(os.path.normpath(os.path.join("mutants.out", outcome["log_path"])))
except Exception:
    caught = set()
for base in ("mutants.out", "extra_mutants.out"):
    for folder, _, files in os.walk(base):
        for name in sorted(files):
            path = os.path.normpath(os.path.join(folder, name))
            if path not in caught:
                print(path)
"""


def oom_warning(events: list[str]) -> str | None:
    """The warning for a remote run whose cgroup's `memory.events` lines
    (`events`) count an `oom_kill`, or None when they count none."""
    counts = dict(parts for line in events if len(parts := line.split()) == 2)
    oom_kill = int(counts.get("oom_kill", 0))
    if not oom_kill:
        return None
    return (
        "the kernel killed processes in the remote run "
        f"(oom_kill {oom_kill}), so its caught counts may include "
        "mutants a kill ended"
    )


def read_lines(path: Path) -> list[str]:
    return path.read_text(encoding="utf-8").splitlines() if path.exists() else []


def timeout_lines(out_dir: Path) -> list[str]:
    """The mutants under `out_dir` (a `mutants.out`) whose tests timed out, as `timeout.txt`'s
    lines tagged `[timeout]` (`timeout_tagged`). They are listed with the survivors, since an
    unexplained timeout is rerun before it counts as caught: in a driver job's `result.json`
    `missed` list, and for a diff run in `mutants.diff/missed_all.txt` too."""
    return [timeout_tagged(line) for line in read_lines(out_dir / "timeout.txt")]


def timeout_tagged(line: str) -> str:
    """`line`, a survivor's line, tagged `[timeout]` after its location, the form a
    timed-out mutant is listed in among the survivors."""
    location, _, what = line.partition(": ")
    return f"{location}: [timeout] {what}"


def run_code(codes: Iterable[int]) -> int:
    """The exit code a run's results combine to: this script's 1 (mutants went
    untested) outranks cargo-mutants' 2 (missed) and 3 (timed out) — a survivor
    is in a driver job's `result.json` `missed` list, an untested mutant in its
    `untested` list. A baseline's 4 stays on top."""
    top = max(codes)
    return 1 if 1 in codes and top < 4 else top


# How a recheck files the outcome of a survivor it reran, by the outcome's word:
# caught, still a survivor, a survivor that timed out (`timeout_tagged`), or not
# tested. The extra pass writes these words itself (`extra_mutants.decided_lines`
# reads them back), and `CARGO_OUTCOMES` turns cargo-mutants' into them. Both are read by index, so
# an outcome with no entry fails loudly rather than being filed as anything.
RECHECK_FILING = {
    "caught": "caught",
    "missed": "survivor",
    "timeout": "timeout",
    "unviable": "untested",
    "untested": "untested",
}
# cargo-mutants' summary of a mutant's outcome, in `outcomes.json`, as the word
# `RECHECK_FILING` files. `Failure` is a mutant one of whose cargo processes ended
# without an exit code, by a signal or a status cargo-mutants does not classify
# (`killed_builds`).
CARGO_OUTCOMES = {
    "CaughtMutant": "caught",
    "MissedMutant": "missed",
    "Timeout": "timeout",
    "Unviable": "unviable",
    "Failure": "untested",
}


def recheck_counts(filing: dict[str, str]) -> str:
    """`filing`, a recheck's survivor lines to their `RECHECK_FILING` words,
    counted by word as its print line says them."""
    filed = list(filing.values())
    return (
        f"{filed.count('caught')} caught, {filed.count('untested')} untested, "
        f"{filed.count('timeout')} timed out, {filed.count('survivor')} still missed"
    )


def recheck_windows(
    missed: list[str], crate: str, tree: str, out: Path
) -> dict[str, str]:
    """Rerun the `missed` survivors (missed.txt lines) of `crate`'s job in
    one cargo-mutants run on this machine, on the full suite. They are the
    survivors a driver job's `driver.recheck_survivors` lists: a VPS shard's that a
    `#[cfg(windows)]` test may catch (WINDOWS_ONLY_TESTS) though Linux cannot
    run it, and, once the job's coverage map has come, every survivor of this
    machine's shards, whether or not that shard selected its tests by the
    map: the map, built on Linux, cannot name such a test. `--re` names each
    mutant escaped and anchored, `-p` `crate`, the job's own, `--output` the
    folder `out` (a folder in the driver's job folder, `recheck/`). It runs
    on `tree`, the git tree the job ran, whose lines the survivors name.

    Returns each line of `missed` to its filing: its outcome's, through
    `CARGO_OUTCOMES` and `RECHECK_FILING`, except that a line `killed_builds`
    finds in the run is not tested. That includes a `CaughtMutant` outcome
    that `caught_by_tests` does not prove (failed tests, and no lost-console
    log), since cargo-mutants files any nonzero test exit in `caught.txt`.
    Not tested either: a line with no outcome in the run's `outcomes.json`,
    and every line when the run did not finish, which it reports:
    cargo-mutants could not be started (an `OSError`, such as Windows
    refusing a command line too long for it), its baseline failed with exit
    4, or it wrote no `outcomes.json`."""
    # An earlier recheck's results are not this one's: a run that fails before
    # cargo-mutants rotates them away would read them otherwise.
    if out.exists():
        remove_tree(out)
    pattern = "^(" + "|".join(re.escape(line) for line in missed) + ")$"
    args = ["-p", crate, "--re", pattern, "--output", str(out)]
    print(f"rechecking {len(missed)} survivors on this machine, on the full suite", flush=True)
    with snapshot_source(tree) as source:
        try:
            run = local_mutants(args, source)
        except OSError as error:
            print(f"the recheck could not start ({error}), so its mutants are filed untested")
            return dict.fromkeys(missed, "untested")
    results = out / "mutants.out"
    outcomes_path = results / "outcomes.json"
    if run.returncode == 4 or not outcomes_path.exists():
        print(
            f"the recheck did not finish (exit {run.returncode}), "
            "so its mutants are filed untested"
        )
        return dict.fromkeys(missed, "untested")
    outcomes = json.loads(outcomes_path.read_text(encoding="utf-8"))["outcomes"]
    killed = set(killed_builds(results))
    filing = dict.fromkeys(missed, "untested")
    for outcome in outcomes:
        if not isinstance(outcome["scenario"], dict):
            continue
        filed = RECHECK_FILING[CARGO_OUTCOMES[outcome["summary"]]]
        name = outcome["scenario"]["Mutant"]["name"]
        if name in filing:
            filing[name] = "untested" if name in killed else filed
    return filing


def recheck_windows_extra(
    missed: list[str], crate: str, tree: str, out: Path
) -> dict[str, str]:
    """`recheck_windows` for the extra kinds' survivors of `crate`'s job
    (`WINDOWS_ONLY_EXTRA`): one `extra_mutants.run_crate` of `crate`, `only`
    restricting it to just the `missed` lines, on `tree`, the git tree the
    VPS's pass ran, whose lines they name. The crate's folder comes from a
    copy of that tree, the way `run_crate` finds it, never from this
    checkout. The run writes into `out` (a folder in the driver's job folder,
    `recheck-extra/`), removed first so a finish retried
    reads no earlier run's leftovers; never into the tree's
    `extra_mutants.out/`.

    Returns each line of `missed`, as given, to its filing: the outcome the
    run wrote for it (`extra_mutants.decided_lines`), through
    `RECHECK_FILING`. A line with no outcome (the run never reached it) is
    not tested, and so is every line when the run raises."""
    import extra_mutants  # deferred: extra_mutants imports this module

    # An earlier finish's results are not this one's: a rerun that fails
    # before writing them would otherwise leave them to be read again.
    if out.exists():
        remove_tree(out)
    with snapshot_source(tree) as source:
        try:
            crate_rel = extra_mutants.crate_dir(crate, source).relative_to(source.resolve())
            extra_mutants.run_crate(
                crate, list(EXTRA_KINDS), only=set(missed), source=source, out=out
            )
        except (SystemExit, Exception) as error:
            # A traceback here would stop the job's finish over a rerun it
            # can do without: the lines are filed untested instead.
            print(
                f"the recheck of {crate} did not finish ({error}), "
                "so its survivors are filed untested"
            )
            return dict.fromkeys(missed, "untested")
    decided = extra_mutants.decided_lines(out, list(EXTRA_KINDS), crate_rel)
    filing: dict[str, str] = {}
    for line in missed:
        outcome = decided.get(line)
        filing[line] = "untested" if outcome is None else RECHECK_FILING[outcome]
    return filing


def windows_only_extra(missed: list[str]) -> list[str]:
    """The lines of `missed`, an extra pass's survivors, in Windows-only code
    (`WINDOWS_ONLY_EXTRA`)."""
    return [
        line
        for line in missed
        if any(pattern.search(line) for pattern in WINDOWS_ONLY_EXTRA)
    ]


def rechecks_here() -> bool:
    """Whether this machine reruns a remote extra pass's Windows-only
    survivors (`recheck_remote_extra`): on Windows."""
    return os.name == "nt"


def recheck_remote_extra(
    missed: list[str], crate: str, tree: str, out: Path
) -> dict[str, str]:
    """A remote extra pass's survivors (`missed`) of `crate`'s job in
    Windows-only code (`windows_only_extra`), rerun here by
    `recheck_windows_extra` on `tree` under the build slot, into `out`, where
    `rechecks_here` says so, else listed as not
    rechecked. Returns `recheck_windows_extra`'s filing of the lines it
    reran; a line it did not rerun is absent, so the filing is empty when
    nothing reran. The slot is only taken past the early returns: a
    finish whose extra survivors need no build never waits on it."""
    windows_extra = windows_only_extra(missed)
    if not windows_extra:
        return {}
    if not rechecks_here():
        print("Windows-only extra mutants, not rechecked:")
        for line in windows_extra:
            print(f"  {line}")
        return {}
    with run_lock():
        filing = recheck_windows_extra(windows_extra, crate, tree, out)
    print(
        "rechecked on this machine (Windows-only extra mutants): " + recheck_counts(filing)
    )
    return filing


def crate_folder(file: str) -> Path:
    """The folder of the crate a mutant lives in, under `ROOT`: the nearest
    `Cargo.toml` above its `file` field."""
    folder = (ROOT / file).parent
    while not (folder / "Cargo.toml").exists() and folder.parent != folder:
        folder = folder.parent
    return folder


def mutant_crate(file: str) -> str:
    """The crate a mutant lives in: the name of its `crate_folder`
    (`crates/libs/pes_savefile/src/...` -> `pes_savefile`,
    `crates/studio_core/src/...` -> `studio_core`). Counting path components
    instead named `studio` and `studio_core`, which sit directly under
    `crates/`, both `src`."""
    return crate_folder(file).name


def load_cost_cache() -> dict[str, dict[str, float]]:
    """`COST_CACHE`: `mutant` (crate -> mean seconds per mutant
    on this machine) and `baseline` (crate -> the baseline seconds of the last
    shard here that ran it on the full suite); empty tables when no run has written them yet.
    Any other table a cache holds, which an older version wrote, is left out,
    so the next write drops it. A cache in the
    older flat form (crate -> median seconds per mutant) seeds `mutant` with
    its values, minus the `src` key of the old crate naming: a median left
    out the timeouts and the cold builds, so it underestimates, but it is
    still nearer than the size fallback."""
    if not COST_CACHE.exists():
        return {"mutant": {}, "baseline": {}}
    cache = json.loads(COST_CACHE.read_text(encoding="utf-8"))
    if isinstance(cache.get("mutant"), dict) and isinstance(cache.get("baseline"), dict):
        return {"mutant": cache["mutant"], "baseline": cache["baseline"]}
    seeds = {crate: seconds for crate, seconds in cache.items() if crate != "src"}
    return {"mutant": seeds, "baseline": {}}


def cost_per_mutant(crate: str, cache: dict[str, dict[str, float]]) -> float:
    """A crate's measured mean seconds per mutant, or the size fallback when
    it has never run here: `1 + nonblank_lines / 1000` over
    `crates/**/<crate>/src/**/*.rs` (overestimates the mid-size crates, which
    errs toward more shards)."""
    if crate in cache["mutant"]:
        return cache["mutant"][crate]
    nonblank = 0
    for src in ROOT.glob(f"crates/**/{crate}/src/**/*.rs"):
        nonblank += sum(
            1
            for line in src.read_text(encoding="utf-8", errors="replace").splitlines()
            if line.strip()
        )
    return 1 + nonblank / 1000


def estimate_seconds(crates: list[str]) -> float:
    """The estimated wall seconds of running these mutants (one crate name per
    mutant) on this machine: the unmutated baseline, which runs alone first,
    then every mutant's cost over the two jobs. The baseline is the largest
    measured for any of the crates: a cold build of the mutated packages in a
    fresh copy of the tree, a minute where a mutant takes seconds, so it
    dominates a small diff (once 64 s of a 270 s run, while counting it as
    one mutant estimated the run at 80 s)."""
    cache = load_cost_cache()
    costs = [cost_per_mutant(crate, cache) for crate in crates]
    baseline = max(
        (cache["baseline"].get(crate, DEFAULT_BASELINE_SECONDS) for crate in set(crates)),
        default=0.0,
    )
    return baseline + sum(costs) / 2


def update_cost_cache(out_dir: Path, crate: str) -> None:
    """Fold the measured costs of the run in `out_dir`, a `mutants.out` this
    machine wrote for `crate`'s job, into `COST_CACHE` under `crate`. `mutant`
    is the mean of the summed phase durations over every mutant outcome,
    caught, missed, timed out or unviable alike, replacing the old value when
    the run had at least 5 of them (below that the mean is noise): each
    listed mutant is one of these, and the mean carries what a median
    dropped, a timeout's whole test timeout and each job's first, cold build
    (40-60 s). The baseline's duration is recorded when the run
    decided at least one mutant. A run with a killed build changes nothing:
    its durations time
    the failure, not the tests (273 builds once lost their console in
    23 s), and would pull later estimates down."""
    path = out_dir / "outcomes.json"
    if not path.exists() or killed_builds(out_dir):
        return
    durations = []
    baseline = None
    for outcome in json.loads(path.read_text(encoding="utf-8"))["outcomes"]:
        scenario = outcome["scenario"]
        seconds = sum(phase["duration"] for phase in outcome["phase_results"])
        if isinstance(scenario, dict):
            durations.append(seconds)
        elif scenario == "Baseline":
            baseline = seconds
    with run_lock(COST_LOCK):
        cache = load_cost_cache()
        if len(durations) >= 5:
            cache["mutant"][crate] = statistics.mean(durations)
        if durations and baseline is not None:
            cache["baseline"][crate] = baseline
        COST_CACHE.parent.mkdir(parents=True, exist_ok=True)
        temp = COST_CACHE.with_suffix(".tmp")
        temp.write_text(json.dumps(cache, indent=1) + "\n", encoding="utf-8")
        os.replace(temp, COST_CACHE)


def set_aside(results: Path) -> None:
    """Move a results folder to `<name>.old`, replacing the older one, so a run's results
    outlive the next run's start. An empty folder, a run that landed nothing, is removed
    instead: kept, it would replace the results before it at the next run's start."""
    if not results.exists():
        return
    if not any(results.iterdir()):
        results.rmdir()
        return
    old = results.with_name(results.name + ".old")
    if old.exists():
        remove_tree(old)
    move_results(results, old)


def move_results(folder: Path, target: Path) -> None:
    """`folder.rename(target)`, a PermissionError retried for up to
    MOVE_RETRY_SECONDS: a handle on a results folder (the antivirus, an
    indexer) releases shortly after a run ends, and a move denied once left a
    run's later crates unstarted. Any other error raises at once; still denied
    past the bound raises a RuntimeError naming both folders, chained to the
    last PermissionError."""
    deadline = time.monotonic() + MOVE_RETRY_SECONDS
    while True:
        try:
            folder.rename(target)
            return
        except PermissionError as error:
            if time.monotonic() >= deadline:
                raise RuntimeError(
                    f"cannot move {folder} to {target}: still denied "
                    f"after {MOVE_RETRY_SECONDS} s"
                ) from error
            time.sleep(0.5)


def extra_run_record() -> Path:
    """`extra_mutants.out/run.json`: the record `--remote-extra` writes of its
    extra pass, the crate, the wall seconds and the outcome counts, beside the
    survivors in `missed_<crate>.txt`, where the shard's fetch brings both
    home. Resolved under `ROOT` at call time so mutants_test's patched `ROOT`
    never reads the real one."""
    return ROOT / "extra_mutants.out" / "run.json"


def record_extra_run(crate: str, counts: dict, seconds: float) -> None:
    path = extra_run_record()
    path.parent.mkdir(exist_ok=True)
    temp = path.with_name(path.name + ".tmp")
    temp.write_text(
        json.dumps({"crate": crate, "seconds": seconds, "counts": dict(counts)})
        + "\n",
        encoding="utf-8",
    )
    os.replace(temp, path)


def list_mutants(selection: list[str], config: Path, source: Path) -> list[dict]:
    """The mutants `cargo mutants <selection> --config config` would test in `source`
    (the job's extracted tree, which `driver.queue` lists its shards and extra
    pass on; `selection` is `["-p", crate]` or a diff run's
    `["-p", crate, "--in-diff", path]`), from
    `--list --json` on this machine: each entry's `file` is the source path
    (slash-separated, relative to the tree, what examine/exclude globs match
    whole) and `name` the string the run's outcomes and missed.txt carry."""
    listed = subprocess.run(
        ["cargo", "mutants", *selection, "--list", "--json",
         "--config", str(config)],
        # UTF-8, not the Windows locale's code page: each mutant's `diff` quotes the source,
        # and characters such as `●` and `⏵` hold bytes cp1252 has no character for, which
        # killed the reader thread and left the listing empty.
        cwd=source, capture_output=True, text=True, encoding="utf-8",
    )
    if listed.returncode != 0:
        raise RuntimeError(f"listing {' '.join(selection)} failed:\n{listed.stderr}")
    return json.loads(listed.stdout) if listed.stdout.strip() else []


def remote_host() -> str | None:
    """`STUDIO_MUTANTS_REMOTE` from the process, else (Windows) from the user's
    registry environment. A process started before the variable was set, such as
    an IDE's or an agent's shell, does not see it, and would silently keep every
    driver job it queues on this PC. An empty value in the process opts out."""
    host = os.environ.get("STUDIO_MUTANTS_REMOTE")
    if host is None and os.name == "nt":
        import winreg

        try:
            with winreg.OpenKey(winreg.HKEY_CURRENT_USER, "Environment") as key:
                host = winreg.QueryValueEx(key, "STUDIO_MUTANTS_REMOTE")[0]
        except OSError:
            host = None
    return host or None


def main(argv: list[str]) -> int:
    # A survivor's line quotes the source, any character of it, and a log file
    # opened in Windows' cp1252 refuses some. A test's StringIO takes them all.
    if isinstance(sys.stdout, io.TextIOWrapper):
        sys.stdout.reconfigure(encoding="utf-8")
    usage = (
        "usage: mutants.py --remote-extra <crate> "
        "[--selection <path>] [--shard <k>/<n>] [--source <path>] [--diff <path>]"
    )
    if argv[1:2] != ["--remote-extra"] or len(argv) < 3:
        print(usage)
        return 1
    # A mutation driver job's extra shard runs this inside the VPS lane's
    # unit (`driver.extra_script`): `--shard` its (k, n) share, `--source`
    # the job's extracted tree — an archive, not a git repository, so no
    # git tree is read; `--diff` its diff, whose changed lines alone
    # the pass tests, for a diff job; and `--selection`
    # naming the coverage map the job built first, each mutant's test
    # phase running the tests covering its lines. The pass runs the
    # `EXTRA_KINDS` mutants in copies
    # of `--source`, its output in `extra_mutants.out/`, where the shard
    # script's `mv` takes it.
    # No lock, no refusal: the unit is alone on its tree.
    import extra_mutants  # deferred: extra_mutants imports this module

    selection = source = shard = lines = None
    args = argv[3:]
    i = 0
    while i < len(args):
        if args[i] in ("--selection", "--shard", "--source", "--diff"):
            if i + 1 == len(args):
                print(usage)
                return 1
            if args[i] == "--selection":
                selection = Path(args[i + 1])
            elif args[i] == "--source":
                source = Path(args[i + 1])
            elif args[i] == "--diff":
                lines = extra_mutants.diff_lines(Path(args[i + 1]).read_bytes())
            else:
                parts = args[i + 1].split("/")
                if (
                    len(parts) != 2
                    or not all(part.isdigit() for part in parts)
                    or int(parts[1]) == 0
                    or int(parts[0]) >= int(parts[1])
                ):
                    print(usage)
                    return 1
                shard = (int(parts[0]), int(parts[1]))
            i += 2
        else:
            print(usage)
            return 1
    _, counts, seconds = extra_mutants.run_crate(
        argv[2], list(EXTRA_KINDS), selection=selection,
        lines=lines, shard=shard, source=source, jobs=REMOTE_EXTRA_JOBS,
    )
    record_extra_run(argv[2], counts, seconds)
    return 1 if counts["untested"] else 0


if __name__ == "__main__":
    sys.exit(main(sys.argv))
