"""`python scripts/review/perturb_check.py <list.py> [label...]`: show that each test fails when the
code it guards is perturbed, for code whose tests are Python's own (the scripts).

`<list.py>` defines `ROOT` (the tree to perturb, a path), `COMMAND` (the test command as a
list, run from `ROOT`, the perturbation's test name appended) and `PERTURBATIONS`, tuples of
(label, file relative to `ROOT`, old text, new text, test name). Each perturbation replaces
`old`, which must occur exactly once, runs the command, then puts the file's original bytes
back (asserted) whatever happened. Each test must first pass on the unperturbed tree: a
misspelt or missing test exits nonzero without running, which would read as caught. Labels on
the command line run those alone, printing the test's output. Prints RED or GREEN per
perturbation; exits 1 when any stayed green.

The tests run with bytecode off: Python reuses a `.pyc` whose source has the same size and
the same whole-second mtime, so a perturbation the size of the one before, written within the
same second, ran the one before's code, and a perturbation looked caught or missed for it.
"""

import os
import runpy
import subprocess
import sys
import time
from pathlib import Path

# A handle on the file just tested (the antivirus, an indexer) can deny the replace for a
# moment, which would leave the perturbation in place. `mutants.move_results` waits out the
# same handles.
REPLACE_RETRY_SECONDS = 60


def write(path: Path, data: bytes) -> None:
    """Put `data` in `path` through `<name>.perturb` and `os.replace`, a PermissionError
    from the replace retried for up to REPLACE_RETRY_SECONDS; any other error raises at
    once. Still denied
    past the bound, it raises a RuntimeError saying the bytes are left in `<name>.perturb`."""
    temp = path.with_name(path.name + ".perturb")
    temp.write_bytes(data)
    deadline = time.monotonic() + REPLACE_RETRY_SECONDS
    while True:
        try:
            os.replace(temp, path)
            return
        except PermissionError as error:
            if time.monotonic() >= deadline:
                raise RuntimeError(
                    f"cannot replace {path}: still denied after {REPLACE_RETRY_SECONDS} s; "
                    f"the bytes meant for it are in {temp}"
                ) from error
            time.sleep(0.5)


def run_test(command: list[str], root: Path, test: str) -> subprocess.CompletedProcess:
    return subprocess.run(
        [*command, test], cwd=root, capture_output=True, text=True, encoding="utf-8",
        errors="replace", timeout=600, env={**os.environ, "PYTHONDONTWRITEBYTECODE": "1"},
    )


def reason(stdout: str, stderr: str) -> str:
    """Why a test run failed, as one line: a Rust test's first panic with the line after it
    (the assertion's message), else a compile error (`error[...]`, so a wrong version that does
    not build reads as one), else the last line naming an `Error` (a Python test's). Cargo's
    closing "error: test failed" line names no reason, so it is never the one picked."""
    lines = (stdout + "\n" + stderr).splitlines()
    for index, line in enumerate(lines):
        if "panicked at" in line:
            return " ".join(lines[index:index + 2])
    for line in lines:
        if line.startswith("error[") or line.startswith("error: could not compile"):
            return line
    errors = [line for line in stderr.splitlines() if "Error" in line]
    return (errors or ["(no error line)"])[-1]


def main(argv: list[str]) -> int:
    if len(argv) < 2 or argv[1].startswith("--"):
        raise SystemExit("usage: perturb_check.py <list.py> [label...]")
    spec = runpy.run_path(argv[1])
    root = Path(spec["ROOT"])
    only = argv[2:]
    perturbations = [p for p in spec["PERTURBATIONS"] if not only or p[0] in only]
    if only and len(perturbations) != len(only):
        raise SystemExit(f"perturb_check: unknown labels among {only}")
    passing = set()
    for label, _, _, _, test in perturbations:
        if test not in passing:
            if run_test(spec["COMMAND"], root, test).returncode != 0:
                raise SystemExit(f"perturb_check: {label}: {test} fails before the perturbation")
            passing.add(test)
    green = 0
    for label, rel, old, new, test in perturbations:
        path = root / rel
        original = path.read_bytes()
        text = original.decode("utf-8")
        if text.count(old) != 1:
            raise SystemExit(f"perturb_check: {label}: the old text occurs {text.count(old)} times")
        write(path, text.replace(old, new).encode("utf-8"))
        try:
            run = run_test(spec["COMMAND"], root, test)
        finally:
            write(path, original)
        assert path.read_bytes() == original, f"{rel} was not restored"
        if only:
            print(run.stdout[-3000:], run.stderr[-3000:])
        caught = run.returncode != 0
        green += not caught
        print(f"{'RED  ' if caught else 'GREEN'} {label}: {reason(run.stdout, run.stderr)[:200]}",
              flush=True)
    print("every perturbation red" if not green else f"{green} perturbations stayed green")
    return 1 if green else 0


if __name__ == "__main__":
    # Redirected, stdout takes the locale's encoding, on Windows its ANSI code page, which may
    # lack the box-drawing characters a test's output carries (nextest's): cp1252 does, and the
    # print raised.
    sys.stdout.reconfigure(encoding="utf-8")
    sys.exit(main(sys.argv))
