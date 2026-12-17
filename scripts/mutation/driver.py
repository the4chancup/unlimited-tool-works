"""`just driver`: the mutation driver, one process per machine taking
cargo-mutants shards from a queue of jobs.

`just driver queue <crate> [--shards N] [--extra]` adds a job: a whole-crate
run of `<crate>` at the committed `HEAD`, cut into shards of about
`SHARD_SECONDS` but never more than it has mutants, or into N shards with
`--shards N`. `--extra` adds the crate's
extra pass (the extra kinds cargo-mutants does not make) as extra shards,
numbered after the cargo-mutants ones so the markers, claims, fetches,
restarts and finish work on them unchanged. Either lane runs them through
the job's own `mutants.py --remote-extra` (`extra_args`): the VPS lane in
its unit (`extra_script`), this PC's lane in a child process
(`pc_extra_shard`).
`just mutants-diff` and `just mutants-closure` queue diff jobs
(`mutants_diff.py`) on the working tree: one per crate with a mutant on the
changed lines, but none for a crate in `mutants.EXCLUDED_CRATES` (`queue`).
Each carries the diff, so its cargo-mutants shards test the diff's mutants
alone and its extra shards the extra mutants on the diff's changed lines.
A lane is a machine taking the queue's shards, named in the markers below:
`pc` for this one, `vps` for the host `STUDIO_MUTANTS_REMOTE` names.
`just driver run [--once]` starts this PC's lane, which runs one shard at a
time and then waits for more; with `--once` it stops when nothing is left.
Both lanes take the oldest job's shards first, a rolling job's (below) only
when no other job has one left. So the first queued job waits at most one
shard, and where several lanes share the queue, the faster one takes more.
`just driver status` prints each lane's state and its queue, then the
crates the rolling job would run next with their last runs' lengths, `hold` pauses
a lane once the shard it runs ends, and `release` lets it take shards again;
each takes `--lane pc|vps|both`. `just driver stop` ends this PC's lane: the
process running `driver.py run` itself, not the shells a detached start puts
above it, with the shard it runs, which goes back to the queue at the next start.

A job is sent to the VPS as it is queued, unless no host is set or the crate
is in `mutants.LOCAL_ONLY_CRATES`; it also stays here when the send fails
(`send` lists how). Its source, `job.json`, a diff job's
`in.diff` and the `.todo` markers are copied into the VPS's queue, and this
PC keeps the job with a `sent.json` and no marker, since two machines cannot
share one rename. The
VPS lane (`run --lane vps`, a service that `just driver deploy` installs
there) takes a sent job's shards, so they go on while this PC is off, and
keeps their results there; it finishes no job. Before its first shard of a
job it builds the job's coverage map, so each mutant of its shards runs only
the tests that cover the mutant's lines — the extra kinds' included when
the job has extra shards. This PC's lane takes the
shards of every job, a sent job's by renaming its marker on the VPS. Between
its shards it syncs each sent job with the VPS (`sync`): a claim it lost goes
back to `.todo` there, the shards the VPS ended are fetched, and so is the
map once the VPS has built it. A cargo-mutants shard this PC runs while the
map is here selects its tests by it too; one it runs before the map comes,
and every extra shard it runs, runs the full suite. The lane finishes each
job once all its shards are done. For a sent job, the finish first removes the VPS's copy, then reruns here, on the full
suite, the VPS's survivors that only a Windows-only test catches. Once the
map has come, it reruns every survivor of this PC's shards too, since the
map, built on Linux, names no Windows-only test. A survivor a rerun did not
test is filed untested, and one it timed out stays a survivor, tagged
`[timeout]`.

This PC's lane also runs the rolling job, which keeps whole-crate runs going
with nobody waiting on them. Whenever the queue holds no job, `run` without
`--once` queues a crate whose folder changed since its last whole-crate run,
in more than the comments and whitespace `code_tokens` leaves out
(`unmeasured`), and that has a mutant to run, the one checked longest ago
first (`queue_rolling`), with its extra pass. With no such crate it queues
nothing until a commit changes one. A rolling job is queued only once it
is sent, so it needs a VPS host. Its finish files it under
`mutants.rolling/<crate>/` in the tree the
driver runs from, as it files every whole-crate job, for the triage that
ends with `just mutants-checked`.

Everything lives under `DRIVER`, one folder per machine shared by every tree
(`VPS_DRIVER` on the VPS):

    guard.lock               held by the running driver for its whole life
    hold-<lane>              while it exists, the lane claims no new shard, and
                             this PC's lane queues no rolling job and finishes
                             no job whose finish builds here (`builds_here`)
    driver.log               the VPS lane's output, appended by its service
    bin/                     the VPS lane's scripts, installed by `deploy`
    tmp/                     the VPS lane's TMPDIR, emptied when the lane starts
                             and before and after a job's coverage map and
                             each shard
    queue/<job>/             <job> is <UTC %Y%m%dT%H%M%S>-<crate>; name order is queue order
      job.json               {"crate", "commit", "tree", "args", "shards", "extra",
                             "queued"}, and "rolling": true for a rolling job,
                             "diff": true for a diff job; "extra_pass": true for
                             a job queued with the extra pass; `commit` is the
                             `HEAD` it was queued from, `tree` that commit's
                             tree, or a diff job's working tree; `extra`
                             counts the last shards, which run the extra
                             pass instead of cargo-mutants
      in.diff                a diff job's diff
      sent.json              {"host": host}: on this PC, a job sent to the VPS
      source/                the job's tree, extracted once
      mutants-vps.toml       the VPS lane's cargo-mutants config for the job
      map.sh                 the VPS lane's script for the job's coverage map
      map.log                its output
      mutants.json           the job's mutants, as the map lists them
      selection.json         the tests covering each mutant's lines, the map's result;
                             missing when the map failed; on this PC, fetched from
                             the VPS (`fetch_map`) and removed at the finish
      selection.json.tmp     on this PC: a fetch of `selection.json` being written,
                             replaced by the next fetch and removed at the finish
      map-exit               the map's exit code, or `killed`, as text, written last;
                             on this PC too once fetched, and kept at the finish
      shard-<k>.todo         an empty marker for each shard not taken yet
      shard-<k>.<lane>       the marker, renamed by the lane that took the shard; a
                             sent job's `.pc` is on the VPS, and here while this PC
                             runs the shard; this PC touches the VPS's while it
                             runs, and the VPS lane, with no `.todo` left, takes
                             back one untouched for `STALE_CLAIM_SECONDS`
                             (`claim_stale`)
      shard-<k>.sh           the VPS lane's script for the shard
      shard-<k>/             the shard's cargo-mutants `--output` folder; a VPS
                             shard's also holds its `log`, `exit` and memory figures,
                             on this PC once fetched; an extra shard's holds its
                             `extra_mutants.out` instead of `mutants.out`
      shard-<k>.done         the shard's exit code, as text, written last
      shard-<k>.fetched      on the VPS: the shard's results are on this PC, and
                             removed there
      baseline-<lane>.json   {"timeout": seconds}, after the lane's first shard of the job
      recheck/               on this PC: a sent job's full-suite rerun of the
                             survivors `recheck_survivors` lists, run when the job
                             finishes
      recheck-extra/         on this PC: the same for the job's extra survivors
                             in Windows-only code
    done/<job>/              a diff job once every shard is done, with
                             result.json: {"code", "missed", "untested",
                             "rechecked", "starved"}, the run's exit code
                             and its mutant lists ("starved": caught only by
                             a test stopped at the time limit); the diff
                             command that queued it moves it on to its
                             tree's `mutants.diff/<crate>/`. A whole-crate
                             job, the rolling job's or not, goes to
                             `mutants.rolling/<crate>/` instead, with the
                             same result.json, the crate's earlier one set
                             aside as `<crate>.old`, and `launched_from.txt`
                             (its commit) written last

A lane takes a shard by renaming its marker, which only one lane can do.
A restarted driver goes on from the folders:

- each shard its lane had taken but not ended goes back to `.todo`, its
  partial results removed (for a sent job, the VPS's marker goes back at
  the next `sync`);
- on this PC, a job in the VPS's queue that no job here will fetch, queued
  more than `STALE_SEND_SECONDS` ago, is removed there (`remove_orphans`);
- each job whose shards all ended is finished.

An error ends the driver as a stop does, and the next start resumes the same way.
"""

import argparse
import calendar
import contextlib
import functools
import getpass
import gzip
import json
import math
import os
import re
import shlex
import shutil
import subprocess
import sys
import tarfile
import tempfile
import threading
import time
from collections.abc import Callable, Iterable
from pathlib import Path

import extra_mutants
import mutants
import mutants_diff
import rm_mutant_copies

sys.path.insert(0, str(Path(__file__).resolve().parents[1] / "gates"))
import build_slot  # noqa: E402

# Beside the cost table: this machine's, whichever tree queues or runs.
DRIVER = mutants.COST_CACHE.with_name("driver")
LANE = "pc"
# The VPS lane's folder, as the driver running there sees it, and the same
# folder in an ssh command, relative to the remote home.
VPS_DRIVER = Path.home() / mutants.REMOTE_DRIVER
REMOTE_DRIVER = mutants.REMOTE_DRIVER
SHARD_UNIT = mutants.SHARD_UNIT
# The length a job's shards are cut to (`shard_count`): queued work waits at
# most one shard for a lane, and a driver stopped midway loses one shard's
# work, not the job's.
SHARD_SECONDS = 1800
# The estimate, in seconds, from which a job gets at least two shards
# (`shard_count`), so both lanes can take one: below it, the second lane's own
# baseline (a cold build and test, about a minute) eats what the halving saves.
TWO_SHARD_SECONDS = 240
POLL_SECONDS = 60
# How long this PC's lane waits, after its rolling job queued nothing, before
# it tries again: a try extracts the whole tree unless `NOTHING_LEFT` holds the
# commit, too much for every poll.
ROLLING_RETRY_SECONDS = 30 * 60
# How old a job is when a lane's start takes it for one nothing will finish
# and removes it: a `.tmp` job in the lane's queue (on the VPS, a send stopped
# midway whose own removal failed with the link; on this PC, a queue cut off
# before it could remove its own, as a restart can leave one), and on this
# PC's lane, a job in the VPS's queue with no sent job here (`remove_orphans`).
# A job still being written is younger, a send's calls bounded by
# `mutants.TRANSFER_TIMEOUT_SECONDS`.
STALE_SEND_SECONDS = 24 * 3600
# How often this PC's lane touches its claim's marker on the VPS while it runs
# a sent job's shard (`refreshing`), and how long a marker goes untouched before
# the VPS lane takes the shard back (`claim_stale`): a few missed touches, so a
# short outage of the link costs no shard run twice.
REFRESH_SECONDS = 5 * 60
STALE_CLAIM_SECONDS = 4 * REFRESH_SECONDS
ON_WINDOWS = os.name == "nt"
# Each memory figure a VPS shard's unit copies from its cgroup, and the name
# the shard folder keeps it under.
MEMORY_FILES = {"memory.peak": "memory_peak", "memory.events": "memory_events"}
# The hosts whose last call failed, so an outage is printed once and not at
# every turn.
unreachable: set[str] = set()
# The crates this process found with no mutant to run (`queue`), each to the
# commit it was listed at. The rolling job passes over such a crate while HEAD
# is that commit, and lists it again at another, which may have given it its
# first mutant. A restarted driver finds each again at the cost of one listing.
NO_MUTANTS: dict[str, str] = {}
# The commits at which this process found no crate left for the rolling job: a
# try at one of them extracts no tree to find the same answer.
NOTHING_LEFT: set[str] = set()
# One token of a Rust source (`code_tokens`). A block comment holding another
# matches nothing, nor does an unclosed string: such a file is not read. A run
# of operators is one token, so `& &` never reads as `&&`; a `?` is always one
# of its own, so a call moved to the line after it changes nothing.
RUST_TOKEN = re.compile(
    r"""
    (?P<space>\s+)
  | (?P<comment>//[^\n]*|/\*(?:(?!/\*|\*/)[\s\S])*\*/)
  | (?P<code>
        [bc]?r(?P<hashes>\#*)"[\s\S]*?"(?P=hashes)
      | [bc]?"(?:\\[\s\S]|[^"\\])*"
      | b?'(?:\\(?:u\{[^}]*\}|x..|.)|[^'\\])'
      | '\w+
      | \w+
      | [()\[\]{},;?]
      | [^\w\s"'()\[\]{},;?/]+
      | /(?!\*)
    )
    """,
    re.VERBOSE,
)


def jobs() -> list[Path]:
    """The queued jobs, oldest first; a job still being written (`.tmp`) is not one."""
    folder = DRIVER / "queue"
    if not folder.exists():
        return []
    return sorted(p for p in folder.iterdir() if p.is_dir() and not p.name.endswith(".tmp"))


def read_job(job: Path) -> dict:
    return json.loads((job / "job.json").read_text(encoding="utf-8"))


def shard_number(marker: Path) -> int:
    """`k` of a `shard-<k>.<anything>` marker."""
    return int(marker.name.split(".")[0][len("shard-"):])


def cargo_shards(spec: dict) -> int:
    """How many of `spec`'s `shards` are cargo-mutants shards: the job's
    `extra` last shards run the extra pass instead. A job without the key
    (queued before it existed) has none."""
    return spec["shards"] - spec.get("extra", 0)


def queue(
    crate: str, shards: int | None = None, extra: int | None = 0, rolling: bool = False,
    diff: bytes | None = None, tree: str | None = None,
) -> Path | None:
    """Queue a whole-crate run of `crate` at `HEAD`'s commit, in `shards` shards, or
    as many as its estimate needs (`shard_count`), at most one per mutant
    listed. `extra` adds that many
    extra shards of the crate's extra pass (the extra kinds), numbered
    after the cargo-mutants ones; None means as many as the pass's estimate
    needs, at most one per mutant, from its listing on the extracted source.
    With `diff` (a diff's bytes, kept as the job's `in.diff`) the job is a diff
    job: its source is `tree` (the working tree the diff was taken against,
    `mutants.working_tree`), its cargo-mutants shards test the diff's mutants
    alone (`mutant_args`) and its extra pass the extra mutants on the diff's
    changed lines (`extra_mutants.in_lines`).
    A job with neither kind of mutant is not queued, before anything is
    sent; a whole-crate one records its crate in `NO_MUTANTS`, with the
    commit it read.
    A job queued with the extra pass (`extra` None or a positive count) records
    `"extra_pass": true` in `job.json`; one queued without (`extra` 0) has no such key, so the
    record says whether the pass was the run's.
    The job is written under a `.tmp` name and moved to its name when
    complete (`mutants.move_results`), so a driver never sees half a job.
    Before the move it is sent to the VPS (`send`), unless no host is set or
    the crate is in `mutants.LOCAL_ONLY_CRATES`; it also stays here when the
    send fails (`send` lists how), and this PC's lane runs all its shards.
    The folder being written is removed on any exception, a Ctrl+C included,
    and so is the VPS's copy of a job already sent.
    `rolling` marks the job as the rolling job's (`queue_rolling`); such a
    job that stays is not queued at all: a rolling job is a whole-crate run
    of hours, which goes to the VPS.
    A crate in `mutants.EXCLUDED_CRATES` gets no job, whatever the kind. A
    whole-crate job is not queued while the queue holds a whole-crate job of
    its crate, since the later finish would replace the earlier one's
    results under `mutants.rolling/<crate>/`; a diff job is filed elsewhere.
    Returns the job's folder, or None when no job was queued."""
    if crate in mutants.EXCLUDED_CRATES:
        print(f"driver: {crate} not queued: it is in mutants.EXCLUDED_CRATES", flush=True)
        return None
    if diff is None:
        for other in jobs():
            try:
                spec = read_job(other)
            except FileNotFoundError:
                continue  # finished, and moved, since it was listed
            if spec["crate"] == crate and not spec.get("diff"):
                print(f"driver: {crate} not queued: {other.name}, a whole-crate job of "
                      f"{crate}, is already queued", flush=True)
                return None
    commit = mutants.git(
        "rev-parse", "HEAD", check=True, capture_output=True, text=True
    ).stdout.strip()
    if tree is None:
        tree = mutants.git(
            "rev-parse", f"{commit}^{{tree}}", check=True, capture_output=True, text=True
        ).stdout.strip()
    moment = time.gmtime()
    job = DRIVER / "queue" / f"{time.strftime('%Y%m%dT%H%M%S', moment)}-{crate}"
    building = job.with_name(job.name + ".tmp")
    (DRIVER / "queue").mkdir(parents=True, exist_ok=True)
    building.mkdir()
    sent = False
    # Nothing claims a `.tmp` job left in the queue, and the lane's start
    # removes one only once it is older than `STALE_SEND_SECONDS`: any
    # exception, a Ctrl+C too, removes it here, and the VPS's copy once the
    # job was sent, since no lane would ever finish it.
    try:
        source = building / "source"
        mutants.extract_tree(tree, source)
        record = {"crate": crate, "commit": commit, "tree": tree, "args": ["-p", crate]}
        if extra != 0:
            record["extra_pass"] = True
        if diff is not None:
            record["diff"] = True
            (building / "in.diff").write_bytes(diff)
        if shards is None:
            with mutants.local_config(source) as config:
                listed = mutants.list_mutants(
                    mutant_args(building, record), config, source
                )
            # No shard is left without a mutant of its own, and a diff touching
            # no cargo-mutants mutant gets no cargo-mutants shard.
            shards = min(shard_count(mutants.estimate_seconds([crate] * len(listed))), len(listed))
        if extra is None:
            crate_rel, rows, _, _ = extra_mutants.listed(
                crate, source, list(mutants.EXTRA_KINDS)
            )
            if diff is not None:
                rows = extra_mutants.in_lines(
                    rows, crate_rel, source, extra_mutants.diff_lines(diff)
                )
            # A crate with no extra mutant gets no shard to run a baseline for
            # nothing, and no shard is left without a mutant of its own.
            extra = 0
            if rows:
                extra = min(shard_count(mutants.estimate_seconds([crate] * len(rows))), len(rows))
        if shards + extra == 0:
            # A job with no shard cannot be sent (`upload` has no marker to
            # write), and kept here it would file a clean run that measured
            # nothing.
            mutants.remove_tree(building)
            if diff is not None:
                print(f"driver: {crate} not queued: no mutant in the diff", flush=True)
            else:
                NO_MUTANTS[crate] = commit
                print(f"driver: {crate} not queued: it has no mutant to run", flush=True)
            return None
        total = shards + extra
        record.update({
            "shards": total, "extra": extra,
            "queued": time.strftime("%Y-%m-%dT%H:%M:%SZ", moment),
        })
        if rolling:
            record["rolling"] = True
        mutants_diff.replace_text(building / "job.json", json.dumps(record))
        for k in range(total):
            (building / f"shard-{k}.todo").touch()
        host = mutants.remote_host()
        sent = (
            host is not None and crate not in mutants.LOCAL_ONLY_CRATES
            and send(host, building, job.name)
        )
        if rolling and not sent:
            mutants.remove_tree(building)
            print(f"driver: {crate} not queued: a rolling job is a whole-crate run of hours, "
                  "which goes to the VPS, and this one was not sent there", flush=True)
            return None
        if sent:
            # The VPS holds the job's markers alone. The source stays for the
            # rechecks this PC runs on the VPS's results, and for the shards
            # this PC's lane claims.
            mutants_diff.replace_text(building / "sent.json", json.dumps({"host": host}))
            for k in range(total):
                (building / f"shard-{k}.todo").unlink()
        mutants.move_results(building, job)
    except BaseException:
        if building.exists():
            mutants.remove_tree(building)
        if sent:
            remove_remote(host, remote_job(job))
        raise
    where = f", sent to {host}" if sent else ""
    counts = f"{shards} shards"
    if extra:
        counts += f" and {extra} extra shards"
    print(f"driver: {crate} queued in {counts}, as {job.name}{where}", flush=True)
    return job


def mutant_args(job: Path, spec: dict) -> list[str]:
    """The cargo-mutants selection of `job`, whose `job.json` is `spec`: its
    `args`, and for a diff job `--in-diff` naming the job's `in.diff`. Built
    where it is used, never kept in `job.json`: the job's folder is another
    path on the VPS."""
    if spec.get("diff"):
        return [*spec["args"], "--in-diff", str(job / "in.diff")]
    return list(spec["args"])


def queue_rolling() -> Path | None:
    """The rolling job's next crate queued, as a rolling job with its extra
    pass: the workspace crate checked longest ago (`pick`), leaving out
    `mutants.LOCAL_ONLY_CRATES`, `mutants.EXCLUDED_CRATES`, each crate
    unchanged since its last whole-crate run (`unmeasured`) and each crate
    `NO_MUTANTS` records at `HEAD`'s commit, read once here. The crates are
    listed on a copy of `HEAD`'s tree (the tree the job's runs measure), so
    an edit or a merge in the checkout cannot reach the list. A crate
    `queue` finds with no mutant to run at that commit joins `NO_MUTANTS`,
    and the next one is picked. Returns the job's folder, or None when
    nothing was queued: no VPS host is set, the job was not queued for
    another reason (`queue`), or no crate is left, which `NOTHING_LEFT`
    then records for `HEAD`'s commit."""
    if mutants.remote_host() is None:
        print("driver: no rolling job: STUDIO_MUTANTS_REMOTE names no VPS host", flush=True)
        return None
    head = mutants.git(
        "rev-parse", "HEAD", check=True, capture_output=True, text=True
    ).stdout.strip()
    if head in NOTHING_LEFT:
        return None
    checked, launched = mutants_diff.read_checked(mutants_diff.CHECKED), launched_times()
    with mutants.snapshot_source(f"{head}^{{tree}}") as source:
        crates = unmeasured(rolling_crates(source), checked, head)
    while crates := {crate for crate in crates if NO_MUTANTS.get(crate) != head}:
        crate = pick(crates, checked, launched, commit_date)
        job = queue(crate, extra=None, rolling=True)
        if NO_MUTANTS.get(crate) != head:
            return job
    NOTHING_LEFT.add(head)
    print(f"driver: no rolling job: no crate is left to run at {head[:9]}", flush=True)
    return None


def rolling_crates(root: Path) -> dict[str, str]:
    """The crates the rolling job may run, of the workspace at `root`: all but
    `mutants.LOCAL_ONLY_CRATES` and `mutants.EXCLUDED_CRATES`, each with its
    folder's path from `root`."""
    return {
        crate: folder.resolve().relative_to(root.resolve()).as_posix()
        for crate, folder in extra_mutants.workspace_crates(root).items()
        if crate not in mutants.LOCAL_ONLY_CRATES | mutants.EXCLUDED_CRATES
    }


def unmeasured(crates: dict[str, str], checked: dict[str, str], head: str) -> set[str]:
    """Those of `crates` (each with its folder) whose folder at commit `head`
    holds other code (`same_code`) than its last whole-crate run measured, at
    the commit its kept run's `launched_from.txt` holds or the one `checked` records.
    A crate with neither commit is one of them, and so is one whose commits
    git no longer has: the diff fails, and says nothing about the folder.
    The run's exit code is not read: a rerun of the same code would mostly
    end the same way, for hours, and `just mutants <crate>` orders one."""

    def measured(crate: str, folder: str) -> bool:
        record = mutants_diff.ROLLING / crate / "launched_from.txt"
        commits = [checked[crate]] if crate in checked else []
        if record.exists():
            commits.append(record.read_text(encoding="utf-8").strip())
        return any(same_code(commit, head, folder) for commit in commits)

    return {crate for crate, folder in crates.items() if not measured(crate, folder)}


def same_code(old: str, new: str, folder: str) -> bool:
    """Whether `folder` holds the same code at commits `old` and `new`: the
    same files with the same bytes, but for `.rs` files whose `code_tokens`
    are the same. False when git lacks a commit, or a file differs that
    `code_tokens` cannot read."""
    diff = mutants.git(
        "diff", "--no-renames", "--name-status", "-z", old, new, "--", folder,
        capture_output=True,
    )
    if diff.returncode != 0:
        return False

    def tokens(commit: str, path: str) -> list[str] | None:
        shown = mutants.git("show", f"{commit}:{path}", check=True, capture_output=True)
        return code_tokens(shown.stdout.decode("utf-8", errors="surrogateescape"))

    fields = diff.stdout.decode("utf-8", errors="surrogateescape").split("\0")[:-1]
    return all(
        status == "M" and path.endswith(".rs")
        and (before := tokens(old, path)) is not None and before == tokens(new, path)
        for status, path in zip(fields[::2], fields[1::2], strict=True)
    )


def code_tokens(text: str) -> list[str] | None:
    """The tokens of the Rust source `text`, comments and whitespace left
    out, so two sources with the same list differ in those alone. A doc
    comment is kept in a file that names `clap`, which prints it as a
    command's help. None when `RUST_TOKEN` cannot read the text whole."""
    tokens = []
    at = 0
    while at < len(text):
        match = RUST_TOKEN.match(text, at)
        if match is None:
            return None
        at = match.end()
        token = match.group()
        if match.lastgroup == "space":
            continue
        if match.lastgroup == "comment" and not (
            "clap" in text and token.startswith(("///", "//!", "/**", "/*!"))
        ):
            continue
        tokens.append(token)
    return tokens


def pick(
    crates: Iterable[str], checked: dict[str, str],
    launched: dict[str, int], date: Callable[[str], int],
) -> str:
    """The crate to run next: the first of `by_last_check`'s order."""
    return by_last_check(crates, checked, launched, date)[0][0]


def by_last_check(
    crates: Iterable[str], checked: dict[str, str],
    launched: dict[str, int], date: Callable[[str], int],
) -> list[tuple[str, int]]:
    """`crates`, each with its last check, the oldest first. A crate's last
    check is the later of the commit `checked` records for it, dated by `date`
    (a commit's committer time), and the time its kept whole-crate run ended
    (`launched`): a run's launch commit can be days older than the run, and
    while HEAD stands still every crate's would tie. A crate with neither was
    never checked (-1) and comes first, and a tie breaks on the name."""

    def last_check(crate: str) -> int:
        dates = [date(checked[crate])] if crate in checked else []
        if crate in launched:
            dates.append(launched[crate])
        return max(dates) if dates else -1

    return sorted(((crate, last_check(crate)) for crate in crates),
                  key=lambda pair: (pair[1], pair[0]))


def launched_times() -> dict[str, int]:
    """When each crate's kept run ended: the time its
    `mutants_diff.ROLLING/<crate>/launched_from.txt` was written, the run's
    last write. A run stopped midway writes none, so only finished runs
    count."""
    return {
        record.parent.name: int(record.stat().st_mtime)
        for record in mutants_diff.ROLLING.glob("*/launched_from.txt")
    }


def last_run_seconds(crate: str) -> int | None:
    """How long `crate`'s kept whole-crate run took, from its queuing (its
    `job.json`'s `queued`) to its end (`launched_times`); None when it has
    none."""
    kept = mutants_diff.ROLLING / crate
    try:
        queued = read_job(kept)["queued"]
        ended = (kept / "launched_from.txt").stat().st_mtime
    except FileNotFoundError:
        return None
    return round(ended) - calendar.timegm(time.strptime(queued, "%Y-%m-%dT%H:%M:%SZ"))


def duration(seconds: int) -> str:
    """`seconds` as `status` words them: `25 min` under an hour, `3 h 05 min`
    from one."""
    hours, minutes = divmod(round(seconds / 60), 60)
    return f"{hours} h {minutes:02} min" if hours else f"{minutes} min"


def commit_date(commit: str) -> int:
    """`commit`'s committer time, seconds since the epoch."""
    return int(
        mutants.git(
            "show", "-s", "--format=%ct", commit,
            check=True, capture_output=True, text=True,
        ).stdout
    )


def send(host: str, building: Path, name: str) -> bool:
    """Copy the job being written in `building` into the VPS's queue as `name`:
    its source, `job.json` and `.todo` markers, under a `.tmp` name renamed
    when complete. Returns True when the job is on the VPS. Returns False,
    after printing why, when it stays this PC's:

    - the VPS's cargo-mutants version differs from this PC's, or asking for
      it failed or timed out;
    - a call of the copy failed or timed out. The half-copied job's removal
      there is then attempted (`remove_remote`); one that fails leaves it
      as a `.tmp` job on the VPS, which the lane's start removes once it is
      older than `STALE_SEND_SECONDS` (`recover`). When the last call's
      rename ran there but its reply was lost, the VPS holds the whole job,
      which this PC's lane removes at a later start (`remove_orphans`)."""
    local_version = mutants.local_mutants_version()
    try:
        probe = mutants.ssh(
            host, "~/.cargo/bin/cargo-mutants mutants --version", capture_output=True, text=True,
            timeout=mutants.POLL_CALL_TIMEOUT_SECONDS,
        )
    except (OSError, subprocess.TimeoutExpired) as error:
        print(f"driver: {name} stays on this PC: cannot reach {host}: {error}", flush=True)
        return False
    if probe.returncode != 0:
        print(f"driver: {name} stays on this PC: cannot ask {host} for its cargo-mutants "
              f"version (exit {probe.returncode})", flush=True)
        return False
    remote_version = probe.stdout.strip()
    if remote_version != local_version:
        print(f"driver: {name} stays on this PC: cargo-mutants differs, {local_version} here, "
              f"{remote_version} on {host}", flush=True)
        return False
    remote = f"~/{REMOTE_DRIVER}/queue/{name}"
    try:
        upload(host, building, remote)
    except (OSError, subprocess.CalledProcessError, subprocess.TimeoutExpired) as error:
        print(f"driver: {name} stays on this PC: sending it to {host} failed: {error}",
              flush=True)
        remove_remote(host, f"{remote}.tmp")
        return False
    return True


def upload(host: str, building: Path, remote: str) -> None:
    """`send`'s copy into `<remote>.tmp` and its rename to `remote`; raises on
    any failed call, or one past `mutants.TRANSFER_TIMEOUT_SECONDS`. A diff job's
    `in.diff` goes with its `job.json`."""
    spec = read_job(building)
    ssh_archive(
        host, [spec["tree"]], f"mkdir -p {remote}.tmp/source && tar -xf - -C {remote}.tmp/source",
        mutants.TRANSFER_TIMEOUT_SECONDS,
    )
    for name in ["job.json", *(["in.diff"] if spec.get("diff") else [])]:
        # Bytes, not text: `text=True` would turn `\n` into `\r\n` on Windows.
        mutants.ssh(
            host, f"cat > {remote}.tmp/{name}", input=(building / name).read_bytes(),
            check=True, timeout=mutants.TRANSFER_TIMEOUT_SECONDS,
        )
    markers = " ".join(f"{remote}.tmp/shard-{k}.todo" for k in range(spec["shards"]))
    mutants.ssh(
        host, f"touch {markers} && mv {remote}.tmp {remote}",
        check=True, timeout=mutants.TRANSFER_TIMEOUT_SECONDS,
    )


def ssh_archive(host: str, archived: list[str], remote: str, timeout: float) -> None:
    """Run `remote` on `host` with `git archive --format=tar <archived>` as its
    stdin; raises on a failed call, or one past `timeout` seconds. The
    archive goes through a file under `mutants.LOCAL_TMPDIR` rather than a
    pipe, as `mutants.extract_tree` reads it."""
    mutants.LOCAL_TMPDIR.mkdir(parents=True, exist_ok=True)
    handle, archive = tempfile.mkstemp(dir=mutants.LOCAL_TMPDIR, suffix=".tar")
    os.close(handle)
    try:
        mutants.git("archive", "--format=tar", f"--output={archive}", *archived, check=True)
        with open(archive, "rb") as stream:
            mutants.ssh(host, remote, stdin=stream, check=True, timeout=timeout)
    finally:
        os.unlink(archive)


def remove_remote(host: str, path: str) -> bool:
    """Remove `path` on `host`, best effort: a failure or a timeout is
    printed, not raised. Returns whether `path` was removed."""
    try:
        removed = mutants.ssh(
            host, f"rm -rf {path}", timeout=mutants.POLL_CALL_TIMEOUT_SECONDS
        ).returncode == 0
    except (OSError, subprocess.TimeoutExpired):
        removed = False
    if not removed:
        print(f"driver: could not remove {path} on {host}", flush=True)
    return removed


def sent_host(job: Path) -> str | None:
    """The host `job` was sent to (its `sent.json`), or None for a job that stayed here."""
    sent = job / "sent.json"
    if not sent.exists():
        return None
    return json.loads(sent.read_text(encoding="utf-8"))["host"]


def remote_job(job: Path) -> str:
    """`job`'s folder on the VPS, in an ssh command."""
    return f"~/{REMOTE_DRIVER}/queue/{job.name}"


def try_remote(
    host: str, command: str, timeout: float = mutants.POLL_CALL_TIMEOUT_SECONDS, **kwargs
) -> tuple[subprocess.CompletedProcess | None, str | None]:
    """One `mutants.ssh` call of `command` on `host`, stopped after `timeout`
    seconds: (the call, None) when it exits 0, else (None, its failure:
    an `OSError`, the timeout or a nonzero exit)."""
    try:
        called = mutants.ssh(host, command, timeout=timeout, **kwargs)
    except OSError as error:
        return None, str(error)
    except subprocess.TimeoutExpired:
        return None, f"timed out after {timeout} s"
    if called.returncode != 0:
        return None, f"exit {called.returncode}"
    return called, None


def call_remote(
    host: str, command: str, timeout: float = mutants.POLL_CALL_TIMEOUT_SECONDS, **kwargs
) -> subprocess.CompletedProcess | None:
    """`command` on `host` through `try_remote`. Returns None when the call
    fails or times out. The first failure of an outage is printed; the next
    ones are not, until a call to `host` succeeds again."""
    called, failure = try_remote(host, command, timeout, **kwargs)
    if called is not None:
        unreachable.discard(host)
        return called
    if host not in unreachable:
        unreachable.add(host)
        print(f"driver: a call to {host} failed ({failure}): its jobs wait until it answers",
              flush=True)
    return None


# Renames the job's lowest-numbered `.todo` to `.pc` and prints its number;
# prints nothing when none is left or the folder is gone. `mv` fails when the
# VPS lane renamed the marker first, and the next one is tried. The marker is
# touched before its rename, which keeps the time: a `.pc` with its `.todo`'s
# age, from the send, would look abandoned (`claim_stale`).
CLAIM_SCRIPT = (
    "cd {folder} 2>/dev/null || exit 0; "
    "for todo in $(ls shard-*.todo 2>/dev/null | sort -t- -k2 -n); do "
    'k=${{todo#shard-}}; k=${{k%.todo}}; '
    'touch -c "$todo"; '
    'if mv "$todo" "shard-$k.pc" 2>/dev/null; then echo "$k"; exit 0; fi; '
    "done"
)


def claim_remote(job: Path, host: str) -> int | None:
    """Take a shard of the sent `job` on `host`, where its markers live, and
    mark it here too. Returns its number, or None when none is left or the
    call failed."""
    called = call_remote(
        host, CLAIM_SCRIPT.format(folder=remote_job(job)),
        capture_output=True, text=True,
    )
    if called is None or not called.stdout.strip():
        return None
    k = int(called.stdout.strip())
    (job / f"shard-{k}.{LANE}").touch()
    return k


def refresh(job: Path, k: int) -> None:
    """Touch this PC's marker of shard `k` on the VPS, where `job` was sent,
    best effort. `touch -c` makes no marker the VPS lane has taken back."""
    call_remote(sent_host(job), f"touch -c {remote_job(job)}/shard-{k}.pc")


@contextlib.contextmanager
def refreshing(job: Path, k: int):
    """While shard `k` of `job` runs on this PC's lane, its marker on the VPS
    is refreshed every `REFRESH_SECONDS` (`refresh`), so the VPS lane can tell
    a claim still running from one this PC left (`claim_stale`). A job that
    stayed here has no marker there to refresh."""
    if sent_host(job) is None:
        yield
        return
    stop = threading.Event()

    def beat():
        while not stop.wait(REFRESH_SECONDS):
            refresh(job, k)

    thread = threading.Thread(target=beat, daemon=True)
    thread.start()
    try:
        yield
    finally:
        stop.set()
        thread.join()


def sync(job: Path) -> None:
    """Bring the sent `job`'s VPS folder in line with this PC's, between this
    lane's shards:

    - a `shard-<k>.pc` there is removed once this PC's `.done` exists, and
      otherwise goes back to `.todo`: a claim this PC lost, since no shard
      runs here while it syncs;
    - a `shard-<k>.done` there with no `shard-<k>.fetched` is fetched
      (`fetch_shard`) unless this PC already has its `.done`; its results
      there are then removed, and it is marked fetched.

    First, the job's coverage map is fetched once the VPS has ended it
    (`fetch_map`). A failed call ends the sync for this turn. A job that
    stayed here, or whose VPS folder is gone, has nothing to sync."""
    host = sent_host(job)
    if host is None:
        return
    folder = remote_job(job)
    listed = call_remote(host, f"ls -1 {folder} 2>/dev/null || true",
                         capture_output=True, text=True)
    if listed is None:
        return
    names = set(listed.stdout.split())
    if not fetch_map(job, names):
        return
    for name in sorted(names):
        marker = job / name
        if marker.suffix not in (".pc", ".done"):
            continue
        k = shard_number(marker)
        done_here = (job / f"shard-{k}.done").exists()
        if marker.suffix == ".pc":
            if done_here:
                command = f"rm -f {folder}/{name}"
            else:
                command = f"mv {folder}/{name} {folder}/shard-{k}.todo"
        elif f"shard-{k}.fetched" in names:
            continue
        else:
            if not done_here and not fetch_shard(job, k):
                return
            # Marked after the removal: a call cut off midway leaves the shard
            # unmarked, and the next sync removes the rest.
            command = f"rm -rf {folder}/shard-{k} && touch {folder}/shard-{k}.fetched"
        if call_remote(host, command) is None:
            return


def fetch_map(job: Path, names: set[str]) -> bool:
    """Copy the sent `job`'s coverage map from the VPS, whose folder lists
    `names`, once the map has ended there, so this PC's next shards of the
    job select their tests. A map that exited 0 brings its
    `selection.json`; then, written last, `map-exit` holds the VPS's code
    here too, so a fetch cut short leaves none and the next sync fetches
    again. Any other code, or a 0 with no `selection.json`, writes
    `map-exit` alone. Nothing is done while the map has no `map-exit` there,
    nor once it has one here. Returns False, with no `map-exit` written,
    when a call failed or timed out."""
    if (job / "map-exit").exists() or "map-exit" not in names:
        return True
    host = sent_host(job)
    folder = remote_job(job)
    read = call_remote(host, f"cat {folder}/map-exit", capture_output=True, text=True)
    if read is None:
        return False
    code = read.stdout.strip()
    if code == "0" and "selection.json" in names:
        mutants.LOCAL_TMPDIR.mkdir(parents=True, exist_ok=True)
        # Gzipped, and through a file as `fetch_shard` copies: a crate's map
        # can pass 100 MB.
        with tempfile.TemporaryFile(dir=mutants.LOCAL_TMPDIR) as archive:
            fetched = call_remote(
                host, f"gzip -c {folder}/selection.json",
                timeout=mutants.TRANSFER_TIMEOUT_SECONDS, stdout=archive,
            )
            if fetched is None:
                return False
            archive.seek(0)
            partial = job / "selection.json.tmp"
            with gzip.open(archive) as unpacked, partial.open("wb") as written:
                shutil.copyfileobj(unpacked, written)
        os.replace(partial, job / "selection.json")
        print(f"driver: {job.name} coverage map fetched: this PC's next shards of the job "
              "select their tests", flush=True)
    else:
        reason = code if code == "killed" else f"exit {code}"
        if code == "0":
            reason += ", no selection.json"
        print(f"driver: {job.name} coverage map failed on the VPS ({reason}): this PC's "
              "shards of the job run the full suite", flush=True)
    mutants_diff.replace_text(job / "map-exit", code)
    return True


def fetch_shard(job: Path, k: int) -> bool:
    """Copy shard `k` of the sent `job` from the VPS into `job/shard-<k>/`,
    replacing a partial copy, and mark it done here. The copy holds:

    - a cargo-mutants shard's `mutants.out` but the logs of mutants their
      tests caught, or an extra shard's whole `extra_mutants.out`
      (`mutants.REMOTE_FETCH_LIST`);
    - its `log`, `exit`, `memory_peak` and `memory_events`, those present.

    A `memory_events` counting an `oom_kill` writes `oom_kills.txt` beside
    them. The `.done`, written last, holds the shard's code (`shard_code`).
    Returns False, with nothing marked done, when the call failed or timed
    out."""
    shard = job / f"shard-{k}"
    if shard.exists():
        mutants.remove_tree(shard)
    shard.mkdir()
    mutants.LOCAL_TMPDIR.mkdir(parents=True, exist_ok=True)
    # Through a file, not memory: a whole run's results once measured 11 GiB,
    # and capturing them held them twice.
    with tempfile.TemporaryFile(dir=mutants.LOCAL_TMPDIR) as archive:
        fetched = call_remote(
            sent_host(job),
            f"cd {remote_job(job)}/shard-{k} && set -o pipefail && "
            f"{{ python3 -; for name in log exit {' '.join(MEMORY_FILES.values())}; do "
            'if [ -f "$name" ]; then echo "$name"; fi; done; } '
            "| tar -cf - --verbatim-files-from -T -",
            timeout=mutants.TRANSFER_TIMEOUT_SECONDS,
            input=mutants.REMOTE_FETCH_LIST.encode(), stdout=archive,
        )
        if fetched is None:
            return False
        archive.seek(0)
        with tarfile.open(fileobj=archive, mode="r|") as tar:
            tar.extractall(shard, filter="data")
    warning = mutants.oom_warning(mutants.read_lines(shard / "memory_events"))
    if warning is not None:
        print(f"driver: {job.name} shard {k + 1}: {warning}", flush=True)
        mutants_diff.replace_text(shard / "oom_kills.txt", warning + "\n")
    mutants_diff.replace_text(job / f"shard-{k}.done", str(shard_code(job, k)))
    return True


def shard_count(estimate: float) -> int:
    """The shards a run estimated at `estimate` seconds here is cut into: one per
    `SHARD_SECONDS`, and at least two past `TWO_SHARD_SECONDS`, so a run that
    long can go to two lanes at once."""
    count = math.ceil(estimate / SHARD_SECONDS)
    if estimate >= TWO_SHARD_SECONDS:
        count = max(count, 2)
    return max(count, 1)


def recover() -> None:
    """Return this lane's claims to the queue: run at the start, under the guard,
    so only a dead driver of this lane can have left one. A claimed shard's
    partial results are removed, and its marker goes back to `.todo`; one whose
    `.done` was written (the driver died before removing the marker) stays done.
    A sent job's marker is removed with no `.todo` here, since the VPS holds
    its markers: `sync` puts the VPS's back. On the VPS lane a shard unit a
    dead driver left running is stopped first, so no shard or map still
    writes what this removes. Then, on the VPS lane:

    - `DRIVER/tmp` is emptied (`empty_tmp`);
    - a coverage map left half done (a `map.log` and no `map-exit`) loses
      its files and its instrumented build (`remove_map_build`), and the
      job's next shard builds it again.

    On either lane, a `.tmp` job older than `STALE_SEND_SECONDS` is
    removed: on the VPS a send stopped midway, on this PC a queue cut off
    before it removed its own. This PC's lane deletes the tree copies killed
    runs left, several GB each. Last, with a VPS host set, it removes the VPS's
    jobs no job here will fetch (`remove_orphans`)."""
    if LANE == "vps":
        if unit_active(SHARD_UNIT) and sudo("systemctl", "stop", SHARD_UNIT).returncode != 0:
            raise RuntimeError(f"could not stop {SHARD_UNIT}, left running by an earlier driver")
        # The lane claims nothing while its disk is under the floor, and a
        # shard's leftovers in the tmp could keep it there for good.
        empty_tmp()
        for log in (DRIVER / "queue").glob("*/map.log"):
            if not log.with_name("map-exit").exists():
                for name in ("map.log", "mutants.json", "selection.json"):
                    log.with_name(name).unlink(missing_ok=True)
                remove_map_build(log.parent)
    for building in (DRIVER / "queue").glob("*.tmp"):
        if time.time() - building.stat().st_mtime > STALE_SEND_SECONDS:
            mutants.remove_tree(building)
    for marker in (DRIVER / "queue").glob(f"*/shard-*.{LANE}"):
        if marker.with_suffix(".done").exists():
            marker.unlink()
            continue
        # Removed before the marker goes back, so a shard waiting as `.todo`
        # never has old results that cargo-mutants would keep beside the new.
        partial = marker.with_suffix("")
        if partial.exists():
            mutants.remove_tree(partial)
        if sent_host(marker.parent) is None:
            marker.rename(marker.with_suffix(".todo"))
        else:
            marker.unlink()
    if LANE == "pc":
        # Under the mutation run lock: a mutation command run by hand builds in such copies too.
        with mutants.run_lock():
            for copy in rm_mutant_copies.copies(mutants.LOCAL_TMPDIR):
                mutants.remove_tree(copy)
        if (host := mutants.remote_host()) is not None:
            remove_orphans(host)


def remove_orphans(host: str) -> None:
    """Remove each job in `host`'s queue that no job here will fetch: one
    whose name has no `queue/<name>` here holding a `sent.json`, queued (the
    UTC stamp its name starts with) more than `STALE_SEND_SECONDS` ago. The
    VPS lane would run its shards for nobody. Such a job is left when
    `upload`'s last call ran on the VPS but its reply was lost, so the job
    stayed here unsent, or when this PC's queue was cut off after the send.
    The age keeps a job being queued now, already copied there while its
    folder here is still `<name>.tmp`. A `.tmp` job there is the VPS lane's
    to remove (`recover`), and a name whose stamp does not parse is left
    alone. A listing that fails or times out is printed, and the next start
    tries again."""
    try:
        listed = mutants.ssh(
            host, f"cd ~/{REMOTE_DRIVER}/queue 2>/dev/null || exit 0; ls -1",
            capture_output=True, text=True, timeout=mutants.POLL_CALL_TIMEOUT_SECONDS,
        )
    except OSError as error:
        failure = str(error)
    except subprocess.TimeoutExpired:
        failure = f"timed out after {mutants.POLL_CALL_TIMEOUT_SECONDS} s"
    else:
        failure = None if listed.returncode == 0 else f"exit {listed.returncode}"
    if failure is not None:
        print(f"driver: could not list {host}'s queue: {failure}", flush=True)
        return
    for name in listed.stdout.splitlines():
        if name.endswith(".tmp") or (DRIVER / "queue" / name / "sent.json").exists():
            continue
        try:
            queued = calendar.timegm(time.strptime(name.partition("-")[0], "%Y%m%dT%H%M%S"))
        except ValueError:
            continue
        if time.time() - queued > STALE_SEND_SECONDS and remove_remote(
            host, f"~/{REMOTE_DRIVER}/queue/{name}"
        ):
            print(f"driver: removed {name} on {host}: no job here will fetch it", flush=True)


def claim() -> tuple[Path, int] | None:
    """Take the next shard: the lowest `.todo` one of the oldest job not
    marked `rolling`, else of the rolling job, renamed to this lane's marker,
    on the VPS for a sent job (`claim_remote`). A job whose `job.json` is gone
    by the time it is read is passed over: on the VPS, this PC's finish
    removes a sent job's folder at any moment. With no `.todo` left, the VPS
    lane takes back a claim this PC left (`claim_stale`). Returns the job and
    the shard, or None when no shard is left."""
    specs = []
    for job in jobs():
        try:
            specs.append((job, read_job(job)))
        except FileNotFoundError:
            continue
    # Queued work goes before the rolling job's, so the first queued job waits
    # at most the shard a lane is running; the sort is stable, so each group
    # keeps its name order.
    ordered = sorted(specs, key=lambda pair: bool(pair[1].get("rolling")))
    for job, _ in ordered:
        host = sent_host(job)
        if host is not None:
            k = claim_remote(job, host)
            if k is not None:
                return job, k
            continue
        for todo in sorted(job.glob("shard-*.todo"), key=shard_number):
            try:
                os.rename(todo, todo.with_suffix(f".{LANE}"))
            except FileNotFoundError:
                continue  # another lane took it first
            return job, shard_number(todo)
    return claim_stale(ordered) if LANE == "vps" else None


def claim_stale(ordered: list[tuple[Path, dict]]) -> tuple[Path, int] | None:
    """On the VPS lane, once no `.todo` is left: take a shard this PC claimed
    and no longer refreshes (`refreshing`), its `.pc` untouched for
    `STALE_CLAIM_SECONDS`, renamed to `.vps`, in `claim`'s job order. So a job
    is not left waiting on a shard while this PC is off. When this PC was only
    cut off from the link, both lanes run the shard: whichever ends first, this
    PC keeps its own results, since `sync` fetches a VPS shard only when this PC
    has no `.done` for it. The PC's finish of the job may then remove the folder
    under the VPS's run, which ends the VPS lane's driver; its restart goes on."""
    for job, _ in ordered:
        for marker in sorted(job.glob("shard-*.pc"), key=shard_number):
            try:
                if time.time() - marker.stat().st_mtime < STALE_CLAIM_SECONDS:
                    continue
                os.rename(marker, marker.with_suffix(f".{LANE}"))
            except FileNotFoundError:
                continue  # this PC's sync put it back first
            print(f"driver: took back {job.name} shard {shard_number(marker) + 1}: its claim "
                  f"on the PC went {STALE_CLAIM_SECONDS // 60} minutes without a refresh",
                  flush=True)
            return job, shard_number(marker)
    return None


def baseline_test_seconds(out: Path) -> float | None:
    """The baseline's test phase seconds in `out` (a `mutants.out`), or None
    when the run recorded none, as a shard with no mutant to test may not."""
    path = out / "outcomes.json"
    outcomes = json.loads(path.read_text(encoding="utf-8"))["outcomes"] if path.exists() else []
    baseline = next((o for o in outcomes if o["scenario"] == "Baseline"), None)
    if baseline is None:
        return None
    return next(p["duration"] for p in baseline["phase_results"] if p["phase"] == "Test")


def unit_active(unit: str) -> bool:
    """Whether systemd runs `unit` on this host: the VPS lane's probe."""
    return subprocess.run(["systemctl", "is-active", "--quiet", unit]).returncode == 0


def sudo(*args: str) -> subprocess.CompletedProcess:
    return subprocess.run(["sudo", "-n", *args])


def hold() -> Path:
    """This lane's hold file (`hold-<lane>`): while it exists, the lane claims
    no new shard, and this PC's lane queues no rolling job and finishes no
    job whose finish builds here (`builds_here`)."""
    return DRIVER / f"hold-{LANE}"


def blocked() -> str | None:
    """Why this lane claims no new shard now, or None. Either lane waits while
    its hold exists. The VPS lane also waits:

    - while `just gates-remote` (`mutants.GATES_UNIT`) runs on the same host,
      since both would build there at once;
    - while the disk holding `DRIVER` has less than
      `mutants.REMOTE_FREE_FLOOR` free."""
    if hold().exists():
        return f"held by {hold()}: no new shard until it is deleted"
    if LANE != "vps":
        return None
    if unit_active(mutants.GATES_UNIT):
        return f"{mutants.GATES_UNIT} is running on this host: no new shard until it ends"
    if shutil.disk_usage(DRIVER).free < mutants.REMOTE_FREE_FLOOR:
        return (f"less than {mutants.REMOTE_FREE_FLOOR / 2**30:.0f} GiB free on the disk "
                f"holding {DRIVER}: no new shard until there is more")
    return None


def memory_max(meminfo: Path = Path("/proc/meminfo")) -> int:
    """The MemoryMax, in bytes, of a shard unit started now: this host's
    available memory less `mutants.REMOTE_MEMORY_RESERVE`, as
    `mutants.remote_memory_max` reckons it. Raises when nothing is left, which
    ends the driver; its service starts it again."""
    available = 1024 * next(
        int(line.split()[1]) for line in meminfo.read_text(encoding="utf-8").splitlines()
        if line.startswith("MemAvailable:")
    )
    cap = available - mutants.REMOTE_MEMORY_RESERVE
    if cap <= 0:
        raise RuntimeError(f"only {available / 2**30:.2f} GiB available: no memory cap to start under")
    return cap


def empty_tmp() -> Path:
    """`DRIVER/tmp`, emptied: a shard's tests leave their scratch folders
    there when a caught mutant's panic skips their cleanup."""
    tmp = DRIVER / "tmp"
    tmp.mkdir(parents=True, exist_ok=True)
    for entry in tmp.iterdir():
        if entry.is_dir() and not entry.is_symlink():
            mutants.remove_tree(entry)
        else:
            entry.unlink()
    return tmp


def unit_environment(tmp: Path) -> list[str]:
    """The lines that set the environment of the VPS lane's unit scripts (a
    shard's, an extra shard's and the coverage map's): their copies of the
    tree in `tmp`, and each test binary cargo starts capped at
    `mutants.REMOTE_TEST_MEMORY`. The coverage map runs its test binaries
    itself, under the unit's `MemoryMax` alone."""
    return [
        f"export TMPDIR={shlex.quote(str(tmp))}",
        # A target runner wraps only the test binaries, so each test caps at
        # the per-test figure while rustc and cargo keep the unit's.
        'export CARGO_TARGET_X86_64_UNKNOWN_LINUX_GNU_RUNNER='
        f'"prlimit --data={mutants.REMOTE_TEST_MEMORY} --"',
    ]


def map_script(job: Path, tmp: Path) -> bytes:
    """The bash script that builds `job`'s coverage map in the VPS lane's
    unit, from the job's source (the unit's working directory):

    - its output to `map.log`, its environment as a shard's (`unit_environment`);
    - the job's mutants listed into `mutants.json`, with the shards'
      arguments and config but no `--shard`, so the map covers every shard;
    - `coverage_map.py` writing `selection.json` from that list, at the
      lowest priority;
    - the map's instrumented build removed;
    - last, `map-exit`: the listing's code when it failed, else the map's.

    LF line ends, as bash needs."""
    spec = read_job(job)
    listed = job / "mutants.json"
    listing = shlex.join([
        "cargo-mutants", "mutants", *mutant_args(job, spec), "--dir", str(job / "source"),
        "--list", "--json", "--config", str(job / "mutants-vps.toml"),
    ])
    coverage = shlex.join([
        "python3", "scripts/mutation/coverage_map.py", spec["crate"],
        str(job / "selection.json"), "--mutants", str(listed),
        # The extra shards' mutants too: their pass reads the same selection.
        *(["--extra"] if spec.get("extra") else []),
    ])
    lines = [
        "#!/bin/bash",
        f"exec > {shlex.quote(str(job / 'map.log'))} 2>&1",
        *unit_environment(tmp),
        f". ~/.cargo/env && {listing} > {shlex.quote(str(listed))}",
        "code=$?",
        'if [ "$code" = 0 ]; then',
        f"nice -n 19 ionice -c3 {coverage}",
        "code=$?",
        "fi",
        # Read by nothing after the map, the instrumented build would fill
        # the disk beside the shards' copies of the tree.
        "rm -rf target/llvm-cov-target",
        f'echo "$code" > {shlex.quote(str(job / "map-exit"))}',
    ]
    return ("\n".join(lines) + "\n").encode("utf-8")


def remove_map_build(job: Path) -> None:
    """Remove the instrumented build `job`'s coverage map makes,
    `source/target/llvm-cov-target`, when there is one: read by nothing once
    the map ends, it would fill the VPS's disk beside the shards' copies of
    the tree."""
    build = job / "source" / "target" / "llvm-cov-target"
    if build.exists():
        mutants.remove_tree(build)


def build_map(job: Path, tmp: Path) -> None:
    """Build `job`'s coverage map through `run_unit` (`map_script`), and
    remove its instrumented build (`remove_map_build`) however the unit
    ended: the script's own removal never runs in a killed unit. A failed
    map is printed, and the job's shards run the full suite. A killed one (no
    `map-exit` after the unit) is a failed map whose `map-exit` is then
    written as `killed`, so no later shard retries it. Raises when the unit
    never ran the script."""
    script = job / "map.sh"
    script.write_bytes(map_script(job, tmp))
    run_unit(script, memory_max())
    # Before a `killed` is written: `recover` removes the build only for a
    # map with no `map-exit`.
    remove_map_build(job)
    if not (job / "map.log").exists():
        raise RuntimeError(f"{SHARD_UNIT} did not start {script}")
    exit_file = job / "map-exit"
    if exit_file.exists():
        code = exit_file.read_text(encoding="utf-8").strip()
        reason = f"exit {code}"
    else:
        code = reason = "killed"
        mutants_diff.replace_text(exit_file, code)
    selection = job / "selection.json"
    if code != "0" or not selection.exists():
        # A map killed after it wrote its selection is still a failed map:
        # its shards run the full suite, as the print says.
        selection.unlink(missing_ok=True)
        print(f"driver: {job.name} coverage map failed ({reason}): its shards run the full "
              f"suite, log {job / 'map.log'}", flush=True)


def unit_script(tmp: Path, out: Path, middle: list[str]) -> bytes:
    """The bash script a VPS shard unit runs, LF line ends, as bash needs.
    Around `middle`, the unit's command lines, which set `code`, it:

    - sends the unit's output to `out/log`;
    - records the time it starts;
    - sets the environment (`unit_environment`);
    - copies the cgroup's memory figures into `out` (`MEMORY_FILES`);
    - writes `out/exit` last, "<code> <seconds>", the seconds since that start:
      a shard with no `exit` was killed before it ended."""
    quoted = shlex.quote(str(out))
    lines = [
        "#!/bin/bash",
        f"exec > {shlex.quote(str(out / 'log'))} 2>&1",
        "start=$(date +%s)",
        *unit_environment(tmp),
        *middle,
        'cgroup="/sys/fs/cgroup$(cut -d: -f3 /proc/self/cgroup)"',
        *(
            f'[ -f "$cgroup/{name}" ] && cp "$cgroup/{name}" {quoted}/{kept}'
            for name, kept in MEMORY_FILES.items()
        ),
        f'echo "$code $(( $(date +%s) - start ))" > {shlex.quote(str(out / "exit"))}',
    ]
    return ("\n".join(lines) + "\n").encode("utf-8")


def shard_script(job: Path, k: int, args: list[str], tmp: Path) -> bytes:
    """The bash script the VPS lane's shard unit runs (`unit_script`):
    cargo-mutants on the job's source at the lowest priority, its output to
    `shard-<k>/log`. When the job's `selection.json` exists,
    `select_tests.py` stands in for cargo, so each mutant runs the tests
    covering its lines."""
    shard = job / f"shard-{k}"
    source = job / "source"
    tasks = mutants.REMOTE_JOBSERVER_TASKS or os.cpu_count() or 2
    # `cargo mutants` would set `CARGO` for the subcommand, overriding the stand-in.
    command = shlex.join([
        "cargo-mutants", "mutants", *args, "--dir", str(source),
        "--jobs", str(mutants.JOBS), "--jobserver-tasks", str(tasks),
        "--config", str(job / "mutants-vps.toml"),
    ])
    selection = job / "selection.json"
    stand_in = ""
    if selection.exists():
        stand_in = (
            f"CARGO={shlex.quote(str(source / 'scripts' / 'mutation' / 'select_tests.py'))} "
            "UTW_REAL_CARGO=$(command -v cargo) "
            f"UTW_MUTANTS_SOURCE={shlex.quote(str(source))} "
            f"UTW_MUTANTS_SELECTION={shlex.quote(str(selection))} "
        )
    return unit_script(tmp, shard, [
        f". ~/.cargo/env && {stand_in}nice -n 19 ionice -c3 {command}",
        "code=$?",
    ])


def extra_args(job: Path, spec: dict, k: int) -> list[str]:
    """The arguments, after the interpreter, that run extra shard `k` of `job`
    (`spec` its `job.json`) on either lane: the job's own `mutants.py
    --remote-extra`, so both lanes cut their shares from one mutant list,
    whatever tree the driver runs from. The pass runs on the job's source (an
    extracted archive, not a git repository) as its shard `j` of `m`: `j` is
    `k` less the job's cargo-mutants count, `m` the job's extra shard count.
    A diff job's `in.diff` is passed with `--diff`, so the pass tests the
    mutants on the diff's changed lines. The arguments are run from the job's
    source, where the pass writes `extra_mutants.out/`."""
    cargo = cargo_shards(spec)
    return [
        "scripts/mutation/mutants.py", "--remote-extra", spec["crate"],
        "--shard", f"{k - cargo}/{spec['shards'] - cargo}", "--source", str(job / "source"),
        *(["--diff", str(job / "in.diff")] if spec.get("diff") else []),
    ]


def extra_script(job: Path, k: int, tmp: Path) -> bytes:
    """The bash script the VPS lane's unit runs for extra shard `k` of `job`
    (`unit_script`): `extra_args` at the same priority as a shard, its
    `extra_mutants.out` moved into `shard-<k>/`, the pass's previous output
    removed first. `selection.json` is named only when the job's coverage
    map left one."""
    shard = job / f"shard-{k}"
    selection = job / "selection.json"
    command = shlex.join([
        "python3", *extra_args(job, read_job(job), k),
        *(["--selection", str(selection)] if selection.exists() else []),
    ])
    return unit_script(tmp, shard, [
        "rm -rf extra_mutants.out",
        f". ~/.cargo/env && nice -n 19 ionice -c3 {command}",
        "code=$?",
        f"mv extra_mutants.out {shlex.quote(str(shard))}",
    ])


def run_unit(script: Path, memory_max: int) -> None:
    """Run `script` as the transient `SHARD_UNIT` service and wait for it to
    end: memory-capped with no swap, so the kernel kills inside the unit
    alone, and CPU-idle, so the host's own services come first. Its exit code
    is not read: each script records its own command's code, a shard's in
    its `exit` file, the coverage map's in `map-exit`."""
    sudo(
        "systemd-run", "--wait", "--collect", "--quiet", f"--unit={SHARD_UNIT}",
        f"--uid={getpass.getuser()}", "-p", f"MemoryMax={memory_max}", "-p", "MemorySwapMax=0",
        "-p", "OOMPolicy=continue", "-p", "CPUWeight=idle",
        f"--working-directory={script.parent / 'source'}", "/bin/bash", str(script),
    )


def shard_code(job: Path, k: int) -> int:
    """The code of shard `k` of `job` run on the VPS: the first number of its
    `exit`, or 1 when there is none (the unit, or its bash, was killed), so
    the job's result ranks it as untested."""
    exit_file = job / f"shard-{k}" / "exit"
    if not exit_file.exists():
        print(f"driver: {job.name} shard {k + 1} was killed before it ended: untested",
              flush=True)
        return 1
    return int(exit_file.read_text(encoding="utf-8").split()[0])


def run_vps_shard(job: Path, k: int, args: list[str]) -> int:
    """Run shard `k` of `job` through `run_unit`, and return its code
    (`shard_code`) — `shard_script` for a cargo-mutants shard, `extra_script`
    for an extra one. The job's coverage map is built first (`build_map`)
    unless the job has a `map-exit`, so the map runs once per job. The
    lane's tmp is emptied (`empty_tmp`) before the map, before the shard
    and after it."""
    config = job / "mutants-vps.toml"
    if not config.exists():
        mutants_diff.replace_text(
            config, mutants.sized_config(os.cpu_count() or 2, source=job / "source")
        )
    tmp = empty_tmp()
    if not (job / "map-exit").exists():
        build_map(job, tmp)
        # The map's unit runs the crate's tests in the same tmp.
        empty_tmp()
    shard = job / f"shard-{k}"
    shard.mkdir()
    script = job / f"shard-{k}.sh"
    if k < cargo_shards(read_job(job)):
        script.write_bytes(shard_script(job, k, args, tmp))
    else:
        script.write_bytes(extra_script(job, k, tmp))
    run_unit(script, memory_max())
    # Empty it after the unit too: the lane reads its disk's free space
    # before it claims one.
    empty_tmp()
    if not (shard / "log").exists():
        # The script never ran (sudo refused, the unit could not start): marking
        # the shard done would mark every next shard done the same way.
        raise RuntimeError(f"{SHARD_UNIT} did not start {script}")
    return shard_code(job, k)


def pc_extra_shard(job: Path, spec: dict, k: int) -> int:
    """Run extra shard `k` of `job` (`spec` its `job.json`) on this PC as the
    VPS lane's unit runs it (`extra_script`): `extra_args` in a process of
    its own, so a pass that fails, its baseline say, ends that process with
    a code and not the driver; its `extra_mutants.out` moved into
    `shard-<k>/`, the pass's previous output removed first. Without
    `--selection`: every mutant runs the full suite, even once the coverage
    map has come, since the map is built on Linux, and a filter naming only
    tests Windows does not build would file the mutant untested. This PC's
    cargo-mutants shards let such a mutant survive (`--no-tests=pass`) for
    the finish's full-suite rerun of their survivors, which the extra pass's
    survivors get only in Windows-only code. Returns the process's code."""
    source = job / "source"
    out = source / "extra_mutants.out"
    if out.exists():
        mutants.remove_tree(out)
    code = run_extra_pass([sys.executable, *extra_args(job, spec, k)], source)
    if out.exists():
        mutants.move_results(out, job / f"shard-{k}" / "extra_mutants.out")
    return code


def run_extra_pass(command: list[str], source: Path) -> int:
    """Run `command` from `source` at `mutants.below_normal` priority, as
    cargo-mutants runs here, and return its exit code. The tests replace
    it, so a fake pass runs no process."""
    return subprocess.run(command, cwd=source, **mutants.below_normal()).returncode


def run_shard(job: Path, k: int) -> int:
    """Run shard `k` of `job` here, which this lane has claimed, and mark it done
    with its exit code, whatever the code: the job's result ranks it. The lane's
    first shard of a job runs the baseline, and its timeout is kept for the
    lane's next shards, which skip it. This PC's lane builds under the build
    slot and folds the shard's timings into the cost table when the shard ran
    the full suite: a selecting shard's timings measure only the tests the
    coverage map selects for its mutants, which would pull the crate's
    measured cost down and cut later jobs into too few shards. The VPS
    lane runs the shard through `run_vps_shard`, and its timings, another
    machine's, are not folded. A sent job's marker on the VPS is removed once the shard is done
    here, best effort: `sync` retries. Returns the code."""
    spec = read_job(job)
    shard = job / f"shard-{k}"
    cargo = cargo_shards(spec)
    baseline = job / f"baseline-{LANE}.json"
    selection = job / "selection.json"
    # The VPS lane's shard script reads the selection itself, once its map is built.
    selects = LANE == "pc" and selection.exists()
    if k < cargo:
        args = [
            *mutant_args(job, spec), "--shard", f"{k}/{cargo}", "--sharding", "round-robin",
            "--output", str(shard),
        ]
        if baseline.exists():
            timeout = json.loads(baseline.read_text(encoding="utf-8"))["timeout"]
            args += ["--baseline", "skip", "--timeout", f"{timeout:.0f}"]
        selected = ", its tests selected by the coverage map" if selects else ""
        print(f"driver: {job.name} shard {k + 1} of {cargo}{selected}: "
              f"cargo-mutants mutants {' '.join(args)}", flush=True)
    else:
        args = []
        print(f"driver: {job.name} extra shard {k - cargo + 1} of {spec['shards'] - cargo}",
              flush=True)
    if LANE == "vps":
        code = run_vps_shard(job, k, args)
    else:
        # In one of the machine's build slots, and under the mutation run lock the
        # mutation commands run outside the driver take too. The claim is refreshed
        # while the shard waits for them as well.
        with (refreshing(job, k), build_slot.slot(f"mutation {job.name} shard {k + 1}"),
              mutants.run_lock()):
            shard.mkdir()
            if k < cargo:
                code = mutants.local_mutants(
                    args, job / "source", selection if selects else None
                ).returncode
            else:
                code = pc_extra_shard(job, spec, k)
    out = shard / "mutants.out"
    # Only a passed baseline sets the timeout: a failed one (exit 4), or a
    # shard that ran none, leaves the next shard to run the baseline again.
    # An extra shard writes no `mutants.out`, so it never sets one.
    if not baseline.exists() and code in (0, 2, 3):
        tests = baseline_test_seconds(out)
        if tests is not None:
            config = extra_mutants.mutants_toml(job / "source")
            timeout = extra_mutants.timeout_seconds(config, tests)
            mutants_diff.replace_text(baseline, json.dumps({"timeout": timeout}))
    if LANE == "pc" and not selects:
        mutants.update_cost_cache(out, spec["crate"])
    mutants_diff.replace_text(job / f"shard-{k}.done", str(code))
    (job / f"shard-{k}.{LANE}").unlink()
    host = sent_host(job)
    if host is not None:
        remove_remote(host, f"{remote_job(job)}/shard-{k}.{LANE}")
    return code


def recheck_survivors(job: Path, spec: dict) -> list[str]:
    """The survivors of `job` (`spec` its `job.json`) that its finish reruns
    on the full suite, in shard order:

    - a VPS shard's that only a Windows-only test catches
      (`mutants.WINDOWS_ONLY_TESTS`);
    - every survivor of this PC's shards when the job's `map-exit` here
      reads 0: the map, built on Linux, names no Windows-only test, and a
      shard of this PC that ran before the map came gets its survivors
      rerun too. `map-exit` is read, not `selection.json`: the finish
      removes `selection.json` after this rerun, so a finish cut short after
      that removal reaches the same decision on its next settle only
      through `map-exit`.

    A VPS shard's folder holds its `log`, which this PC's shards never write;
    its `exit` is missing when the shard was killed."""
    map_here = mutants.read_lines(job / "map-exit") == ["0"]
    lines = []
    for k in range(cargo_shards(spec)):
        shard = job / f"shard-{k}"
        vps = (shard / "log").exists()
        for line in mutants.read_lines(shard / "mutants.out" / "missed.txt"):
            if vps and any(pattern.search(line) for pattern in mutants.WINDOWS_ONLY_TESTS):
                lines.append(line)
            elif not vps and map_here:
                lines.append(line)
    return lines


def tagged(line: str, tag: str) -> bool:
    """Whether `line`, a survivor's line, carries `[tag]` after its location."""
    return line.partition(": ")[2].startswith(f"[{tag}] ")


def extra_survivors(job: Path, spec: dict) -> tuple[list[str], list[str]]:
    """The lines of `job`'s extra shards (`spec` its `job.json`), in shard
    order, split into (the survivors, the untested mutants): a line the pass
    tagged `[untested]` after its location (a build killed on the VPS) was
    never tested, so it is no survivor. An extra shard with no
    `extra_mutants.out/run.json`, which `--remote-extra` writes once its pass
    has run, was stopped before the end, so it is named untested whole
    (`shard-<k>: never finished its extra pass`), its missed file still read
    when it has one."""
    survivors, untested = [], []
    for k in range(cargo_shards(spec), spec["shards"]):
        out = job / f"shard-{k}" / "extra_mutants.out"
        if not (out / "run.json").exists():
            untested.append(f"shard-{k}: never finished its extra pass")
        for line in mutants.read_lines(out / f"missed_{spec['crate']}.txt"):
            if tagged(line, "untested"):
                untested.append(line)
            else:
                survivors.append(line)
    return survivors, untested


def unreached(job: Path, spec: dict) -> list[str]:
    """The mutants each cargo-mutants shard of `job` (`spec` its `job.json`)
    selected, in its `mutants.out/mutants.json`, that have no outcome in its
    `outcomes.json`: a shard killed midway, or whose baseline failed, never
    reached them. A shard with no `mutants.json` was stopped before it listed
    its mutants, so it is named whole (`shard-<k>: never listed its
    mutants`)."""
    lines = []
    for k in range(cargo_shards(spec)):
        out = job / f"shard-{k}" / "mutants.out"
        if not (out / "mutants.json").exists():
            lines.append(f"shard-{k}: never listed its mutants")
            continue
        decided = set()
        if (out / "outcomes.json").exists():
            outcomes = json.loads((out / "outcomes.json").read_text(encoding="utf-8"))
            decided = {
                outcome["scenario"]["Mutant"]["name"]
                for outcome in outcomes["outcomes"]
                if isinstance(outcome["scenario"], dict)
            }
        selected = json.loads((out / "mutants.json").read_text(encoding="utf-8"))
        lines += [mutant["name"] for mutant in selected if mutant["name"] not in decided]
    return lines


def builds_here(job: Path, spec: dict) -> bool:
    """Whether finishing `job` (`spec` its `job.json`) would build on this PC:
    `recheck` reruns the survivors `recheck_survivors` lists on Windows, and
    `mutants.recheck_remote_extra` its Windows-only extra survivors where
    `mutants.rechecks_here` says so."""
    if ON_WINDOWS and recheck_survivors(job, spec):
        return True
    survivors, _ = extra_survivors(job, spec)
    return mutants.rechecks_here() and bool(mutants.windows_only_extra(survivors))


def recheck(job: Path, spec: dict) -> dict[str, str]:
    """Rerun here on the full suite, in a build slot, under the mutation run
    lock and into
    `job/recheck/`, the survivors `recheck_survivors` lists: the VPS's that
    only a Windows-only test catches and, once the coverage map has come,
    every survivor of this PC's shards, whether or not that shard selected
    its tests. Returns `mutants.recheck_windows`' filing, keyed by every
    line it was given: a rerun that cannot start or finish files each of them
    untested. Off Windows they are printed, none is rerun, and the filing is
    empty."""
    lines = recheck_survivors(job, spec)
    if not lines:
        return {}
    if not ON_WINDOWS:
        print("survivors a full run on Windows may catch, not rechecked:", flush=True)
        for line in lines:
            print(f"  {line}", flush=True)
        return {}
    with build_slot.slot(f"mutation {job.name} recheck"), mutants.run_lock():
        filing = mutants.recheck_windows(
            lines, spec["crate"], spec["tree"], out=job / "recheck"
        )
    print(f"rechecked on this machine on the full suite: {mutants.recheck_counts(filing)}",
          flush=True)
    return filing


def file_rechecked(
    lines: list[str], filing: dict[str, str]
) -> tuple[list[str], list[str], list[str]]:
    """`lines`, survivors, filed by a recheck's `filing` (a line to its
    `mutants.RECHECK_FILING` filing): (the survivors left, the lines
    caught, the lines not tested), each in `lines`' order. A line that timed
    out stays a survivor, tagged `[timeout]` (`mutants.timeout_tagged`), and
    a line absent from `filing`, which the recheck did not rerun, stays as
    it is."""
    survivors, caught, untested = [], [], []
    for line in lines:
        filed = filing.get(line, "survivor")
        if filed == "caught":
            caught.append(line)
        elif filed == "untested":
            untested.append(line)
        elif filed == "timeout":
            survivors.append(mutants.timeout_tagged(line))
        else:
            survivors.append(line)
    return survivors, caught, untested


def ended(job: Path, spec: dict) -> bool:
    """Whether every shard of `job` (`spec` its `job.json`) is done."""
    return all((job / f"shard-{k}.done").exists() for k in range(spec["shards"]))


def finish(job: Path) -> Path | None:
    """Once every shard of `job` is done: for a sent job, first remove its
    VPS folder; when that fails, return None with nothing rerun or written,
    and the next settle tries again. Then write its `result.json`:

    - the combined code, in which any untested entry ranks as `run_code`'s 1
      and any survivor tagged `[timeout]` as a cargo-mutants timeout's 3;
    - the survivors in shard order, a survivor a recheck found timed out
      tagged `[timeout]` (`file_rechecked`);
    - the untested mutants: those `mutants.killed_builds` finds in the
      shards, those `unreached` lists, the extra pass's `[untested]` lines
      and unfinished shards (`extra_survivors`), and the survivors a
      recheck did not test;
    - the survivors the rechecks caught;
    - the catches `mutants.starved_catches` lists, the shards' then the
      recheck run's, then `recheck-extra/`'s
      (`extra_mutants.starved_lines`), whose count it prints when there
      are any.

    Then remove its source and its fetched `selection.json`, and move the
    job: a diff job to `done/`; a whole-crate job, the rolling job's or
    not, under the tree lock to `mutants_diff.ROLLING/<crate>/`, the
    crate's earlier one set aside as `<crate>.old`, with `launched_from.txt`,
    its commit, written last. Returns the new folder, or
    None while a shard is not done or the VPS folder is still there."""
    spec = read_job(job)
    if not ended(job, spec):
        return None
    host = sent_host(job)
    # Before anything is filed: once the job has moved, no later finish
    # would see it to try the removal again.
    if host is not None and call_remote(host, f"rm -rf {remote_job(job)}") is None:
        return None
    codes = [
        int((job / f"shard-{k}.done").read_text(encoding="utf-8"))
        for k in range(spec["shards"])
    ]
    missed, rechecked, untested = file_rechecked(
        mutants_diff.missed_lines(job), recheck(job, spec)
    )
    untested = [*mutants.killed_builds(job), *unreached(job, spec), *untested]
    # The extra shards' survivors follow the cargo-mutants ones, in shard
    # order; those in Windows-only code get the same rerun here into the
    # job's folder. `recheck_remote_extra` takes its slot and the lock itself when
    # it reruns; it prints them and reruns nothing off Windows.
    extra_missed, extra_untested = extra_survivors(job, spec)
    untested += extra_untested
    if extra_missed:
        extra_filing = mutants.recheck_remote_extra(
            extra_missed, spec["crate"], spec["tree"], out=job / "recheck-extra"
        )
        extra_missed, extra_caught, extra_recheck_untested = file_rechecked(
            extra_missed, extra_filing
        )
        rechecked += extra_caught
        untested += extra_recheck_untested
    missed += extra_missed
    # Untested mutants count as `run_code`'s 1, as a run outside the driver reports them.
    code = mutants.run_code([*codes, 1 if untested else 0])
    # A timeout ranks as cargo-mutants' 3 though its shard did not end 3: an extra
    # pass's exits 0, and a recheck's timeout came after the shard ended.
    if any(tagged(line, "timeout") for line in missed):
        code = mutants.run_code([code, 3])
    # cargo-mutants' 2 says mutants were missed. An extra survivor is one too, though
    # its shard exits 0; and once the recheck caught every survivor, none was.
    if missed:
        code = mutants.run_code([code, 2])
    elif rechecked and code == 2:
        code = 0
    starved = (
        mutants.starved_catches(job)
        + mutants.starved_catches(job / "recheck" / "mutants.out")
        + extra_mutants.starved_lines(job / "recheck-extra")
    )
    mutants_diff.replace_text(
        job / "result.json",
        json.dumps({
            "code": code, "missed": missed, "untested": untested, "rechecked": rechecked,
            "starved": starved,
        }),
    )
    if starved:
        print(f"driver: {job.name}: {len(starved)} caught only by a test stopped at the time "
              "limit (starved in result.json)", flush=True)
    if (job / "source").exists():
        mutants.remove_tree(job / "source")
    # `map-exit` stays as the record; the map itself is the job's working copy.
    (job / "selection.json").unlink(missing_ok=True)
    (job / "selection.json.tmp").unlink(missing_ok=True)
    if not spec.get("diff"):
        finished = mutants_diff.ROLLING / spec["crate"]
        with mutants.run_lock(mutants.tree_lock_path()):
            mutants.set_aside(finished)
            finished.parent.mkdir(parents=True, exist_ok=True)
            mutants.move_results(job, finished)
            # Last, as it dates the crate: a finish stopped before it leaves
            # the crate to come up again.
            mutants_diff.replace_text(finished / "launched_from.txt", f"{spec['commit']}\n")
    else:
        finished = DRIVER / "done" / job.name
        finished.parent.mkdir(parents=True, exist_ok=True)
        mutants.move_results(job, finished)
    print(f"driver: {spec['crate']} done, exit {code}: {len(missed)} missed or timed out, "
          f"{len(untested)} untested, in {finished}", flush=True)
    return finished


def run(once: bool = False) -> int:
    """This machine's lane (`LANE`): take shards until stopped, or with `once`
    until none is left. Returns 1 at once when another driver runs on this
    machine."""
    DRIVER.mkdir(parents=True, exist_ok=True)
    with open(DRIVER / "guard.lock", "a+b") as guard:
        if not mutants.try_lock(guard):
            print(f"driver: another driver holds {DRIVER / 'guard.lock'}", flush=True)
            return 1
        try:
            return take_shards(once)
        finally:
            mutants.unlock(guard)


def running() -> bool:
    """Whether a driver runs on this machine: `run` holds `DRIVER/guard.lock`
    for its whole life. The lock is tried and, when taken, released at once."""
    guard = DRIVER / "guard.lock"
    if not guard.exists():
        return False
    with open(guard, "a+b") as handle:
        if not mutants.try_lock(handle):
            return True
        mutants.unlock(handle)
    return False


def settle(waiting: set[str]) -> None:
    """This PC's lane between its shards: each sent job synced with the VPS
    (`sync`), then each job whose shards are all done finished. So a job
    whose last shard ended on the VPS, or before a driver stopped, is
    finished though no shard of it is left to run here. While the lane is
    held (`hold`, read for each job just before it is decided, since a
    finish can take minutes), a job whose finish would build here
    (`builds_here`) waits for the hold to go, which is said once per job:
    `waiting` holds the names of the jobs already said to wait."""
    for job in jobs():
        sync(job)
        spec = read_job(job)
        if hold().exists() and ended(job, spec) and builds_here(job, spec):
            if job.name not in waiting:
                waiting.add(job.name)
                print(f"driver: {job.name} waits for {hold()} to be deleted, since its "
                      "finish reruns survivors on this PC", flush=True)
            continue
        finish(job)


def take_shards(once: bool) -> int:
    """The lane's loop. Only this PC's lane finishes jobs: the VPS lane's are
    this PC's to finish once it has their results. This PC's lane settles
    (`settle`) at each turn, held or not, so a job whose last shard ended on
    the VPS is finished while a hold keeps the lane from claiming, unless
    its finish would build here. A job is finished by the next turn's
    settle, not right after its last shard: a hold made while the shard ran
    applies to its finish too. Without `once`, and while no hold is up, this
    PC's lane queues the rolling job (`queue_rolling`) when the
    queue holds no job, and takes its next turn at once: queuing takes minutes,
    and a hold made meanwhile applies to the job's first shard too. When nothing
    was queued it tries again `ROLLING_RETRY_SECONDS` later. This PC's lane keeps
    one of the machine's build slots while it is held, so that the hold, made
    to keep the PC light, frees no room for another build."""
    recover()
    waiting = None
    held_jobs: set[str] = set()
    rolling_after = None
    with contextlib.ExitStack() as held_slot:
        while True:
            if LANE == "pc":
                settle(held_jobs)
            reason = blocked()
            if reason is not None:
                if reason != waiting:
                    print(f"driver: {reason}", flush=True)
                    waiting = reason
                if LANE == "pc" and build_slot.HELD not in os.environ:
                    held_slot.enter_context(build_slot.slot("mutation lane, held"))
                time.sleep(POLL_SECONDS)
                continue
            held_slot.close()
            waiting = None
            claimed = claim()
            if claimed is None and LANE == "pc" and not once and not jobs():
                if rolling_after is None or time.monotonic() >= rolling_after:
                    if queue_rolling() is not None:
                        continue
                    rolling_after = time.monotonic() + ROLLING_RETRY_SECONDS
            if claimed is None:
                if once:
                    return 0
                time.sleep(POLL_SECONDS)
                continue
            run_shard(*claimed)


def service_unit(user: str, home: str) -> str:
    """The VPS lane's systemd unit, for `user` whose home is `home` there."""
    folder = f"{home}/{REMOTE_DRIVER}"
    return (
        "[Unit]\n"
        "Description=The mutation driver's VPS lane\n"
        "\n"
        "[Service]\n"
        f"User={user}\n"
        f"ExecStart=/usr/bin/python3 -u {folder}/bin/scripts/mutation/driver.py run --lane vps\n"
        "Restart=always\n"
        "RestartSec=60\n"
        f"StandardOutput=append:{folder}/driver.log\n"
        f"StandardError=append:{folder}/driver.log\n"
        "Nice=10\n"
        "CPUWeight=idle\n"
        "\n"
        "[Install]\n"
        "WantedBy=multi-user.target\n"
    )


def deploy(host: str) -> None:
    """Install the VPS lane on `host` from `HEAD`'s `scripts/mutation/`, with
    the modules its scripts import from elsewhere (`scripts/gates/process_tree.py`,
    which `extra_mutants` imports, and `scripts/gates/build_slot.py`, which
    `mutants` and this script import), and restart it. A restart stops a running
    shard, and the restarted lane runs it again from the start. A failed call,
    or one past `mutants.TRANSFER_TIMEOUT_SECONDS`, raises and ends the command."""
    folder = f"~/{REMOTE_DRIVER}"
    ssh_archive(
        host, ["HEAD", "scripts/mutation", "scripts/gates/process_tree.py",
               "scripts/gates/build_slot.py"],
        f"rm -rf {folder}/bin.new && mkdir -p {folder}/bin.new && "
        f"tar -xf - -C {folder}/bin.new && rm -rf {folder}/bin && mv {folder}/bin.new {folder}/bin",
        mutants.TRANSFER_TIMEOUT_SECONDS,
    )
    user, home = mutants.ssh(
        host, 'id -un; echo "$HOME"', capture_output=True, text=True, check=True,
        timeout=mutants.TRANSFER_TIMEOUT_SECONDS,
    ).stdout.splitlines()
    # Bytes, not text: `text=True` would turn `\n` into `\r\n` on Windows.
    mutants.ssh(
        host, "sudo -n tee /etc/systemd/system/studio-driver.service > /dev/null",
        input=service_unit(user, home).encode("utf-8"), check=True,
        timeout=mutants.TRANSFER_TIMEOUT_SECONDS,
    )
    mutants.ssh(
        host,
        "sudo -n systemctl daemon-reload && sudo -n systemctl enable studio-driver && "
        "sudo -n systemctl restart studio-driver",
        check=True, timeout=mutants.TRANSFER_TIMEOUT_SECONDS,
    )
    print(f"driver: the VPS lane installed on {host} and restarted", flush=True)


def shard_counts(names: Iterable[str]) -> dict[str, int]:
    """A job's shards counted by state from `names`, the file names in its
    folder: `.todo` waiting, `.pc`/`.vps` with no `.done` running, `.done`
    done. The `shard-<k>` results folder and a shard's `.sh` are not markers."""
    states: dict[int, set[str]] = {}
    for name in names:
        stem, _, marker = name.partition(".")
        if marker not in ("todo", "pc", "vps", "done") or not stem.startswith("shard-"):
            continue
        number = stem[len("shard-"):]
        if not number.isdigit():
            continue
        states.setdefault(int(number), set()).add(marker)
    counts = {"waiting": 0, "running": 0, "done": 0}
    for markers in states.values():
        if "done" in markers:
            counts["done"] += 1
        elif markers & {"pc", "vps"}:
            counts["running"] += 1
        else:
            counts["waiting"] += 1
    return counts


def job_status(name: str, spec: dict, counts: dict[str, int] | None,
               host: str | None = None) -> str:
    """A job's status line: its name, `rolling`/`diff` when `spec` carries
    either flag, then `sent to <host>: counted under vps` for a job sent to
    the VPS (`counts` None, its markers living there), else its shards'
    counts (`shard_counts`)."""
    flags = "".join(f" {flag}" for flag in ("rolling", "diff") if spec.get(flag))
    if counts is None:
        return f"{name}{flags}, sent to {host}: counted under vps"
    return (
        f"{name}{flags}: {counts['waiting']} waiting, "
        f"{counts['running']} running, {counts['done']} done"
    )


def parse_remote_status(output: str) -> tuple[str, str | None, list[dict]]:
    """`STATUS_SCRIPT`'s lines parsed: the service's state word (`unknown`
    when no `service` line came), the lane's hold's text (None when there is
    no hold, empty for one made by hand), and each job's {"name", "spec" (its
    `job.json`), "marks" (its `shard-*` names)}."""
    service, held = "unknown", None
    jobs: list[dict] = []
    for line in output.splitlines():
        key, _, rest = line.partition(" ")
        if key == "job":
            jobs.append({"name": rest, "spec": {}, "marks": []})
        elif key == "spec" and jobs:
            jobs[-1]["spec"] = json.loads(rest)
        elif key == "marks" and jobs:
            jobs[-1]["marks"] = rest.split()
        elif key == "service":
            service = rest
        elif key == "hold" and rest != "no":
            held = rest.removeprefix("yes").strip()
    return service, held, jobs


def vps_call(script: str) -> tuple[str, subprocess.CompletedProcess] | None:
    """(host, its answer) for `script` run on the VPS through `try_remote`,
    or None after printing why there is none: no host is set, or the call
    failed."""
    host = mutants.remote_host()
    if host is None:
        print("driver: vps: STUDIO_MUTANTS_REMOTE names no host", flush=True)
        return None
    called, failure = try_remote(host, script, capture_output=True, text=True)
    if called is None:
        print(f"driver: vps: the call to {host} failed ({failure})", flush=True)
        return None
    return host, called


# The one ssh call `status` makes to the VPS: the lane's service state as
# `systemctl is-active` words it, whether its hold exists and what it says,
# and each queued job's name, `job.json` (one line) and `shard-*` names,
# printed as `service`, `hold`, `job`, `spec` and `marks` lines
# `parse_remote_status` reads.
STATUS_SCRIPT = (
    f"state=$(systemctl is-active {mutants.REMOTE_DRIVER} 2>/dev/null || true); "
    'echo "service ${state:-inactive}"; '
    f'[ -e {mutants.VPS_HOLD} ] && echo "hold yes $(cat {mutants.VPS_HOLD})" || echo "hold no"; '
    f"cd ~/{REMOTE_DRIVER}/queue 2>/dev/null || exit 0; "
    "for job in */; do "
    '[ -d "$job" ] || continue; '
    'case "$job" in *.tmp/) continue;; esac; '
    'echo "job ${job%/}"; '
    'echo "spec $(cat "$job/job.json" 2>/dev/null)"; '
    'echo "marks $(cd "$job" && ls -d shard-* 2>/dev/null | tr \'\\n\' \' \')"; '
    "done"
)
# `status`'s line for a VPS hold whose process no longer runs on this PC.
STALE_HOLD = ("driver: vps: {hold} names process {pid}, which no longer runs on this PC: "
              "the lane takes no shard until `just driver release --lane vps` deletes it")


def status_pc() -> int:
    """The PC part of `status`: whether a driver runs here (`running`) and
    `hold-pc` exists, then each queued job's line (`job_status`)."""
    state = "running" if running() else "not running"
    path = DRIVER / "hold-pc"
    held = f"held by {path}" if path.exists() else "not held"
    print(f"driver: pc: {state}, {held}", flush=True)
    for job in jobs():
        try:
            spec = read_job(job)
            host = sent_host(job)
            # A sent job's markers live on the VPS: it is counted there.
            counts = None
            if host is None:
                counts = shard_counts(p.name for p in job.iterdir())
        except FileNotFoundError:
            continue  # finished, and moved, since it was listed
        print(f"driver:   {job_status(job.name, spec, counts, host)}", flush=True)
    return 0


def status_vps() -> int:
    """The VPS part of `status`: the lane's service state, hold and queued
    jobs, from one `STATUS_SCRIPT` call. A hold naming a process of this PC
    that no longer runs gets a line of its own, `STALE_HOLD`'s: a `just
    gates-remote` or `just remote` run ended without deleting it, and the
    lane takes no shard until it goes. Returns 1 when the VPS has no host or
    gave no answer."""
    import psutil  # deferred: only `status`, run on this PC, needs it

    answered = vps_call(STATUS_SCRIPT)
    if answered is None:
        return 1
    host, called = answered
    service, held, remote_jobs = parse_remote_status(called.stdout)
    held_by = "not held" if held is None else f"held by {mutants.VPS_HOLD}"
    print(f"driver: vps ({host}): service {service}, {held_by}", flush=True)
    if held and held.isdigit() and not psutil.pid_exists(int(held)):
        print(STALE_HOLD.format(hold=mutants.VPS_HOLD, pid=held), flush=True)
    for job in remote_jobs:
        counts = shard_counts(job["marks"])
        print(f"driver:   {job_status(job['name'], job['spec'], counts)}", flush=True)
    return 0


def status_rolling() -> None:
    """`status`'s last part: the crates the rolling job would run once the
    queued jobs end, in the order `pick` would take them, each with its last
    check, its last run's length (`last_run_seconds`) and the total of those
    lengths so far. Only crates changed since their last whole-crate run are
    listed (`unmeasured`), and one line says so when there is none. A crate a
    queued whole-crate job runs, the rolling job's or not, is left out. A crate
    with no run yet adds nothing: it may have no mutant to run, and then the
    driver passes over it. The order is a forecast: a diff's job queued
    meanwhile runs first, and a crate found with no mutant to run is passed
    over."""
    running = set()
    for job in jobs():
        try:
            spec = read_job(job)
        except FileNotFoundError:
            continue  # finished, and moved, since it was listed
        if not spec.get("diff"):
            running.add(spec["crate"])
    checked, launched = mutants_diff.read_checked(mutants_diff.CHECKED), launched_times()
    crates = unmeasured(rolling_crates(mutants_diff.ROOT), checked, "HEAD") - running
    if not crates:
        print("driver: rolling order: nothing to run until a crate changes", flush=True)
        return
    print("driver: rolling order, after the queued jobs:", flush=True)
    total = 0
    for crate, last in by_last_check(crates, checked, launched, functools.cache(commit_date)):
        when = "never checked"
        if last >= 0:
            when = f"checked {time.strftime('%Y-%m-%d %H:%M', time.localtime(last))}"
        seconds = last_run_seconds(crate)
        if seconds is None:
            run = "no run yet"
        else:
            run = f"last run {duration(seconds)}"
            total += seconds
        print(f"driver:   {crate}: {when}, {run}; done after {duration(total)}", flush=True)


# The ssh call `hold` makes to the VPS: `kept` when the lane's hold already
# exists (its file is left alone), `made` when the call made it. `mkdir -p`
# covers a host the lane was never deployed to.
HOLD_SCRIPT = (
    f"mkdir -p ~/{REMOTE_DRIVER} && "
    f"if [ -e {mutants.VPS_HOLD} ]; then echo kept; "
    f"else touch {mutants.VPS_HOLD} && echo made; fi"
)


def hold_pc() -> int:
    """The PC part of `hold`: make `hold-pc` empty (`just gates-wsl`'s hold
    names its process; an empty one is a hold made by hand, which it leaves
    alone), or say the lane was already held."""
    DRIVER.mkdir(parents=True, exist_ok=True)
    path = DRIVER / "hold-pc"
    if path.exists():
        print(f"driver: pc: already held by {path}", flush=True)
        return 0
    path.touch()
    print(f"driver: pc: {path} made: the lane finishes the shard it runs and "
          "takes no new one", flush=True)
    return 0


def hold_vps() -> int:
    """The VPS part of `hold`: make the lane's hold through one `HOLD_SCRIPT`
    call, or say it was already there. Returns 1 when the VPS has no host or
    gave no answer."""
    answered = vps_call(HOLD_SCRIPT)
    if answered is None:
        return 1
    host, called = answered
    if called.stdout.strip() == "kept":
        print(f"driver: vps: already held by {mutants.VPS_HOLD} on {host}", flush=True)
    else:
        print(f"driver: vps: {mutants.VPS_HOLD} made on {host}: the lane finishes "
              "the shard it runs and takes no new one", flush=True)
    return 0


# The ssh call `release` makes to the VPS: `released` when it deleted the
# lane's hold, `not held` when there was none.
RELEASE_SCRIPT = (
    f"if [ -e {mutants.VPS_HOLD} ]; then rm -f {mutants.VPS_HOLD} && echo released; "
    'else echo "not held"; fi'
)


def release_pc() -> int:
    """The PC part of `release`: delete `hold-pc`, or say the lane is not held."""
    path = DRIVER / "hold-pc"
    if not path.exists():
        print("driver: pc: not held", flush=True)
        return 0
    path.unlink()
    print(f"driver: pc: {path} deleted: the lane takes new shards", flush=True)
    return 0


def release_vps() -> int:
    """The VPS part of `release`: delete the lane's hold through one
    `RELEASE_SCRIPT` call, or say it is not held. Returns 1 when the VPS has
    no host or gave no answer."""
    answered = vps_call(RELEASE_SCRIPT)
    if answered is None:
        return 1
    host, called = answered
    if called.stdout.strip() == "released":
        print(f"driver: vps: {mutants.VPS_HOLD} deleted on {host}: the lane "
              "takes new shards", flush=True)
    else:
        print(f"driver: vps: not held on {host}", flush=True)
    return 0


# How long `stop` waits for `guard.lock` to be free once the driver is killed:
# the OS releases it as the process ends.
STOP_WAIT = 30


def is_driver_run(arguments: list[str]) -> bool:
    """Whether a process's arguments run the driver's `run`: the script's path
    as one argument, `run` the next. A shell above the driver (a detached
    start's) holds the whole command in one argument, and `just` names no
    script, so neither is taken for it."""
    return any(
        arg.replace("\\", "/").endswith("scripts/mutation/driver.py") and following == "run"
        for arg, following in zip(arguments, arguments[1:])
    )


def stop_pc() -> int:
    """`stop`: kill this PC's driver, each process `is_driver_run` names, with
    every process under it (a shard's build and tests), then wait up to
    `STOP_WAIT` seconds for `guard.lock` to be free. A shard it was running
    goes back to the queue when the driver next starts (`recover`). Returns 1
    when the lock is held and no process runs the driver, or stays held."""
    import psutil  # deferred: only this PC's commands need it

    found = [process.pid for process in psutil.process_iter(["cmdline"])
             if is_driver_run(process.info["cmdline"] or [])]
    guard = DRIVER / "guard.lock"
    if not found:
        if running():
            print(f"driver: pc: {guard} is held, but no process runs driver.py run", flush=True)
            return 1
        print("driver: pc: not running", flush=True)
        return 0
    for pid in found:
        subprocess.run(["taskkill", "/F", "/T", "/PID", str(pid)], capture_output=True)
    deadline = time.monotonic() + STOP_WAIT
    while running():
        if time.monotonic() >= deadline:
            print(f"driver: pc: {guard} is still held {STOP_WAIT} s after process "
                  f"{', '.join(map(str, found))} was killed", flush=True)
            return 1
        time.sleep(1)
    print(f"driver: pc: process {', '.join(map(str, found))} stopped, {guard} free", flush=True)
    return 0


def for_lanes(lane: str, pc: Callable[[], int], vps: Callable[[], int]) -> int:
    """Run `pc` and `vps` for the lanes `lane` names, this PC's first. Returns
    a part's nonzero exit code when one failed, else 0."""
    code = 0
    if lane != "vps":
        code = pc()
    if lane != "pc":
        code = vps() or code
    return code


def main(argv: list[str]) -> int:
    global DRIVER, LANE
    parser = argparse.ArgumentParser(prog="driver", allow_abbrev=False)
    commands = parser.add_subparsers(dest="command", required=True)
    queued = commands.add_parser("queue", help="add a whole-crate job", allow_abbrev=False)
    queued.add_argument("crate")
    queued.add_argument("--shards", type=int)
    queued.add_argument(
        "--extra", action="store_true",
        help="add the crate's extra pass as extra shards",
    )
    running = commands.add_parser("run", help="take shards on this machine", allow_abbrev=False)
    running.add_argument("--once", action="store_true")
    running.add_argument("--lane", choices=["pc", "vps"], default="pc")
    commands.add_parser(
        "deploy", help="install the VPS lane from HEAD and restart it", allow_abbrev=False
    )
    showing = commands.add_parser(
        "status", help="print each lane's state and its queue, then the rolling order",
        allow_abbrev=False
    )
    showing.add_argument("--lane", choices=["pc", "vps", "both"], default="both")
    holding = commands.add_parser(
        "hold", help="pause each lane once the shard it runs ends", allow_abbrev=False
    )
    holding.add_argument("--lane", choices=["pc", "vps", "both"], default="both")
    releasing = commands.add_parser(
        "release", help="let a held lane take new shards", allow_abbrev=False
    )
    releasing.add_argument("--lane", choices=["pc", "vps", "both"], default="both")
    commands.add_parser(
        "stop", help="kill this PC's driver and the shard it runs", allow_abbrev=False
    )
    options = parser.parse_args(argv[1:])
    if options.command == "queue":
        if options.shards is not None and options.shards < 1:
            parser.error("--shards must be at least 1")
        if options.crate not in extra_mutants.workspace_crates(mutants_diff.ROOT):
            print(f"driver: no workspace crate named {options.crate}", flush=True)
            return 1
        queued = queue(options.crate, options.shards, None if options.extra else 0)
        return 1 if queued is None else 0
    if options.command == "deploy":
        host = mutants.remote_host()
        if host is None:
            parser.error("no VPS: STUDIO_MUTANTS_REMOTE names none")
        deploy(host)
        return 0
    if options.command == "status":
        code = for_lanes(options.lane, status_pc, status_vps)
        status_rolling()
        return code
    if options.command == "hold":
        return for_lanes(options.lane, hold_pc, hold_vps)
    if options.command == "release":
        return for_lanes(options.lane, release_pc, release_vps)
    if options.command == "stop":
        return stop_pc()
    if options.lane == "vps":
        DRIVER, LANE = VPS_DRIVER, "vps"
    return run(options.once)


if __name__ == "__main__":
    sys.exit(main(sys.argv))
