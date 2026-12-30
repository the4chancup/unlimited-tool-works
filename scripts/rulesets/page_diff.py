"""Compares the rules on a cup's wiki page with the page they were copied from, line by line.

    python scripts/rulesets/page_diff.py PAGE START END BASE BASE_START BASE_END

PAGE is a file with the text of the cup's page, and BASE one with the text of the page it was
copied from. START and END are the lines just before and just after the page's rules, usually two of
its headings, each given whole. BASE_START and BASE_END are the same for the other page. Where START
stands more than once, the last one counts, since a wiki page lists its headings first.

Prints, under a count, each line that the other page lacks word for word:

    CHANGED  a line of PAGE and the nearest one of BASE, as one: [-only in BASE-] {+only in PAGE+}
    NEW      a line of PAGE with none like it in BASE
    GONE     a line of BASE with none like it in PAGE

Exits 0 when the pages were compared, whatever was found, and 2 when they could not be. A page
that states a rule twice in different words is not found out: that takes a reader."""
import difflib
import sys
from pathlib import Path

# The least likeness, from 0 to 1, at which two lines are taken for one line reworded.
ALIKE = 0.6


def rules(path: str, start: str, end: str) -> list[str]:
    text = Path(path).read_text(encoding="utf-8-sig")
    lines = [" ".join(line.split()) for line in text.splitlines() if line.strip()]
    start, end = " ".join(start.split()), " ".join(end.split())
    if start not in lines:
        raise ValueError(f"{path} has no line `{start}`")
    first = len(lines) - lines[::-1].index(start)
    if end not in lines[first:]:
        raise ValueError(f"{path} has no line `{end}` after its last `{start}`")
    return lines[first:lines.index(end, first)]


def merged(old: str, new: str) -> str:
    was, now = old.split(), new.split()
    out = []
    for kind, a, b, c, d in difflib.SequenceMatcher(None, was, now, autojunk=False).get_opcodes():
        if kind == "equal":
            out.append(" ".join(was[a:b]))
            continue
        if a < b:
            out.append(f"[-{' '.join(was[a:b])}-]")
        if c < d:
            out.append(f"{{+{' '.join(now[c:d])}+}}")
    return " ".join(out)


def compare(page: list[str], base: list[str]) -> list[str]:
    found, reworded = [], set()
    for line in page:
        if line in base:
            continue
        near = difflib.get_close_matches(line, base, n=1, cutoff=ALIKE)
        if near:
            reworded.add(near[0])
            found.append(f"CHANGED  {merged(near[0], line)}")
        else:
            found.append(f"NEW      {line}")
    found += [f"GONE     {line}" for line in base if line not in page and line not in reworded]
    return found


def main(arguments: list[str]) -> int:
    sys.stdout.reconfigure(encoding="utf-8")
    if len(arguments) != 6:
        print(__doc__, file=sys.stderr)
        return 2
    try:
        page, base = rules(*arguments[:3]), rules(*arguments[3:])
    except (OSError, ValueError) as error:
        print(f"page_diff: {error}", file=sys.stderr)
        return 2
    found = compare(page, base)
    print(f"{len(page)} lines of the page and {len(base)} of its base read, {len(found)} differences")
    for line in found:
        print(f"\n{line}")
    return 0


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
