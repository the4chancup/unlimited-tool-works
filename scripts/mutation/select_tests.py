#!/usr/bin/env python3
"""The program cargo-mutants runs in cargo's place when a shard selects its tests by the
coverage map, on either lane of the mutation driver.

cargo-mutants starts whatever `$CARGO` names for each cargo call of its run — the builds, the
test listing and each mutant's test phase — in its own copy of the tree with the mutant
applied. This script passes every call to the real cargo. In a test phase it first finds the
lines the mutant changed (the copy against the run's source), looks up the tests covering
them in the selection file and adds a nextest filter (`-E`) for them. On Windows `$CARGO`
names `select_tests.cmd` beside it, since cargo-mutants cannot start a `.py` there.

Three variables wire it up; a missing one exits 2 without running anything:
- `UTW_REAL_CARGO`: the real cargo's path;
- `UTW_MUTANTS_SOURCE`: the unmutated tree the run copies;
- `UTW_MUTANTS_SELECTION`: a JSON file giving each listed mutant the filter of its tests.

A fourth is optional: `UTW_MUTANTS_NO_TESTS_PASS`, set to "1" by this PC's lane
(`mutants.local_mutants`), makes a filtered test phase pass when its filter
matches no test (`with_filter`). It exists for this PC alone, whose map is
built on Linux and so can name tests Windows does not build; the VPS's lane
sets none, its map being built on the same platform and tree, where a filter
matching nothing is a selection or wiring fault.

Whenever the answer is not one clear filter — no file changed (the baseline), several changed
files, no listed mutant on the changed lines, a mutant no test covers, a filter too long for
one command line — the real cargo runs with the arguments unchanged, so a gap costs time
and never hides a mutant. A selection file that cannot be read is a wiring fault, like a
missing variable, and exits 2 too. That fails the run's baseline and stops the run at once,
where running the full suite would only make the run slow, unnoticed.
"""

import json
import os
import subprocess
import sys
import threading
from collections.abc import Mapping
from pathlib import Path

# Windows' command line holds 32,767 characters, and one rule for both machines is simpler.
MAX_FILTER_CHARS = 30_000
REQUIRED_VARS = ("UTW_REAL_CARGO", "UTW_MUTANTS_SOURCE", "UTW_MUTANTS_SELECTION")
# Optional, "1" only on this PC's lane (`mutants.local_mutants`): a filtered test
# phase gets `--no-tests=pass`, since the Linux-built map can name tests Windows
# does not build. The VPS's lane sets none; there a match of nothing is a fault.
NO_TESTS_PASS_VAR = "UTW_MUTANTS_NO_TESTS_PASS"


def changed_lines(original: bytes, mutated: bytes) -> tuple[int, int] | None:
    """The 1-based, inclusive range of `original`'s lines that `mutated` changed, or `None`
    when the two are equal. A change that only inserts lines maps to the original line the
    insertion sits before (the last line when it sits at the end)."""
    if original == mutated:
        return None
    before = original.splitlines(keepends=True)
    after = mutated.splitlines(keepends=True)
    prefix = 0
    while prefix < len(before) and prefix < len(after) and before[prefix] == after[prefix]:
        prefix += 1
    suffix = 0
    while (
        prefix + suffix < len(before)
        and prefix + suffix < len(after)
        and before[len(before) - 1 - suffix] == after[len(after) - 1 - suffix]
    ):
        suffix += 1
    if len(before) - suffix == prefix:
        line = min(prefix + 1, len(before))
        return line, line
    return prefix + 1, len(before) - suffix


def _read(path: Path) -> bytes | None:
    """A file's bytes, `None` when it cannot be read: a missing file counts as changed."""
    try:
        return path.read_bytes()
    except OSError:
        return None


def filter_for(
    selection: list[dict], file: str, start: int, end: int
) -> tuple[str | None, str]:
    """The nextest expression for `file`'s `start`-`end` lines (1-based,
    inclusive): the filters of the listed mutants overlapping them joined,
    and a one-line reason;
    `None` runs the full suite (no listed mutant there, one no test covers, a
    filter too long for one command line). `selection` is the selection file's
    `mutants` list."""
    where = f"{file}:{start}-{end}"
    mutants = [
        entry
        for entry in selection
        if entry["file"] == file and entry["start"] <= end and start <= entry["end"]
    ]
    if not mutants:
        return None, f"no listed mutant on {where}"
    if any(entry["filter"] is None for entry in mutants):
        return None, f"no test covers {where}"
    filters = list(dict.fromkeys(entry["filter"] for entry in mutants))
    expression = " | ".join(filters)
    if len(expression) > MAX_FILTER_CHARS:
        return None, f"the filter is too long ({len(expression)} characters)"
    return expression, f"{len(mutants)} mutants' filters on {where}"


def test_filter(selection: list[dict], source: Path, copy: Path) -> tuple[str | None, str]:
    """The nextest expression a mutant's test phase adds, and a one-line reason; `None` runs
    the full suite. `selection` is the selection file's `mutants` list, `source` the run's
    unmutated tree and `copy` cargo-mutants' copy of it with the mutant applied."""
    files = list(dict.fromkeys(entry["file"] for entry in selection))
    changed = [file for file in files if _read(source / file) != _read(copy / file)]
    if not changed:
        return None, "no listed file differs from the source (the baseline)"
    if len(changed) > 1:
        return None, "several files differ from the source: " + ", ".join(changed)
    file = changed[0]
    lines = changed_lines(_read(source / file) or b"", _read(copy / file) or b"")
    if lines is None:
        return None, f"no line of {file} differs from the source"
    start, end = lines
    return filter_for(selection, file, start, end)


def with_filter(args: list[str], expression: str, no_tests_pass: bool) -> list[str]:
    """`args` with `-E <expression>` added — before `--` when `args` carries
    one, nextest handing what follows the separator to the test binaries —
    and `--no-tests=pass` after it when `no_tests_pass` holds. The flag is for
    this PC's lane alone: the map is built on Linux, so on Windows a filter can
    name only tests Windows does not build, and without it nextest's exit 4
    would file a mutant no selected test covers untested where `pass` lets it
    survive for the finish's rerun of this PC's survivors on the full suite.
    On the VPS the map is built on the same platform and tree, so a filter
    matching nothing is a selection or wiring fault the flag would hide by
    filing the mutant missed though no test ran: there `no_tests_pass` is
    False and exit 4 stands."""
    insert = args.index("--") if "--" in args else len(args)
    extra = ["-E", expression, *(["--no-tests=pass"] if no_tests_pass else [])]
    return [*args[:insert], *extra, *args[insert:]]


def cargo_command(
    args: list[str], env: Mapping[str, str], copy: Path
) -> tuple[list[str], str | None]:
    """The command to run in place of `args` on the real cargo, and the line to print to
    stderr (`None` prints nothing). Only a test phase — `nextest run` without `--no-run` —
    can gain a filter; every other call passes through unchanged."""
    cargo = env["UTW_REAL_CARGO"]
    if args[:2] != ["nextest", "run"] or "--no-run" in args:
        return [cargo, *args], None
    selection = json.loads(
        Path(env["UTW_MUTANTS_SELECTION"]).read_text(encoding="utf-8")
    )["mutants"]
    expression, reason = test_filter(
        selection, Path(env["UTW_MUTANTS_SOURCE"]), copy
    )
    if expression is not None:
        args = with_filter(
            args, expression, no_tests_pass=env.get(NO_TESTS_PASS_VAR) == "1"
        )
    return [cargo, *args], f"select_tests: {reason}"


def watch_parent(cargo: subprocess.Popen) -> None:
    """Wait (Windows) for the process that started this one to end, then end `cargo`'s
    process tree and this process with exit 1. A parent already gone ends them at once."""
    import ctypes
    from ctypes import wintypes

    kernel32 = ctypes.WinDLL("kernel32")
    kernel32.OpenProcess.restype = wintypes.HANDLE
    kernel32.OpenProcess.argtypes = (wintypes.DWORD, wintypes.BOOL, wintypes.DWORD)
    kernel32.WaitForSingleObject.argtypes = (wintypes.HANDLE, wintypes.DWORD)
    synchronize = 0x00100000
    infinite = 0xFFFFFFFF
    handle = kernel32.OpenProcess(synchronize, False, os.getppid())
    if handle:
        kernel32.WaitForSingleObject(handle, infinite)
    subprocess.run(
        ["taskkill", "/F", "/T", "/PID", str(cargo.pid)],
        stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL,
    )
    os._exit(1)


def main(argv: list[str]) -> int:
    for name in REQUIRED_VARS:
        if not os.environ.get(name):
            print(f"select_tests: {name} is not set", file=sys.stderr)
            return 2
    try:
        command, line = cargo_command(argv, os.environ, Path.cwd())
    except (OSError, ValueError, KeyError) as error:
        print(f"select_tests: the selection file cannot be read ({error!r})", file=sys.stderr)
        return 2
    if line is not None:
        print(line, file=sys.stderr)
    if os.name == "posix":
        # exec replaces this process, so a timeout's kill reaches cargo with no
        # process between.
        os.execvp(command[0], command)
    # Windows has no exec, and a timeout there kills only the cmd.exe running
    # `select_tests.cmd`, which leaves this process and cargo's tree running:
    # the watchdog ends them once that cmd.exe is gone.
    cargo = subprocess.Popen(command)
    threading.Thread(target=watch_parent, args=(cargo,), daemon=True).start()
    return cargo.wait()


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
