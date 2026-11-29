r"""The mentions a diff's removed lines held that other texts still state:
`python scripts/review/stale_mentions.py <base> [<tree>]`.

An edit making a fact false (a file moves, a refusal narrows, a phrase is
corrected) leaves the old fact in every other text that states it. For each
mention a removed line held that no added line restates, this lists where
else it still stands. A removed line mentions each backticked span of three characters or
more (`mutants.local.toml`), each path-like token with an extension (`.py`,
`.rs`, `.toml`, `.md`, `.json`, `.txt`, `.sh`, `.html`), and, from a prose
line, each run of four consecutive words — words being `[a-z]+` runs of the
lowercased text, so `_` splits like any non-letter and
`test_x_is_named_by_its_place` yields "test x is named", "x is named by" and so on. A prose line
is a removed line of a `.md` file; a comment line (its stripped text starts
with `#` but not `#[`, or with `//`); a line the file's docstrings hold at
<base> (`comment_refs`' `docstring_lines` over `git show <base>:<path>`); or
a `def`/`fn` line, whose words come from its name alone.

A mention an added line still holds is dropped — matched as below, in exact
case — since the diff restates it. Each mention left is searched in `<tree>`
with `git grep -n -i -P` over tracked files — a phrase with `[\s_]+` between
its words and no letter just outside them (`(?<![a-z])` and `(?![a-z])`, not
`\b`, under which `_` is a word character so it never matches inside
`by_its_place`), a span or path literally. A hit on a line the diff added is
not listed. Past twenty hits a mention prints one line saying how many and
lists none: so common a phrase states no one fact.

Per mention with hits, in the diff's order: the mention (a phrase quoted, a
span in backticks, a path bare), then each hit indented two spaces,
`<path>:<line>: <text>` (the text stripped). The last line is `1 mention still stands`,
`N mentions still stand` or `no mention still stands`. `<tree>` (the current
folder by default) is the working copy compared, uncommitted edits included.
Exit 0 whatever it finds; 1 on a bad argument or a git failure, with git's
message.
"""

import io
import re
import subprocess
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[1] / "gates"))

from comment_refs import docstring_lines  # noqa: E402

USAGE = "usage: stale_mentions.py <base> [<tree>]"
MAX_HITS = 20

HUNK = re.compile(r"@@ -(\d+)(?:,\d+)? \+(\d+)")
SPAN = re.compile(r"`([^`]+)`")
PATH_TOKEN = re.compile(r"[\w.-]+(?:/[\w.-]+)*\.(?:py|rs|toml|md|json|txt|sh|html)")
WORD = re.compile(r"[a-z]+")
# `def`/`fn` at the line's start, the qualifiers of both languages before it:
# `async def`, `pub(crate) fn`, `unsafe fn`, `const fn`.
FUNC = re.compile(
    r"(?:(?:pub(?:\s*\([^)]*\))?|async|unsafe|const)\s+)*(?:def|fn)\s+(\w+)"
)
GREP_LINE = re.compile(r"^([^:]+):(\d+):(.*)$")


def parse_diff(diff: str) -> tuple[list[tuple[str, int, str]], dict[str, set[int]], list[str]]:
    """From a `-U0` diff: each removed line as (its file's old path, its
    number there, its text stripped); the line numbers each file's added
    lines take under their new path; and each added line's text stripped."""
    removed = []
    added_lines: dict[str, set[int]] = {}
    added_texts = []
    old_path, new_path, old_no, new_no = "", "", 0, 0
    for line in diff.splitlines():
        if line.startswith("--- "):
            old_path = line[4:].removeprefix("a/")
        elif line.startswith("+++ "):
            new_path = line[4:].removeprefix("b/")
        elif line.startswith("@@ "):
            match = HUNK.match(line)
            old_no, new_no = int(match.group(1)), int(match.group(2))
        elif line.startswith("-"):
            removed.append((old_path, old_no, line[1:].strip()))
            old_no += 1
        elif line.startswith("+"):
            added_lines.setdefault(new_path, set()).add(new_no)
            added_texts.append(line[1:].strip())
            new_no += 1
    return removed, added_lines, added_texts


def docstring_lines_at_base(
    tree: str, base: str, removed: list[tuple[str, int, str]]
) -> dict[str, set[int]] | None:
    """{path: the line numbers its docstrings hold at `base`} over each
    Python file a removed line comes from, or None on a git failure (git's
    message already written to stderr)."""
    found = {}
    for path in sorted({p for p, _, _ in removed if p.endswith(".py")}):
        run = subprocess.run(
            ["git", "-C", tree, "show", f"{base}:{path}"],
            capture_output=True, text=True, encoding="utf-8", errors="replace",
        )
        if run.returncode != 0:
            sys.stderr.write(run.stderr)
            return None
        found[path] = {number for number, _ in docstring_lines(path, run.stdout)}
    return found


def is_prose(
    path: str, number: int, text: str, docstrings: dict[str, set[int]]
) -> bool:
    """The removed line `number` of `path` (stripped `text`) is prose: the
    file is Markdown, the line is a comment (`#` but not `#[`, or `//`), or a
    docstring holds it at `<base>`."""
    return (
        path.endswith(".md")
        or text.startswith("//")
        or (text.startswith("#") and not text.startswith("#["))
        or number in docstrings.get(path, set())
    )


def line_mentions(text: str, prose: bool) -> list[tuple[str, str]]:
    """The (kind, text) mentions of a removed line, stripped: every
    backticked span of three characters or more, every path-like token with a
    known extension, and — for a prose line, or a `def`/`fn` line for its
    name — every run of four consecutive words."""
    found = [
        ("span", match.group(1).strip())
        for match in SPAN.finditer(text)
        if len(match.group(1).strip()) >= 3
    ]
    found += [("path", match.group(0)) for match in PATH_TOKEN.finditer(text)]
    if prose:
        words = WORD.findall(text.lower())
    else:
        match = FUNC.match(text)
        words = WORD.findall(match.group(1).lower()) if match else []
    found += [
        ("phrase", " ".join(words[i:i + 4])) for i in range(len(words) - 3)
    ]
    return found


def pattern_of(kind: str, text: str) -> str:
    r"""The `git grep -P` pattern a mention is searched with: `[\s_]+`
    between a phrase's words and no letter just outside them (`_` reads as a
    word break but letters still bound), the text itself otherwise."""
    if kind == "phrase":
        joined = r"[\s_]+".join(re.escape(word) for word in text.split(" "))
        return f"(?<![a-z]){joined}(?![a-z])"
    return re.escape(text)


def display_of(kind: str, text: str) -> str:
    """A mention's printed form: a phrase quoted, a span in backticks, a
    path bare."""
    if kind == "phrase":
        return f'"{text}"'
    if kind == "span":
        return f"`{text}`"
    return text


def main(argv: list[str]) -> int:
    # A mention or a hit's text may hold any character of the removed line;
    # a pipe or console in Windows' cp1252 refuses some, and text mode writes
    # CRLF there. A test's StringIO takes all and leaves the line ends alone.
    if isinstance(sys.stdout, io.TextIOWrapper):
        sys.stdout.reconfigure(encoding="utf-8", newline="\n")
    if len(argv) not in (2, 3):
        print(USAGE, file=sys.stderr)
        return 1
    tree = argv[2] if len(argv) == 3 else "."
    run = subprocess.run(
        ["git", "-C", tree, "diff", "-M", "-U0", "--no-color", "--no-ext-diff",
         argv[1]],
        capture_output=True, text=True, encoding="utf-8", errors="replace",
    )
    if run.returncode != 0:
        sys.stderr.write(run.stderr)
        return 1
    removed, added_lines, added_texts = parse_diff(run.stdout)
    docstrings = docstring_lines_at_base(tree, argv[1], removed)
    if docstrings is None:
        return 1

    kept = []
    seen = set()
    for path, number, text in removed:
        for kind, mention in line_mentions(text, is_prose(path, number, text, docstrings)):
            pattern = pattern_of(kind, mention)
            if pattern in seen:
                continue
            seen.add(pattern)
            kept.append((kind, mention, re.compile(pattern)))
    kept = [
        (kind, mention, pattern)
        for kind, mention, pattern in kept
        if not any(pattern.search(added) for added in added_texts)
    ]

    stood = []
    for kind, mention, pattern in kept:
        run = subprocess.run(
            ["git", "-C", tree, "grep", "-n", "-i", "-P", "--no-color",
             "-e", pattern.pattern],
            capture_output=True, text=True, encoding="utf-8", errors="replace",
        )
        if run.returncode not in (0, 1):
            sys.stderr.write(run.stderr)
            return 1
        hits = []
        for line in run.stdout.splitlines():
            match = GREP_LINE.match(line)
            if match is None:
                continue
            if int(match.group(2)) not in added_lines.get(match.group(1), set()):
                hits.append((match.group(1), match.group(2), match.group(3).strip()))
        if hits:
            stood.append((kind, mention, hits))

    for kind, mention, hits in stood:
        print(display_of(kind, mention))
        if len(hits) > MAX_HITS:
            print(f"  {len(hits)} hits")
        else:
            for hit_path, number, text in hits:
                print(f"  {hit_path}:{number}: {text}")
    if not stood:
        print("no mention still stands")
    elif len(stood) == 1:
        print("1 mention still stands")
    else:
        print(f"{len(stood)} mentions still stand")
    return 0


if __name__ == "__main__":
    sys.exit(main(sys.argv))
