"""Check the drafts' save-layout table against the code's.

    python scripts/gates/draft_save_layout.py

The drafts (`docs/prototypes/`) show save paths in several tools, and each reads them from one
table, `SAVE_LAYOUT` in `docs/prototypes/save_layout.js`: per PES version, the game's folder
under Documents\\KONAMI, whether an account's folder comes before `save`, and the file name.
The code's answer is the `match` in `pes_savefile::save_layout`
(`crates/libs/pes_savefile/src/discovery.rs`). This script reads both and prints each version
whose row differs, or that only one of them has. Exit 1 when anything differs, or when either
file yields no rows (a reshaped table must not pass by being unread); 0 when they agree.

A row the code lacks once came into a draft from memory, and a draft whose paths are spelt by
hand shows the maintainer a folder the built tool never looks in.
"""

import re
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
DRAFT = "docs/prototypes/save_layout.js"
CODE = "crates/libs/pes_savefile/src/discovery.rs"

# `"2015": ["Pro Evolution Soccer 2015", false, "EDIT.bin"],`
DRAFT_ROW = re.compile(r'"(\d{4})":\s*\["([^"]*)",\s*(true|false),\s*"([^"]*)"\]')
# `PesVersion::Pes15 => ("Pro Evolution Soccer 2015", false, "EDIT.bin"),`
CODE_ROW = re.compile(r'PesVersion::Pes(\d\d)\s*=>\s*\("([^"]*)",\s*(true|false),\s*"([^"]*)"\)')

Layout = dict[str, tuple[str, bool, str]]


def draft_layout(text: str) -> Layout:
    """The draft table's rows, by four-digit year."""
    return {year: (folder, accounts == "true", file)
            for year, folder, accounts, file in DRAFT_ROW.findall(text)}


def code_layout(text: str) -> Layout:
    """The rows of `save_layout`'s `match`, by four-digit year; the rest of the file is not
    read, so a `PesVersion` arm elsewhere in it cannot pass for one."""
    start = text.find("pub fn save_layout(")
    if start < 0:
        return {}
    end = text.find("\n}\n", start)
    body = text[start:] if end < 0 else text[start:end]
    return {"20" + year: (folder, accounts == "true", file)
            for year, folder, accounts, file in CODE_ROW.findall(body)}


def differences(code: Layout, draft: Layout) -> list[str]:
    """One line per version whose rows differ or that only one side has, by year."""
    lines = []
    for year in sorted(code.keys() | draft.keys()):
        if year not in draft:
            lines.append(f"{year}: in {CODE} but not in {DRAFT}: {code[year]}")
        elif year not in code:
            lines.append(f"{year}: in {DRAFT} but not in {CODE}: {draft[year]}")
        elif code[year] != draft[year]:
            lines.append(f"{year}: {DRAFT} has {draft[year]}, {CODE} has {code[year]}")
    return lines


def main() -> int:
    draft = draft_layout((ROOT / DRAFT).read_text(encoding="utf-8"))
    code = code_layout((ROOT / CODE).read_text(encoding="utf-8"))
    empty = [path for path, rows in ((DRAFT, draft), (CODE, code)) if not rows]
    for path in empty:
        print(f"draft_save_layout: no rows read from {path}; was the table reshaped?")
    lines = differences(code, draft)
    for line in lines:
        print(f"draft_save_layout: {line}")
    if lines:
        print(f"draft_save_layout: make {DRAFT}'s SAVE_LAYOUT match pes_savefile::save_layout")
    return 1 if empty or lines else 0


if __name__ == "__main__":
    sys.exit(main())
