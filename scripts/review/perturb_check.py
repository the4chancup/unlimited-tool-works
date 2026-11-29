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
other than a test that a wrong version could shorten (one that opens a branch or a way out,
or that holds counted parts) while fewer perturbations span it than the wrong versions it is
owed (a perturbation spans the lines of its old text that its new text changes), exiting 1
when there is one. A Python file's owed lines come from its syntax tree and one `tokenize`
pass; a shell file's from its lines. It refuses on a Python or shell file the index does not
hold — `git diff` shows nothing of one — naming `git add -N <file>` as the fix. An ignored
file and a test file do not count; the lists given are not refused as untracked files. A list
may name lines owed no wrong version in `UNCOVERED`, tuples of (file, the line stripped, the
reason): each entry exempts one such line, so a text added twice needs two. A list that held
only the wrong versions its writer thought of left new branches that no test fails without.

`--cover` also owes the texts that state the changed behaviour (`unruled_texts`): some list
gives `TEXTS_GREP`, the words of a search of the whole repository, and `TEXTS`, a ruling for
each tracked file the search finds, or it refuses; each file found and not ruled is listed,
and exits 1."""

import ast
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

# A line that opens a branch or a way out is owed one wrong version, whatever parts it
# also holds. Python's forms are read on its syntax tree and tokens: an `if` or `elif`
# (`If`), `while`, `except`, `match` and each `case` (its pattern's row) open a branch,
# and so do a conditional expression (`a if c else b`), an `else` first on its line
# and a comprehension's `if`; `continue`, `break`, `raise`, a `sys.exit(...)` or
# `exit(...)` call statement and a `return` an `if`, `for`, `while`, `try`, `except`
# or `case` holds inside its innermost function open a way out. Shell's are read on
# the masked line (a `#` comment or a string's text holds none): `if`, `elif`,
# `case`, `else`, `break`, `continue` and `exit` at a command's start — the line's
# own or after `;` or `{`. A line's own `&&`/`||` is a chain, counted by its parts,
# not a form here.
BRANCH = re.compile(r"(?:^|[;{])\s*(?:if|elif|case|else|break|continue|exit)\b")

# The statement kinds that make a `return` inside them an early return, a way out: an
# `if`, `for` or `async for`, `while`, `try` or `try*` (its `except` bodies too) or
# `case` between it and its innermost function. A function's own last `return` is
# owed nothing.
HOLDERS = (
    ast.If, ast.For, ast.AsyncFor, ast.While, ast.Try, ast.TryStar, ast.match_case,
)
# The node kinds that open a branch on their own row. An `elif` is a nested `If`; each
# `case` is read on its pattern's row; `else` is a keyword token's.
BRANCHES = (ast.If, ast.While, ast.ExceptHandler, ast.Match, ast.IfExp)
# The node kinds that open a way out on their own row, wherever they stand.
WAYS_OUT = (ast.Continue, ast.Break, ast.Raise)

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


def masked_code(line: str) -> tuple[str, list[str]]:
    """A shell `line` with every string's content blanked and its `#` comment cut,
    beside each string's content. A `'...'` has no escapes and a `#` comments out only
    at a word's start."""
    masked, contents, i = list(line), [], 0
    while i < len(line):
        c = line[i]
        if c == "#" and (i == 0 or line[i - 1] in " \t;|&()<>"):
            break
        if c not in "'\"":
            i += 1
            continue
        end = i + 1
        while end < len(line) and not line.startswith(c, end):
            end += 2 if line[end] == "\\" and c == '"' else 1
        contents.append(line[i + 1:end])
        masked[i + 1:end] = " " * (end - i - 1)
        i = end + 1
    return "".join(masked[:i]), contents


def pattern_parts(content: str, raw: bool) -> list[int]:
    """The places inside a string read as a pattern where each part stands, as char
    indexes: each `(...)` group holding a `|` at the group's own level owes one per
    alternative on its `(` (`(a|b)` is 2, `(x (a|b) |y)` is 4); a `raw` string holding
    a top-level `|` owes one per non-empty piece between `|`s, on the piece's first
    character (`r"a|b"` is 2, `r"|x"` is 1). A `\\` escapes the next character and a
    `[...]` class's inside is skipped, so neither shapes a pattern's count."""
    parts, levels, tops = [], [], []
    i = 0
    while i < len(content):
        c = content[i]
        if c == "\\":
            i += 1
        elif c == "[":
            while i < len(content) and content[i] != "]":
                i += 2 if content[i] == "\\" else 1
        elif c == "(":
            levels.append([i, 0])
        elif c == ")" and levels:
            opened, pipes = levels.pop()
            parts += [opened] * (pipes + 1) if pipes else []
        elif c == "|" and levels:
            levels[-1][1] += 1
        elif raw and c == "|":
            tops.append(i)
        i += 1
    if raw and tops:
        parts += [
            a for a, b in zip([0] + [t + 1 for t in tops], tops + [len(content)])
            if content[a:b].strip()
        ]
    return parts


def chain_parts(content: str) -> list[int]:
    """The places inside a command string where each `&&`/`||` operand stands, as char
    indexes: the content split on `;`, each piece of `n` operators owes one per
    operand holding a non-space character (the spans between them), on the operand's
    first non-space character, and a piece with none owes nothing."""
    parts, start = [], 0
    for piece in content.split(";"):
        ops = list(re.finditer(r"&&|\|\|", piece))
        bounds = [0] + [m.end() for m in ops]
        ends = [m.start() for m in ops] + [len(piece)]
        for a, b in zip(bounds, ends) if ops else []:
            span = piece[a:b]
            offset = next((i for i, c in enumerate(span) if not c.isspace()), None)
            if offset is not None:
                parts.append(start + a + offset)
        start += len(piece) + 1
    return parts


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


def shell_owed_lines(text: str) -> dict[int, int]:
    """Each line of a shell file's `text` owed wrong versions, to how many, as if every
    line were added: the larger of one, when it opens a branch or a way out (`BRANCH`,
    or a `case` arm), and its parts — a string's `(...)` groups' alternatives (no
    chains), the operands of a `&&`/`||` chain outside the strings (a `;` ends one
    chain and starts another, a comma does neither), a `case` arm's patterns and the
    commands of a `$(...)` joined by `;`. A line whose masked code ends in `&&` or
    `||` owes its own operands and lends its chain's last operand to the next line:
    that one counts it only when it holds no chain of its own (a chain's first
    operand is the carried one), so its chain count is `len(chain) or carry`."""
    owed, carry = {}, 0
    for number, line in enumerate(text.splitlines(), 1):
        code, contents = masked_code(line)
        count = (len(chain_parts(code)) or carry) + dollar_commands(code)
        count += sum(len(pattern_parts(c, False)) for c in contents)
        arm = shell_arm(code)
        count += arm if arm > 1 else 0
        carry = 1 if code.rstrip().endswith(("&&", "||")) else 0
        if count or arm > 0 or BRANCH.search(code):
            owed[number] = max(1, count)
    return owed


def blank_fields(content: str) -> str:
    """An f-string's content with each `{...}` replacement field blanked to one space,
    a `{{` or `}}` reading as a literal brace. Before Python 3.12 an f-string is one
    `STRING` token, so its fields are blanked by hand; from 3.12 on, its
    `FSTRING_MIDDLE` tokens leave them out."""
    out, i = [], 0
    while i < len(content):
        c = content[i]
        if c == "{":
            if content[i + 1:i + 2] == "{":
                out.append("{")
                i += 2
            else:
                end = content.find("}", i + 1)
                out.append(" ")
                i = len(content) if end < 0 else end + 1
        elif c == "}" and content[i + 1:i + 2] == "}":
            out.append("}")
            i += 2
        else:
            out.append(c)
            i += 1
    return "".join(out)


def string_content(token) -> tuple[str, str]:
    """A `STRING` or `FSTRING_START` token's (prefix, content): the letters before its
    quote, and the text between its quotes (an `FSTRING_START`'s end quote is not in
    the token, so its content is empty)."""
    text, i = token.string, 0
    while text[i] not in "'\"":
        i += 1
    quote = text[i] * 3 if text.startswith(text[i] * 3, i) else text[i]
    return text[:i], text[i + len(quote):-len(quote)]


def fstring_middles(tokens: list, start: int) -> tuple[list[str], int]:
    """The `FSTRING_MIDDLE` texts of the f-string `tokens[start]` (an `FSTRING_START`)
    opens, beside the index of its `FSTRING_END`: the literal text, a `{{` or `}}`
    held resolved inside a middle, the fields' tokens left out — they are code, read
    by the tree."""
    middles, depth, i = [], 0, start + 1
    fstring_middle = getattr(tokenize, "FSTRING_MIDDLE", -1)
    fstring_end = getattr(tokenize, "FSTRING_END", -1)
    while tokens[i].type != fstring_end or depth:
        token = tokens[i]
        if token.type == tokenize.OP:
            depth += (token.string == "{") - (token.string == "}")
        elif depth == 0 and token.type == fstring_middle:
            middles.append(token.string)
        i += 1
    return middles, i


def leaves(node: ast.BoolOp) -> "list[ast.expr]":
    """The leaf operands of an `and`/`or` chain, its nested `BoolOp` operands
    flattened: `a and (b or c)` is `a`, `b`, `c`."""
    return [
        leaf
        for value in node.values
        for leaf in (leaves(value) if isinstance(value, ast.BoolOp) else [value])
    ]


def visit(node: ast.AST, held: bool, parts: Counter, opens: set) -> None:
    """Walk `node`'s subtree: each outermost `BoolOp` owes one on each of its leaf
    operands' rows; `BRANCHES` nodes, each `match_case` (its pattern's row), `WAYS_OUT`
    nodes, an early `Return` (`held`, reset at each innermost function) and a
    `sys.exit(...)` or `exit(...)` call statement each owe one on their row."""
    if isinstance(node, (ast.FunctionDef, ast.AsyncFunctionDef)):
        held = False
    if isinstance(node, HOLDERS):
        held = True
    if isinstance(node, ast.BoolOp):
        for leaf in leaves(node):
            parts[leaf.lineno] += 1
            visit(leaf, held, parts, opens)
        return
    if isinstance(node, BRANCHES):
        opens.add(node.lineno)
    elif isinstance(node, ast.match_case):
        opens.add(node.pattern.lineno)
    elif isinstance(node, ast.comprehension):
        for cond in node.ifs:
            opens.add(cond.lineno)
    elif isinstance(node, WAYS_OUT):
        opens.add(node.lineno)
    elif isinstance(node, ast.Return):
        if held:
            opens.add(node.lineno)
    elif isinstance(node, ast.Expr) and isinstance(node.value, ast.Call):
        func = node.value.func
        if (isinstance(func, ast.Name) and func.id == "exit"
                or isinstance(func, ast.Attribute) and func.attr == "exit"
                and isinstance(func.value, ast.Name) and func.value.id == "sys"):
            opens.add(node.lineno)
    for child in ast.iter_child_nodes(node):
        visit(child, held, parts, opens)


def python_owed_lines(text: str, name: str) -> dict[int, int]:
    """Each line of a Python file's `text` owed wrong versions, to how many, as if
    every line were added: the larger of one, when it opens a branch or a way out (the
    forms `BRANCH`'s comment lists), and its parts — the leaf operands of each
    outermost `and`/`or` chain, and the parts of each joined string (its raw
    fragments' pattern, its other fragments' `&&`/`||` chains), owed where each
    starts. A row a multi-line string covers is owed nothing, whatever node starts
    there. `name` names the file in a failure: a file that does not parse or
    tokenize fails loudly, a `--cover` over one proves nothing."""
    try:
        tree = ast.parse(text)
        tokens = list(tokenize.generate_tokens(io.StringIO(text).readline))
    except (tokenize.TokenError, SyntaxError) as error:
        raise SystemExit(f"perturb_check: {name}: cannot read Python: {error}") from error
    inside, events, first = set(), [], {}
    fstring_start = getattr(tokenize, "FSTRING_START", -1)
    skipped = (
        tokenize.ENCODING, tokenize.NL, tokenize.NEWLINE, tokenize.COMMENT,
        tokenize.INDENT, tokenize.DEDENT, tokenize.ENDMARKER,
    )
    i = 0
    while i < len(tokens):
        token = tokens[i]
        if token.type == tokenize.STRING:
            if token.end[0] > token.start[0]:
                inside.update(range(token.start[0], token.end[0] + 1))
            else:
                prefix, content = string_content(token)
                if "f" in prefix.lower():
                    content = blank_fields(content)
                events.append((i, i, (content, token.start[0],
                                      "r" in prefix.lower())))
        elif token.type == fstring_start:
            middles, end = fstring_middles(tokens, i)
            if tokens[end].end[0] > token.start[0]:
                inside.update(range(token.start[0], tokens[end].end[0] + 1))
            else:
                prefix, _ = string_content(token)
                events.append((i, end, (" ".join(middles), token.start[0],
                                        "r" in prefix.lower())))
            i = end
        elif token.type not in skipped:
            first.setdefault(token.start[0], token)
        i += 1
    parts, opens = Counter(), set()
    visit(tree, False, parts, opens)
    opens |= {
        row for row, token in first.items()
        if token.type == tokenize.NAME and token.string == "else"
    }
    runs, last = [], 0
    for start, end, frag in events:
        if runs and all(
            token.type in (tokenize.COMMENT, tokenize.NL)
            for token in tokens[last + 1:start]
        ):
            runs[-1].append(frag)
        else:
            runs.append([frag])
        last = end
    for run in runs:
        for raw, read in ((True, "pattern"), (False, "chain")):
            joined = "".join(content for content, row, r in run if r == raw)
            rows = [row for content, row, r in run if r == raw for _ in content]
            places = pattern_parts(joined, True) if raw else chain_parts(joined)
            for index in places:
                parts[rows[index]] += 1
    owed = dict(parts)
    for row in opens:
        owed[row] = max(owed.get(row, 0), 1)
    return {row: count for row, count in owed.items() if row not in inside}


def owed_lines(text: str, language: str, name: str) -> dict[int, int]:
    """The line numbers of the file `text` each owed wrong versions, to how many, as
    if every line were added (`shell_owed_lines` or `python_owed_lines`); `name`
    names the file in a failure."""
    if language == "shell":
        return shell_owed_lines(text)
    return python_owed_lines(text, name)


def added_owed_lines(root: Path, base: str) -> list[tuple[str, int, str, int]]:
    """The added lines a wrong version is owed for, comments apart, of `git diff
    <base>` in `root`'s tree, in its Python and shell files other than tests: (path,
    line number, the line stripped, the wrong versions it is owed), in the diff's
    order. Each changed file's owed lines come from `owed_lines`, read once per file;
    the printed text still comes from the diff line.
    A file the index does not hold is not in the diff, so `cover` refuses on one,
    unless it is ignored, a test or a list given, rather than leave it unread."""
    diff = subprocess.run(
        ["git", "diff", "-U0", "--no-color", base, "--", "*.py", "*.sh"], cwd=root,
        capture_output=True, text=True, encoding="utf-8", check=True,
    ).stdout
    found, path, language, number, owed = [], None, "python", 0, {}
    for line in diff.splitlines():
        if line.startswith("+++ "):
            name = line[4:].removeprefix("b/")
            language = "shell" if name.endswith(".sh") else "python"
            path = None if name.endswith(("_test.py", "_test.sh")) else name
            owed = {}
            if path is not None and name != "/dev/null":
                owed = owed_lines(
                    (root / name).read_text(encoding="utf-8"), language, name)
        elif line.startswith("@@ "):
            number = int(re.match(r"@@ -\S+ \+(\d+)", line).group(1))
        elif line.startswith("+") and path is not None:
            text = line[1:]
            if not text.lstrip().startswith("#") and number in owed:
                found.append((path, number, text.strip(), owed[number]))
            number += 1
    return found


def cover(base: str, lists: list[str]) -> int:
    """Print each line `added_owed_lines` finds, against `base` in the first list's `ROOT`,
    that fewer perturbations of `lists` span than the wrong versions it is owed (a
    perturbation spans the lines of its old text, where it occurs once, that its new
    text changes: a replaced or deleted old line, and the old line an insertion
    precedes; each perturbation counts once), and that no list's `UNCOVERED` (tuples
    of file, the line stripped, the reason no wrong version is owed) exempts. The span, not the text: a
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
