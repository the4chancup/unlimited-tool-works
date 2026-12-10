"""`just extra-mutants <crate>`: run the mutants `cargo-mutants` lacks.

`crates/dev/extra_mutants` lists the kinds cargo-mutants never makes: `guard` (an `if`
condition replaced with `false`), `literal` (an element removed from a literal list),
`normalize` (a `.trim()`-style call removed), `order` (a `sort()`-style statement
deleted), `call` (any other method-call statement deleted)
and `bool` (a `true`/`false` flipped). This script applies each listed patch
in one of `mutants.JOBS` copies of the working tree (`mutants.REMOTE_EXTRA_JOBS`
in a driver job's extra shard) — that many mutants run at once, a copy each, as cargo-mutants'
`--jobs` run them — builds it
(`cargo nextest run --no-run`) and, when it built, lets `cargo nextest run
-p <crate>` decide whether the suite catches it (`build_outcome`,
`test_outcome`). An `[[exclude]]`
entry of `.cargo/extra_mutants.toml` (path, kind and whole description, never a
line number) drops the mutants it matches before they run: the file is the extra
kinds' list of what the runs no longer measure, each entry's `why` naming the
equivalence. `exclude_globs` in the copy's `.cargo/mutants.toml` drops them too,
the way cargo-mutants drops the files its entries match (`glob_matchers`).
An `[[exclude]]` entry that matches no listed mutant of its crate and kinds is
stale: printed, and written into the missed files as a `stale exclusion` line,
so a mutation driver job lists it among its survivors for triage. Outcomes land in
`extra_mutants.out/` (gitignored): `outcomes_<kinds>.tsv` has a row per mutant run (an
excluded one is not), written as each is decided, so a run stopped midway keeps them;
`missed_<kinds>.txt` the survivors as `crates/...:<line>: [<kind>] <what>` lines, and the
timeouts and untested mutants the same way, tagged `[timeout]` or `[untested]` after the
location. An untested mutant (`build_outcome`, `test_outcome`) fails the run.
`missed_<crate>.txt` holds the same lines for a mutation driver job, whose extra shards
run the converge kinds (`mutants.EXTRA_KINDS`) through `mutants.py --remote-extra`.
`starved_<crate>.txt` lists each starved catch — a caught mutant whose test output
shows a test stopped at the time limit and none failed — by its survivor line
untagged, `log/` each catch's output as `<crate>_<index>.log`, `index` its 0-based
place among the mutants the run ran; a job's finish reads them from its `recheck-extra/` for its
`starved` list (`starved_lines`). `--list`
only prints the mutants and their counts, without running anything. `--kind <name>`
(repeatable) restricts the run or the listing to those kinds.
"""

import concurrent.futures
import glob
import json
import math
import os
import queue
import re
import shutil
import subprocess
import sys
import threading
import time
import tomllib
from collections import Counter
from pathlib import Path

import mutants
import select_tests

sys.path.insert(0, str(Path(__file__).resolve().parents[1] / "gates"))
from process_tree import kill_tree  # noqa: E402

ROOT = Path(__file__).resolve().parents[2]
OUT_DIR = ROOT / "extra_mutants.out"
LISTER = ["cargo", "run", "-q", "--release", "-p", "extra_mutants", "--", "list"]
# Every kind the lister can emit; `--kind` restricts a run or listing to a subset.
ALL_KINDS = ("bool", "call", "guard", "literal", "normalize", "order")


def build_outcome(code: int, out: str) -> str | None:
    """A mutant's outcome from its build phase, or None when it built and its
    tests decide: `unviable` or `untested` as `mutants.unviable_build` rules
    the failure — a build killed or starved for reasons outside the mutant, or
    failed another way, is untested, since unviable would say a compiling
    mutant does not compile."""
    if code == 0:
        return None
    return "unviable" if mutants.unviable_build(code, out) else "untested"


def test_outcome(code: int | None, out: str) -> str:
    """A mutant's outcome from its test phase's `cargo nextest run` exit code
    (None: timed out) and output: `timeout`, `missed`, `caught`, or `untested`.
    Nextest's code for a failed test run (`mutants.TEST_RUN_FAILED`), the one
    `mutants.caught_by_tests` reads for cargo-mutants' runs, is a catch even
    when a test binary was killed while its tests ran (SIGKILL, out of
    memory): the mutant made it blow up. A binary that never started
    (`mutants.LOST_CONSOLE`) ran nothing, so the mutant is untested."""
    if code is None:
        return "timeout"
    if code == 0:
        return "missed"
    if code == mutants.TEST_RUN_FAILED:
        return "untested" if mutants.LOST_CONSOLE in out.lower() else "caught"
    return "untested"


def workspace_crates(root: Path) -> dict[str, Path]:
    """Each workspace crate's name to its folder in the tree at `root`, from
    `cargo metadata`."""
    out = subprocess.run(
        ["cargo", "metadata", "--format-version", "1", "--no-deps"],
        cwd=root,
        check=True,
        capture_output=True,
        text=True,
        encoding="utf-8",
    ).stdout
    return {
        package["name"]: Path(package["manifest_path"]).resolve().parent
        for package in json.loads(out)["packages"]
    }


def crate_dir(name: str, root: Path) -> Path:
    """The named workspace crate's directory in the tree at `root`, from `cargo metadata`."""
    crates = workspace_crates(root)
    if name not in crates:
        raise SystemExit(f"extra_mutants: no workspace crate named {name}")
    return crates[name]


def list_mutants(directory: Path) -> list[list[str]]:
    """The lister's rows (`path`, `start`, `end`, `kind`, `line`, `replacement`,
    `description`), run on the crate's sources under `directory`."""
    out = subprocess.run(
        [*LISTER, str(directory)],
        cwd=ROOT,
        capture_output=True,
        text=True,
        encoding="utf-8",
    )
    if out.returncode != 0:
        raise SystemExit(f"extra_mutants: the lister failed:\n{out.stderr}")
    rows = [line.split("\t") for line in out.stdout.splitlines() if line]
    for row in rows:
        if len(row) != 7:
            raise SystemExit(f"extra_mutants: malformed lister row: {row}")
    return rows


def exclusions(tree_root: Path) -> list[dict]:
    """The `[[exclude]]` entries of `.cargo/extra_mutants.toml` under `tree_root`
    (the run's copy of the tree, so what is excluded is the file the tree under
    test carries). Every entry is exactly `path`, `kind`, `description` and
    `why`, each a string; a malformed file or entry stops the run, an entry
    named by its index."""
    path = tree_root / ".cargo" / "extra_mutants.toml"
    if not path.exists():
        return []
    try:
        entries = tomllib.loads(path.read_text(encoding="utf-8")).get("exclude", [])
    except tomllib.TOMLDecodeError as error:
        raise SystemExit(f"extra_mutants: {path}: not TOML: {error}")
    for index, entry in enumerate(entries, 1):
        if (
            not isinstance(entry, dict)
            or set(entry) != {"path", "kind", "description", "why"}
            or not all(isinstance(value, str) for value in entry.values())
        ):
            raise SystemExit(
                f"extra_mutants: {path}: entry {index} is not exactly "
                "path, kind, description and why, each a string"
            )
        # A misspelt kind matches no mutant, and its staleness is never reported either.
        if entry["kind"] not in ALL_KINDS:
            raise SystemExit(
                f"extra_mutants: {path}: entry {index} has kind {entry['kind']!r}, "
                f"none of {', '.join(ALL_KINDS)}"
            )
    return entries


def apply_exclusions(
    rows: list[list[str]], crate_rel: Path, entries: list[dict], kinds: list[str]
) -> tuple[list[bool], list[str]]:
    """Per `rows` row, whether an entry claims it (path, kind and whole
    description equal, exact text; an entry drops every mutant it matches), and
    the stale-entry lines: an entry of this crate whose kind the run includes
    but which matched no listed mutant, shaped as a missed line for triage."""
    matched = [False] * len(entries)
    excluded = []
    for row in rows:
        hit = False
        for index, entry in enumerate(entries):
            if (
                (crate_rel / row[0]).as_posix() == entry["path"]
                and row[3] == entry["kind"]
                and row[6] == entry["description"]
            ):
                matched[index] = True
                hit = True
        excluded.append(hit)
    prefix = crate_rel.as_posix() + "/"
    stale = [
        f"{entry['path']}: [{entry['kind']}] stale exclusion: {entry['description']}"
        for entry, was_matched in zip(entries, matched)
        if not was_matched
        and entry["path"].startswith(prefix)
        and entry["kind"] in kinds
    ]
    return excluded, stale


def glob_matchers(globs: list[str]) -> list[re.Pattern]:
    """`exclude_globs` entries compiled to match a path from the tree's root,
    by cargo-mutants' rules (`cargo mutants --help`): an entry holding a `/`
    matches the whole path; one without matches a file or folder of that name
    anywhere in the tree, contents included. `*` stays inside one path
    component and `**` crosses them. An entry with a `{a,b}` alternation,
    which cargo-mutants accepts and `glob.translate` does not, stops the run:
    spell its alternatives out as separate entries."""
    matchers = []
    for entry in globs:
        if "{" in entry:
            raise SystemExit(
                f"extra_mutants: exclude_globs entry {entry!r} uses {{a,b}}, which the extra "
                "kinds do not read: list each alternative as its own entry"
            )
        patterns = [entry] if "/" in entry else [f"**/{entry}", f"**/{entry}/**"]
        for pattern in patterns:
            matchers.append(
                re.compile(
                    glob.translate(pattern, recursive=True, include_hidden=True, seps="/")
                )
            )
    return matchers


def path_excluded(path: str, matchers: list[re.Pattern]) -> bool:
    """Whether `path`, a `/`-separated path from the tree's root, is covered by
    a compiled `exclude_globs` entry (`glob_matchers`)."""
    return any(matcher.fullmatch(path) for matcher in matchers)


def mutants_toml(cwd: Path) -> dict:
    """The run's `.cargo/mutants.toml` under `cwd` (its copy of the tree), parsed."""
    return tomllib.loads(
        (cwd / ".cargo" / "mutants.toml").read_text(encoding="utf-8")
    )


def _cargo(
    command: list[str], cwd: Path, timeout: float | None
) -> tuple[int | None, str]:
    """Start `command` in `cwd`, output merged and the temporary files in
    `LOCAL_TMPDIR`, and return (exit code, output); the code is None when
    `timeout` killed the process tree."""
    if os.name == "nt":
        kwargs = mutants.below_normal()
    else:
        # No `below_normal()` here: its `preexec_fn` can deadlock a child forked
        # from a worker thread of the pool, and the remote job already runs the
        # pass under `nice`, which the children inherit. A session of their own,
        # so kill_tree also reaches a process whose parent ended first.
        kwargs = {"start_new_session": True}
    proc = subprocess.Popen(
        command,
        cwd=cwd,
        env=mutants.tmpdir_env(),
        stdout=subprocess.PIPE,
        stderr=subprocess.STDOUT,
        text=True,
        encoding="utf-8",
        errors="replace",
        **kwargs,
    )
    try:
        out, _ = proc.communicate(timeout=timeout)
    except subprocess.TimeoutExpired:
        kill_tree(proc)
        return None, ""
    return proc.returncode, out


def test_threads(jobs: int) -> int:
    """One job's `--test-threads`: the logical CPUs split `jobs` ways (the
    run's job count), rounded up, as `cpu_share` splits them."""
    return cpu_share(os.cpu_count() or 1, jobs)


def build_jobs(jobs: int) -> int:
    """One job's `--build-jobs`: the run's CPUs split `jobs` ways, rounded
    up — the machine's count, or `mutants.REMOTE_JOBSERVER_TASKS` when the
    build cap is set, the same budget a VPS shard's cargo-mutants runs on.
    There is no shared jobserver between the jobs' cargo processes, so each
    gets its own share."""
    return cpu_share(mutants.REMOTE_JOBSERVER_TASKS or os.cpu_count() or 1, jobs)


def cpu_share(cpus: int, jobs: int) -> int:
    """`cpus` split `jobs` ways, rounded up: rounded down, a count that does
    not divide (8 CPUs, 3 jobs) leaves CPUs no job may use, idle whenever every
    job is in a parallel stretch, while one thread too many only waits its turn."""
    return math.ceil(cpus / jobs)


def build(crate: str, cwd: Path, jobs: int = mutants.JOBS) -> tuple[int, str]:
    """`mutants.test_command`'s `cargo nextest run` of `crate` in `cwd` plus
    `--build-jobs` (this job's share of the run's CPUs, `build_jobs`, among
    `jobs` jobs) and `--no-run` (the test binaries built, nothing run): a
    mutant's build phase, split from its tests as cargo-mutants splits them.
    No timeout — cargo-mutants sets none on builds either."""
    command = mutants.test_command(crate, mutants_toml(cwd), test_threads(jobs))
    code, out = _cargo(
        [*command, f"--build-jobs={build_jobs(jobs)}", "--no-run"], cwd, timeout=None
    )
    assert code is not None  # only a timeout yields None, and a build sets none
    return code, out


def run_tests(
    crate: str, cwd: Path, timeout: float | None, expression: str | None = None,
    jobs: int = mutants.JOBS,
) -> tuple[int | None, str]:
    """`mutants.test_command`'s `cargo nextest run` of `crate` in `cwd` (the run's copy
    of the tree, whose `.cargo/mutants.toml` it reads): a mutant's test phase,
    run only after `build` succeeded; `--test-threads` is `test_threads`'
    share of this machine's logical CPUs among `jobs` jobs. `expression` (a nextest
    filterset, the tests covering the mutant's lines) is added as
    `select_tests.with_filter` adds it, without its `--no-tests=pass`: the pass
    filters only on the VPS (`mutants.py --remote-extra`; this PC's extra recheck
    reruns the full suite), where the map is built on the same platform and tree,
    so a filter matching nothing is a selection or wiring fault the flag would
    hide. None runs the full suite. Returns (exit code, output);
    the code is None when the timeout killed the process tree."""
    command = mutants.test_command(crate, mutants_toml(cwd), test_threads(jobs))
    if expression is not None:
        command = select_tests.with_filter(command, expression, no_tests_pass=False)
    return _cargo(command, cwd, timeout)


def check_timeout_config(config: dict) -> None:
    """Stops the run, naming the key, when `config` (a parsed
    `.cargo/mutants.toml`) lacks one a mutant's timeout needs — there is no
    default."""
    for key in ("timeout_multiplier", "minimum_test_timeout"):
        if key not in config:
            raise SystemExit(f"extra_mutants: .cargo/mutants.toml lacks {key}")


def timeout_seconds(config: dict, baseline: float) -> float:
    """A mutant's test-phase timeout from the run's parsed `.cargo/mutants.toml`:
    `max(minimum_test_timeout, timeout_multiplier x baseline)`, the same rule
    cargo-mutants reads from the file. `check_timeout_config` stops the run on
    a missing key."""
    check_timeout_config(config)
    return max(config["minimum_test_timeout"], config["timeout_multiplier"] * baseline)


def baseline_seconds(crate: str, cwd: Path, jobs: int = mutants.JOBS) -> float:
    """The unmutated test phase's wall time in `cwd`, the timeout's yardstick,
    on one job's share of the CPUs among `jobs`, as the mutants' tests run:
    the build runs first, timed apart, since `timeout_multiplier` is a
    multiple of the tests alone. A failing phase ends the run."""
    code, out = build(crate, cwd, jobs)
    if code == 0:
        start = time.monotonic()
        code, out = run_tests(crate, cwd, timeout=None, jobs=jobs)
    if code != 0:
        print("extra_mutants: the unmutated baseline fails; last lines:")
        print("\n".join(out.splitlines()[-30:]))
        raise SystemExit(1)
    return time.monotonic() - start


def byte_lines(data: bytes, start: int, end: int) -> tuple[int, int]:
    """The 1-based, inclusive lines of `data` holding a mutant's byte range
    `start:end` (end exclusive, as `apply_patch` reads it): the line of the
    first byte and the line of the last."""
    return (
        data.count(b"\n", 0, start) + 1,
        data.count(b"\n", 0, max(start, end - 1)) + 1,
    )


def diff_lines(diff: bytes) -> dict[str, set[int]]:
    """Each changed file's new-side path (its `+++ b/<path>` line; a deleted
    file's `/dev/null` names none) mapped to the 1-based new-side numbers of
    its `+` lines, counted through each `@@ -a,b +c,d @@` hunk: a context line
    advances the count, a `-` line does not, and the marker for a missing
    newline at end of file is skipped. The hunk's own counts bound its body,
    so an added line that looks like a header is still a `+` line."""
    changed: dict[str, set[int]] = {}
    path: str | None = None
    new_line = 0
    old_left = new_left = 0
    # `replace`: a non-UTF-8 file's diffed lines garble but keep their line
    # numbers, the only thing this map holds.
    for raw in diff.decode("utf-8", errors="replace").splitlines():
        if old_left or new_left:
            if raw.startswith("+"):
                if path is not None:
                    changed[path].add(new_line)
                new_line += 1
                new_left -= 1
            elif raw.startswith("-"):
                old_left -= 1
            elif not raw.startswith("\\"):
                new_line += 1
                old_left -= 1
                new_left -= 1
            continue
        if raw.startswith("+++ "):
            marker = raw[4:]
            path = marker.removeprefix("b/") if marker != "/dev/null" else None
            if path is not None:
                changed.setdefault(path, set())
        elif raw.startswith("@@ "):
            match = re.match(r"@@ -\d+(?:,(\d+))? \+(\d+)(?:,(\d+))? @@", raw)
            assert match is not None, raw
            old_left = int(match.group(1) or 1)
            new_line = int(match.group(2))
            new_left = int(match.group(3) or 1)
    return changed


def apply_patch(path: Path, start: int, end: int, replacement: str, removed: str) -> None:
    """Replace `data[start:end]` with `replacement`, checking the range holds the text
    the lister described (so a drifted file cannot silently patch somewhere else)."""
    data = path.read_bytes()
    if not (0 <= start <= end <= len(data)):
        raise AssertionError(f"{path}: mutant byte range {start}..{end} out of bounds")
    actual = " ".join(data[start:end].decode("utf-8").split())
    if actual != removed:
        raise AssertionError(
            f"{path}: the byte range holds {actual!r}, the lister described {removed!r}"
        )
    patched = data[:start] + replacement.encode("utf-8") + data[end:]
    if patched == data:
        raise AssertionError(f"{path}: mutant at {start}..{end} changes nothing")
    path.write_bytes(patched)


def write_out(path: Path, text: str) -> None:
    temp = path.with_name(path.name + ".tmp")
    temp.write_text(text, encoding="utf-8", newline="\n")
    os.replace(temp, path)


def parse_args(argv: list[str]) -> tuple[str, list[str], bool]:
    """(crate, kinds, list_only)."""
    args = argv[1:]
    list_only = "--list" in args
    args = [arg for arg in args if arg != "--list"]
    kinds = []
    positional = []
    i = 0
    while i < len(args):
        if args[i] == "--kind":
            i += 1
            if i == len(args):
                raise SystemExit("extra_mutants: --kind needs a name")
            kinds.append(args[i])
        else:
            positional.append(args[i])
        i += 1
    unknown = [kind for kind in kinds if kind not in ALL_KINDS]
    if len(positional) != 1 or unknown:
        raise SystemExit("usage: extra_mutants.py <crate> [--list] [--kind <name>]...")
    return positional[0], sorted(set(kinds)) or list(ALL_KINDS), list_only


def missed_line(crate_rel: Path, row: list[str], decided: str = "missed") -> str:
    """`row`'s line in `run_crate`'s missed files, `path:line: [kind]
    description` — cargo-mutants' missed.txt shape plus the kind's tag; a
    `decided` other than missed is also tagged after the location
    (`path:line: [timeout] [kind] ...`), as `mutants.timeout_lines` tags
    cargo-mutants'."""
    tag = "" if decided == "missed" else f"[{decided}] "
    return f"{(crate_rel / row[0]).as_posix()}:{row[4]}: {tag}[{row[3]}] {row[6]}"


def outcomes_path(out: Path, kinds: list[str]) -> Path:
    """`run_crate`'s `outcomes_<kinds>.tsv` under `out`: a row per mutant
    decided, its outcome, then the lister's row, tab-separated."""
    return out / f"outcomes_{'_'.join(kinds)}.tsv"


def decided_lines(out: Path, kinds: list[str], crate_rel: Path) -> dict[str, str]:
    """The outcomes in `out`'s `outcomes_path` for `kinds`, which the last
    `run_crate` to write it decided, each keyed by its mutant's untagged
    line (`missed_line`) in the crate at `crate_rel`; empty when there is no
    such file."""
    decided = {}
    for text in mutants.read_lines(outcomes_path(out, kinds)):
        outcome, *row = text.split("\t")
        decided[missed_line(crate_rel, row)] = outcome
    return decided


def starved_lines(out: Path) -> list[str]:
    """The lines of every `starved_*.txt` under `out` (`run_crate` writes
    one per crate), the files in name order; empty when `out` or the files
    are missing. A driver job's finish lists them after the shards' and
    the cargo-mutants recheck's starved catches."""
    return [
        line
        for path in sorted(out.glob("starved_*.txt"))
        for line in mutants.read_lines(path)
    ]


def listed(
    crate: str, root: Path, kinds: list[str]
) -> tuple[Path, list[list[str]], list[str], int]:
    """`crate`'s mutants of `kinds` in the tree at `root`, as `run_crate` reads
    them: the crate's folder relative to `root`, the lister's rows left after
    the `[[exclude]]` entries and the config's `exclude_globs`, the
    stale-entry lines and how many rows were excluded."""
    crate_rel = crate_dir(crate, root).relative_to(root.resolve())
    rows = [row for row in list_mutants(root / crate_rel) if row[3] in kinds]
    excluded, stale = apply_exclusions(rows, crate_rel, exclusions(root), kinds)
    # The config's `exclude_globs` drop listed mutants the way cargo-mutants
    # drops the files they match (`glob_matchers` holds its rules).
    matchers = glob_matchers(mutants_toml(root).get("exclude_globs", []))
    excluded = [
        drop or path_excluded((crate_rel / row[0]).as_posix(), matchers)
        for row, drop in zip(rows, excluded)
    ]
    rows = [row for row, drop in zip(rows, excluded) if not drop]
    return crate_rel, rows, stale, sum(excluded)


def in_lines(
    rows: list[list[str]], crate_rel: Path, root: Path, lines: dict[str, set[int]]
) -> list[list[str]]:
    """The `rows` (of `listed`, in the crate at `crate_rel` of the tree at
    `root`) whose mutant's own lines, `byte_lines` of its byte range in its
    file, meet the set `lines` (`diff_lines`' map) holds for that file's
    workspace-relative path."""
    kept = []
    for row in rows:
        changed = lines.get((crate_rel / row[0]).as_posix())
        if not changed:
            continue
        data = (root / crate_rel / row[0]).read_bytes()
        first, last = byte_lines(data, int(row[1]), int(row[2]))
        if not changed.isdisjoint(range(first, last + 1)):
            kept.append(row)
    return kept


def copy_source(source: Path, dest: Path) -> None:
    """Copy `source`, an extracted tree, into `dest`, without its top-level
    `target/` or `extra_mutants.out/`: the first holds the coverage map's
    builds, the second another pass's results, and both are large."""

    def leave_out(directory, names):
        if Path(directory) == source:
            return {"target", "extra_mutants.out"} & set(names)
        return set()

    shutil.copytree(source, dest, ignore=leave_out)


def run_crate(
    crate: str, kinds: list[str], tree: str | None = None,
    only: set[str] | None = None, selection: Path | None = None,
    lines: dict[str, set[int]] | None = None, jobs: int = mutants.JOBS,
    shard: tuple[int, int] | None = None, source: Path | None = None,
    out: Path | None = None,
) -> tuple[list[str], Counter, float]:
    """Run every `kinds` mutant the lister finds in `crate`, `jobs` of
    them at once as cargo-mutants' jobs run: git `tree` (the working tree when
    None) is extracted that many times — or `source`, an extracted tree, is
    copied that many times, its top-level `target/` and `extra_mutants.out/`
    left out (`copy_source`); giving both raises ValueError — and each mutant
    is applied in one of
    the copies, built (`build`) and, when it built, decided by `cargo nextest
    run -p <crate>` (`run_tests`), the baseline — always the full suite —
    measured in the first copy before any mutant. An outcome is appended to
    `outcomes_<kinds>.tsv` and
    printed as it is decided — the main thread does both — while the missed
    files keep the listing's order whatever order the mutants finish in. With
    `only`, only the mutants whose missed line it
    holds run (exclusions still apply first). With `lines` (`diff_lines`' map
    of a diff's changed lines per file, as a diff job's extra shard passes it
    through `mutants.py --remote-extra --diff`) only the mutants on those
    lines run (`in_lines`); a crate
    none of whose mutants the diff touches prints its 0-mutants line, runs no
    baseline, writes no files and returns its stale exclusions alone. With
    `shard` (k, n), after the `lines` and `only` filters, only the rows whose
    index in the filtered list is k modulo n run (round-robin, as
    cargo-mutants' `--sharding round-robin` splits its mutants), and the
    stale-entry lines are shard 0's alone: every shard lists the same ones.
    `selection` is the coverage
    map's file (`coverage_map.py --extra` writes the extra kinds' entries too):
    each mutant's test phase runs the filter of the entries covering its
    lines, and every gap — a missing file (one line printed), a line no entry
    covers, a `null` filter, a filter too long — falls back to the full suite,
    so a gap costs time and never hides a mutant; a file that cannot be read
    is a wiring fault and stops the run. Writes under `out` (`OUT_DIR`, the
    `extra_mutants.out/` of the tree this script runs from, when None):

    - `outcomes_<kinds>.tsv` and `missed_<kinds>.txt`;
    - `missed_<crate>.txt`, the same survivors named by crate, which a
      mutation driver job's finish reads from each of its extra shards;
    - `starved_<crate>.txt`, one untagged survivor line per starved catch (a
      caught mutant whose test output shows a test stopped at the time limit
      and none failed, the test `mutants.starved_catches` applies to
      cargo-mutants' logs), and `log/<crate>_<index>.log`, each such catch's
      output, `index` its 0-based place among the mutants the run ran (the
      listing after the exclusions and the `lines`, `only` and `shard`
      filters); the finish reads them from the job's `recheck-extra/`
      (`starved_lines`).

    Returns (the missed lines, the per-outcome counts, the wall seconds)."""
    if out is None:
        out = OUT_DIR
    entries: list[dict] | None = None
    if selection is not None:
        if not selection.exists():
            print(
                f"extra_mutants: no selection file at {selection} (the "
                "coverage map failed): every mutant runs the full suite",
                flush=True,
            )
        else:
            try:
                entries = json.loads(
                    selection.read_text(encoding="utf-8")
                )["mutants"]
            except (OSError, ValueError, KeyError, TypeError) as error:
                raise SystemExit(
                    f"extra_mutants: the selection file at {selection} cannot "
                    f"be read ({error})"
                )
    if tree is not None and source is not None:
        raise ValueError("run_crate takes `tree` or `source`, not both")
    if source is None:
        tree = tree or mutants.working_tree()
    copies = [
        mutants.LOCAL_TMPDIR / f"extra-mutants-{os.getpid()}-{index}"
        for index in range(jobs)
    ]
    for copy_dir in copies:
        if copy_dir.exists():
            # The copy of an interrupted run whose pid this one reuses: removed rather than
            # tested against. Other interrupted runs' copies stay until
            # `scripts/mutation/rm_mutant_copies.py` removes them.
            mutants.remove_tree(copy_dir)
    wall_start = time.monotonic()
    try:
        for copy_dir in copies:
            if source is not None:
                copy_source(source, copy_dir)
            else:
                mutants.extract_tree(tree, copy_dir)
        # The crate's folder as the snapshot holds it, not the live tree: a queued run
        # reaches its turn long after its snapshot.
        crate_rel, rows, stale, excluded_count = listed(crate, copies[0], kinds)
        config = mutants_toml(copies[0])
        if lines is not None:
            rows = in_lines(rows, crate_rel, copies[0], lines)
        if only is not None:
            rows = [row for row in rows if missed_line(crate_rel, row) in only]
        if shard is not None:
            rows = [
                row for index, row in enumerate(rows) if index % shard[1] == shard[0]
            ]
        # Every shard lists the same stale entries: shard 0's alone are filed.
        if shard is not None and shard[0] != 0:
            stale = []
        # Reported before the baseline's minutes: a stale entry means the code
        # changed under a ruling, worth knowing before the run spends its time.
        for line in stale:
            print(line, flush=True)
        if lines is not None and not rows:
            print(
                f"extra_mutants: {len(rows)} mutants, {excluded_count} excluded",
                flush=True,
            )
            return stale, Counter(), time.monotonic() - wall_start
        check_timeout_config(config)
        baseline = baseline_seconds(crate, copies[0], jobs)
        timeout = timeout_seconds(config, baseline)
        print(
            f"extra_mutants: baseline {baseline:.0f} s, timeout {timeout:.0f} s, "
            f"{len(rows)} mutants, {excluded_count} excluded",
            flush=True,
        )
        out.mkdir(exist_ok=True)
        kinds_key = "_".join(kinds)
        # A row per mutant as it is decided, so a run stopped hours in keeps what it measured.
        tsv = outcomes_path(out, kinds)
        write_out(tsv, "")
        free = queue.Queue()
        for copy_dir in copies:
            free.put(copy_dir)
        stop = threading.Event()

        def decide(row: list[str]) -> tuple[str, bool | None, str | None] | None:
            """One mutant's outcome, whether its test phase ran on its
            filter, and that phase's output when the mutant is a starved
            catch — a `caught` whose output shows a test stopped at the time
            limit (`mutants.TIMEOUT_STATUS`) and none failed
            (`mutants.FAIL_STATUS`), the test `mutants.starved_catches`
            applies to cargo-mutants' logs. None for all three when `stop`
            ended the run before it started, for the last two when the
            mutant's build decided it — no test phase ran. Patched, built
            and tested in the copy this job holds alone, the file restored
            either way."""
            copy_dir = free.get()
            try:
                if stop.is_set():
                    return None
                rel, start, end, kind, line, replacement, description = row
                # A mutant path must stay inside the copy: an absolute or
                # escaping one would patch the real working tree.
                rel_path = Path(rel)
                if rel_path.is_absolute() or ".." in rel_path.parts:
                    raise RuntimeError(
                        f"extra_mutants: mutant path escapes the copy: {rel}"
                    )
                removed = description.rsplit(" | removed: ", 1)[-1]
                target = copy_dir / crate_rel / rel_path
                original = target.read_bytes()
                # The lines are the unpatched file's: the map's entries name
                # the mutants by where they sit before any patch is applied.
                expression = None
                if entries is not None:
                    first, last = byte_lines(original, int(start), int(end))
                    expression, _ = select_tests.filter_for(
                        entries, (crate_rel / rel_path).as_posix(), first, last
                    )
                starved_log = None
                try:
                    apply_patch(
                        target, int(start), int(end), replacement, removed
                    )
                    decided = build_outcome(*build(crate, copy_dir, jobs))
                    ran_selected = None
                    if decided is None:
                        ran_selected = expression is not None
                        code, test_out = run_tests(
                            crate, copy_dir, timeout, expression, jobs
                        )
                        decided = test_outcome(code, test_out)
                        if (
                            decided == "caught"
                            and mutants.TIMEOUT_STATUS.search(test_out)
                            and not mutants.FAIL_STATUS.search(test_out)
                        ):
                            starved_log = test_out
                finally:
                    target.write_bytes(original)
                return decided, ran_selected, starved_log
            finally:
                free.put(copy_dir)

        # Indexed by the row's place among the run's rows: the missed files list
        # in that order whatever order the jobs finish in.
        outcomes: list[tuple[str, list[str], str | None] | None] = [None] * len(rows)
        failed: BaseException | None = None
        selected_count = 0
        full_count = 0
        with concurrent.futures.ThreadPoolExecutor(max_workers=jobs) as pool:
            futures = {
                pool.submit(decide, row): index for index, row in enumerate(rows)
            }
            decided_count = 0
            for future in concurrent.futures.as_completed(futures):
                index = futures[future]
                try:
                    decided = future.result()
                except BaseException as error:
                    # One job's failure stops the run: no mutant not yet
                    # started starts, the ones running finish.
                    stop.set()
                    if failed is None:
                        failed = error
                    continue
                if decided is None:
                    continue
                outcome, ran_selected, starved_log = decided
                if ran_selected is True:
                    selected_count += 1
                elif ran_selected is False:
                    full_count += 1
                decided_count += 1
                outcomes[index] = (outcome, rows[index], starved_log)
                with open(tsv, "a", encoding="utf-8", newline="\n") as rows_file:
                    rows_file.write(outcome + "\t" + "\t".join(rows[index]) + "\n")
                print(
                    f"[{decided_count}/{len(rows)}] {outcome}: "
                    f"{rows[index][0]}:{rows[index][4]} {rows[index][6]}",
                    flush=True,
                )
        if failed is not None:
            raise failed
        decided_outcomes = [outcome for outcome in outcomes if outcome is not None]
        missed = [
            missed_line(crate_rel, row, decided)
            for decided, row, _ in decided_outcomes
            if decided in ("missed", "timeout", "untested")
        ]
        missed_text = "".join(text + "\n" for text in missed + stale)
        write_out(out / f"missed_{kinds_key}.txt", missed_text)
        write_out(out / f"missed_{crate}.txt", missed_text)
        starved = [
            (index, outcome[1], outcome[2])
            for index, outcome in enumerate(outcomes)
            if outcome is not None and outcome[2] is not None
        ]
        # Always written, empty when there is no starved catch: a rerun into
        # the same `out` (a finish retried) overwrites an earlier run's file
        # rather than leaving it to be read again.
        write_out(
            out / f"starved_{crate}.txt",
            "".join(missed_line(crate_rel, row) + "\n" for _, row, _ in starved),
        )
        if starved:
            (out / "log").mkdir(exist_ok=True)
            for index, _, log in starved:
                write_out(out / "log" / f"{crate}_{index}.log", log)
        per_outcome = Counter(decided for decided, _, _ in decided_outcomes)
        per_kind = Counter(row[3] for _, row, _ in decided_outcomes)
        print(
            "outcomes: "
            + (", ".join(f"{name} {n}" for name, n in sorted(per_outcome.items())) or "none")
        )
        print(
            "per kind: "
            + (", ".join(f"{name} {n}" for name, n in sorted(per_kind.items())) or "none")
        )
        wall = time.monotonic() - wall_start
        print(f"wall time: {wall:.0f} s")
        if selection is not None:
            print(
                f"extra_mutants: {selected_count} mutants ran selected tests, "
                f"{full_count} the full suite",
                flush=True,
            )
        if per_outcome["untested"]:
            print(
                f"{per_outcome['untested']} mutants were NOT tested: a build or a test binary "
                "was killed or lost its console, or cargo failed before any test ran. Rerun "
                "them with less running here (the [untested] lines above)."
            )
        return missed + stale, per_outcome, wall
    finally:
        for copy_dir in copies:
            if copy_dir.exists():
                try:
                    mutants.remove_tree(copy_dir)
                except OSError as error:
                    print(f"extra_mutants: could not remove {copy_dir}: {error}")


def main(argv: list[str]) -> int:
    # A description quotes the source, whose characters a Windows console's code page lacks
    # (a `▸` in a UI string stopped a listing).
    sys.stdout.reconfigure(encoding="utf-8")
    crate, kinds, list_only = parse_args(argv)
    if list_only:
        directory = crate_dir(crate, ROOT)
        crate_rel = directory.relative_to(ROOT)
        rows = [row for row in list_mutants(directory) if row[3] in kinds]
        excluded, stale = apply_exclusions(rows, crate_rel, exclusions(ROOT), kinds)
        matchers = glob_matchers(
            mutants_toml(ROOT).get("exclude_globs", [])
        )
        excluded = [
            drop or path_excluded((crate_rel / row[0]).as_posix(), matchers)
            for row, drop in zip(rows, excluded)
        ]
        for row, is_excluded in zip(rows, excluded):
            print("\t".join(row) + ("\t(excluded)" if is_excluded else ""))
        per_kind = Counter(row[3] for row in rows)
        counts = ", ".join(f"{kind} {n}" for kind, n in sorted(per_kind.items()))
        print(f"{len(rows)} mutants ({counts}), {sum(excluded)} excluded")
        for line in stale:
            print(line)
        return 0
    tree = mutants.working_tree()
    with mutants.run_lock(mutants.tree_lock_path()), mutants.run_lock():
        _, counts, _ = run_crate(crate, kinds, tree)
    return 1 if counts["untested"] else 0


if __name__ == "__main__":
    sys.exit(main(sys.argv))
