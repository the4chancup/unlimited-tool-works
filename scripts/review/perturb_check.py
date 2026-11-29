"""`python scripts/review/perturb_check.py <list.py> [label...]`: show that each test fails when the
code it guards is perturbed, for code whose tests are Python's own (the scripts).

`<list.py>` defines `ROOT` (the tree to perturb, a path), `COMMAND` (the test command as a
list, run from `ROOT`, the perturbation's test name appended) and `PERTURBATIONS`, tuples of
(label, file relative to `ROOT`, old text, new text, test name). Each perturbation replaces
`old`, which must occur exactly once, runs the command, then puts the file's original bytes
back (asserted) whatever happened. Each test must first pass on the unperturbed tree: a
misspelt or missing test exits nonzero without running, which would read as caught. Labels on
the command line run those alone, printing the test's output. Prints RED or GREEN per
perturbation; exits 1 when any stayed green.

The tests run with bytecode off: Python reuses a `.pyc` whose source has the same size and
the same whole-second mtime, so a perturbation the size of the one before, written within the
same second, ran the one before's code, and a perturbation looked caught or missed for it.

`perturb_check.py --cover <base> <list.py>...` runs nothing: it reads `git diff <base>` in the
lists' `ROOT` (one tree for them all) and lists each line it adds to a Python or shell file
other than a test that a wrong version could shorten (a branch or a way out, `BRANCH`, or
a line of several parts, `parts`) while fewer perturbations span it than it has parts (a
perturbation spans the lines of its old text that its new text changes), exiting 1 when
there is one. It refuses on a Python or shell file the index does not hold — `git diff` shows
nothing of one — naming `git add -N <file>` as the fix. An ignored file, a test file and the
lists given do not count. A list
may name lines owed no wrong version in `UNCOVERED`, tuples of (file, the line stripped, the
reason): each entry exempts one such line, so a text added twice needs two. A list that held
only the wrong versions its writer thought of left new branches that no test fails without.

`--cover` also owes the texts that state the changed behaviour (`unruled_texts`): some list
gives `TEXTS_GREP`, the words of a search of the whole repository, and `TEXTS`, a ruling for
each tracked file the search finds, or it refuses; each file found and not ruled is listed,
and exits 1."""

import difflib
import io
import os
import re
import runpy
import subprocess
import sys
import time
import tokenize
from collections import Counter
from pathlib import Path

# A line that opens a branch or a way out: what a test must fail without. Read on the
# masked line: a `#` comment or a string's text holds no branch. Python's `continue` and
# `break` open a way out after `;` too, and a `match` or `case` line ending in its colon
# opens a branch; shell's branch forms match at a command's start, after `;` or `{` as
# well as at the line's start. A line's own `&&`/`||` is a chain, counted by `parts`,
# not a form here.
BRANCH = {
    "python": re.compile(
        r"^\s*(?:(?:if|elif|while|except)\b|else\s*:)|(?:^|;)\s*(?:continue|break)\b"
        r"|^\s*(?:match|case)\b.*:\s*$"
    ),
    "shell": re.compile(r"(?:^|[;{])\s*(?:if|elif|case|exit)\b"),
}

# The operator of an operand chain: `and`/`or` in Python code, `&&`/`||` in a shell command
# (a Python string's, a shell line's outside its quotes).
OPERAND = {
    "python": re.compile(r"\b(?:and|or)\b"),
    "shell": re.compile(r"&&|\|\|"),
}

# A handle on the file just tested (the antivirus, an indexer) can deny the replace for a
# moment: once it ended a run with the perturbation still in place. `mutants.move_results`
# waits out the same handles.
REPLACE_RETRY_SECONDS = 60


def write(path: Path, data: bytes) -> None:
    """Put `data` in `path` through `<name>.perturb` and `os.replace`, a PermissionError
    from the replace retried for up to REPLACE_RETRY_SECONDS; any other error raises at
    once. Still denied
    past the bound, it raises a RuntimeError saying the bytes are left in `<name>.perturb`."""
    temp = path.with_name(path.name + ".perturb")
    temp.write_bytes(data)
    deadline = time.monotonic() + REPLACE_RETRY_SECONDS
    while True:
        try:
            os.replace(temp, path)
            return
        except PermissionError as error:
            if time.monotonic() >= deadline:
                raise RuntimeError(
                    f"cannot replace {path}: still denied after {REPLACE_RETRY_SECONDS} s; "
                    f"the bytes meant for it are in {temp}"
                ) from error
            time.sleep(0.5)


def run_test(command: list[str], root: Path, test: str) -> subprocess.CompletedProcess:
    return subprocess.run(
        [*command, test], cwd=root, capture_output=True, text=True, encoding="utf-8",
        errors="replace", timeout=600, env={**os.environ, "PYTHONDONTWRITEBYTECODE": "1"},
    )


def masked_code(line: str, language: str) -> tuple[str, list[tuple[str, bool]]]:
    """`line` with every string's content blanked and its `#` comment cut, beside each
    string's (content, raw): raw when a Python string's prefix holds `r` (a raw string,
    whose backslash is literal). A Python string can carry triple quotes; a shell `'...'` has no
    escapes and a `#` comments out only at a word's start."""
    masked, contents, i = list(line), [], 0
    while i < len(line):
        c = line[i]
        if c == "#" and (language == "python" or i == 0 or line[i - 1] in " \t;|&()<>"):
            break
        if c not in "'\"":
            i += 1
            continue
        word = i
        while word > 0 and line[word - 1] in "rRbBfFuU":
            word -= 1
        quote = c * 3 if language == "python" and line.startswith(c * 3, i) else c
        end = i + len(quote)
        while end < len(line) and not line.startswith(quote, end):
            end += 2 if line[end] == "\\" and (language == "python" or c == '"') else 1
        contents.append(
            (line[i + len(quote):end], language == "python" and "r" in line[word:i].lower())
        )
        masked[i + len(quote):end] = " " * (end - i - len(quote))
        i = end + len(quote)
    return "".join(masked[:i]), contents


def string_parts(content: str, chains: bool, raw: bool) -> int:
    """The parts inside one string: the alternatives of each `(...)` group holding a `|`
    at the group's own level (`(a|b)` is 2, `(x (a|b) |y)` is 4); when `chains`, the
    operands of an `&&`/`||` chain outside the groups; and, in a raw string holding a
    top-level `|`, the non-empty pieces between `|`s outside the groups (`r"a|b"` is 2,
    `r"|x"` is 1). A `\\` escapes the next character and a `[...]` class's inside is
    skipped, so neither shapes a pattern's count."""
    count, ops, levels, tops = 0, 0, [], []
    i = 0
    while i < len(content):
        c = content[i]
        if c == "\\":
            i += 1
        elif c == "[":
            while i < len(content) and content[i] != "]":
                i += 2 if content[i] == "\\" else 1
        elif c == "(":
            levels.append(0)
        elif c == ")" and levels:
            opened = levels.pop()
            count += opened + 1 if opened else 0
        elif c == "|" and levels:
            levels[-1] += 1
        elif raw and c == "|":
            tops.append(i)
        elif chains and not levels and c in "&|" and content[i:i + 2] == c * 2:
            ops += 1
            i += 1
        i += 1
    if raw and tops:
        pieces = [
            content[a:b].strip()
            for a, b in zip([0] + [t + 1 for t in tops], tops + [len(content)])
        ]
        count += sum(bool(p) for p in pieces)
    if ops:
        count += ops + 1
    return count


def dollar_commands(code: str) -> int:
    """The commands joined by `;` inside each `$(...)` of a `masked_code` shell line,
    summed: `$(x; y)` is 2, a `$(...)` of one command is none."""
    count, start = 0, 0
    while (start := code.find("$(", start)) >= 0:
        depth, commands, content = 1, 0, False
        i = start + 2
        while i < len(code) and depth:
            c = code[i]
            if c == "(":
                depth += 1
            elif c == ")":
                depth -= 1
            elif depth == 1 and c == ";":
                commands += content
                content = False
            elif depth == 1 and not c.isspace():
                content = True
            i += 1
        commands += content
        count += commands if commands > 1 else 0
        start += 2
    return count


def shell_arm(code: str) -> int:
    """The patterns of the `case` arm a shell `code` line ends in (`a|b)` is 2), 0 when it
    ends otherwise or its last `)` closes a `(` of its own. `code` has its strings blanked
    and its comment cut (`masked_code`)."""
    stripped = code.strip()
    if not stripped.endswith(")"):
        return 0
    depth = 0
    for c in stripped[:-1]:
        depth += (c == "(") - (c == ")")
        if depth < 0:
            return 0
    return stripped[:-1].count("|") + 1 if depth == 0 else 0


def parts(line: str, language: str) -> int:
    """The parts of `line` a wrong version drops one of, 0 when it has none: inside a
    string, the alternatives of each `(...)` group holding a `|` at the group's own level,
    and in a raw string the non-empty pieces between `|`s outside the groups; the operands
    of each `and`/`or` chain in Python code, or of each `&&`/`||` chain (a Python
    string's, a shell line's outside its quotes), a `,` or `;` outside a string ending
    one chain and starting another; in shell, the patterns of a `case` arm and the
    commands of a `$(...)` joined by `;`."""
    code, contents = masked_code(line, language)
    count = sum(
        string_parts(c, language == "python", raw) for c, raw in contents
    )
    for piece in re.split(r"[,;]", code):
        ops = len(OPERAND[language].findall(piece))
        count += ops + 1 if ops else 0
    if language == "shell":
        count += dollar_commands(code)
        arm = shell_arm(code)
        count += arm if arm > 1 else 0
    return count


def multiline_string_rows(path: Path, name: str) -> set[int]:
    """The line numbers inside each multi-line string of the Python file `path`, from
    `tokenize`: a `STRING` token's rows after its first through its last, and the same
    across an f-string's `FSTRING_START`/`FSTRING_END` span. Those lines hold prose, not
    code, so a diff line there is owed nothing. A file `tokenize` cannot read fails
    loudly with its name: a `--cover` over a broken file proves nothing."""
    try:
        tokens = tokenize.generate_tokens(
            io.StringIO(path.read_text(encoding="utf-8")).readline
        )
        rows, fstring = set(), []
        fstring_start = getattr(tokenize, "FSTRING_START", -1)
        fstring_end = getattr(tokenize, "FSTRING_END", -1)
        for token in tokens:
            if token.type == tokenize.STRING and token.end[0] > token.start[0]:
                rows.update(range(token.start[0] + 1, token.end[0] + 1))
            elif token.type == fstring_start:
                fstring.append(token.start[0])
            elif token.type == fstring_end:
                started = fstring.pop()
                if token.end[0] > started:
                    rows.update(range(started + 1, token.end[0] + 1))
        return rows
    except (tokenize.TokenError, SyntaxError) as error:
        raise SystemExit(f"perturb_check: {name}: cannot read Python: {error}") from error


def added_owed_lines(root: Path, base: str) -> list[tuple[str, int, str, int]]:
    """The added lines a wrong version is owed for, comments and lines inside multi-line
    Python strings (`multiline_string_rows`) apart, of `git diff <base>` in `root`'s tree,
    in its Python and shell files other than tests: (path, line number, the line stripped,
    the wrong versions it is owed), in the diff's order. A line holding parts is owed one
    wrong version per part `parts` counts, and a line that only opens a branch or a way
    out (`BRANCH` for its language, read on the masked line; a `case` arm in shell) is
    owed one.
    A file the index does not hold is not in the diff, so `cover` refuses on one, unless
    it is ignored, a test or a list given, rather than leave it unread."""
    diff = subprocess.run(
        ["git", "diff", "-U0", "--no-color", base, "--", "*.py", "*.sh"], cwd=root,
        capture_output=True, text=True, encoding="utf-8", check=True,
    ).stdout
    found, path, language, number, skip = [], None, "python", 0, set()
    for line in diff.splitlines():
        if line.startswith("+++ "):
            name = line[4:].removeprefix("b/")
            language = "shell" if name.endswith(".sh") else "python"
            path = None if name.endswith(("_test.py", "_test.sh")) else name
            skip = set()
            if path is not None and language == "python" and name != "/dev/null":
                skip = multiline_string_rows(root / name, name)
        elif line.startswith("@@ "):
            number = int(re.match(r"@@ -\S+ \+(\d+)", line).group(1))
        elif line.startswith("+") and path is not None:
            text = line[1:]
            if not text.lstrip().startswith("#") and number not in skip:
                code = masked_code(text, language)[0]
                count = parts(text, language)
                arm = language == "shell" and shell_arm(code) > 0
                if count > 0 or arm or BRANCH[language].search(code):
                    found.append((path, number, text.strip(), max(1, count)))
            number += 1
    return found


def cover(base: str, lists: list[str]) -> int:
    """Print each line `added_owed_lines` finds, against `base` in the first list's `ROOT`,
    that fewer perturbations of `lists` span than it has parts (a perturbation spans the
    lines of its old text, where it occurs once, that its new text changes: a replaced or
    deleted old line, and the old line an insertion precedes; each perturbation counts
    once), and that no list's `UNCOVERED` (tuples of file, the line stripped, the reason
    no wrong version is owed) exempts. The span, not the text: a
    line such as `continue` or `else:` recurs, and another one's perturbation proves
    nothing of it. For the same reason an exemption is one line's: each entry exempts the
    first line with its file and text left uncovered and no earlier entry took. Then prints
    each text `unruled_texts` finds. Returns 1 when a line or a text is left, else 0."""
    specs = [runpy.run_path(path) for path in lists]
    root = Path(specs[0]["ROOT"])
    if any(Path(spec["ROOT"]) != root for spec in specs):
        raise SystemExit("perturb_check: --cover reads one tree: the lists name different ROOTs")
    given = {Path(path).resolve() for path in lists}
    untracked = [
        name
        for name in subprocess.run(
            ["git", "ls-files", "--others", "--exclude-standard", "--", "*.py", "*.sh"],
            cwd=root, capture_output=True, text=True, encoding="utf-8", check=True,
        ).stdout.splitlines()
        if not name.endswith(("_test.py", "_test.sh"))
        and (root / name).resolve() not in given
    ]
    if untracked:
        raise SystemExit(
            f"perturb_check: --cover reads git diff, which leaves out a new file git does not "
            f"track yet: {', '.join(untracked)}; mark each with git add -N <file> first"
        )
    spans: dict[str, list[set[int]]] = {}
    for spec in specs:
        for label, rel, old, new, _ in spec["PERTURBATIONS"]:
            text = (Path(spec["ROOT"]) / rel).read_text(encoding="utf-8")
            if text.count(old) != 1:
                raise SystemExit(f"perturb_check: {label}: the old text occurs {text.count(old)} times")
            first = text.count("\n", 0, text.index(old)) + 1
            old_lines = old.splitlines()
            changed = set()
            for tag, i1, i2, _, _ in difflib.SequenceMatcher(
                None, old_lines, new.splitlines(), autojunk=False
            ).get_opcodes():
                if tag == "equal":
                    continue
                if i1 < i2:
                    changed.update(range(i1, i2))
                else:
                    changed.add(min(i1, len(old_lines) - 1))
            spans.setdefault(Path(rel).as_posix(), []).append(
                {first + i for i in changed}
            )
    exempt = Counter(
        (Path(rel).as_posix(), text)
        for spec in specs for rel, text, reason in spec.get("UNCOVERED", []) if reason.strip()
    )
    left = []
    for path, number, text, count in added_owed_lines(root, base):
        spanned = sum(number in span for span in spans.get(path, []))
        if spanned >= count:
            continue
        if exempt[(path, text)] > 0:
            exempt[(path, text)] -= 1
            continue
        left.append((path, number, text, count, spanned))
    unruled = unruled_texts(root, specs)
    for path, number, text, count, spanned in left:
        if count == 1:
            print(f"{path}:{number}: no perturbation spans `{text}`")
        else:
            print(
                f"{path}:{number}: {spanned} of {count} parts spanned "
                f"by a wrong version: {text}"
            )
    if left:
        print(f"{len(left)} new line{'' if len(left) == 1 else 's'} short of wrong versions")
    else:
        print("every new line has its wrong versions")
    for name in unruled:
        print(f"{name}: a text the search finds, with no ruling in TEXTS")
    if unruled:
        print(f"{len(unruled)} text{'' if len(unruled) == 1 else 's'} found and not ruled")
    return 1 if left or unruled else 0


def unruled_texts(root: Path, specs: list[dict]) -> list[str]:
    """The tracked files of `root` that a fixed-string search for the lists' `TEXTS_GREP`
    words finds and no list's `TEXTS` rules: tuples of (a file, or a folder ending in `/`
    for every file under it, and the ruling: brought up to date, or why not). Refuses when
    no list gives a word: the texts that state a
    changed behaviour are found by a search of the whole repository, which leaves no trace
    unless its words and their rulings stand in the list."""
    words = [word for spec in specs for word in spec.get("TEXTS_GREP", [])]
    if not words:
        raise SystemExit(
            "perturb_check: --cover owes the texts that state the changed behaviour: give a "
            "list TEXTS_GREP, the words of a whole-repository search for them, and TEXTS, a "
            "(file or folder/, ruling) for each file the search finds"
        )
    ruled = [
        Path(rel).as_posix() + ("/" if rel.endswith("/") else "")
        for spec in specs for rel, ruling in spec.get("TEXTS", []) if ruling.strip()
    ]
    found = subprocess.run(
        ["git", "grep", "-l", "-z", "-F", *[arg for word in words for arg in ("-e", word)]],
        cwd=root, capture_output=True, text=True, encoding="utf-8",
    )
    if found.returncode > 1:
        raise SystemExit(f"perturb_check: the texts' search failed: {found.stderr.strip()}")
    return [
        name for name in found.stdout.split("\0")
        if name and not any(
            name == rel or rel.endswith("/") and name.startswith(rel) for rel in ruled
        )
    ]


def main(argv: list[str]) -> int:
    if len(argv) >= 4 and argv[1] == "--cover":
        return cover(argv[2], argv[3:])
    if len(argv) < 2 or argv[1].startswith("--"):
        raise SystemExit(
            "usage: perturb_check.py <list.py> [label...] | --cover <base> <list.py>..."
        )
    spec = runpy.run_path(argv[1])
    root = Path(spec["ROOT"])
    only = argv[2:]
    perturbations = [p for p in spec["PERTURBATIONS"] if not only or p[0] in only]
    if only and len(perturbations) != len(only):
        raise SystemExit(f"perturb_check: unknown labels among {only}")
    passing = set()
    for label, _, _, _, test in perturbations:
        if test not in passing:
            if run_test(spec["COMMAND"], root, test).returncode != 0:
                raise SystemExit(f"perturb_check: {label}: {test} fails before the perturbation")
            passing.add(test)
    green = 0
    for label, rel, old, new, test in perturbations:
        path = root / rel
        original = path.read_bytes()
        text = original.decode("utf-8")
        if text.count(old) != 1:
            raise SystemExit(f"perturb_check: {label}: the old text occurs {text.count(old)} times")
        write(path, text.replace(old, new).encode("utf-8"))
        try:
            run = run_test(spec["COMMAND"], root, test)
        finally:
            write(path, original)
        assert path.read_bytes() == original, f"{rel} was not restored"
        if only:
            print(run.stdout[-3000:], run.stderr[-3000:])
        caught = run.returncode != 0
        green += not caught
        errors = [line for line in run.stderr.splitlines() if "Error" in line]
        print(f"{'RED  ' if caught else 'GREEN'} {label}: {(errors or ['(no error line)'])[-1][:140]}",
              flush=True)
    print("every perturbation red" if not green else f"{green} perturbations stayed green")
    return 1 if green else 0


if __name__ == "__main__":
    sys.exit(main(sys.argv))
