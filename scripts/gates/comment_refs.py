"""List code comments and Python docstring lines that point at the project's history instead
of standing on their own.

    python scripts/gates/comment_refs.py [--count] [<file>...]

CONTRIBUTING.md "Code style", "A comment stands on its own": a comment never cites a plan,
DECISIONS.md, the worklog or the log, a step, a review round or concern, an agent, a
Markdown document other than a spec, CONTRIBUTING.md, RUNBOOK.md or a fixture folder's
README, the commit a mutation run was made at, or who decided and when. This
script reads the whole-line comments of every tracked Rust, TOML and Python file (Rust
`//`, `///`, `//!`; TOML and Python `#`) and prints `path:line: kind: text` for each one
matching a pattern below. `--count` prints the number of hits per crate under `crates/`,
per top-level folder or root file elsewhere. With files named, it reads those of them alone, as
a commit does with the ones it changes. Exit 1 when anything matches, 0 when nothing does.

A Python file's docstrings (module, class and function) are read too. Only the kinds that are
history by nature apply to them (`step`, `review`, `history`, `attribution`): a docstring names
the documents and agents a script works on as its subject, which the other kinds' patterns
cannot tell from a citation.

A `legacy` kind lists a comment's names of the tools the suite replaces, their files, tables
and functions (CONTRIBUTING.md "Code does not refer to the legacy tools"). It is read for
comments under `crates/` only — the scripts name those tools as their subject — and not in
the parity files `LEGACY_EXEMPT` holds.

The patterns aim at what the rule names, not at every use of the words: "plan" is matched as
a word, so "planned" and "plane" pass. The shapes each kind reads and the near-misses it lets
through (a version or an exponent where a step was meant) are in its pattern's comment below.
Each pattern reads one line at a time: a citation phrased in other words, or wrapped over two
lines, is a review's to find, not this gate's.
"""

import ast
import re
import subprocess
import sys
from collections import Counter
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]

# Each kind of pointer the rule forbids, as one pattern.
PATTERNS = {
    "plan": re.compile(
        r"\bplans/|\b(?:core|the|its|this) plan\b|\bplan's\b|\b[a-z]\w*'s plan\b|\bPhase \d",
        re.I,
    ),
    "decisions": re.compile(r"DECISIONS"),
    "worklog": re.compile(r"\bworklog\b|\bLOG\.md\b", re.I),
    # A letter after the number (`5.6e`, `0.0.1m2`, `3.w`), not a signed exponent (`1.3e-5`); a
    # bare number only where a word or a possessive marks it as a step ("step 4.18", "3.7's"),
    # since "1.5 points" cannot be told apart from "at 3.8" otherwise. `Slice`/`slice` and
    # `Worklog`/`worklog` make one a step too, a hyphenated one included (`worklog
    # 0.0.2-poc12`, `slice 0.0.2-logo a`), `Slice` and `Worklog` so a sentence can open with
    # one: without the word that shape is a version (`0.0.2-pes14.1`). A letter
    # right after the dot or a possessive needs a first number from 1, so versions pass
    # (`0.y.z`, "egui 0.37's").
    "step": re.compile(
        r"\b\d+\.\d+(?:\.\d+)?(?!e[-+]\d)[a-z]\d*\b"
        r"|\b[1-9]\d*\.[a-z]\b"
        r"|\b(?:[Ss]tep|[Ss]lice|[Ww]orklog) \d+\.\d+"
        r"|(?<![\w.])[1-9]\d*\.\d+'s\b"
    ),
    # The commit a mutation run was made at, given to the old recipe `mutants-diff` or to the
    # command `mutants_diff` that replaced it.
    "history": re.compile(r"\bmutants[-_]diff [0-9a-f]{7,40}\b"),
    # A Markdown file other than a spec file, the two tooling documents (what a tooling file's
    # comment may point at) or a fixture folder's README (its provenance): a plan, the worklog.
    "document": re.compile(
        r"(?<![\w./-])"
        r"(?!(?:docs/)?(?:spec/|CONTRIBUTING\.md|RUNBOOK\.md)|[\w./-]*fixtures/[\w./-]*README\.md)"
        r"[\w./-]*\.md\b"
    ),
    # A round's concern or the round named (`S4a-2`, `round S4`), or a round ID in the shape
    # the worklog gives it today (`S1docrefs`, `P2d4b`, `A1pcmap`): a capital, digits, then a
    # lowercase letter and letters or digits. The capitals are pinned inside `re.I` with
    # `(?-i:...)`, since case-insensitive the shape hits hex (`a1b2c3`); the lowercase letter
    # keeps a bare `S3` out, a name and not a citation. `same <word>'s` with a word
    # from a round's vocabulary is the prose form that names no ID; `same grid's` is none.
    "review": re.compile(
        r"\b[SAR]\d+[a-z0-9]*-\d+\b|\bround [SA]\d+\b"
        r"|(?-i:\b[SPA]\d+[a-z][a-z0-9]*\b)|\bsame (?:ruling|finding|decision|concern)'s\b",
        re.I,
    ),
    # An agent by name or role, or the brief one worked from. `lead's` is possessive
    # only (`side-lead's` reaches it through the hyphen); a row's "lead space" is none.
    "agent": re.compile(
        r"\bAstra\b|\bSWE-2\b|\bsidekick\b|\b(?:the|this|its|a) brief\b|\bbrief's\b"
        r"|\blead's\b",
        re.I,
    ),
    # Who decided and when: "maintainer" with a date or a deciding verb after it, or one word
    # then a date, bracketed or not (`the maintainer's split (2026-10-27)`). Anchored on the
    # one word, since a wrapped comment leaves "the" on the line before; "the maintainer's
    # save" or "desk" passes, naming where a value came from rather than who ruled.
    "attribution": re.compile(
        r"\bmaintainer(?:'s)?,? (?:(?:\w+ )?\(?20\d\d-\d\d-\d\d\b|(?:asked|chose|decided|rejected|ruled|wanted)\b)",
        re.I,
    ),
    # The names of the tools the suite replaces and of their files, tables and functions:
    # the converters, the addons, the scripts. A comment names the format or the behaviour
    # instead. `Red` and `Blue` stay out but for their possessive (`Red's`, capitalized): the
    # AATF "Red system" and the colour channels use the bare words; `Texport`, `.4ccs` and
    # `.4cct` name formats this code reads; "converter" and "add-on" are ordinary words that
    # also mean this suite's own. The `*.cpp`, `*.h`, `*.c` and `*.py` names are the legacy
    # tools' own files, one by one, since the DDS code cites DirectXTex's `DDS.cpp`; the
    # other names are their tables and functions. Each name is a whole word, so
    # `missingBonesX` passes.
    "legacy": re.compile(
        r"\b4ccEditor\b|\bpes-file-tools\b|\bmissingBones\b|\bmovedBones\b"
        r"|\bPesSkeletonData\b|\bsimplifyModel\b|\btexconv\b|\bMidcupping\b|\bRigdio\b"
        r"|\bSEN:P-AI\b|\bVTLEditor\b|\bpesXdecrypter\b|\blibpesXcrypter\b"
        r"|\bpes-fmdl\b|\bpes-model\b|\bsimplify\.py\b|\baatf\.cpp\b"
        r"|\bpes\d\d\.cpp\b|\bsave\w*\.py\b|\b19to16\b|\b16to21\b"
        r"|\baes_converter_16to21\b|\b4cc-model-simplifier-15\b"
        r"|\b(?:menu_lists|data_util|comparator|fpc)\.cpp\b|\beditor\.h\b"
        r"|\bcrypt\.(?:h|cpp|c)\b|\bmasterkey\.c\b|\bgpc_\w+|\bplayskills\b|\bcomstyles\b"
        r"|\b(?:export_check|xml_check|xml_editing|export_move|FmdlFile|ModelFile)\.py\b"
        r"|\bconvertPlayerSaveData\b|\bfind_mtl_file\b|\bmodel_names_fix\b"
        r"|\btransplant-aesthetics\b|\bcompare-saves\b|\baddMeshGroup\b|\baddBoundingBox\b"
        r"|\bparseBoneGroups\b|\baddBone\b|(?-i:\b(?:Red|Blue)'s\b)",
        re.I,
    ),
}

# The kinds a docstring is read for: history by nature, in PATTERNS' order. A docstring names
# the documents and agents a script works on as its subject, which the other kinds cannot tell
# from a citation.
DOCSTRING_KINDS = ("step", "history", "review", "attribution")

# Files the rule does not apply to: this script and its test name the patterns themselves.
SKIPPED = {"scripts/gates/comment_refs.py", "scripts/gates/comment_refs_test.py"}

# The parity files whose comments hold a listed name, which the `legacy` kind skips: each one
# compares with a legacy tool's output (a test, an example, golden data), so CONTRIBUTING.md's
# exception lets it name the tool. Another joins when its comments do.
LEGACY_EXEMPT = {
    "crates/libs/pes_savefile/src/interchange/legacy_golden.rs",
    "crates/libs/pes_savefile/src/schema/playstyle_golden.rs",
    "crates/tools/team_compiler/examples/red_parity.rs",
    "crates/tools/team_compiler/tests/parity.rs",
    "crates/tools/team_compiler/tests/parity_prefox.rs",
}


def comment_of(line: str, suffix: str) -> str | None:
    """The comment text of `line` (a file of type `suffix`), or None when it holds none.

    Only whole-line comments are read: a trailing comment after code is rare in this
    repository, and finding one safely would need each language's string rules."""
    stripped = line.strip()
    if suffix == ".rs":
        return stripped if stripped.startswith("//") else None
    return stripped if stripped.startswith("#") else None


def docstring_lines(path: str, text: str) -> list[tuple[int, str]]:
    """The (line number, stripped text) of every docstring line of `text`, the file at `path`:
    the first-statement string of the module, each class and each function, async ones
    included. A non-Python file has none; one that does not parse fails the gate naming it."""
    if Path(path).suffix != ".py":
        return []
    try:
        tree = ast.parse(text, filename=path)
    except SyntaxError as error:
        raise SystemExit(f"comment_refs: {path} does not parse: {error}") from error
    lines = []
    for node in ast.walk(tree):
        if not isinstance(
            node, (ast.Module, ast.ClassDef, ast.FunctionDef, ast.AsyncFunctionDef)
        ):
            continue
        first = node.body[0] if node.body else None
        if not (
            isinstance(first, ast.Expr)
            and isinstance(first.value, ast.Constant)
            and isinstance(first.value.value, str)
        ):
            continue
        for offset, line in enumerate(first.value.value.splitlines()):
            lines.append((first.value.lineno + offset, line.strip()))
    return lines


def hits_in(path: str, text: str) -> list[tuple[int, str, str]]:
    """Every (line number, kind, text) of `text` (the file at `path`) that a pattern matches;
    a comment is read for every kind but `legacy`, which is read for comments under `crates/`
    outside `LEGACY_EXEMPT` only, and a docstring line for DOCSTRING_KINDS; a line is
    listed once, under the first kind that matches it."""
    suffix = Path(path).suffix
    legacy = path.startswith("crates/") and path not in LEGACY_EXEMPT
    found, listed = [], set()
    for number, line in enumerate(text.splitlines(), start=1):
        comment = comment_of(line, suffix)
        if comment is None:
            continue
        for kind, pattern in PATTERNS.items():
            if kind == "legacy" and not legacy:
                continue
            if pattern.search(comment):
                found.append((number, kind, comment))
                listed.add(number)
                break
    for number, line in docstring_lines(path, text):
        if number in listed:
            continue
        for kind in DOCSTRING_KINDS:
            if PATTERNS[kind].search(line):
                found.append((number, kind, line))
                break
    found.sort()
    return found


def tracked_files() -> list[str]:
    """The tracked Rust, TOML and Python files, repository-relative with forward slashes.

    A file deleted from the tree but not yet from the index is left out: it holds no comment
    left to check, and reading it would stop the gate.
    """
    listed = subprocess.run(
        ["git", "ls-files", "*.rs", "*.toml", "*.py"],
        cwd=ROOT,
        capture_output=True,
        text=True,
        check=True,
    ).stdout.split("\n")
    return [
        path
        for path in listed
        if path and path not in SKIPPED and (ROOT / path).is_file()
    ]


def main(argv: list[str]) -> int:
    sys.stdout.reconfigure(encoding="utf-8")
    count = "--count" in argv
    per_folder: Counter[str] = Counter()
    total = 0
    named = {arg for arg in argv if arg != "--count"}
    for path in tracked_files():
        if named and path not in named:
            continue
        text = (ROOT / path).read_text(encoding="utf-8", errors="replace")
        for number, kind, comment in hits_in(path, text):
            total += 1
            parts = path.split("/")
            if parts[0] != "crates":
                folder = parts[0]
            elif parts[1] in ("libs", "tools", "dev"):
                folder = "/".join(parts[:3])
            else:
                folder = "/".join(parts[:2])
            per_folder[folder] += 1
            if not count:
                print(f"{path}:{number}: {kind}: {comment}")
    if count:
        for folder, hits in per_folder.most_common():
            print(f"{hits:5} {folder}")
    print(
        f"{total} comment{'s' if total != 1 else ''} or docstring "
        f"line{'s' if total != 1 else ''} citing the project's history"
    )
    return 1 if total else 0


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
