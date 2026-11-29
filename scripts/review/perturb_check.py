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

`perturb_check.py --cover <base> <list.py>...` runs nothing: it reads `git diff <base>` in the
lists' `ROOT` (one tree for them all) and lists each line it adds to a Python file other than a
test that opens a branch or a way out (`BRANCH`) and that no perturbation's old text spans (the
line lies among the lines that text takes in the file), exiting 1 when there is one. It
refuses on a Python file the index does not hold — `git diff` shows nothing of one — naming
`git add -N <file>` as the fix. An ignored file, a test file and the lists given do not
count. A list
may name lines owed no wrong version in `UNCOVERED`, tuples of (file, the line stripped, the
reason): each entry exempts one such line, so a text added twice needs two. A list that held
only the wrong versions its writer thought of left new branches that no test fails without."""

import os
import re
import runpy
import subprocess
import sys
import time
from collections import Counter
from pathlib import Path

# A line that opens a branch or a way out: what a test must fail without. `&&` and `||`, taken
# anywhere in a line that is not a comment, mostly stand for a shell command inside a Python
# string, where a `;` in their place runs on past a failure; another line holding one (a
# pattern, a message) gets an `UNCOVERED` reason.
BRANCH = re.compile(r"^\s*(?:(?:if|elif|while|except)\b|else\s*:|continue\b|break\b)|&&|\|\|")

# A handle on the file just tested (the antivirus, an indexer) can deny the replace for a
# moment: once it ended a run with the perturbation still in place. `mutants.move_results`
# waits out the same handles.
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


def added_branches(root: Path, base: str) -> list[tuple[str, int, str]]:
    """The added lines that `BRANCH` matches, comments apart, of `git diff <base>` in `root`'s
    tree, in its Python files other than tests: (path, line number, the line stripped), in
    the diff's order. A file the index does not hold is not in the diff, so `cover` refuses
    on one, unless it is ignored, a test or a list given, rather than leave it unread."""
    diff = subprocess.run(
        ["git", "diff", "-U0", "--no-color", base, "--", "*.py"], cwd=root,
        capture_output=True, text=True, encoding="utf-8", check=True,
    ).stdout
    found, path, number = [], None, 0
    for line in diff.splitlines():
        if line.startswith("+++ "):
            name = line[4:].removeprefix("b/")
            path = None if name.endswith("_test.py") else name
        elif line.startswith("@@ "):
            number = int(re.match(r"@@ -\S+ \+(\d+)", line).group(1))
        elif line.startswith("+") and path is not None:
            if BRANCH.search(line[1:]) and not line[1:].lstrip().startswith("#"):
                found.append((path, number, line[1:].strip()))
            number += 1
    return found


def cover(base: str, lists: list[str]) -> int:
    """Print each line `added_branches` finds, against `base` in the first list's `ROOT`,
    that no perturbation of `lists` spans (the lines its old text takes in the file, where it
    occurs once), and that no list's `UNCOVERED` (tuples of file, the line stripped, the
    reason no wrong version is owed) exempts. The span, not the text: a line such as
    `continue` or `else:` recurs, and another one's perturbation proves nothing of it. For
    the same reason an exemption is one line's: each entry exempts the first line with its
    file and text that no span covers and no earlier entry took. Returns 1 when any is left,
    else 0."""
    specs = [runpy.run_path(path) for path in lists]
    root = Path(specs[0]["ROOT"])
    if any(Path(spec["ROOT"]) != root for spec in specs):
        raise SystemExit("perturb_check: --cover reads one tree: the lists name different ROOTs")
    given = {Path(path).resolve() for path in lists}
    untracked = [
        name
        for name in subprocess.run(
            ["git", "ls-files", "--others", "--exclude-standard", "--", "*.py"],
            cwd=root, capture_output=True, text=True, encoding="utf-8", check=True,
        ).stdout.splitlines()
        if not name.endswith("_test.py") and (root / name).resolve() not in given
    ]
    if untracked:
        raise SystemExit(
            f"perturb_check: --cover reads git diff, which leaves out a new file git does not "
            f"track yet: {', '.join(untracked)}; mark each with git add -N <file> first"
        )
    spans: dict[str, list[range]] = {}
    for spec in specs:
        for label, rel, old, _, _ in spec["PERTURBATIONS"]:
            text = (Path(spec["ROOT"]) / rel).read_text(encoding="utf-8")
            if text.count(old) != 1:
                raise SystemExit(f"perturb_check: {label}: the old text occurs {text.count(old)} times")
            first = text.count("\n", 0, text.index(old)) + 1
            spans.setdefault(Path(rel).as_posix(), []).append(
                range(first, first + old.rstrip("\n").count("\n") + 1)
            )
    exempt = Counter(
        (Path(rel).as_posix(), text)
        for spec in specs for rel, text, reason in spec.get("UNCOVERED", []) if reason.strip()
    )
    left = []
    for path, number, text in added_branches(root, base):
        if any(number in span for span in spans.get(path, [])):
            continue
        if exempt[(path, text)] > 0:
            exempt[(path, text)] -= 1
            continue
        left.append((path, number, text))
    for path, number, text in left:
        print(f"{path}:{number}: no perturbation spans `{text}`")
    if left:
        print(f"{len(left)} new branch line{'' if len(left) == 1 else 's'} uncovered")
    else:
        print("every new branch line is covered")
    return 1 if left else 0


def main(argv: list[str]) -> int:
    if len(argv) >= 4 and argv[1] == "--cover":
        return cover(argv[2], argv[3:])
    if len(argv) < 2 or argv[1].startswith("--"):
        raise SystemExit(
            "usage: perturb_check.py <list.py> [label...] | --cover <base> <list.py>..."
        )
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
        errors = [line for line in run.stderr.splitlines() if "Error" in line]
        print(f"{'RED  ' if caught else 'GREEN'} {label}: {(errors or ['(no error line)'])[-1][:140]}",
              flush=True)
    print("every perturbation red" if not green else f"{green} perturbations stayed green")
    return 1 if green else 0


if __name__ == "__main__":
    sys.exit(main(sys.argv))
