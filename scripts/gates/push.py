"""`just push [--before TIME]`: push main up to the last commit the pipeline passed whole.

A push sends the commit that both the checkpoint and the Linux gates passed (`pipeline.PASSED`,
moved only by `just pipeline`): a commit only the checkpoint passed can still fail on Linux,
which CI would then find after the push. The maintainer's yes to a push covers the commits
that exist when it is given, so `--before TIME` sends the newest of main's own commits, up to
that one, made before TIME (`2026-12-12 15:40`, as `git rev-list --before` reads it; a commit
merged from a branch is not main's own, and is sent with its merge).

It refuses a commit that is not in main's history, then fetches origin's main and refuses a push
that would not be a fast-forward (origin's main moved past what is sent). It prints each commit it sends
with its time, then pushes that commit, never the branch, so later commits stay here.
"""

import subprocess
import sys
from pathlib import Path

from pipeline import PASSED

ROOT = Path(__file__).resolve().parents[2]
REMOTE = "origin"
USAGE = "usage: push.py [--before TIME]"


def git(*args: str) -> subprocess.CompletedProcess[str]:
    return subprocess.run(["git", *args], cwd=ROOT, capture_output=True, text=True)


def out(*args: str) -> str:
    """`git args`'s output; a failed call stops the push with git's own message."""
    result = git(*args)
    if result.returncode != 0:
        sys.exit(f"`git {' '.join(args)}` failed: {result.stderr.strip()}")
    return result.stdout.strip()


def contains(newer: str, older: str) -> bool:
    """Whether `older` is in `newer`'s history (or is `newer`)."""
    return git("merge-base", "--is-ancestor", older, newer).returncode == 0


def main(argv: list[str]) -> int:
    match argv[1:]:
        case []:
            before = None
        case ["--before", time] if time:
            before = time
        case _:
            sys.exit(USAGE)
    passed = git("rev-parse", "--verify", "--quiet", PASSED).stdout.strip()
    if not passed:
        sys.exit(f"no commit has passed a whole pipeline run yet ({PASSED} is missing): run `just pipeline`")
    if not contains("refs/heads/main", passed):
        sys.exit(f"{passed[:8]}, the last commit the pipeline passed, is not in main's history")
    sha = passed
    if before:
        sha = out("rev-list", "-1", "--first-parent", f"--before={before}", passed)
        if not sha:
            sys.exit(f"no commit on main up to {passed[:8]} was made before {before}")
    out("fetch", "--quiet", REMOTE, "main")
    remote = out("rev-parse", f"{REMOTE}/main")
    if contains(remote, sha):
        print(f"nothing to push: {REMOTE}'s main already has {sha[:8]}")
        return 0
    if not contains(sha, remote):
        sys.exit(f"not a fast-forward: {REMOTE}'s main ({remote[:8]}) is not in {sha[:8]}'s history")
    log = out("log", "--format=%h %cd %s", "--date=format:%Y-%m-%d %H:%M", f"{remote}..{sha}")
    count = len(log.splitlines())
    print(f"pushing to {REMOTE}'s main, up to {sha[:8]}, {count} commit{'s' if count > 1 else ''}:\n{log}",
          flush=True)
    return subprocess.run(["git", "push", REMOTE, f"{sha}:refs/heads/main"], cwd=ROOT).returncode


if __name__ == "__main__":
    sys.exit(main(sys.argv))
