"""The history words a prose citation may carry: a census of every comment line and Python
docstring line of the tracked Rust, TOML and Python files holding one, read with the
comment gate's own extraction.

    python scripts/review/history_words.py

The comment gate lists the pointer forms only: a citation phrased in other words is the
design sweep's to find, and this census's hits are the texts that sweep reads (`just
history-words`). Its word list grows by each word a review round finds citing the
project's history in prose. Prints the count per word, then each hit as
`word where path:line: text`, to standard output; writes no file. Exit 0 whatever it
finds: it is a census for a person to read, not a gate.
"""
import re
import sys
from collections import Counter
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
sys.path.insert(0, str(ROOT / "scripts" / "gates"))
import comment_refs  # noqa: E402

# Each word whose presence in a comment may cite the project's history in prose, as one
# pattern. A word joins the list when a review finds it cited so. Not every use of a word
# cites history: the sweep reads each hit and rules it.
WORDS = {
    "phase": re.compile(r"\bphases?(?:'s)?\b", re.I),
    "ruling": re.compile(r"\brulings?(?:'s)?\b", re.I),
    "finding": re.compile(r"\bfinding(?:'s)?\b", re.I),
    "decision": re.compile(r"\bdecisions?(?:'s)?\b", re.I),
    "slice": re.compile(r"\bslices?(?:'s)?\b", re.I),
    "review": re.compile(r"\breview(?:s|'s|ed|er|ers)?\b", re.I),
    "converge": re.compile(r"\bconverge[sd]?\b", re.I),
    "lead": re.compile(r"\b(?:side-)?lead(?:'s)?\b", re.I),
    "maintainer": re.compile(r"\bmaintainers?(?:'s)?\b", re.I),
    "brief": re.compile(r"\bbriefs?(?:'s)?\b", re.I),
    "incident": re.compile(r"\bincidents?\b", re.I),
    "once": re.compile(r"\bonce (?:[a-z]+ed|ran|let|hit|lost|took|made|cost|broke)\b", re.I),
    "skipped": re.compile(r"\bwas skipped\b|\buntil (?:a|the) (?:slice|review|round)\b", re.I),
}


def lines_of(path: str, text: str):
    """The (line number, "comment" or "docstring", text) of each whole-line comment and
    each Python docstring line of `text` (the file at `path`), read the way
    `comment_refs` reads them."""
    suffix = Path(path).suffix
    for number, line in enumerate(text.splitlines(), start=1):
        comment = comment_refs.comment_of(line, suffix)
        if comment is not None:
            yield number, "comment", comment
    for number, line in comment_refs.docstring_lines(path, text):
        yield number, "docstring", line


def hits_in(path: str, text: str) -> list[tuple[str, str, int, str]]:
    """Every (word, where, line number, text) of `text` (the file at `path`) whose
    comment or docstring line a WORDS pattern matches."""
    found = []
    for number, where, line in lines_of(path, text):
        for word, pattern in WORDS.items():
            if pattern.search(line):
                found.append((word, where, number, line))
    return found


def main() -> int:
    sys.stdout.reconfigure(encoding="utf-8")
    counts: Counter[str] = Counter()
    hits = []
    for path in comment_refs.tracked_files():
        text = (ROOT / path).read_text(encoding="utf-8", errors="replace")
        for word, where, number, line in hits_in(path, text):
            counts[word] += 1
            hits.append(f"{word} {where} {path}:{number}: {line}")
    for word in WORDS:
        print(f"{counts[word]:6} {word}")
    print()
    for hit in hits:
        print(hit)
    return 0


if __name__ == "__main__":
    sys.exit(main())
