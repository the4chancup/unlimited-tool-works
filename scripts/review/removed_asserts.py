"""The assertion lines a diff removes: `python scripts/review/removed_asserts.py <base> [<tree>]`.

Prints, in the diff's order, `<path>:<line>: <text>` for each removed line
whose stripped text reads as an assertion: unittest's `self.assert` and
`self.fail(`, Python's `assert ` and `assert(`, and Rust's assert macros
(`assert!`, `pretty_assertions::assert_eq!` and their kin), a leading `with `
dropped first. `<path>` is the file's old path (renames are followed) and
`<line>` its number at `<base>`, read from each hunk's `@@ -a` and counted on
through the hunk. A removed assertion whose text the diff also adds to the
same file is still listed, marked ` (an identical line is added in this
file)`: the same text in another test must not hide a deletion. The last
line is `N assertion lines removed`, or `no assertion line removed`.

`<tree>` (the current folder by default) is the working copy compared,
uncommitted edits included; untracked files remove nothing and are not read.
Only .py and .rs files are read. An assertion spread over several lines is
found by its first: a kept first line whose later lines changed is not found.
"""

import re
import subprocess
import sys

USAGE = "usage: removed_asserts.py <base> [<tree>]"
NOTE = " (an identical line is added in this file)"
HUNK = re.compile(r"@@ -(\d+)")
# A macro name or `path::to::macro` whose name holds `assert` before the `!`:
# `assert!`, `assert_eq!`, `debug_assert!`, `pretty_assertions::assert_eq!`.
RUST_ASSERT = re.compile(r"^[\w:]*assert\w*!")


def is_assertion(text: str) -> bool:
    """`text`, a removed line stripped, reads as an assertion's first line:
    unittest's `self.assert` and `self.fail(`, Python's `assert`, or a Rust
    assert macro, a leading `with ` (`assertRaises`, `assertWarns`) dropped."""
    text = text.removeprefix("with ")
    return (
        text.startswith(("self.assert", "self.fail(", "assert ", "assert("))
        or RUST_ASSERT.match(text) is not None
    )


def removed_assertions(diff: str) -> list[tuple[str, int, str, bool]]:
    """Each assertion line `diff` (a `-U0` diff) removes: (the file's old
    path, the line's number in the old file, the line stripped, whether the
    same stripped text is added in the same file), in the diff's order."""
    found, removed, added = [], [], set()
    path, number = "", 0
    for line in diff.splitlines():
        if line.startswith("--- "):
            found += [(path, n, t, t in added) for n, t in removed]
            path, removed, added, number = line[4:].removeprefix("a/"), [], set(), 0
        elif line.startswith("+++ "):
            pass
        elif line.startswith("@@ "):
            number = int(HUNK.match(line).group(1))
        elif line.startswith("-"):
            text = line[1:].strip()
            if is_assertion(text):
                removed.append((number, text))
            number += 1
        elif line.startswith("+"):
            added.add(line[1:].strip())
    found += [(path, n, t, t in added) for n, t in removed]
    return found


def main(argv: list[str]) -> int:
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
