"""Fails while the drafts' copy of the help (`docs/prototypes/help.js`) differs from the build's.

    python scripts/gates/draft_help.py

Runs the `studio` test that compares the two (`just cargo test -p studio --bin utw draft_help`),
never letting it write the file, so a difference fails and is printed. `scripts/commit.py` runs
it for a commit that changes a tool's message catalog without `help.js`: a catalog row's text
is in that file, and a tool's own tests never run the `studio` test, so a row changed without
`just draft-help` reached main and would have failed the next checkpoint.
"""

import os
import subprocess
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
# The variable that makes the test write the file instead of comparing it (`just draft-help`).
WRITE = "UTW_WRITE_DRAFT_HELP"


def main() -> int:
    env = {name: value for name, value in os.environ.items() if name != WRITE}
    command = ["just", "cargo", "test", "-p", "studio", "--bin", "utw", "draft_help"]
    return subprocess.run(command, cwd=ROOT, env=env).returncode


if __name__ == "__main__":
    sys.exit(main())
