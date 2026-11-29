"""Finds repeated code shapes: CONTRIBUTING.md's "The third copy is a function", measured. Each
line is reduced to its shape (every identifier `I`, every string `S`, every number `N`; keywords,
punctuation and macros' `!` kept); dropped are lines no token starts on (blank lines, comment
lines, the inner lines of a string that spans them), brackets-only lines, the language's
`use`/`mod`/`import` lines, and attribute and decorator lines. Rust's comments are removed
before its text is tokenized whole, so a `//` inside a multi-line string is string text and the
string is one `S` on its opening line; Python is read through the stdlib `tokenize`, and this
script shapes each string of any form (an f-string's fields included) the same way, comments
dropped. A run of at least `WINDOW` shaped lines found three or more times in one crate, or a
run of at least `LONG` lines found twice, is a cluster. Clusters are listed per crate, non-test
code first, ranked by the lines a helper would save ((copies - 1) x run length).

Usage: clones.py [--window N] [--long N] [--across | --files] [<crate path prefix> ...] > report.txt
       clones.py [--window N] [--long N] --diff BASE
(prefixes relative to crates/, e.g. `libs/aatf`; none: every crate). The crate modes read the
crates' Rust. `--files` ranks the files holding test code instead, by how many of their test
lines sit in a repeated run, with each file's length (the test design-health pass's worst-first
list). `--diff BASE` is a mode of its own — it takes no other mode argument or prefix. It reads
the .rs and .py files `git diff BASE` adds lines to (the working copy, uncommitted edits
included; a new file only once `git add` or `git add -N` has staged it), shapes each changed
file beside the files it may have been copied from — a changed .rs beside its crate's tracked
.rs files, a changed .py beside every tracked .py file — and lists only the copies the diff
makes: per file, the clusters of `LONG` shaped lines or more holding a span the diff made —
every shaped line inside it an added line; the header counts those made spans, and a cluster
with made spans in two changed files is listed under each. Only here do occurrences that share
a run's start but not its whole run count: each group whose next window still shares a key
extends on as a cluster of its own, and a run overlapping its own copies is cut to the gap when
the gap is `WINDOW` or more; under it the overlapping copies drop, as in the crate modes.
Tests: `python scripts/review/clones_test.py`.
"""
import argparse
import bisect
import io
import re
import subprocess
import sys
import tokenize
from collections import defaultdict
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
CRATES = ROOT / "crates"

KEYWORDS = {
    "as", "async", "await", "break", "const", "continue", "crate", "dyn", "else", "enum",
    "extern", "false", "fn", "for", "if", "impl", "in", "let", "loop", "match", "mod", "move",
    "mut", "pub", "ref", "return", "self", "Self", "static", "struct", "super", "trait", "true",
    "type", "unsafe", "use", "where", "while", "Some", "None", "Ok", "Err",
}
TOKEN = re.compile(
    r"""
    (?P<string>b?r(?P<hashes>\#*)"(?s:.*?)"(?P=hashes)|b?"(?:\\[\s\S]|[^"\\])*")
  | (?P<char>b?'(?:\\.|[^'\\])')
  | (?P<lifetime>'[A-Za-z_][A-Za-z0-9_]*)
  | (?P<number>\d[\d_]*(?:\.\d[\d_]*)?(?:[eE][+-]?\d+)?[A-Za-z0-9_]*|0x[0-9A-Fa-f_]+[A-Za-z0-9_]*)
  | (?P<ident>[A-Za-z_][A-Za-z0-9_]*)
  | (?P<punct>::|->|=>|==|!=|<=|>=|&&|\|\||\.\.=?|[^\sA-Za-z0-9_])
    """,
    re.VERBOSE,
)
BRACKETS_ONLY = re.compile(r"^[\s{}()\[\];,]*$")
ACTING = re.compile(r"\(|(?<![=!<>])=(?![=>])|\. I|\b(if|let|match|for|while|return|loop)\b|\?")


def strip_comments(text: str) -> str:
    """`text` with `//` and `/* */` comments blanked, strings left alone, line count kept."""
    out = []
    i = 0
    n = len(text)
    while i < n:
        ch = text[i]
        if text.startswith("//", i):
            end = text.find("\n", i)
            i = n if end < 0 else end
        elif text.startswith("/*", i):
            depth = 0
            while i < n:
                if text.startswith("/*", i):
                    depth += 1
                    i += 2
                elif text.startswith("*/", i):
                    depth -= 1
                    i += 2
                    if depth == 0:
                        break
                else:
                    if text[i] == "\n":
                        out.append("\n")
                    i += 1
        elif ch == '"' or (ch in "rb" and re.match(r'b?r#*"|b"', text[i:i + 4])):
            match = TOKEN.match(text, i)
            if match and match.group("string"):
                out.append(match.group(0))
                i = match.end()
            else:
                out.append(ch)
                i += 1
        else:
            out.append(ch)
            i += 1
    return "".join(out)


def token_shape(match) -> str:
    """One `TOKEN` match's shape: a string or char `S`, a number `N`, a
    lifetime `'L`, a keyword itself, any other identifier `I`, punctuation
    its text."""
    kind = match.lastgroup
    if kind == "string" or kind == "char":
        return "S"
    if kind == "number":
        return "N"
    if kind == "lifetime":
        return "'L"
    text = match.group(0)
    if kind == "ident":
        return text if text in KEYWORDS else "I"
    return text


def shape(line: str) -> str:
    """The line's shape: identifiers, strings and numbers replaced by one
    letter each."""
    return " ".join(token_shape(match) for match in TOKEN.finditer(line))


CFG_TEST_MOD = re.compile(r"#\[cfg\(test\)\]\s*(?:#\[[^\]]*\]\s*)*(?:pub(?:\([a-z]+\))?\s+)?mod\s+([a-z_0-9]+)\s*;")


def test_modules(crate: Path) -> set:
    """The files and folders of every module declared `#[cfg(test)] mod name;`: test code
    whatever its path (aatf's `src/fixtures/`)."""
    found = set()
    for path in crate.rglob("*.rs"):
        if "target" in path.parts:
            continue
        text = strip_comments(path.read_text(encoding="utf-8", errors="replace"))
        home = path.parent if path.name in ("lib.rs", "main.rs", "mod.rs") else path.with_suffix("")
        for name in CFG_TEST_MOD.findall(text):
            found.add(home / f"{name}.rs")
            found.add(home / name)
    return found


def is_test_path(path: Path, crate: Path, modules: set) -> bool:
    relative = path.relative_to(crate).parts
    if any(path == module or module in path.parents for module in modules):
        return True
    return relative[0] in ("tests", "benches", "examples") or path.name == "tests.rs" or (
        "tests" in relative[:-1]
    )


def collapse_same_shape(lines):
    """`lines`, (line number, shape, ...) tuples, with each run of one shape collapsed to its
    first: a table's rows (a list of records, a match's arms) are not copies, they count once."""
    previous = None
    for item in lines:
        if item[1] == previous:
            continue
        previous = item[1]
        yield item


def shaped_lines(path: Path):
    """(line number, shape, is_test) of each significant line; in a source file, the lines from
    a `#[cfg(test)]` on count as test lines. The comment-stripped text is tokenized whole, each
    token's shape on the line it starts on, so a string spanning lines is one `S` on its first
    line and the lines it covers drop for want of a token starting on them."""
    text = strip_comments(path.read_text(encoding="utf-8", errors="replace"))
    starts = [0]
    for match in re.finditer("\n", text):
        starts.append(match.end())
    rows = defaultdict(list)
    for match in TOKEN.finditer(text):
        rows[bisect.bisect_right(starts, match.start())].append(token_shape(match))
    physical = text.splitlines()
    in_tests = False
    lines = []
    for number in sorted(rows):
        stripped = physical[number - 1].strip()
        if stripped.startswith("#[cfg(test)]"):
            in_tests = True
        if (
            BRACKETS_ONLY.match(stripped)
            or stripped.startswith(("use ", "pub use ", "pub(crate) use ", "mod ", "pub mod "))
            or stripped.startswith(("#[", "#!["))
        ):
            continue
        lines.append((number, " ".join(rows[number]), in_tests))
    yield from collapse_same_shape(lines)


FSTRING_START = getattr(tokenize, "FSTRING_START", -1)
FSTRING_END = getattr(tokenize, "FSTRING_END", -1)
TSTRING_START = getattr(tokenize, "TSTRING_START", -1)
TSTRING_END = getattr(tokenize, "TSTRING_END", -1)


def python_shaped_lines(path: Path):
    """(line number, shape) of each significant line of a Python file, read through the
    stdlib tokenizer: a string of any form is one `S` on the row it starts on (an f-string
    or t-string, nested ones inside it included, the same), a number `N`, a name a keyword
    or `I`, an operator its text; comments, line ends, indents and an f-string's middle are
    nothing. A row drops when no token starts on it (a multi-line string's inner lines),
    when its pieces are all brackets, `;` or `,`, or when its first token is `import`,
    `from` or `@`.
    A file the tokenizer refuses ends the run with the error on stderr."""
    try:
        tokens = tokenize.generate_tokens(
            io.StringIO(path.read_text(encoding="utf-8", errors="replace")).readline
        )
        rows = {}
        firsts = {}
        inside = 0  # the f/t-strings being skipped, nested ones counted
        for token in tokens:
            if inside:
                if token.type in (FSTRING_START, TSTRING_START):
                    inside += 1
                elif token.type in (FSTRING_END, TSTRING_END):
                    inside -= 1
                continue
            if token.type == tokenize.STRING:
                piece = "S"
            elif token.type in (FSTRING_START, TSTRING_START):
                piece = "S"
                inside = 1
            elif token.type == tokenize.NUMBER:
                piece = "N"
            elif token.type == tokenize.NAME:
                piece = token.string if token.string in KEYWORDS else "I"
            elif token.type in (tokenize.OP, tokenize.ERRORTOKEN):
                piece = token.string
            else:  # comments, line ends, indents, ENDMARKER, FSTRING_MIDDLE
                continue
            rows.setdefault(token.start[0], []).append(piece)
            firsts.setdefault(token.start[0], token.string)
    except (tokenize.TokenError, SyntaxError) as error:
        sys.stderr.write(f"clones.py: {path}: {error}\n")
        sys.exit(1)
    lines = [
        (number, " ".join(pieces))
        for number, pieces in sorted(rows.items())
        if not all(piece in "{}()[];," for piece in pieces)
        and firsts[number] not in ("import", "from", "@")
    ]
    yield from collapse_same_shape(lines)


NEW_HUNK = re.compile(r"@@ -\S+ \+(\d+)")


def crate_folder(path, root):
    """The changed .rs file's crate: the nearest folder at or above it holding a
    `Cargo.toml`, or its own folder when there is none. `path` is root-relative,
    `root` the repository; the answer is the root-relative folder."""
    folder = Path(path).parent
    while not (Path(root) / folder / "Cargo.toml").exists():
        if str(folder) in ("", ".") or folder.parent == folder:
            return Path(path).parent
        folder = folder.parent
    return folder


def diff_clusters(base, root, window, long):
    """The copied runs `git diff <base>` makes in `root`'s working copy (uncommitted edits
    included): [(path, made copies, [(run length, spans)])] for each .rs and .py file
    the diff adds lines to. Each changed file is shaped beside the files it may have
    been copied from — a .rs file beside its crate's tracked .rs files (`crate_folder`),
    a .py file beside every tracked .py file — and `clusters` runs once over each pool.
    Listed per changed file are the clusters of `long` shaped lines or more holding a
    span the diff made — every shaped line inside it an added line, and only spans in a
    changed file can be made. Exits 1 on a git failure, with git's message."""
    proc = subprocess.run(
        ["git", "-C", str(root), "diff", "-U0", "--no-color", "-M", "--no-ext-diff", base],
        capture_output=True, text=True, encoding="utf-8", errors="replace",
    )
    if proc.returncode != 0:
        sys.stderr.write(proc.stderr)
        sys.exit(1)
    added = {}
    path, number = None, 0
    for line in proc.stdout.splitlines():
        if line.startswith("+++ "):
            path = line[4:].removeprefix("b/")
        elif line.startswith("@@ "):
            number = int(NEW_HUNK.match(line).group(1))
        elif line.startswith("+"):
            added.setdefault(path, set()).add(number)
            number += 1
    changed = [p for p in added if p.endswith((".rs", ".py"))]
    if not changed:
        return []
    proc = subprocess.run(
        ["git", "-C", str(root), "ls-files", "-z"],
        capture_output=True, text=True, encoding="utf-8", errors="replace",
    )
    if proc.returncode != 0:
        sys.stderr.write(proc.stderr)
        sys.exit(1)
    tracked = proc.stdout.split("\0")
    pools = defaultdict(list)  # the pool each changed file is clustered against
    for p in changed:
        pools[crate_folder(p, root) if p.endswith(".rs") else None].append(p)
    made_in = defaultdict(list)
    for key, paths in pools.items():
        if key is None:
            members = [f for f in tracked if f.endswith(".py")]
        else:
            prefix = key.as_posix()
            prefix = "" if prefix == "." else prefix + "/"
            members = [
                f for f in tracked if f.startswith(prefix) and f.endswith(".rs")
            ]
        sequences = {}
        for member in members:
            full = Path(root) / member
            if member.endswith(".rs"):
                sequences[member] = [(n, s) for n, s, _ in shaped_lines(full)]
            else:
                sequences[member] = list(python_shaped_lines(full))
        shaped_in = {p: {n for n, _ in sequences[p]} for p in paths}
        for run, spans in clusters(sequences, window, long, branch=True):
            if run < long:
                continue
            for p in paths:
                made = [
                    s for s in spans
                    if s[0] == p
                    and all(n in added[p] for n in shaped_in[p] if s[1] <= n <= s[2])
                ]
                if made:
                    made_in[p].append((run, spans, len(made)))
    found = []
    for p in changed:
        entries = made_in.get(p)
        if entries:
            found.append(
                (p, sum(count for _, _, count in entries),
                 [(run, spans) for run, spans, _ in entries])
            )
    return found


def print_diff(results):
    """`diff_clusters`' result printed as the other modes print clusters: a header per file,
    each cluster's copies and spans, then the file count."""
    for path, copies, found in results:
        print(f"== {path}: {copies} {'copy' if copies == 1 else 'copies'} made by the diff")
        for run, spans in found:
            print(f"  {len(spans)} copies x {run} lines:")
            for span_path, first, last in spans:
                print(f"    {span_path}:{first}-{last}")
    if not results:
        print("no copy made by the diff")
    elif len(results) == 1:
        print("1 file with copies")
    else:
        print(f"{len(results)} files with copies")


def crates(prefixes):
    for manifest in sorted(CRATES.rglob("Cargo.toml")):
        crate = manifest.parent
        if "target" in crate.parts or ".tmp" in crate.parts:
            continue
        name = str(crate.relative_to(CRATES)).replace("\\", "/")
        if prefixes and not any(name.startswith(prefix) for prefix in prefixes):
            continue
        yield name, crate


def cluster_spans(sequences, places, run, window, long, cut):
    """(run, spans, places) for `places`, (file, start) pairs sharing a run of `run`
    shaped lines, or None when they do not count: when `cut`, a run overlapping its own
    copies in one file is cut to the smallest gap that is `window` or more; without it,
    overlapping copies drop out. Declarations (an enum's variants, a struct's fields)
    repeat a shape without being copied logic: a run counts only with two lines that
    act (a call, an assignment, a field access, a control keyword)."""
    places = sorted(places)
    gaps = [b[1] - a[1] for a, b in zip(places, places[1:]) if a[0] == b[0]]
    overlapping = [gap for gap in gaps if gap < run]
    if cut and overlapping and min(overlapping) >= window:
        run = min(overlapping)
    else:
        kept = []
        for file, start in places:
            if kept and kept[-1][0] == file and start < kept[-1][1] + run:
                continue
            kept.append((file, start))
        places = kept
    if len(places) < 2 or (len(places) < 3 and run < long):
        return None
    first_file, first_start = places[0]
    acting = sum(
        1
        for _, line_shape in sequences[first_file][first_start:first_start + run]
        if ACTING.search(line_shape)
    )
    if acting < 2:
        return None
    spans = [
        (file, sequences[file][start][0], sequences[file][start + run - 1][0])
        for file, start in places
    ]
    return run, spans, places


def clusters(sequences, window, long, branch=False):
    """Maximal repeated runs over `sequences` ({file: [(line, shape)]}): each a tuple
    (run length in shaped lines, [(file, first line, last line)]). With `branch`, a set
    of places that stops extending together splits at the divergence: each group of two
    or more whose next window shares a key extends on as a cluster of its own, from the
    same start; and a run overlapping its own copies in one file is cut to the smallest
    gap when that is `window` or more (under it, the copies are dropped as before).
    With `branch` too, a cluster is not listed when one already found has a run at least
    as long and holds every one of its places."""
    hashes = {}
    occurrences = defaultdict(list)
    for file, lines in sequences.items():
        keys = []
        for start in range(len(lines) - window + 1):
            key = tuple(shape for _, shape in lines[start:start + window])
            keys.append(key)
            occurrences[key].append((file, start))
        hashes[file] = keys

    if branch:
        return branched_clusters(sequences, hashes, occurrences, window, long)

    def occurrence_set(file, start):
        if start < 0 or start >= len(hashes[file]):
            return None
        return occurrences[hashes[file][start]]

    found = []
    seen = set()
    for key, places in occurrences.items():
        if len(places) < 2:
            continue
        shifted_back = sorted((f, s - 1) for f, s in places)
        previous = occurrence_set(*places[0][:1], places[0][1] - 1)
        if previous is not None and sorted(previous) == shifted_back:
            continue  # not the start of the run
        length = 0
        while True:
            following = occurrence_set(places[0][0], places[0][1] + length + 1)
            if following is None or sorted(following) != sorted(
                (f, s + length + 1) for f, s in places
            ):
                break
            length += 1
        run = window + length
        outcome = cluster_spans(sequences, places, run, window, long, cut=False)
        if outcome is None:
            continue
        run, spans, places = outcome
        region = tuple(places)
        if region in seen:
            continue
        seen.add(region)
        found.append((run, spans))
    found.sort(key=lambda item: (len(item[1]) - 1) * item[0], reverse=True)
    return found


def branched_clusters(sequences, hashes, occurrences, window, long):
    """`clusters`' `branch` path, over its hashing prelude."""
    def key_at(file, start):
        if start < 0 or start >= len(hashes[file]):
            return None
        return hashes[file][start]

    found = []
    found_regions = []

    def emit(places, run):
        outcome = cluster_spans(sequences, places, run, window, long, cut=True)
        if outcome is None:
            return
        run, spans, places = outcome
        if any(
            found_run >= run and set(places) <= set(found_places)
            for found_run, found_places in found_regions
        ):
            return
        found_regions.append((run, places))
        found.append((run, spans))

    for key, places in occurrences.items():
        if len(places) < 2:
            continue
        before = {key_at(f, s - 1) for f, s in places}
        if len(before) == 1 and None not in before:
            continue  # the windows before share a key: a run starting earlier holds these
        stack = [(places, 0)]
        while stack:
            group, length = stack.pop()
            while True:
                following = defaultdict(list)
                for f, s in group:
                    following[key_at(f, s + length + 1)].append((f, s))
                if len(following) == 1 and None not in following:
                    length += 1
                    continue
                break
            emit(group, window + length)
            for next_key, sub in following.items():
                if next_key is not None and len(sub) >= 2:
                    stack.append((sub, length + 1))
    found.sort(key=lambda item: (len(item[1]) - 1) * item[0], reverse=True)
    return found


def file_ranking(sequences, found):
    """[(file, shaped lines, shaped lines inside a repeated run)] over `sequences`' files, the
    most repeated first: a line two clusters cover counts once."""
    covered = defaultdict(set)
    for _, spans in found:
        for file, first, last in spans:
            covered[file].update(
                number for number, _ in sequences[file] if first <= number <= last
            )
    ranking = [(file, len(lines), len(covered[file])) for file, lines in sequences.items()]
    ranking.sort(key=lambda item: (-item[2], item[0]))
    return ranking


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("--window", type=int, default=4)
    parser.add_argument("--long", type=int, default=10)
    modes = parser.add_mutually_exclusive_group()
    modes.add_argument(
        "--across",
        action="store_true",
        help="pool every crate's non-test code and list only the runs found in two crates or more",
    )
    modes.add_argument(
        "--files",
        action="store_true",
        help="rank the files holding test code by their test lines inside a repeated run",
    )
    modes.add_argument(
        "--diff",
        metavar="BASE",
        help="list only the copies `git diff BASE` makes, per changed .rs or .py file",
    )
    parser.add_argument("prefixes", nargs="*")
    args = parser.parse_args()
    if args.diff is not None and args.prefixes:
        parser.error("the --diff mode takes no crate path prefixes")
    if args.diff is not None:
        print_diff(diff_clusters(args.diff, ROOT, args.window, args.long))
        return
    if args.across:
        pooled = {}
        for name, crate in crates(args.prefixes):
            modules = test_modules(crate)
            for path in sorted(crate.rglob("*.rs")):
                if "target" in path.parts or is_test_path(path, crate, modules):
                    continue
                relative = str(path.relative_to(ROOT)).replace("\\", "/")
                lines = [(n, s) for n, s, in_tests in shaped_lines(path) if not in_tests]
                if lines:
                    pooled[relative] = lines

        def crate_of(file):
            parts = file.split("/")
            return "/".join(parts[1:3]) if parts[1] in ("libs", "tools", "dev") else parts[1]

        found = [
            (run, spans)
            for run, spans in clusters(pooled, args.window, args.long)
            if len({crate_of(file) for file, _, _ in spans}) > 1
        ]
        print(f"== across crates: {len(found)} clusters")
        for run, spans in found:
            print(f"  {len(spans)} copies x {run} lines:")
            for file, first, last in spans:
                print(f"    {file}:{first}-{last}")
        return
    ranking = []
    for name, crate in crates(args.prefixes):
        source = {}
        tests = {}
        modules = test_modules(crate)
        for path in sorted(crate.rglob("*.rs")):
            if "target" in path.parts:
                continue
            relative = str(path.relative_to(ROOT)).replace("\\", "/")
            test_file = is_test_path(path, crate, modules)
            for number, line_shape, in_tests in shaped_lines(path):
                kind = tests if (test_file or in_tests) else source
                kind.setdefault(relative, []).append((number, line_shape))
        if args.files:
            ranking += file_ranking(tests, clusters(tests, args.window, args.long))
            continue
        for label, sequences in (("source", source), ("tests", tests)):
            found = clusters(sequences, args.window, args.long)
            if not found:
                continue
            saved = sum((len(spans) - 1) * run for run, spans in found)
            print(f"== {name} ({label}): {len(found)} clusters, about {saved} shaped lines repeated")
            for run, spans in found:
                print(f"  {len(spans)} copies x {run} lines:")
                for file, first, last in spans:
                    print(f"    {file}:{first}-{last}")
    if args.files:
        ranking.sort(key=lambda item: (-item[2], item[0]))
        print("repeated  shaped  file lines  file (test code; * past 1000 lines)")
        for file, shaped, repeated in ranking:
            lines = len((ROOT / file).read_text(encoding="utf-8", errors="replace").splitlines())
            mark = " *" if lines > 1000 else ""
            print(f"{repeated:8}  {shaped:6}  {lines:10}  {file}{mark}")


if __name__ == "__main__":
    main()
