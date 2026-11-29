r"""The mentions a diff's removed lines held that other texts still state:
`python scripts/review/stale_mentions.py <base> [<tree>]`.

An edit making a fact false (a file moves, a refusal narrows, a phrase is
corrected) leaves the old fact in every other text that states it. For each
mention a removed line held that no added line restates, this lists where
else it still stands. A file the diff deletes (`--- a/<path>` over
`+++ /dev/null`, or `Binary files a/<path> and /dev/null differ`) or
moves (`rename from <path>`) gives its old path as a path mention,
ordered before that file's removed lines, whatever the extension list
holds. A removed
line mentions each backticked span of three characters or more
(`mutants.local.toml`) that is not a commit hash (a span of 7 to 40
lowercase hex characters), each path-like token whose extension a tracked
file carries (`git ls-files` supplies the list at each run, binary files'
`.cpk`/`.fpk` included), each name a code line defines (`class X`,
`pub(crate) struct X`, `type X =`, `NAME = `, `NAME: T = `, Rust's `const
NAME:`/`static NAME:`; `const fn` stays a `fn`), and, from a prose line,
each run of four consecutive words — words being `[a-z0-9]+` runs of the
lowercased text with an apostrophe and letters kept inside (`job's` is one
word), so `_` splits like any non-word and `test_x_is_named_by_its_place`
yields "test x is named", "x is named by" and so on. A path token has no
`[\w.-]` just before it and no `\w` just after it (`self.locked` gives no
`self.lock`). On a code line it counts only with a `/` in it, inside a
string literal (double quotes in a `.rs` file, single or double elsewhere)
or a backticked span (`"mutants.local.toml"` and `` `x.json` `` stay,
`self.lock()` and `args.json` go). A prose line keeps every token.

A prose line is a removed line of a file `KINDS` declares prose (`.md`,
`.wikitext` and `.html` — a `docs/prototypes/` page is code); a comment
line (its stripped text starts with `#` but not `#[`, or with `//`); or a
line the file's docstrings hold at <base> (`comment_refs`'
`docstring_lines` over `git show <base>:<path>`). A removed line of a kind
`KINDS` lacks ends the run, `stale_mentions.py: <path>: no kind for
<suffix>: add it to KINDS` on stderr, exit 1. On a prose `.html` line
each tag (`<[^>]*>`) is blanked before its words are read. A
`<code>…</code>` span there is a span like a backticked one. A `def`/`fn`
line is code: it gives its name as a name mention, beside the phrases its
name's words form. The files of `FROZEN` are left out whole, their removed
and added lines and their moved or deleted paths alike: an append-only log
states what was true when it was written, and a generated file repeats a
source the diff changes too.

A mention an added line still holds is dropped — a phrase matched without
case, a span, path or name in exact case — since the diff restates it. The
added lines are read per file as runs of consecutive line numbers, each
line stripped and its leading comment marker (`#`, `//`, `///`, `//!`)
removed, a run's lines joined by newlines: a restatement rewrapped over
added lines still counts.

Each mention left is searched in `<tree>` by one `git grep -n -I -i -P -f`
over tracked files (the `FROZEN` ones excluded), every pattern a line of
the file: a phrase's words joined by `[^a-z0-9]+` — prose breaks words on
any non-word run, a comma's `, ` or a comment marker's `// ` alike — with
no letter or digit just outside them (`(?<![a-z0-9])` and `(?![a-z0-9])`,
not `\b`, under which `_` is a word character so it never matches inside
`by_its_place`); a span, path or name its literal text, with no
`[A-Za-z0-9_]` just outside an end that is a word character (`nproc` does
not hit `OpenProcess`). Each hit line is given to the patterns it matches
in Python, a name's hits in exact case — a prose `timeout` is no use of
`TIMEOUT` — the `-i` search alone a superset. A hit on a line the diff
added is not listed, and neither is a phrase's hit whose line shares fewer
than five consecutive words with a removed line the phrase came from (all
of the line's words when it holds fewer). Past `MAX_HITS` hits a span,
path or name prints its first `MAX_HITS` and a count of the rest; a phrase
prints the count alone: so common a phrase states no one fact.

Mentions of one removed line whose listed hits are the same print once,
under the first. Per mention printed, in the diff's order: the mention (a
phrase quoted, a span or name in backticks, a path bare), then each hit
indented two spaces, `<path>:<line>: <text>` (the text stripped). The last
line is `1 mention still stands`, `N mentions still stand` or `no mention
still stands`, counting the headers printed. `<tree>` (the current folder
by default) is the working copy compared, uncommitted edits included. Exit
0 whatever it finds; 1 on a bad argument, a removed line of a kind `KINDS`
lacks, or a git failure, with git's message.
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
# Each tracked text file's kind by suffix, or by name for one with none
# (`icon_11`, `justfile`): a "prose" file's lines give phrases, a "code"
# file's do not. Every suffix of the tree's tracked text files is declared;
# a removed line of a kind the table lacks ends the run.
KINDS = {
    ".html": "prose",
    ".md": "prose",
    ".wikitext": "prose",
    ".4ccm": "code",
    ".bat": "code",
    ".bin": "code",
    ".cmd": "code",
    ".css": "code",
    ".js": "code",
    ".json": "code",
    ".lock": "code",
    ".mtl": "code",
    ".ps1": "code",
    ".py": "code",
    ".rhai": "code",
    ".rs": "code",
    ".sh": "code",
    ".svg": "code",
    ".toml": "code",
    ".tsv": "code",
    ".txt": "code",
    ".xml": "code",
    ".yml": "code",
    ".editorconfig": "code",
    ".gitattributes": "code",
    ".gitignore": "code",
    ".gitkeep": "code",
    ".nojekyll": "code",
    "CNAME": "code",
    "icon_11": "code",
    "justfile": "code",
    "LICENSE-APACHE": "code",
    "LICENSE-MIT": "code",
}
TAG = re.compile(r"<[^>]*>")
CODE_SPAN = re.compile(r"<code(?:\s[^>]*)?>([^<]*)</code>")
# A string literal on a code line: `"..."` alone in a `.rs` file, `'...'`
# included elsewhere — a `.rs` `'x'` is a char and `'x` a lifetime.
STRING = re.compile(r"\"(?:[^\"\\]|\\.)*\"|'(?:[^'\\]|\\.)*'")
STRING_RS = re.compile(r'"(?:[^"\\]|\\.)*"')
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


def parse_diff(diff: str) -> tuple[
    list[tuple[str, int, str]], dict[str, set[int]], list[str],
    list[tuple[int, str]],
]:
    """From a `-U0` diff: each removed line as (its file's old path, its
    number there, its text stripped); the line numbers each file's added
    lines take under their new path; each run of consecutive added lines
    outside `FROZEN` as one text, its lines stripped and their leading comment
    marker removed, joined by newlines; and each file the diff moves
    (`rename from`) or deletes (`+++ /dev/null`, or `Binary files a/<path>
    and /dev/null differ`), as (the removed-line index it lands before, its
    old path)."""
    removed = []
    added_lines: dict[str, set[int]] = {}
    added_runs = []
    run_parts = []
    gone = []
    old_path, new_path, old_no, new_no = "", "", 0, 0
    for line in diff.splitlines():
        if line.startswith("--- "):
            old_path = line[4:].removeprefix("a/")
        elif line.startswith("+++ "):
            new_path = line[4:].removeprefix("b/")
            if new_path == "/dev/null":
                gone.append((len(removed), old_path))
        elif line.startswith("rename from "):
            gone.append(
                (len(removed), line.removeprefix("rename from ")))
        elif line.startswith("Binary files a/") and line.endswith(
            " and /dev/null differ"
        ):
            gone.append((
                len(removed),
                line.removeprefix("Binary files a/").removesuffix(
                    " and /dev/null differ"),
            ))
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
    return removed, added_lines, added_runs, gone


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


def kind_of(path: str) -> "str | None":
    """`path`'s kind in `KINDS` — its suffix's, or its name's when it has
    none — None when the table lacks it. A `docs/prototypes/` `.html` page
    is code: the drafts are markup, not prose to quote."""
    if path.startswith("docs/prototypes/") and path.endswith(".html"):
        return "code"
    return KINDS.get(Path(path).suffix or Path(path).name)


def is_prose(
    path: str, number: int, text: str, docstrings: dict[str, set[int]]
) -> bool:
    """The removed line `number` of `path` (stripped `text`) is prose: the
    file's kind is prose, the line is a comment (`#` but not `#[`, or `//`),
    or a docstring holds it at `<base>`."""
    return (
        kind_of(path) == "prose"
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
    # would cut `x.fpkd` short. No `[\w.-]` just before a token and no `\w`
    # just after: `self.locked` gives no `self.lock`.
    alternatives = "|".join(
        re.escape(ext) for ext in sorted(extensions, key=len, reverse=True)
    ) or r"(?!)"
    return re.compile(
        r"(?<![\w.-])[\w.-]+(?:/[\w.-]+)*\.(?:" + alternatives + r")(?!\w)",
        re.IGNORECASE,
    )


def line_words(path: str, text: str, prose: bool) -> list[str]:
    """A removed line's words: all of them for a prose line (a `.html`
    line's tags blanked first), a `def`/`fn` line's name's words, none for
    another code line."""
    if prose:
        if path.endswith(".html"):
            text = TAG.sub(" ", text)
        return WORD.findall(text.lower())
    match = FUNC.match(text)
    return WORD.findall(match.group(1).lower()) if match else []


def line_mentions(
    path: str, text: str, prose: bool, path_re: "re.Pattern"
) -> list[tuple[str, str]]:
    """The (kind, text) mentions of a removed line `text`, stripped, of
    `path`: every backticked span of three characters or more that is not a
    commit hash (a prose `.html` line's `<code>…</code>` spans alike), every
    path-like token whose extension a tracked file carries — on a code line
    only one holding a `/` or lying inside a string literal or a backticked
    span — the name a code line's `def`/`fn`, definition or upper-case
    constant gives, and — for a prose line, or a `def`/`fn` line for its
    name — every run of four consecutive words."""
    found = [
        ("span", match.group(1).strip())
        for match in SPAN.finditer(text)
        if len(match.group(1).strip()) >= 3
        and not COMMIT_HASH.fullmatch(match.group(1).strip())
    ]
    if prose and path.endswith(".html"):
        found += [
            ("span", match.group(1).strip())
            for match in CODE_SPAN.finditer(text)
            if len(match.group(1).strip()) >= 3
            and not COMMIT_HASH.fullmatch(match.group(1).strip())
        ]
    if prose:
        found += [
            ("path", match.group(0)) for match in path_re.finditer(text)
        ]
    else:
        literal = [
            match.span()
            for match in (
                STRING_RS if path.endswith(".rs") else STRING
            ).finditer(text)
        ]
        literal += [match.span() for match in SPAN.finditer(text)]
        found += [
            ("path", match.group(0)) for match in path_re.finditer(text)
            if "/" in match.group(0)
            or any(
                start <= match.start() <= match.end() <= end
                for start, end in literal
            )
        ]
    # A prose line starting "class of ..." defines nothing.
    for pattern in () if prose else (FUNC, TYPE_DEF, ALIAS_DEF, CONST_DEF):
        match = pattern.match(text)
        if match:
            found.append(("name", match.group(1)))
            break
    words = line_words(path, text, prose)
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


def add_mention(
    mentions: list, seen: dict, kind: str, text: str, source: tuple,
    index: int,
) -> None:
    """A mention of `kind`/`text` first seen at `index` into `mentions`,
    deduplicated by `seen` on its search pattern: a repeat joins `source` (a
    removed line's word tuple) to the mention already held."""
    pattern = pattern_of(kind, text)
    if pattern in seen:
        mentions[seen[pattern]].sources.add(source)
        return
    seen[pattern] = len(mentions)
    mentions.append(Mention(
        kind, text, pattern,
        re.compile(pattern, re.IGNORECASE if kind == "phrase" else 0),
        {source}, index,
    ))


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
    removed, added_lines, added_runs, gone = parse_diff(run.stdout)
    docstrings = docstring_lines_at_base(tree, argv[1], removed)
    if docstrings is None:
        return 1
    path_re = tracked_extensions(tree)
    if path_re is None:
        return 1

    gone_at = {}
    for position, gone_path in gone:
        if gone_path not in FROZEN:
            gone_at.setdefault(position, []).append(gone_path)

    mentions = []
    seen = {}
    for index, (path, number, text) in enumerate(removed):
        for gone_path in gone_at.get(index, ()):
            add_mention(mentions, seen, "path", gone_path, (), index)
        if path in FROZEN:
            continue
        if kind_of(path) is None:
            sys.stderr.write(
                f"stale_mentions.py: {path}: no kind for "
                f"{Path(path).suffix or Path(path).name}: add it to KINDS\n"
            )
            return 1
        prose = is_prose(path, number, text, docstrings)
        source = tuple(line_words(path, text, prose))
        for kind, text_of in line_mentions(path, text, prose, path_re):
            add_mention(mentions, seen, kind, text_of, source, index)
    for gone_path in gone_at.get(len(removed), ()):
        add_mention(mentions, seen, "path", gone_path, (), len(removed))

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
        # A name's hits are exact-case: `timeout` is no use of `TIMEOUT`.
        searches = [
            re.compile(
                mention.pattern,
                0 if mention.kind == "name" else re.IGNORECASE,
            )
            for mention in kept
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
