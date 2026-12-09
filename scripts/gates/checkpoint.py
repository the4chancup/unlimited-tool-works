"""`just checkpoint` and `just checkpoint-status`: the one command a checkpoint is.

A checkpoint (CONTRIBUTING.md "Testing and verification": the end of a review loop, a worklog
step's close, a merge, before a push is asked for) run by hand is several commands and a
hand-typed note of the last commit that passed: easy to skip or mistype, and a skipped one
lets a push go red on CI. Here it is one command, and the last
gated commit is a git ref the command moves itself, `refs/checkpoints/gated`, so nobody types
it and anything can ask how far HEAD has run past it.

`run` needs a clean tree (the ref names a commit, so what is gated must be one): it runs
`just gates-changed <gated>`, then `mutants_diff.py <mutated>` (skipped by `--no-mutants`),
and moves the ref to the commit it started on when the gates pass. `mutants_diff.py` runs its
mutants as mutation driver jobs, so it needs this PC's driver running. The mutation run has a
ref of its own, `refs/checkpoints/mutated`, moved only by a run whose mutants all ran: a run with
`--no-mutants` moves `gated` alone, so the next run's mutants still start from the last commit
whose mutants ran, and no commit is left out of every mutation run (166 commits were, at the
0.0.2 cut, when one ref served both). A head already gated but not mutated runs the mutants
alone. The tree must stay as it
was until they have: the gates read the working tree, so a commit or an edit made while they
run leaves the ref where it was. One made during the mutation run is fine, and is simply not
gated yet. Surviving mutants do not stop the ref: they are assertions nobody wrote, listed in
`mutants.diff/missed_all.txt` for triage. Mutants that went untested do: `mutants-diff`'s
other exit codes mean some mutants never ran, and those are in the `untested` list of each
job's `result.json` (`mutants.diff/<crate>/`).

`status` prints the gated commit, how many commits HEAD is past it (docs-only ones apart),
how many commits are not pushed, and what CI made of the pushed head. With
`--max-ungated N` it exits 1 when more than N commits that touch code are past the gate.
"""

import json
import os
import subprocess
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
REF = "refs/checkpoints/gated"
MUTATED = "refs/checkpoints/mutated"
# The `just mutants-diff` recipe's line, run directly: on Windows a recipe runs under PowerShell's
# `-Command`, which turns every nonzero exit into 1, so a run with survivors (2, 3) read as one
# with untested mutants and the refs never moved. It inherits the lowered priority of the
# `just checkpoint` it runs under.
MUTANTS_DIFF = [sys.executable, "scripts/mutation/mutants_diff.py"]


def git(*args: str) -> str:
    return subprocess.run(["git", *args], cwd=ROOT, capture_output=True, text=True, check=True).stdout.strip()


def docs_only(paths: list[str]) -> bool:
    """Whether a commit touching `paths` changes no code: every path is under `docs/` or is a
    root-level `.md` file. A commit touching nothing (a merge) is not docs-only: what it
    brings in is its parents' business, counted with them."""
    return bool(paths) and all(p.startswith("docs/") or ("/" not in p and p.endswith(".md")) for p in paths)


def ref(name: str, seed: str) -> str:
    """The commit `name` points at; exits naming how to seed it (`seed`, the commit it
    should hold) when the repository has none."""
    found = subprocess.run(["git", "rev-parse", "--verify", "--quiet", name], cwd=ROOT, capture_output=True, text=True)
    if found.returncode != 0:
        sys.exit(f"no {name}: seed it with {seed}, `git update-ref {name} <sha>`")
    return found.stdout.strip()


def gated() -> str:
    return ref(REF, "the last commit the checkpoint passed at")


def mutated() -> str:
    return ref(MUTATED, "the last commit whose mutation run tested every mutant")


def commits_past(base: str) -> tuple[int, int]:
    """The commits of `base..HEAD`: how many touch code, how many are docs-only."""
    code = docs = 0
    for sha in git("rev-list", "--no-merges", f"{base}..HEAD").split():
        paths = git("show", "--format=", "--name-only", sha).splitlines()
        if docs_only(paths):
            docs += 1
        else:
            code += 1
    return code, docs


def ci_of(sha: str) -> str:
    """What the CI workflow made of `sha`, in a few words; never an error: this is a status line."""
    try:
        listed = subprocess.run(
            ["gh", "run", "list", "--branch", "main", "--limit", "20", "--json", "headSha,status,conclusion,workflowName"],
            cwd=ROOT, capture_output=True, text=True, timeout=30,
        )
    except (OSError, subprocess.TimeoutExpired) as error:
        return f"unknown ({error})"
    if listed.returncode != 0:
        return f"unknown (gh: {listed.stderr.strip()[:80]})"
    for run in json.loads(listed.stdout):
        if run["workflowName"] == "CI" and run["headSha"] == sha:
            return run["conclusion"] or run["status"]
    return "no run found"


def status(max_ungated: int | None) -> int:
    base = gated()
    code, docs = commits_past(base)
    print(f"gated: {git('log', '-1', '--format=%h %s', '--abbrev=8', base)}")
    mutation_base = mutated()
    if mutation_base != base:
        print(f"mutated: {git('log', '-1', '--format=%h %s', '--abbrev=8', mutation_base)} (the next mutation run starts there)")
    print(f"past the gate: {code} commits touching code, {docs} docs-only")
    pushed = subprocess.run(["git", "rev-parse", "--verify", "--quiet", "origin/main"], cwd=ROOT, capture_output=True, text=True)
    if pushed.returncode == 0:
        sha = pushed.stdout.strip()
        print(f"not pushed: {git('rev-list', '--count', f'{sha}..HEAD')} commits; CI on the pushed {sha[:8]}: {ci_of(sha)}")
    if max_ungated is not None and code > max_ungated:
        print(f"CHECKPOINT DUE: {code} code commits past the gate (more than {max_ungated}); run `just checkpoint`")
        return 1
    return 0


def run(mutants: bool) -> int:
    if git("status", "--porcelain"):
        sys.exit("the tree is not clean: commit first, a checkpoint gates a commit")
    base = gated()
    mutation_base = mutated()
    # The commit the gates read, taken now: a commit made while they run is not gated by them.
    head = git("rev-parse", "HEAD")
    gates_due = base != head
    mutants_due = mutants and mutation_base != head
    if not gates_due and not mutants_due:
        print("HEAD is the gated commit already")
        return status(None)
    if gates_due:
        # The file a pipeline names for the mutation wait is not the gates': their script tests
        # call that wait too, and would end the pipeline's count as a build while the gates build.
        env = {k: v for k, v in os.environ.items() if k != "STUDIO_PIPELINE_WAITING"}
        gates = subprocess.run(["just", "gates-changed", base], cwd=ROOT, env=env)
        if gates.returncode != 0:
            print(f"the gates failed: {REF} stays at {base[:8]}")
            return gates.returncode
        # The gates read the working tree, not the commit: a tree that moved under them (a
        # commit, a merge, an edit) was not `head`'s, so their pass says nothing of it.
        if git("rev-parse", "HEAD") != head or git("status", "--porcelain"):
            print(f"the tree changed while the gates ran: {REF} stays at {base[:8]}; run the checkpoint again")
            return 1
        # Not "passed": a mutation run may still follow, and under `just pipeline` the Linux
        # gates too, so a pass read here would be claimed too early.
        print(f"the gates are through on {head[:8]}; whether the checkpoint passed is the pipeline's last line", flush=True)
    if mutants_due:
        diff = subprocess.run([*MUTANTS_DIFF, mutation_base], cwd=ROOT)
        # 0, 2 and 3 mean every mutant ran (missed, timed out, or caught). On
        # anything else mutants went untested, and gating these commits would
        # lose the measurement the run was for.
        if diff.returncode not in (0, 2, 3):
            print(f"mutants-diff ended with exit code {diff.returncode}")
            print(f"mutants went untested: {REF} stays at {base[:8]}, {MUTATED} at {mutation_base[:8]}")
            return diff.returncode
        print(f"mutants-diff ended with exit code {diff.returncode}; its survivors, if any, are in mutants.diff/missed_all.txt")
    if gates_due:
        git("update-ref", REF, head)
    if mutants_due:
        git("update-ref", MUTATED, head)
    return status(None)


def main(argv: list[str]) -> int:
    match argv[1:]:
        case ["status"]:
            return status(None)
        case ["status", "--max-ungated", limit] if limit.isdigit():
            return status(int(limit))
        case ["run"]:
            return run(mutants=True)
        case ["run", "--no-mutants"]:
            return run(mutants=False)
    sys.exit("usage: checkpoint.py status [--max-ungated N] | run [--no-mutants]")


if __name__ == "__main__":
    sys.exit(main(sys.argv))
