"""Moves a Rust file's inline test module into a file of its own, as a pure move
(`CONTRIBUTING.md` "Placement"):

    just move-tests-out <file.rs>... [--dry-run]

When a file ends with its test module, `#[cfg(test)]` and `mod tests { ... }`, the module
becomes `mod tests;` and its body becomes the `tests.rs` Rust looks for: beside a crate root
(`lib.rs`, `main.rs`) or a `mod.rs`, in a folder named after any other file (`theme.rs` gives
`theme/tests.rs`). The body keeps its indentation, but for its leading whitespace, and one
`just cargo fmt --all` removes the rest.

It refuses, writing nothing:
- a file whose test module does not open once and close at its end;
- a file whose `tests.rs` exists;
- a file directly in `src/bin/` or in a package's `examples/`, `tests/` or `benches/`, which
  may be a crate root under another name: those are moved by hand;
- a file whose tests include another file by a relative path (`include_bytes!("..")`) when the
  move puts them in another folder, where that path would name another file.

Every file is checked before any is written, and each write goes through a sibling temp file
and `os.replace`, in UTF-8 with LF line ends.
"""

import os
import sys
from pathlib import Path

OPEN = "#[cfg(test)]\nmod tests {\n"
# The files whose `mod tests;` Rust looks for beside them: a crate root's, and a `mod.rs`'s.
BESIDE = ("lib.rs", "main.rs", "mod.rs")
# What a relative path given to it names depends on the folder of the file it stands in.
INCLUDES = ('include_bytes!("', 'include_str!("', 'include!("')


def target(source: Path) -> Path:
    """Where Rust looks for `source`'s `mod tests;`."""
    if source.name in BESIDE:
        return source.with_name("tests.rs")
    return source.with_suffix("") / "tests.rs"


def target_folder(source: Path) -> bool:
    """`source` stands where Cargo finds a crate's root by its folder: `src/bin/`, or a
    package's `examples/`, `tests/` or `benches/`."""
    folder = source.parent
    if folder.name == "bin" and folder.parent.name == "src":
        return True
    return folder.name in ("examples", "tests", "benches") and (folder.parent / "Cargo.toml").exists()


def plan(source: Path) -> tuple[str, str]:
    """`source`'s new text and its tests' body; exits naming the file when the move is not
    a pure one."""
    # Bytes decoded, not `read_text`, which would turn CR LF into LF: the move keeps every byte.
    text = source.read_bytes().decode("utf-8")
    if text.count(OPEN) != 1:
        sys.exit(f"{source}: `#[cfg(test)] mod tests {{` occurs {text.count(OPEN)} times, not once")
    if target_folder(source):
        sys.exit(f"{source}: a file in `{source.parent.name}/` may be a crate root: move it by hand")
    if target(source).exists():
        sys.exit(f"{target(source)} exists already")
    if not text.endswith("}\n"):
        sys.exit(f"{source}: the test module does not end the file")
    head, body = text.split(OPEN)
    body = body.removesuffix("}\n")
    # The module's closing brace is a lone `}` at column 0, as rustfmt leaves it: one left in
    # the body closed the module before the file's end. A longer line opening with `}` is
    # inside a string.
    if any(line == "}" for line in body.split("\n")):
        sys.exit(f"{source}: the test module does not end the file")
    if target(source).parent != source.parent and any(macro in body for macro in INCLUDES):
        sys.exit(f"{source}: its tests include a file by a path relative to it, which would name "
                 f"another file from {target(source).parent}")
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
