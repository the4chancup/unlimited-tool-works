"""The lead's checks of a sidekick's slice in its worktree, before the commit (RUNBOOK.md "Lead and
sidekick", "The lead's review, in this project"): the changed packages' tests, clippy and fmt, then
the gates that read text.

    python scripts/review/verify_slice.py WORKTREE PACKAGE...      (`just verify-slice`)

Every step runs even after one fails. Each prints its last lines and its exit code; the run ends
with a line naming the failed steps, and exits 1 when any failed. It writes nothing itself: the
steps build in the worktree's `target/`, each cargo step capped at four jobs.

The doc readers (`scripts/gates/doc_readers.py`) are not a step: they test only the paths they are
given, which `scripts/commit.py` passes them at the commit.
"""
import argparse
import os
import subprocess
import sys

TAIL = 8
# `acceptance` last: it would take the next name as its mode.
TEXT_GATES = ("line-endings", "doc-pointers", "changelog", "comment-refs", "colour-literals",
              "corner-radius", "wait-bounds", "draft-save-layout", "acceptance")


def steps(packages):
    flags = [arg for package in packages for arg in ("-p", package)]
    return [
        ("tests", ["cargo", "nextest", "run", *flags]),
        ("clippy", ["cargo", "clippy", *flags, "--all-targets", "--", "-D", "warnings"]),
        ("fmt", ["cargo", "fmt", *flags, "--", "--check"]),
        ("text gates", ["just", *TEXT_GATES]),
    ]


def run(worktree, packages, runner=subprocess.run):
    """Runs every step in `worktree`, printing each one's tail; returns the exit code."""
    env = {**os.environ, "CARGO_BUILD_JOBS": "4"}
    failed = []
    for name, command in steps(packages):
        print(f"== {name}", flush=True)
        result = runner(command, cwd=worktree, env=env, stdout=subprocess.PIPE,
                        stderr=subprocess.STDOUT, text=True, encoding="utf-8", errors="replace")
        for line in result.stdout.splitlines()[-TAIL:]:
            print(line)
        print(f"{name} exit {result.returncode}", flush=True)
        if result.returncode != 0:
            failed.append(name)
    print(f"failed: {', '.join(failed)}" if failed else "all steps passed")
    return 1 if failed else 0


def main(argv, runner=subprocess.run):
    parser = argparse.ArgumentParser(allow_abbrev=False)
    parser.add_argument("worktree")
    parser.add_argument("packages", nargs="+", metavar="PACKAGE")
    args = parser.parse_args(argv)
    if not os.path.isdir(args.worktree):
        parser.error(f"no such folder: {args.worktree}")
    # A log on Windows is opened in the locale's code page, which lacks nextest's box-drawing
    # characters.
    sys.stdout.reconfigure(encoding="utf-8", errors="replace")
    return run(args.worktree, args.packages, runner)


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
