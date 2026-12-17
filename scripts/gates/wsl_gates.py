"""`just gates-wsl [commit]`: `just gates` on a commit (default HEAD) on Linux from Windows, in
WSL's Ubuntu 22.04 as the build user, in that user's own clone on WSL's disk (`wsl_gates.sh`).

It gates a commit, so uncommitted edits are not in it; it says so when the tree has some. The
commit must be on a branch of this repository or at one of its `refs/checkpoints/`, which the
clone fetches. The first run needs
`scripts/release/wsl/setup.sh`, as `just release-wsl` does, and builds from cold; the clone's
`target/` is trimmed past `TRIM_GB`. A run while another holds the clone is
refused, as is one with the setup's Rust, venv or `just` missing, each with exit code 2 and one
line saying why. Before the setup ever ran, WSL itself refuses the build user, which the setup
creates.

The gates build on this PC's CPUs, as the mutation driver's PC lane does, so the run makes
that lane's hold (`driver.hold()`), naming its own process: the lane starts no new shard once
it reads the hold. A hold already there stays when it was made by hand (empty) or by a run
still going; one naming a process that no longer runs, left by a run that ended without
deleting it, is taken over. The run
deletes the hold it made or took over when it ends.

The run does not wait for the lane's running shard (`mutants.run_lock()`) but builds beside
it, as the checkpoint's Windows gates do: a shard can run for hours, and the cargo jobs' limit
keeps both builds within this PC's room. `just gates-remote`, by contrast, waits for the VPS
lane's running shard, because the VPS has no room for both builds.
"""

import os
import subprocess
import sys
from pathlib import Path

import psutil

sys.path.insert(0, str(Path(__file__).resolve().parents[1] / "release"))
sys.path.insert(0, str(Path(__file__).resolve().parents[1] / "mutation"))
from wsl_release import BUILD_USER, DISTRO, git, wsl_path  # noqa: E402

import driver  # noqa: E402

SCRIPT = Path(__file__).with_name("wsl_gates.sh")
# Past this, a long-lived tree's `target/` is mostly caches and older builds. The pipeline's
# `before` (`bonsai.toml`) trims main and the gate past the same figure.
TRIM_GB = 30


def take_hold(hold: Path) -> bool:
    """Makes `hold`, naming this process, and returns True; returns False when it is there
    already, made by hand (empty) or by a run still going, and stays. A hold naming a process
    that no longer runs was left by a run that ended without deleting it: this run takes it
    over and returns True."""
    try:
        with hold.open("x", encoding="utf-8") as file:
            file.write(str(os.getpid()))
        return True
    except FileExistsError:
        owner = hold.read_text(encoding="utf-8").strip()
        if not owner.isdigit() or psutil.pid_exists(int(owner)):
            return False
    print(f"gates-wsl: {hold} was left by process {owner}, which no longer runs: "
          "this run takes it over")
    hold.write_text(str(os.getpid()), encoding="utf-8")
    return True


def main(args: list[str]) -> int:
    if len(args) > 1:
        print("usage: wsl_gates.py [commit]", file=sys.stderr)
        return 2
    commit = git("rev-parse", "--verify", f"{args[0] if args else 'HEAD'}^{{commit}}")
    if git("status", "--porcelain"):
        print(f"gates-wsl: the tree has uncommitted edits, which {commit[:8]}'s gates leave out")
    git_dir = git("rev-parse", "--path-format=absolute", "--git-common-dir")
    hold = driver.hold()
    hold.parent.mkdir(parents=True, exist_ok=True)
    made = take_hold(hold)
    try:
        return subprocess.run(["wsl.exe", "-d", DISTRO, "-u", BUILD_USER, "--", "bash",
                               wsl_path(str(SCRIPT)), wsl_path(git_dir), commit,
                               str(TRIM_GB)]).returncode
    finally:
        if made:
            hold.unlink(missing_ok=True)


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
