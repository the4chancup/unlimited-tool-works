"""The Windows-only lists' census (`just windows-only-census`).

For each row of `mutants_test.RecheckWindows.WINDOWS_ONLY_CASES` (imported:
the rows live beside the tests that check the lists against them), the mutants
each tool prints for the row's file: one `cargo mutants --list --workspace`
with a `--file` per row's file, and the extra kinds' lister per crate the rows
name, each of its rows shaped as `extra_mutants.missed_line` makes it. Row `i`
pairs with `mutants.WINDOWS_ONLY_TESTS[i]` and `mutants.WINDOWS_ONLY_EXTRA[i]`:
the lines each entry matches are printed under the row, and the row fails when
a function of it (a non-`whole` row) is named by no matched line (`in
<function>` at the end of a cargo-mutants line, `in <function>:` in an extra
line, or `replace <function> ` for a function of the row's `replaced`), or when
a `whole` row matches no line at all. Exits 1 when there is a failure line;
every line is then fixed or its function moved to the exempt table.
"""

import subprocess
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
sys.path.insert(0, str(ROOT / "scripts" / "mutation"))
sys.stdout.reconfigure(encoding="utf-8")

import extra_mutants  # noqa: E402
import mutants  # noqa: E402
import mutants_test  # noqa: E402


def crate_parts(file: str) -> tuple[str, Path]:
    """(crate name, crate dir relative to the tree) of a `crates/...` file."""
    parts = Path(file).parts
    if parts[1] in ("libs", "dev", "tools"):
        return parts[2], Path(*parts[:3])
    return parts[1], Path(*parts[:2])


def matched_lines(
    cargo_pattern, extra_pattern, cargo_lines: list[str], extra_lines: list[str]
) -> list[str]:
    """The listed mutants of either tool the row's two entries match."""
    return [
        line
        for line in [*cargo_lines, *extra_lines]
        if cargo_pattern.search(line) or extra_pattern.search(line)
    ]


def unmatched(
    rows: list, tests: list, extra: list, cargo_lines: list[str], extra_lines: list[str]
) -> list[str]:
    """The census's failure lines: a `whole` row no listed mutant of its file
    matches, and a function of another row that no matched line names (`in
    <function>` ending a cargo-mutants line, `in <function>:` in an extra one,
    `replace <function> ` only for a function of the row's `replaced`)."""
    failures = []
    for (file, functions, whole, replaced), cargo_pattern, extra_pattern in zip(
        rows, tests, extra
    ):
        matched = matched_lines(cargo_pattern, extra_pattern, cargo_lines, extra_lines)
        if whole:
            if not matched:
                failures.append(
                    f"{file}: no listed mutant matches the whole "
                    "WINDOWS_ONLY_CASES row"
                )
            continue
        for function in functions:
            if not any(
                line.endswith(f" in {function}")
                or f" in {function}:" in line
                or (function in replaced and f"replace {function} " in line)
                for line in matched
            ):
                failures.append(
                    f"{file}: {function}: no listed mutant names it "
                    "(the WINDOWS_ONLY_CASES row's function)"
                )
    return failures


def cargo_listed(files: list[str]) -> list[str]:
    """`cargo mutants --list --workspace` over `files`, its output's lines."""
    out = subprocess.run(
        [
            "just", "cargo", "mutants", "--list", "--workspace",
            *(arg for file in files for arg in ("--file", file)),
        ],
        cwd=ROOT, capture_output=True, text=True, encoding="utf-8",
    )
    if out.returncode != 0:
        raise SystemExit(f"cargo mutants --list failed:\n{out.stderr}{out.stdout}")
    return out.stdout.splitlines()


def extra_listed(crates: dict[str, Path]) -> list[str]:
    """The extra kinds' lines over each crate (`just extra-mutants <crate>
    --list --kind ...`), each lister row shaped as `missed_line` makes it, the
    excluded rows left out."""
    kinds = [arg for kind in mutants.EXTRA_KINDS for arg in ("--kind", kind)]
    lines = []
    for crate, crate_rel in crates.items():
        out = subprocess.run(
            ["just", "extra-mutants", crate, "--list", *kinds],
            cwd=ROOT, capture_output=True, text=True, encoding="utf-8",
        )
        if out.returncode != 0:
            raise SystemExit(
                f"{crate}: the lister failed:\n{out.stderr}{out.stdout}"
            )
        for line in out.stdout.splitlines():
            fields = line.split("\t")
            if len(fields) >= 7 and "(excluded)" not in fields[7:]:
                lines.append(extra_mutants.missed_line(crate_rel, fields[:7]))
    return lines


def main() -> int:
    cases = mutants_test.RecheckWindows.WINDOWS_ONLY_CASES
    tests, extra = mutants.WINDOWS_ONLY_TESTS, mutants.WINDOWS_ONLY_EXTRA
    if not len(tests) == len(extra) == len(cases):
        raise SystemExit(
            f"the lists and the cases differ in length: {len(tests)} "
            f"WINDOWS_ONLY_TESTS, {len(extra)} WINDOWS_ONLY_EXTRA, "
            f"{len(cases)} WINDOWS_ONLY_CASES"
        )
    crates = {}
    for file, *_ in cases:
        crate, crate_rel = crate_parts(file)
        crates.setdefault(crate, crate_rel)
    cargo_lines = cargo_listed([file for file, *_ in cases])
    extra_lines = extra_listed(crates)
    for (file, functions, whole, _), cargo_pattern, extra_pattern in zip(
        cases, tests, extra
    ):
        matched = matched_lines(cargo_pattern, extra_pattern, cargo_lines, extra_lines)
        print(f"{file}{' (whole)' if whole else ''}:")
        for line in matched:
            print(f"    {line}")
        if not matched:
            print("    (no listed mutant matched)")
    failures = unmatched(cases, tests, extra, cargo_lines, extra_lines)
    for line in failures:
        print(f"failure: {line}")
    return 1 if failures else 0


if __name__ == "__main__":
    sys.exit(main())
