"""List `CHANGELOG.md` `[Unreleased]` entries about a tool no release has presented, and say when
the section is too long to be read or two versions stand too close or too far apart.

    python scripts/gates/changelog_tools.py

A tool whose code ships but which no release's notes and not the `README.md` have presented
gets no changelog entries: nobody has been told it exists, so its changes are noise in the
help's What's new chapter, the release notes and the update dialog, and the release that
first presents it describes it whole in one bullet (CONTRIBUTING.md "Commits"; DECISIONS
2026-11-06 "a tool no release has presented gets no entries"). Nothing else stops such an
entry: the rule every agent reads says "a change a member would notice gets its line", and
between 2026-11-08 and 2026-11-13 eleven entries for the Compiler and the Export
upgrader landed that way, before 0.0.2 presented the two.

`UNPRESENTED` names such tools as an entry's bold label spells them; it is empty while every
tool with code in a release has been presented, and a tool built ahead of its release goes in
with its first commit. An entry is a bullet
that opens with a bold label (`- **The Compiler**: ...`, `- **The Compiler and Ruleset
editor**: ...`); one whose label names an unpresented tool is listed, with its line. A tool
leaves the list in the commit whose release notes present it.

`MOST_LINES` is the length the whole `[Unreleased]` section may have. Entries are added one at a
time, each short enough by itself, and the section that they make together was once too long for
anyone to read. Past the limit, an entry is grouped with those about the same thing, or left out.

`BLANK_LINES` is how many blank lines stand between one version's section and the next, in the
whole file, so that a reader who scrolls sees where each version starts.

Exit 1 when anything is listed, the section is too long or two versions stand too close or too far
apart, 0 otherwise.
"""

import re
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]

# The tools no release has presented, as a changelog label names them. 0.0.2 named these two as
# previews and 0.0.3 hides their windows, so nobody uses them until the release that shows them.
UNPRESENTED: tuple[str, ...] = ("Compiler", "Export upgrader")

# The most lines of the `[Unreleased]` section, its heading and its blank lines included.
MOST_LINES = 60

# The blank lines between one version's section and the next.
BLANK_LINES = 2

LABEL = re.compile(r"^- \*\*([^*]+)\*\*")


def unpresented_entries(changelog: str) -> list[tuple[int, str]]:
    """Each (line number, label) of an `[Unreleased]` bullet whose bold label names a tool
    of `UNPRESENTED`. The section runs from the `## [Unreleased]` heading to the next `## `
    heading; a released section's entries are history and are not read."""
    found = []
    inside = False
    for number, line in enumerate(changelog.splitlines(), start=1):
        if line.startswith("## "):
            inside = line.startswith("## [Unreleased]")
            continue
        label = LABEL.match(line) if inside else None
        if label and any(tool.lower() in label.group(1).lower() for tool in UNPRESENTED):
            found.append((number, label.group(1)))
    return found


def unreleased_length(changelog: str) -> int:
    """How many lines the `[Unreleased]` section has, up to its last line of text; 0 without one."""
    _, heading, rest = changelog.partition("## [Unreleased]\n")
    return len((heading + rest.partition("\n## ")[0]).rstrip().splitlines())


def wrong_gaps(changelog: str) -> list[tuple[int, int]]:
    """Each (line number, blank lines above it) of a version's heading that does not have
    `BLANK_LINES` above it. The first version stands under the file's title, not under another
    version, so it is not listed."""
    found = []
    blank = 0
    first = True
    for number, line in enumerate(changelog.splitlines(), start=1):
        if not line.strip():
            blank += 1
            continue
        if line.startswith("## "):
            if not first and blank != BLANK_LINES:
                found.append((number, blank))
            first = False
        blank = 0
    return found


def main() -> int:
    changelog = (ROOT / "CHANGELOG.md").read_text(encoding="utf-8")
    found = unpresented_entries(changelog)
    for number, label in found:
        print(f"CHANGELOG.md:{number}: an entry for {label}, which no release has presented")
    if found:
        print(
            f"{len(found)} entries for an unpresented tool (CONTRIBUTING.md \"Commits\"): "
            "remove them, or take the tool out of UNPRESENTED in the commit that presents it"
        )
    length = unreleased_length(changelog)
    if length > MOST_LINES:
        print(
            f"CHANGELOG.md: [Unreleased] has {length} lines, and {MOST_LINES} are the most that "
            "anyone reads: group its entries, or leave out the smallest"
        )
    gaps = wrong_gaps(changelog)
    for number, blank in gaps:
        print(
            f"CHANGELOG.md:{number}: blank lines above this version: {blank}, and there must "
            f"be {BLANK_LINES}"
        )
    return 1 if found or length > MOST_LINES or gaps else 0


if __name__ == "__main__":
    sys.exit(main())
