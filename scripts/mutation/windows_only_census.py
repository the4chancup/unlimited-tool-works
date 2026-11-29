"""The Windows-only lists' census (`just windows-only-census`).

For each row of `mutants_test.RecheckWindows.WINDOWS_ONLY_CASES` (imported:
the rows live beside the tests that check the lists against them), the mutants
each tool prints for the row's file: one `cargo mutants --list --workspace`
with a `--file` per row's file, and the extra kinds' lister
(`extra_mutants.listed`) per crate the rows' files live in, each of its rows
shaped as `extra_mutants.missed_line` makes it. Row `i` pairs with
`mutants.WINDOWS_ONLY_TESTS[i]` and `mutants.WINDOWS_ONLY_EXTRA[i]`: the lines
each entry matches are printed under the row, and the row fails when a
function of it (a non-`whole` row) is named by no matched line (`in
<function>` at the end of a cargo-mutants line, `in <function>:` in an extra
line, or `replace <function> ` for a function of the row's `replaced`), or
when a `whole` row matches no line at all. Exits 1 when there is a failure
line. How each failure is answered is CONTRIBUTING's "Testing and
verification", under "Mutation runs".
"""

import io
import subprocess
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
sys.path.insert(0, str(ROOT / "scripts" / "mutation"))

import extra_mutants  # noqa: E402
import mutants  # noqa: E402
import mutants_test  # noqa: E402


def crate_of(path: Path, crates: dict[str, Path]) -> str:
    """The workspace crate whose folder (`crates`' value, as
    `extra_mutants.workspace_crates` gives it) holds the absolute `path`, by
    `Path.is_relative_to`: a crate's name can be a prefix of another's
    (`studio`, `studio_core`), which a string-prefix match misreads."""
    for name, folder in crates.items():
        if path.is_relative_to(folder):
            return name
    raise SystemExit(f"windows_only_census: no workspace crate holds {path}")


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


def extra_listed(files: list[str]) -> list[str]:
    """The extra kinds' missed lines over each crate `files` live in:
    `extra_mutants.listed` per crate, in name order, each listed row shaped
    as `missed_line` makes it (the exclusions applied, as the pass applies
    them)."""
    crates = extra_mutants.workspace_crates(ROOT)
    names = sorted({crate_of(ROOT / file, crates) for file in files})
    lines = []
    for crate in names:
        crate_rel, rows, _, _ = extra_mutants.listed(
            crate, ROOT, list(mutants.EXTRA_KINDS)
        )
        lines += [extra_mutants.missed_line(crate_rel, row) for row in rows]
    return lines


def main() -> int:
    # A mutant's description quotes the source, whose characters a Windows
    # console's code page may lack. A test's StringIO has no `reconfigure`.
    if isinstance(sys.stdout, io.TextIOWrapper):
        sys.stdout.reconfigure(encoding="utf-8")
    cases = mutants_test.RecheckWindows.WINDOWS_ONLY_CASES
    tests, extra = mutants.WINDOWS_ONLY_TESTS, mutants.WINDOWS_ONLY_EXTRA
    if not len(tests) == len(extra) == len(cases):
        raise SystemExit(
            f"the lists and the cases differ in length: {len(tests)} "
            f"WINDOWS_ONLY_TESTS, {len(extra)} WINDOWS_ONLY_EXTRA, "
            f"{len(cases)} WINDOWS_ONLY_CASES"
        )
    files = [file for file, *_ in cases]
    cargo_lines = cargo_listed(files)
    extra_lines = extra_listed(files)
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
