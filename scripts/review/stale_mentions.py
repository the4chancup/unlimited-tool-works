r"""The mentions a diff's removed lines held that other texts still state:
`python scripts/review/stale_mentions.py <base> [<tree>]`.

An edit making a fact false (a file moves, a refusal narrows, a phrase is
corrected) leaves the old fact in every other text that states it. For each
mention a removed line held that no added line restates, this lists where
else it still stands. A removed line mentions each backticked span of three
characters or more (`mutants.local.toml`) that is not a commit hash (a span of
7 to 40 lowercase hex characters), each path-like token whose extension a
tracked file carries (`git ls-files` supplies the list at each run, binary
files' `.cpk`/`.fpk` included), each name a code line defines or sets as an
upper-case constant (`class X`, `pub(crate) struct X`, `type X =`, `NAME = `,
`NAME: T = `, Rust's `const NAME:`/`static NAME:`; `const fn` stays a `fn`),
and, from a prose line, each run of four consecutive words — words being
`[a-z0-9]+` runs of the lowercased text with an apostrophe and letters kept
inside (`job's` is one word), so `_` splits like any non-word and
`test_x_is_named_by_its_place` yields "test x is named", "x is named by" and
so on. A prose line is a removed line of a `.md` file; a comment line (its
stripped text starts with `#` but not `#[`, or with `//`); a line the file's
docstrings hold at <base> (`comment_refs`' `docstring_lines` over `git show
<base>:<path>`); or a `def`/`fn` line, whose words come from its name alone.
The files of `FROZEN` are left out whole, their removed and added lines alike:
an append-only log states what was true when it was written, and a generated
file repeats a source the diff changes too.

A mention an added line still holds is dropped — a phrase matched without
case, a span, path or name in exact case — since the diff restates it. The
added lines are read per file as runs of consecutive line numbers, each line
stripped and its leading comment marker (`#`, `//`, `///`, `//!`) removed, a
run's lines joined by newlines: a restatement rewrapped over added lines
still counts.

Each mention left is searched in `<tree>` by one `git grep -n -I -i -P -f`
over tracked files (the `FROZEN` ones excluded), every pattern a line of the
file: a phrase's words joined by `[^a-z0-9]+` — prose breaks words on any
non-word run, a comma's `, ` or a comment marker's `// ` alike — with no
letter or digit just outside them (`(?<![a-z0-9])` and `(?![a-z0-9])`, not
`\b`, under which `_` is a word character so it never matches inside
`by_its_place`); a span, path or name its literal text, with no `[A-Za-z0-9_]`
just outside an end that is a word character (`nproc` does not hit
`OpenProcess`). Each hit line is given to the patterns it matches in Python.
A hit on a line the diff added is not listed, and neither is a phrase's hit
whose line shares fewer than five consecutive words with a removed line the
phrase came from (all of the line's words when it holds fewer). Past
`MAX_HITS` hits a span, path or name prints its first `MAX_HITS` and a count
of the rest; a phrase prints the count alone: so common a phrase states no
one fact.

Mentions of one removed line whose listed hits are the same print once,
under the first. Per mention printed, in the diff's order: the mention (a
phrase quoted, a span or name in backticks, a path bare), then each hit
indented two spaces, `<path>:<line>: <text>` (the text stripped). The last
line is `1 mention still stands`, `N mentions still stand` or `no mention
still stands`, counting the headers printed. `<tree>` (the current folder by
default) is the working copy compared, uncommitted edits included. Exit 0
whatever it finds; 1 on a bad argument or a git failure, with git's message.
"""

import io
import os
import re
import subprocess
import sys
import tempfile
from pathlib import Path
from typing import NamedTuple

sys.path.insert(0, str(Path(__file__).resolve().parents[1] / "gates"))

from comment_refs import docstring_lines  # noqa: E402

USAGE = "usage: stale_mentions.py <base> [<tree>]"
MAX_HITS = 20

# Frozen or generated: neither their removed nor their added lines are read,
# and they are not searched.
FROZEN = {
    "docs/DECISIONS.md",
    "docs/LOG.md",
    "docs/maintainer/inbox.html",
    "docs/maintainer/roadmap.html",
    "docs/prototypes/help.js",
}

HUNK = re.compile(r"@@ -(\d+)(?:,\d+)? \+(\d+)")
SPAN = re.compile(r"`([^`]+)`")
COMMIT_HASH = re.compile(r"[0-9a-f]{7,40}")
WORD = re.compile(r"[a-z0-9]+(?:'[a-z]+)*")
WORD_CHAR = re.compile(r"[A-Za-z0-9_]")
# The markers a comment line can start with (`//`, `///` or `//!`, and `#`).
COMMENT_MARK = re.compile(r"^(?:/{2,3}!?|#)")
# `def`/`fn` at the line's start, the qualifiers of both languages before it:
# `async def`, `pub(crate) fn`, `unsafe fn`, `const fn`.
FUNC = re.compile(
    r"(?:(?:pub(?:\s*\([^)]*\))?|async|unsafe|const)\s+)*(?:def|fn)\s+(\w+)"
)
# Definition lines the line's name is a mention of, in the same qualifier
# style. `const`/`static`/`mut` qualify a constant, not a type line.
QUALIFIERS = r"(?:(?:pub(?:\s*\([^)]*\))?|async|unsafe)\s+)*"
TYPE_DEF = re.compile(QUALIFIERS + r"(?:class|struct|enum|trait)\s+([A-Za-z_]\w*)")
ALIAS_DEF = re.compile(QUALIFIERS + r"type\s+([A-Za-z_]\w*)\s*=")
CONST_DEF = re.compile(
    r"(?:(?:pub(?:\s*\([^)]*\))?|const|static|mut)\s+)*"
    r"([A-Z][A-Z0-9_]*)\s*(?::[^=\n]+)?="
)
GREP_LINE = re.compile(r"^([^:]+):(\d+):(.*)$")


class Mention(NamedTuple):
    kind: str            # "span" | "path" | "name" | "phrase"
    text: str            # the mention as extracted
    pattern: str         # the `git grep -P` pattern it is searched with
    restate: re.Pattern  # its restatement check (a phrase's is case-insensitive)
    sources: set         # a phrase's word tuples, one per removed line it came from
    line: int            # index of the first removed line it came from


def parse_diff(diff: str) -> tuple[list[tuple[str, int, str]], dict[str, set[int]], list[str]]:
    """From a `-U0` diff: each removed line as (its file's old path, its
    number there, its text stripped); the line numbers each file's added
    lines take under their new path; and each run of consecutive added lines
    outside `FROZEN` as one text, its lines stripped and their leading comment
    marker removed, joined by newlines."""
    removed = []
    added_lines: dict[str, set[int]] = {}
    added_runs = []
    run_parts = []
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
            if new_path not in FROZEN:
                run_parts.append(COMMENT_MARK.sub("", line[1:].strip()))
            new_no += 1
            continue
        if run_parts:
            added_runs.append("\n".join(run_parts))
            run_parts = []
    if run_parts:
        added_runs.append("\n".join(run_parts))
    return removed, added_lines, added_runs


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


def tracked_extensions(tree: str) -> "re.Pattern | None":
    """The path-token pattern whose extension list is every tracked file's
    (`git ls-files -z`), or None on a git failure (git's message already
    written to stderr)."""
    run = subprocess.run(
        ["git", "-C", tree, "ls-files", "-z"],
        capture_output=True, text=True, encoding="utf-8", errors="replace",
    )
    if run.returncode != 0:
        sys.stderr.write(run.stderr)
        return None
    extensions = {
        Path(name).suffix[1:]
        for name in run.stdout.split("\0")
        if len(Path(name).suffix) > 1
    }
    # Longest first: an alternation takes the first that matches, and `fpk`
    # would cut `x.fpkd` short.
    alternatives = "|".join(
        re.escape(ext) for ext in sorted(extensions, key=len, reverse=True)
    ) or r"(?!)"
    return re.compile(
        r"[\w.-]+(?:/[\w.-]+)*\.(?:" + alternatives + r")", re.IGNORECASE
    )


def line_words(text: str, prose: bool) -> list[str]:
    """A removed line's words: all of them for a prose line, a `def`/`fn`
    line's name's words, none for another code line."""
    if prose:
        return WORD.findall(text.lower())
    match = FUNC.match(text)
    return WORD.findall(match.group(1).lower()) if match else []


def line_mentions(
    text: str, prose: bool, path_re: "re.Pattern"
) -> list[tuple[str, str]]:
    """The (kind, text) mentions of a removed line, stripped: every
    backticked span of three characters or more that is not a commit hash,
    every path-like token whose extension a tracked file carries, the name a
    code line's definition or upper-case constant gives, and — for a prose line, or
    a `def`/`fn` line for its name — every run of four consecutive words."""
    found = [
        ("span", match.group(1).strip())
        for match in SPAN.finditer(text)
        if len(match.group(1).strip()) >= 3
        and not COMMIT_HASH.fullmatch(match.group(1).strip())
    ]
    found += [("path", match.group(0)) for match in path_re.finditer(text)]
    # A prose line starting "class of ..." defines nothing.
    for pattern in () if prose else (TYPE_DEF, ALIAS_DEF, CONST_DEF):
        match = pattern.match(text)
        if match:
            found.append(("name", match.group(1)))
            break
    words = line_words(text, prose)
    found += [
        ("phrase", " ".join(words[i:i + 4])) for i in range(len(words) - 3)
    ]
    return found


def pattern_of(kind: str, text: str) -> str:
    r"""The `git grep -P` pattern a mention is searched with: `[^a-z0-9]+`
    between a phrase's words (a non-word run of any kind breaks them) and no
    letter or digit just outside them; a span, path or name its literal text,
    with no `[A-Za-z0-9_]` just outside an end that is a word character."""
    if kind == "phrase":
        joined = r"[^a-z0-9]+".join(
            re.escape(word) for word in text.split(" ")
        )
        return f"(?<![a-z0-9]){joined}(?![a-z0-9])"
    pattern = re.escape(text)
    if WORD_CHAR.match(text):
        pattern = r"(?<![A-Za-z0-9_])" + pattern
    if WORD_CHAR.match(text[-1]):
        pattern += r"(?![A-Za-z0-9_])"
    return pattern


def display_of(kind: str, text: str) -> str:
    """A mention's printed form: a phrase quoted, a span or name in
    backticks, a path bare."""
    if kind == "phrase":
        return f'"{text}"'
    if kind in ("span", "name"):
        return f"`{text}`"
    return text


def shares_five_words(sources: set, text: str) -> bool:
    """`text` shares five consecutive words with a word tuple in `sources`
    (all of the tuple's words when it holds fewer than five)."""
    hit_words = WORD.findall(text.lower())
    for words in sources:
        size = min(5, len(words))
        wanted = {
            tuple(words[i:i + size]) for i in range(len(words) - size + 1)
        }
        held = {
            tuple(hit_words[i:i + size])
            for i in range(len(hit_words) - size + 1)
        }
        if wanted & held:
            return True
    return False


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
    removed, added_lines, added_runs = parse_diff(run.stdout)
    docstrings = docstring_lines_at_base(tree, argv[1], removed)
    if docstrings is None:
        return 1
    path_re = tracked_extensions(tree)
    if path_re is None:
        return 1

    mentions = []
    seen = {}
    for index, (path, number, text) in enumerate(removed):
        if path in FROZEN:
            continue
        prose = is_prose(path, number, text, docstrings)
        source = tuple(line_words(text, prose))
        for kind, text_of in line_mentions(text, prose, path_re):
            pattern = pattern_of(kind, text_of)
            if pattern in seen:
                mentions[seen[pattern]].sources.add(source)
                continue
            seen[pattern] = len(mentions)
            mentions.append(Mention(
                kind, text_of, pattern,
                re.compile(pattern, re.IGNORECASE if kind == "phrase" else 0),
                {source}, index,
            ))

    kept = [
        mention for mention in mentions
        if not any(mention.restate.search(run_text) for run_text in added_runs)
    ]

    hits = [[] for _ in kept]
    if kept:
        fd, pattern_file = tempfile.mkstemp(
            prefix="stale_mentions_", suffix=".txt")
        try:
            with os.fdopen(fd, "w", encoding="utf-8", newline="\n") as patterns:
                for mention in kept:
                    patterns.write(mention.pattern + "\n")
            run = subprocess.run(
                ["git", "-C", tree, "grep", "-n", "-I", "-i", "-P",
                 "--no-color", "-f", pattern_file, "--", "."]
                + [f":(exclude){path}" for path in sorted(FROZEN)],
                capture_output=True, text=True, encoding="utf-8",
                errors="replace",
            )
        finally:
            os.unlink(pattern_file)
        if run.returncode not in (0, 1):
            sys.stderr.write(run.stderr)
            return 1
        # A hit is offered to a pattern only after a cheaper check: the
        # literal text for a span, path or name, a phrase's end words.
        needles = [
            (mention.text.lower(),) if mention.kind != "phrase"
            else (mention.text.split(" ")[0], mention.text.split(" ")[-1])
            for mention in kept
        ]
        searches = [
            re.compile(mention.pattern, re.IGNORECASE) for mention in kept
        ]
        for line in run.stdout.splitlines():
            match = GREP_LINE.match(line)
            if match is None:
                continue
            hit_path, number, hit_text = match.groups()
            if int(number) in added_lines.get(hit_path, set()):
                continue
            lower = hit_text.lower()
            for i, mention in enumerate(kept):
                if all(n in lower for n in needles[i]) \
                        and searches[i].search(hit_text):
                    hits[i].append((hit_path, number, hit_text.strip()))

    stood = []
    for mention, listed in zip(kept, hits):
        if mention.kind == "phrase":
            listed = [
                hit for hit in listed
                if shares_five_words(mention.sources, hit[2])
            ]
        if listed:
            stood.append((mention, listed))

    printed = 0
    hits_seen: dict[int, set] = {}
    for mention, listed in stood:
        key = tuple(listed)
        if key in hits_seen.get(mention.line, set()):
            continue
        hits_seen.setdefault(mention.line, set()).add(key)
        printed += 1
        print(display_of(mention.kind, mention.text))
        if len(listed) <= MAX_HITS:
            for hit_path, number, hit_text in listed:
                print(f"  {hit_path}:{number}: {hit_text}")
        elif mention.kind == "phrase":
            print(f"  {len(listed)} hits")
        else:
            for hit_path, number, hit_text in listed[:MAX_HITS]:
                print(f"  {hit_path}:{number}: {hit_text}")
            print(f"  and {len(listed) - MAX_HITS} more")
    if printed == 0:
        print("no mention still stands")
    elif printed == 1:
        print("1 mention still stands")
    else:
        print(f"{printed} mentions still stand")
    return 0


if __name__ == "__main__":
    sys.exit(main(sys.argv))
