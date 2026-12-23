"""Remove the build folder `target/` of merged, clean sidekick worktrees (`sk_*`, and those
reused under another name, `REUSED`) and the lead's
look worktrees (`look_*`, a release build for a look), all regenerable, and of a hand-given
build's worktree (`vgl27`).

    python scripts/builds/clear_targets.py [--dry-run] NAME...     NAME = a folder under 4cc-studio-temp, e.g. sk_nocup

`--dry-run` runs every check and prints what it would remove, removing nothing; run it first.
A misspelled option stops the script rather than read as a NAME.

Each NAME is checked first: its worktree's HEAD is in main, pes14 or a hand-given build's
branch, its tree is clean, no running process has an exe under its target, and none works in
the worktree (a sidekick that has not edited yet). Everything in
`<temp>/<NAME>/target` is removed but `dist/`, which holds packed archives: a hand-given
build's go to its user with their SHA-256, which a new pack need not match. A NAME that
fails a check is skipped with one line saying why (the exit code is then 1), and the others
are still cleared.
"""
import argparse
import os
import shutil
import stat
import subprocess
import sys
from pathlib import Path

import psutil

REPO = Path(__file__).resolve().parents[2]
TEMP = REPO.parent / (REPO.name + "-temp")
NEVER = {"gate", "pes14", "release_003dev1"}
# Hand-given builds' worktrees, each on the branch of its name.
HAND_BUILDS = {"vgl27"}
# Worktrees reused for one branch after another, under the first one's name.
REUSED = {"grid9", "testsel"}


def git(*args, cwd):
    return subprocess.run(["git", *args], check=False, cwd=cwd, capture_output=True, text=True)


def merged(head):
    return any(
        git("merge-base", "--is-ancestor", head, branch, cwd=REPO).returncode == 0
        for branch in ("main", "pes14", *HAND_BUILDS)
    )


def writable(func, path, _exc):
    os.chmod(path, stat.S_IWRITE)
    func(path)


parser = argparse.ArgumentParser(allow_abbrev=False)
parser.add_argument("--dry-run", action="store_true")
parser.add_argument("names", nargs="+", metavar="NAME")
args = parser.parse_args()
names = args.names
targets = []
refused = []
for name in names:
    assert name not in NEVER and "/" not in name and "\\" not in name, name
    assert name.startswith(("sk_", "look_")) or name in HAND_BUILDS | REUSED, name
    tree = TEMP / name
    target = tree / "target"
    if not target.exists():
        print("already clear", target)
        continue
    assert target.is_dir(), f"{target} is no folder"
    assert target.resolve().parent == tree.resolve() and tree.resolve().parent == TEMP.resolve()
    head = git("rev-parse", "HEAD", cwd=tree).stdout.strip()
    if not (head and merged(head)):
        refused.append(f"{name}: HEAD {head} is in neither main nor pes14")
        continue
    dirty = git("status", "--short", cwd=tree).stdout.splitlines()
    if dirty:
        refused.append(f"{name}: {len(dirty)} uncommitted changes (git status --short)")
        continue
    targets.append(target)

def working_in(tree: Path) -> list[int]:
    """The pids of the processes whose working directory is `tree` or a folder under it: a
    sidekick at work there (its agent, its shells, its cargo), whose tree can still be clean
    and on a merged commit before its first edit. A process whose working directory cannot be
    read (another user's, or gone) is not one of ours."""
    prefix = str(tree.resolve()).lower()
    pids = []
    for proc in psutil.process_iter(["pid"]):
        try:
            cwd = proc.cwd().lower()
        except (psutil.AccessDenied, psutil.NoSuchProcess, psutil.ZombieProcess):
            continue
        if cwd == prefix or cwd.startswith(prefix + os.sep):
            pids.append(proc.info["pid"])
    return pids


for target in list(targets):
    prefix = str(target.resolve()).lower()
    running = [
        proc.info["pid"]
        for proc in psutil.process_iter(["exe", "pid"])
        if prefix in (proc.info["exe"] or "").lower()
    ]
    if running:
        refused.append(f"{target.parent.name}: processes {running} run from its target")
        targets.remove(target)
        continue
    working = working_in(target.parent)
    if working:
        refused.append(f"{target.parent.name}: processes {working} work in it")
        targets.remove(target)

for target in targets:
    if args.dry_run:
        print("would remove", target, "(dist/ kept)" if (target / "dist").exists() else "")
        continue
    for entry in target.iterdir():
        if entry.name == "dist":
            continue
        if entry.is_dir():
            shutil.rmtree(entry, onerror=writable)
        else:
            entry.unlink()
    print("removed", target, "(dist/ kept)" if (target / "dist").exists() else "")
for reason in refused:
    print("skipped", reason)
sys.exit(1 if refused else 0)
