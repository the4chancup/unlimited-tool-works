"""The lead's checks of a sidekick's slice in its worktree, before the commit (RUNBOOK.md "Lead and
sidekick", "The lead's review, in this project"): the changed packages' tests and clippy, each
package on its own as `CONTRIBUTING.md` asks of a code commit, fmt over the workspace, then each
gate that reads text.

    python scripts/review/verify_slice.py WORKTREE PACKAGE... [--perturb LIST]      (`just verify-slice`)

`--perturb LIST` runs one step more, the last: the development cycle's `tend perturb_check` on LIST, the
slice's wrong versions, each of which has to fail its test.

It first stages the worktree's files (`git add -A`), as the lead does before touching a
sidekick's tree: the text gates read only tracked files, and a sidekick adds none. Every step
runs even after one fails. Each prints what libtest says of its failed tests and every `test result:`
line, then its last lines and its exit code (the wrong versions' step prints whole, a line for each); the run ends with a
line naming the failed steps, and exits 1 when any failed. The steps build in the worktree's own
target folder (an inherited `CARGO_TARGET_DIR` is dropped, since a folder shared with another
tree can serve its stale builds), each cargo step capped at four jobs.

The doc readers (`scripts/gates/doc_readers.py`) are not a step: they test only the paths they are
given, which the commit wrapper passes them at the commit.
"""
import argparse
import os
import shutil
import subprocess
import sys

TAIL = 8
WRONG_VERSIONS = "wrong versions"
# `acceptance` last, as the gates run.
TEXT_GATES = ("line-endings", "doc-pointers", "changelog", "comment-refs", "colour-literals",
              "corner-radius", "wait-bounds", "draft-save-layout", "acceptance")


def steps(packages, perturb=None):
    # `tend` is a `.cmd` on Windows, which starts only by its whole path.
    wrong = [(WRONG_VERSIONS, [shutil.which("tend") or "tend", "perturb_check", perturb])] if perturb else []
    return [
        ("stage", ["git", "add", "-A"]),
        *((f"tests {p}", ["cargo", "test", "-p", p, "--no-fail-fast"]) for p in packages),
        *((f"clippy {p}", ["cargo", "clippy", "-p", p, "--all-targets", "--", "-D", "warnings"])
          for p in packages),
        ("fmt", ["cargo", "fmt", "--all", "--", "--check"]),
        *((gate, ["just", gate]) for gate in TEXT_GATES),
        *wrong,
    ]


def run(worktree, packages, perturb=None, runner=subprocess.run):
    """Runs every step in `worktree`, printing each one's test results and tail; returns the exit code."""
    env = {**os.environ, "CARGO_BUILD_JOBS": "4"}
    env.pop("CARGO_TARGET_DIR", None)
    failed = []
    for name, command in steps(packages, perturb):
        print(f"== {name}", flush=True)
        result = runner(command, cwd=worktree, env=env, stdout=subprocess.PIPE,
                        stderr=subprocess.STDOUT, text=True, encoding="utf-8", errors="replace")
        lines = result.stdout.splitlines()
        tail = len(lines) if name == WRONG_VERSIONS else TAIL
        # `cargo test` prints each test binary's failures and result line, the unit tests' first:
        # above the tail, they would leave only the last binary's to read.
        failures = False
        for line in lines[:-tail]:
            result_line = line.startswith("test result:")
            failures = (failures or line == "failures:") and not result_line
            if failures or result_line:
                print(line)
        for line in lines[-tail:]:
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
    parser.add_argument("--perturb", metavar="LIST")
    args = parser.parse_args(argv)
    if not os.path.isdir(args.worktree):
        parser.error(f"no such folder: {args.worktree}")
    if args.perturb and not os.path.isfile(args.perturb):
        parser.error(f"no such list: {args.perturb}")
    # The steps run in the worktree, and the list is named from here.
    perturb = args.perturb and os.path.abspath(args.perturb)
    # A log on Windows is opened in the locale's code page, which lacks characters tools print
    # (nextest's box drawing crashed a run).
    sys.stdout.reconfigure(encoding="utf-8", errors="replace")
    return run(args.worktree, args.packages, perturb, runner)


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
