"""`just pipeline`: the checkpoint and the Linux gates on main's latest commit, run in a
worktree of their own, so main's tree stays free to work in while they run.

`just checkpoint` reads the working tree it is started in, which froze main for as long as
the gates ran (no commit, no merge, no edit), and the Linux gates after it made the wait
longer: work stood still after every slice. Here both run from the gate worktree
(`../4cc-studio-temp/gate`, or the folder `STUDIO_GATE_WORKTREE` names), detached at the
commit main's HEAD was on when this started, with that worktree's own `target/`. The ref
`refs/checkpoints/gated` is the repository's, shared by every worktree, so a pass moves it
as a checkpoint run in main does, and `just checkpoint-status` in main reads it. A run whose
checkpoint and Linux gates both pass also moves `PASSED`, the ref `just push` sends.

What it gates is a commit: work not committed in main is not part of the run, and commits
made while it runs wait for the next one. A failure is fixed by a commit on top, as one CI
finds is. One run at a time: a second would move the worktree under the first, so a marker
file under the worktree's `.tmp/` refuses it.

The Linux gates run in WSL (`just gates-wsl` on the commit gated); when WSL's VM will not
start, the run is refused before the checkpoint rather than after it. `--remote` runs them on the VPS
(`just gates-remote`) in its place: before the checkpoint, it waits for another remote gates
run to end, then refuses a remote it cannot reach, one where `just gates-remote` runs, or one
short of disk. A shard the mutation driver's VPS lane is running is no reason to refuse:
`just gates-remote` holds the lane and waits for the shard to end. They start beside the
checkpoint, not after it, so that their hold keeps the lane's queued shards waiting, the
checkpoint's own mutation jobs among them; their output comes in among the checkpoint's, each
line after `GATES_PREFIX`. The run waits for both, and fails when either does.
`--local` runs the Linux gates in neither place and leaves them owed, for when neither WSL
nor the VPS can take them. Its checkpoint still sends its mutation driver jobs to the VPS, and a job that
cannot be sent runs on this PC, its extra shards included. `--no-mutants` skips the
checkpoint's mutation run.
Start it detached and logged, as any long command (`RUNBOOK.md` "How the work runs").
"""

import os
import subprocess
import sys
import threading
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
sys.path.insert(0, str(ROOT / "scripts" / "mutation"))
sys.path.insert(0, str(ROOT / "scripts" / "release"))
import mutants  # noqa: E402 (found through the lines above)
from wsl_release import BUILD_USER, DISTRO  # noqa: E402

TEMP = ROOT.parent / "4cc-studio-temp"
GATE = Path(os.environ.get("STUDIO_GATE_WORKTREE") or TEMP / "gate")
MARKER = GATE / ".tmp" / "pipeline.running"
# Present while the run builds nothing more on this PC: a `--remote` or `--local` run, once its
# checkpoint's mutation run waits on the driver (`mutants_diff.py` creates it), and a remote
# run once its checkpoint ends, with only its VPS gates left. `launchcheck.py` then stops counting the run as a cargo job, by this name
# in the run's working folder: a run that only waits is not counted as a build at launch.
WAITING = ROOT / ".tmp" / "pipeline.waiting"
# Past this, a long-lived tree's `target/` is mostly caches and older builds.
TRIM_GB = 30
REMOTE_GATES = ["just", "gates-remote"]
# The last commit a run passed whole, the checkpoint and the Linux gates: what `just push`
# sends. `refs/checkpoints/gated` cannot say it, since the checkpoint moves that ref before
# the Linux gates have passed, and whatever their outcome.
PASSED = "refs/checkpoints/pipeline"
# Before each line the VPS's gates print, which comes in among the checkpoint's.
GATES_PREFIX = "linux gates | "


def git(where: Path, *args: str) -> str:
    return subprocess.run(["git", *args], cwd=where, capture_output=True, text=True, check=True).stdout.strip()


def start_remote_gates() -> tuple[subprocess.Popen, threading.Thread]:
    """`just gates-remote` started in the gate worktree, with the thread that prints each line
    of its output after `GATES_PREFIX`, so that the checkpoint's own output beside it stays
    readable."""
    process = subprocess.Popen(REMOTE_GATES, cwd=GATE, stdout=subprocess.PIPE,
                               stderr=subprocess.STDOUT)

    def relay() -> None:
        # Bytes in, bytes out: printed as text, a character the log's encoding lacks (cp1252
        # in a detached run's) would end this thread, and the gates would then hang on a
        # full pipe.
        for line in process.stdout:
            sys.stdout.buffer.write(GATES_PREFIX.encode() + line)
            sys.stdout.buffer.flush()

    thread = threading.Thread(target=relay)
    thread.start()
    return process, thread


def failure(step: list[str], code: int, head: str) -> int:
    """`code`, printed as `step`'s failure when it is not 0."""
    if code != 0:
        print(f"`{' '.join(step)}` failed on {head[:8]} (exit code {code})", flush=True)
    return code


def main(argv: list[str]) -> int:
    flags = argv[1:]
    local, remote = "--local" in flags, "--remote" in flags
    if (not set(flags) <= {"--no-mutants", "--local", "--remote"} or len(set(flags)) != len(flags)
            or local and remote):
        sys.exit("usage: pipeline.py [--no-mutants] [--local | --remote]")
    checkpoint = ["just", "checkpoint"] + (["--no-mutants"] if "--no-mutants" in flags else [])
    if not (GATE / ".git").exists():
        sys.exit(f"no gate worktree at {GATE}: create it once with `git worktree add --detach {GATE} HEAD`")
    if MARKER.exists():
        sys.exit(f"a pipeline run is going ({MARKER.read_text().strip()}); if none is, delete {MARKER}")
    if git(GATE, "status", "--porcelain"):
        sys.exit(f"the gate worktree is not clean: {GATE}")
    # The Linux gates fail on a VM that will not start, and refuse a remote that is busy or
    # short of disk, but only once they start, after the checkpoint in WSL and beside it on
    # the VPS: ask first.
    if not local and not remote:
        if subprocess.run(["wsl.exe", "-d", DISTRO, "-u", BUILD_USER, "--", "true"]).returncode != 0:
            sys.exit("WSL will not start (above); `just pipeline --remote` runs the Linux gates on the VPS")
    host = mutants.remote_host() if remote else None
    refusal = None
    if host:
        # `remote_refusal` empties the host's tmp folder, so it runs under the
        # remote lock, which keeps the gates from placing work there meanwhile.
        # A running shard of the driver's VPS lane is no reason to refuse
        # here: `just gates-remote` holds the lane and waits for the shard,
        # and refusing would stop nearly every run made while the driver
        # works.
        with mutants.run_lock(mutants.REMOTE_LOCK):
            refusal = mutants.remote_refusal(host, lane_shard=False)
    if refusal:
        sys.exit(f"the remote cannot take this run: {refusal}")
    head = git(ROOT, "rev-parse", "HEAD")
    MARKER.parent.mkdir(exist_ok=True)
    MARKER.write_text(f"{head[:8]}, pid {os.getpid()}\n", encoding="utf-8")
    WAITING.unlink(missing_ok=True)  # a killed run's
    try:
        # Main's and the gate's `target/` keep every older build and cache; past TRIM_GB they
        # go, and the current builds stay. A tree a build or test runs in is skipped.
        trees = ["main"] + ([GATE.name] if GATE.parent.resolve() == TEMP.resolve() else [])
        clear = [sys.executable, str(ROOT / "scripts" / "builds" / "clear_caches.py"), "--over", str(TRIM_GB)]
        subprocess.run([*clear, *trees], cwd=ROOT)
        git(GATE, "checkout", "-q", "--detach", head)
        print(f"gating {head[:8]} in {GATE}", flush=True)
        # Started after the checkpoint, the VPS's gates waited for every shard of its mutation
        # jobs; started beside it, their hold keeps the driver's VPS lane from starting those
        # shards or any other until they end (this PC's lane still takes them).
        gates = start_remote_gates() if remote else None
        # WSL's gates build here after the checkpoint, so only a run without them frees its slot.
        env = {**os.environ, "STUDIO_PIPELINE_WAITING": str(WAITING)} if remote or local else None
        code = failure(checkpoint, subprocess.run(checkpoint, cwd=GATE, env=env).returncode, head)
        if gates:
            WAITING.touch()  # only the VPS's gates are left, which build nothing here
            process, relay = gates
            relay.join()
            code = failure(REMOTE_GATES, process.wait(), head) or code
        elif not local and not code:
            wsl = ["just", "gates-wsl", head]
            code = failure(wsl, subprocess.run(wsl, cwd=GATE).returncode, head)
        if code:
            return code
        if local:
            print(f"{head[:8]} passed the checkpoint; the Linux gates are still owed")
        else:
            git(ROOT, "update-ref", PASSED, head)
            print(f"{head[:8]} passed the checkpoint and the Linux gates")
        return 0
    finally:
        WAITING.unlink(missing_ok=True)
        MARKER.unlink()


if __name__ == "__main__":
    sys.exit(main(sys.argv))
