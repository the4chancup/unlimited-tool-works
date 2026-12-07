"""Fails while the drafts' copy of the help (`docs/prototypes/help.js`) differs from the build's.

    python scripts/gates/draft_help.py

Runs the `studio` test that compares the two (`just cargo test -p studio --bin utw draft_help`),
never letting it write the file, so a difference fails and is printed. `scripts/commit.py` runs
it for a commit that changes a tool's message catalog without `help.js`: a catalog row's text
is in that file, and a tool's own tests never run the `studio` test, so a row changed without
`just draft-help` reached main and would have failed the next checkpoint.

The test exists on Windows alone: the drafts show the Windows build's help, which names the
program `UTW` where other platforms' builds write `utw`. A run in which no test ran fails on
Windows, since a filter matching nothing would otherwise pass in silence; elsewhere it passes
and says that nothing was compared.
"""

import os
import re
import subprocess
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
# The variable that makes the test write the file instead of comparing it (`just draft-help`).
WRITE = "UTW_WRITE_DRAFT_HELP"
COMMAND = ["just", "cargo", "test", "-p", "studio", "--bin", "utw", "draft_help"]
# cargo's summary of a run in which at least one test passed.
RAN = re.compile(r"^test result: ok\. [1-9]\d* passed", re.MULTILINE)


def main() -> int:
    env = {name: value for name, value in os.environ.items() if name != WRITE}
    run = subprocess.run(COMMAND, cwd=ROOT, env=env, capture_output=True, text=True,
                         encoding="utf-8", errors="replace")
    print(run.stdout + run.stderr, end="")
    if run.returncode != 0:
        return run.returncode
    if RAN.search(run.stdout):
        return 0
    if sys.platform == "win32":
        print("draft_help: no test ran: the filter matched no `studio` test")
        return 1
    print("draft_help: not compared: the test runs on Windows only")
    return 0


if __name__ == "__main__":
    sys.exit(main())
