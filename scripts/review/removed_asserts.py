"""The assertion lines a diff removes: `python scripts/review/removed_asserts.py <base> [<tree>]`.

Prints, in the diff's order, `<path>:<line>: <text>` for each removed line
whose stripped text reads as an assertion: Python's `assert` statement
(`assert x`, `assert(x)`); `self.fail(` or `AssertionError(` anywhere in
the line; a Rust assert macro anywhere (`assert!`, `assert_eq!`,
`debug_assert!`, `pretty_assertions::assert_eq!` and their kin); or an
`assert`-named call anywhere (unittest's `self.assertX(`, helpers like
`assert_refused(`, `run.assert_called_once()`, a chain's `.assert_refused(`),
unless the line defines one (`def assert_x(`, `pub fn assert_refused(`,
`pub(crate) fn assert_y(`). A comment line (`#` or `//`) never counts.
`<path>` is the file's old path (renames are followed) and `<line>`
its number at `<base>`, read from each hunk's `@@ -a` and counted on
through the hunk. A removed assertion whose line the diff also adds to
the same file, indentation and trailing text included, is still listed,
marked ` (an identical line is added in this file)`: the same line in
another test must not hide a deletion. The last
line is `1 assertion line removed` for one, `N assertion lines removed` for
several, or `no assertion line removed`.

`<tree>` (the current folder by default) is the working copy compared,
uncommitted edits included; untracked files remove nothing and are not read.
Only .py and .rs files are read. An assertion spread over several lines is
found by its first line that reads as one: when that line stays and only
later lines change, the change is not found.
"""

import io
import re
import subprocess
import sys

USAGE = "usage: removed_asserts.py <base> [<tree>]"
NOTE = " (an identical line is added in this file)"
HUNK = re.compile(r"@@ -(\d+)")
# A macro whose name holds `assert`, anywhere in the line:
# `assert_eq!(Comparison::from_keyword("=>"), None);`,
# `debug_assert!(width <= 32, "a bit run is at most 32 bits");`,
# `CheckError::Values { function, .. } => assert_eq!(function, "tier_values"),`.
RUST_ASSERT = re.compile(r"assert\w*!")
# A call whose name starts with `assert`, anywhere in the line:
# `assert_patches_parse(text, &mutants);`, `run.assert_called_once()`,
# `.assert_refused(2, &["--coverage", "invalid value"]);`. The lookbehind
# keeps a name holding `assert` further in (`is_assertion(`) out.
ASSERT_CALL = re.compile(r"(?<!\w)assert\w*\(")
# The line starts the definition of an `assert`-named function, `pub` or
# `pub(...)` allowed before the keyword: `def assert_page_committed(`,
# `pub fn assert_refused(`, `pub(crate) fn assert_wrote_and_kept(`. The
# `\A` anchors it, so a `search` cannot find a `fn ` inside a string; the
# name keeps a one-line test method's own assertion listed.
DEFINITION = re.compile(r"\A(?:pub(?:\([\w:]+\))?\s+)?(?:def|fn)\s+assert")


def is_assertion(text: str) -> bool:
    """`text`, a removed line stripped, reads as an assertion's first line:
    Python's `assert` statement (`assert x`, `assert(x)`), `self.fail(` or
    `AssertionError(` anywhere, a Rust assert macro anywhere, or an
    `assert`-named call anywhere, unless the line defines one. A comment
    line (`#`, `//`) is never one."""
    if text.startswith(("#", "//")):
        return False
    return (
        text.startswith("assert ")
        or "self.fail(" in text
        or "AssertionError(" in text
        or RUST_ASSERT.search(text) is not None
        or (ASSERT_CALL.search(text) is not None
            and DEFINITION.search(text) is None)
    )


def removed_assertions(diff: str) -> list[tuple[str, int, str, bool]]:
    """Each assertion line `diff` (a `-U0` diff) removes: (the file's old
    path, the line's number in the old file, the line stripped, whether the
    same line, indentation and trailing text included, is added in the
    same file), in the diff's order."""
    found, removed, added = [], [], set()
    path, number = "", 0
    for line in diff.splitlines():
        if line.startswith("--- "):
            found += [(path, line_number, stripped, raw in added)
                      for line_number, stripped, raw in removed]
            path, removed, added, number = line[4:].removeprefix("a/"), [], set(), 0
        elif line.startswith("+++ "):
            pass
        elif line.startswith("@@ "):
            number = int(HUNK.match(line).group(1))
        elif line.startswith("-"):
            text = line[1:].strip()
            if is_assertion(text):
                removed.append((number, text, line[1:]))
            number += 1
        elif line.startswith("+"):
            added.add(line[1:])
    found += [(path, line_number, stripped, raw in added)
              for line_number, stripped, raw in removed]
    return found


def main(argv: list[str]) -> int:
    # A removed line's text is printed whole, and Windows' cp1252 cannot
    # print every character one can hold; text mode would also write CRLF
    # line ends there. The isinstance guard leaves a test's StringIO alone.
    if isinstance(sys.stdout, io.TextIOWrapper):
        sys.stdout.reconfigure(encoding="utf-8", newline="\n")
    if len(argv) not in (2, 3):
        print(USAGE, file=sys.stderr)
        return 1
    tree = argv[2] if len(argv) == 3 else "."
    run = subprocess.run(
        ["git", "-C", tree, "diff", "-M", "-U0", "--no-color", "--no-ext-diff",
         argv[1], "--", "*.py", "*.rs"],
        capture_output=True, text=True, encoding="utf-8", errors="replace",
    )
    if run.returncode != 0:
        sys.stderr.write(run.stderr)
        return 1
    found = removed_assertions(run.stdout)
    for path, number, text, again in found:
        print(f"{path}:{number}: {text}{NOTE if again else ''}")
    if found:
        print(f"{len(found)} assertion line{'s' if len(found) != 1 else ''} removed")
    else:
        print("no assertion line removed")
    return 0


if __name__ == "__main__":
    sys.exit(main(sys.argv))
