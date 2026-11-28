"""List script tests whose waits are bounded by anything but 120 seconds, or that time a step.

    python scripts/gates/wait_bounds.py

`CONTRIBUTING.md` "A test fails, it never hangs": a bound on a wait for another thread or
process only stops a hang, never measures speed, so it is the same 120 seconds everywhere,
and a tighter one fails under a loaded full-suite run. This script reads every tracked
`*_test.py` under `scripts/` and prints `path:line: what` for each of:

- a bound on a wait that is not 120: the `timeout=` of a call named as a wait in `WAITS`
  (`proc.wait`, `thread.join`, `subprocess.run`, an event's or a barrier's `wait`), or the
  first positional argument of a `wait` or `join` when it is a number or a name bound to one
  (`", ".join(parts)` is no wait). The bound must be the number 120 or a name the file binds
  to 120 and to nothing else. A `timeout=` the script cannot read as a number (an
  expression, a parameter) is listed; `None`, no bound at all, is not, since a wait with no
  bound is the per-file limit's (`scripts/gates/temp_alias.py`);
- a deadline, a clock's reading plus a number (`time.monotonic() + 30`, or `start + 30` where
  the same function binds `start` to a reading), whose number is not 120 in the same sense;
- an assertion (a `self.assert...` call, or an `assert` statement) on a clock's difference:
  `time.monotonic() - start`, a name bound to one (`elapsed`), or two readings subtracted
  (`end - start`). The clocks are `time`'s `monotonic`, `perf_counter` and `time`, their
  `_ns` forms included.

A wait meant to run out, a window in which a wrong outcome must not show, is no such bound:
its line, or the comment line right above it, says so with `# waitbound: <why>`. A marker
with no reason exempts nothing.

It reads Python's syntax, not its dataflow: the waits by their names, a clock's reading kept
in a plain name within one function. A call of the code under test that happens to be named
like a wait needs the marker. These shapes it does not read, so the review still asks for
their bounds (`RUNBOOK.md`'s honesty sweep):
- a bound given by position to any call but `wait` and `join` (`queue.get(True, 5)`), or
  through `**` (`subprocess.run(argv, **options)`);
- a deadline built in a helper from its parameter, with `+=`, from a reading kept in an
  attribute, an annotated name or an unpacked tuple, or as a counted loop
  (`for _ in range(1200): ... sleep(0.1)`);
- a step timed outside an assertion (`if elapsed > 5: self.fail(...)`).
Exit 1 when anything is listed, 0 when nothing is.
"""

import ast
import re
import subprocess
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]

# `CONTRIBUTING.md` "A test fails, it never hangs".
BOUND = 120

# Calls whose `timeout=` bounds a wait on another thread or process.
WAITS = {"wait", "join", "communicate", "run", "check_output", "check_call", "call", "get",
         "acquire", "result", "wait_for"}

# Calls whose first positional argument is the bound, when it is a number.
POSITIONAL_WAITS = {"wait", "join"}

CLOCKS = {"monotonic", "perf_counter", "time", "monotonic_ns", "perf_counter_ns", "time_ns"}

MARKER = re.compile(r"#\s*waitbound:\s*(\S.*)?$")


def callee(node: ast.Call) -> str:
    """The called function's last name: `join` for `thread.join(...)`, "" for anything else."""
    if isinstance(node.func, ast.Attribute):
        return node.func.attr
    if isinstance(node.func, ast.Name):
        return node.func.id
    return ""


def is_clock(node: ast.AST) -> bool:
    """Whether `node` reads a clock: `time.monotonic()`, `driver.time.perf_counter()`, or a
    bare `monotonic()` imported from `time`."""
    if not isinstance(node, ast.Call) or node.args or node.keywords:
        return False
    func = node.func
    if isinstance(func, ast.Attribute):
        owner = func.value
        owner_name = owner.attr if isinstance(owner, ast.Attribute) else getattr(owner, "id", "")
        return owner_name == "time" and func.attr in CLOCKS
    return isinstance(func, ast.Name) and func.id in CLOCKS


def numbers(tree: ast.AST) -> dict[str, set]:
    """Every name the file binds to a number, anywhere, with each number it is given."""
    bound: dict[str, set] = {}
    for node in ast.walk(tree):
        if isinstance(node, ast.Assign) and isinstance(node.value, ast.Constant):
            for target in node.targets:
                if isinstance(target, ast.Name):
                    bound.setdefault(target.id, set()).add(node.value.value)
    return bound


def value_of(node: ast.AST, bound: dict[str, set]):
    """The number `node` stands for, or None when it is not one the file states."""
    if isinstance(node, ast.Constant) and type(node.value) in (int, float):
        return node.value
    if isinstance(node, ast.Name) and len(bound.get(node.id, ())) == 1:
        (value,) = bound[node.id]
        if type(value) in (int, float):
            return value
    return None


def readings(function: ast.AST) -> tuple[set[str], set[str]]:
    """The names `function` binds to a clock's reading (`start`), and those it binds to an
    expression holding a clock's difference (`elapsed`)."""
    clock_names: set[str] = set()
    assigns = [node for node in ast.walk(function) if isinstance(node, ast.Assign)]
    for node in assigns:
        if is_clock(node.value):
            clock_names |= {t.id for t in node.targets if isinstance(t, ast.Name)}
    elapsed: set[str] = set()
    for node in assigns:
        if difference_in(node.value, clock_names, set()):
            elapsed |= {t.id for t in node.targets if isinstance(t, ast.Name)}
    return clock_names, elapsed


def difference_in(node: ast.AST, clock_names: set[str], elapsed: set[str]) -> bool:
    """Whether `node` holds a clock's difference, or a name bound to one."""

    def reads_clock(side: ast.AST) -> bool:
        return is_clock(side) or (isinstance(side, ast.Name) and side.id in clock_names)

    for inner in ast.walk(node):
        if isinstance(inner, ast.BinOp) and isinstance(inner.op, ast.Sub):
            if reads_clock(inner.left) or reads_clock(inner.right):
                return True
        if isinstance(inner, ast.Name) and inner.id in elapsed:
            return True
    return False


def deadline_hits(node: ast.AST, clock_names: set[str], bad_bound, found: list) -> None:
    """Add to `found` the deadline `node` is when it is one with a bad bound: a clock's
    reading, or a name in `clock_names` bound to one, plus a number."""
    if not (isinstance(node, ast.BinOp) and isinstance(node.op, ast.Add)):
        return
    for clock, other in ((node.left, node.right), (node.right, node.left)):
        reads = is_clock(clock) or (isinstance(clock, ast.Name) and clock.id in clock_names)
        if reads and bad_bound(other):
            found.append((node.lineno, f"a deadline {ast.unparse(node)}"))


def is_assertion(node: ast.AST) -> bool:
    if isinstance(node, ast.Assert):
        return True
    return isinstance(node, ast.Call) and callee(node).startswith("assert")


def hits_in(text: str) -> list[tuple[int, str]]:
    """Every (line number, what) of `text`, a Python test file's, that breaks the bound."""
    tree = ast.parse(text)
    lines = text.splitlines()
    bound = numbers(tree)
    found: list[tuple[int, str]] = []

    def bad_bound(node: ast.AST) -> bool:
        return value_of(node, bound) != BOUND

    for node in ast.walk(tree):
        if isinstance(node, ast.Call) and callee(node) in WAITS:
            for keyword in node.keywords:
                unbounded = isinstance(keyword.value, ast.Constant) and keyword.value.value is None
                if keyword.arg == "timeout" and not unbounded and bad_bound(keyword.value):
                    found.append((keyword.value.lineno, f"a wait bounded by {ast.unparse(keyword.value)}"))
            if callee(node) in POSITIONAL_WAITS and node.args:
                first = node.args[0]
                if value_of(first, bound) is not None and bad_bound(first):
                    found.append((first.lineno, f"a wait bounded by {ast.unparse(first)}"))
        deadline_hits(node, set(), bad_bound, found)
        if isinstance(node, (ast.FunctionDef, ast.AsyncFunctionDef)):
            clock_names, elapsed = readings(node)
            for inner in ast.walk(node):
                deadline_hits(inner, clock_names, bad_bound, found)
                if is_assertion(inner) and difference_in(inner, clock_names, elapsed):
                    found.append((inner.lineno, "an assertion on how long a step took"))

    def marked(number: int) -> bool:
        here = MARKER.search(lines[number - 1])
        above = number >= 2 and lines[number - 2].strip().startswith("#") and MARKER.search(lines[number - 2])
        return any(match and match.group(1) for match in (here, above))

    return sorted({hit for hit in found if not marked(hit[0])})


def script_tests(listing: list[str]) -> list[str]:
    """The script test files among `listing`, the repository's tracked paths."""
    return [path for path in listing if path.startswith("scripts/") and path.endswith("_test.py")]


def main() -> int:
    sys.stdout.reconfigure(encoding="utf-8")
    listing = subprocess.run(["git", "ls-files", "scripts"], cwd=ROOT, capture_output=True,
                             text=True, check=True).stdout.splitlines()
    total = 0
    for path in script_tests(listing):
        # A tracked file deleted in the working copy is still listed: reading it would stop
        # the gate.
        if not (ROOT / path).is_file():
            continue
        for number, what in hits_in((ROOT / path).read_text(encoding="utf-8")):
            total += 1
            print(f"{path}:{number}: {what}")
    print(f"script tests' waits bounded by other than {BOUND} seconds, or steps timed: {total}"
          " (CONTRIBUTING.md \"A test fails, it never hangs\")")
    return 1 if total else 0


if __name__ == "__main__":
    sys.exit(main())
