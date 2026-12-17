"""Runs the tests that read a file under `docs/`, for a commit that changes it.

    python scripts/gates/doc_readers.py <changed path>...

A few crates' tests read a file under `docs/` as their expected value: `kit_config` compares
the spec's `config.toml` block with what its writer emits, `pes_savefile` the spec's
operations block, `aatf` and `ruleset_editor` the drafts' event logos. A commit of such a file
alone (a spec edit) runs no test, so a spec sentence written ahead of its code once reached
main and failed the next checkpoint. The commit wrapper (`bonsai.toml`, `[commit]`) runs this
script on a commit's changed paths under `docs/`. For those `READERS` names, each crate reading one is tested whole (`just cargo test -p <crate>`), and
a failure refuses the commit.

`READERS` is kept complete by its test, which searches the crates for a string naming a path
under `docs/` that exists and fails on one whose crate the table does not give for that path.
`EXEMPT` holds the readers the gate leaves out, each with its reason.
"""

import os
import re
import subprocess
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]

# A file, or a folder ending in `/`, under `docs/`, and the crates whose tests read it.
READERS = (
    ("docs/spec/kit_config_editor.md", ("kit_config",)),
    ("docs/spec/pes_savefile/operations.md", ("pes_savefile",)),
    ("docs/prototypes/assets/logos/", ("aatf", "ruleset_editor")),
)

# Readers the gate does not run, and why: (path, crate, reason).
EXEMPT = (
    ("docs/prototypes/help.js", "studio",
     "only `just draft-help` writes it, and that recipe runs the test that reads it"),
)

# A Rust string literal naming a path with a `docs/` segment.
LITERAL = re.compile(r'"([^"\n]*\bdocs/[^"\n]*)"')


def matches(key: str, path: str) -> bool:
    """Whether `path` is the table's `key`, or lies in it when `key` is a folder."""
    if key.endswith("/"):
        return path == key[:-1] or path.startswith(key)
    return path == key


def crates_of(path: str) -> tuple[str, ...]:
    """The crates whose tests read `path`, by the table; none when it names no reader."""
    return tuple(crate for key, crates in READERS if matches(key, path) for crate in crates)


def docs_path(literal: str) -> str:
    """The part of a literal from its `docs/` segment, cut before a `{` placeholder, with no
    trailing `/`: `../../../docs/prototypes/assets/logos/{stem}.png` gives
    `docs/prototypes/assets/logos`."""
    start = literal.index("docs/")
    return literal[start:].split("{", 1)[0].rstrip("/")


def readers(root: Path) -> set[tuple[str, str]]:
    """Each (path under `docs/`, crate) a crate's Rust source names in a string, the line
    not a whole-line `//` comment, where the path exists under `root`; the crate is the
    folder under `crates/libs/` or `crates/tools/`, or `studio`."""
    found = set()
    for source in (root / "crates").rglob("*.rs"):
        parts = source.relative_to(root / "crates").parts
        crate = parts[1] if parts[0] in ("libs", "tools") else parts[0]
        for line in source.read_text(encoding="utf-8").splitlines():
            if line.lstrip().startswith("//"):
                continue
            for literal in LITERAL.findall(line):
                path = docs_path(literal)
                if (root / path).exists():
                    found.add((path, crate))
    return found


def unlisted(root: Path) -> list[str]:
    """Each reader `readers` finds that neither `READERS` nor `EXEMPT` gives, as `path (crate)`."""
    missing = []
    for path, crate in sorted(readers(root)):
        listed = crate in crates_of(path) or any(
            matches(key, path) and crate == exempt for key, exempt, _ in EXEMPT)
        if not listed:
            missing.append(f"{path} ({crate})")
    return missing


def main(paths: list[str], run=subprocess.run) -> int:
    """Tests each crate a path in `paths` names a reader for, whole, through `run`
    (`subprocess.run`'s call); 1 when one fails, 0 when none is read or all pass."""
    crates = sorted({crate for path in paths for crate in crates_of(path)})
    env = {**os.environ}
    env.setdefault("CARGO_BUILD_JOBS", "4")
    for crate in crates:
        print(f"doc_readers: testing {crate}, which reads a changed file under docs/")
        if run(["just", "cargo", "test", "-p", crate], cwd=ROOT, env=env).returncode:
            print(f"doc_readers: {crate}'s tests fail with the changed files under docs/")
            return 1
    return 0


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
