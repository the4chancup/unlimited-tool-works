"""Moves a Rust file's inline test module into a file of its own, as a pure move
(`CONTRIBUTING.md` "Placement"):

    just move-tests-out <file.rs>... [--dry-run]

The `#[cfg(test)]\\nmod tests {` that ends each file becomes `#[cfg(test)]\\nmod tests;`, and
the module's body becomes `tests.rs` where Rust looks for it: beside a `mod.rs`,
in a folder named after any other file (`theme.rs` gives `theme/tests.rs`). The body keeps its
indentation, but for its first line's, and one `just cargo fmt --all` removes the rest.

It refuses, writing nothing, a file whose test module does not open once and close at its
end, or whose `tests.rs` exists. Every file is checked before any is written, and each write
goes through a sibling temp file and `os.replace`, in UTF-8 with LF line ends.
"""

import os
import sys
from pathlib import Path

OPEN = "#[cfg(test)]\nmod tests {\n"


def target(source: Path) -> Path:
    """Where Rust looks for `source`'s `mod tests;`."""
    if source.name == "mod.rs":
        return source.with_name("tests.rs")
    return source.with_suffix("") / "tests.rs"


def plan(source: Path) -> tuple[str, str]:
    """`source`'s new text and its tests' body; exits naming the file when the move is not
    a pure one."""
    # Bytes decoded, not `read_text`, which would turn CR LF into LF: the move keeps every byte.
    text = source.read_bytes().decode("utf-8")
    if text.count(OPEN) != 1:
        sys.exit(f"{source}: `#[cfg(test)] mod tests {{` occurs {text.count(OPEN)} times, not once")
    if target(source).exists():
        sys.exit(f"{target(source)} exists already")
    head, body = text.split(OPEN)
    body = body.removesuffix("}\n")
    # The module's closing brace is the one line it holds starting with `}`: left in the body,
    # it closed the module before the file's end.
    if any(line.startswith("}") for line in body.split("\n")):
        sys.exit(f"{source}: the test module does not end the file")
    # The first line's indent goes too: rustfmt's first pass turns it into a blank line, which
    # only a second pass removes.
    return head + "#[cfg(test)]\nmod tests;\n", body.lstrip()


def write(path: Path, text: str) -> None:
    temp = path.with_name(path.name + ".move.tmp")
    temp.write_text(text, encoding="utf-8", newline="\n")
    os.replace(temp, path)


def main(argv: list[str]) -> int:
    dry = "--dry-run" in argv
    files = [Path(arg) for arg in argv if arg != "--dry-run"]
    if not files or any(arg.startswith("-") and arg != "--dry-run" for arg in argv):
        sys.exit("usage: move_tests_out.py <file.rs>... [--dry-run]")
    planned = [(source, *plan(source)) for source in files]
    for source, _, body in planned:
        print(f"{source}: {len(body.splitlines())} lines to {target(source)}")
    if dry:
        return 0
    for source, new_source, body in planned:
        target(source).parent.mkdir(exist_ok=True)
        write(target(source), body)
        write(source, new_source)
    print("moved; now `just cargo fmt --all`")
    return 0


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
