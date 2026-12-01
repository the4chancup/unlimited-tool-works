"""`just gates-wsl [commit]`: `just gates` on a commit (default HEAD) on Linux from Windows, in
WSL's Ubuntu 22.04 as the build user, in that user's own clone on WSL's disk (`wsl_gates.sh`).

It gates a commit, so uncommitted edits are not in it; it says so when the tree has some. The
commit must be on a branch of this repository or at one of its `refs/checkpoints/`, which the
clone fetches. The first run needs
`scripts/release/wsl/setup.sh`, as `just release-wsl` does, and builds from cold; the clone's
`target/` is trimmed past `just pipeline`'s `TRIM_GB`. A run while another holds the clone is
refused, as is one with the setup's Rust, venv or `just` missing, each with exit code 2 and one
line saying why. Before the setup ever ran, WSL itself refuses the build user, which the setup
creates.

The gates build on this PC's CPUs, as the mutation driver's PC lane does, so the run makes
that lane's hold (`driver.hold()`) unless it is there: the lane claims no new shard while the
gates run. The hold is deleted when the run ends, unless it was there before. The run does not
wait for the lane's running shard (`mutants.run_lock()`), but builds beside it, as the Windows
gates before it do: a shard can run for hours, and the cargo jobs' limit already keeps the
two within this PC's room, where `just gates-remote` waits because the VPS has no such room.
"""

import subprocess
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[1] / "release"))
sys.path.insert(0, str(Path(__file__).resolve().parents[1] / "mutation"))
from wsl_release import BUILD_USER, DISTRO, git, wsl_path  # noqa: E402

import driver  # noqa: E402
from pipeline import TRIM_GB  # noqa: E402

SCRIPT = Path(__file__).with_name("wsl_gates.sh")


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
    try:
        hold.open("x").close()
        made = True
    except FileExistsError:
        # The maintainer's, or another run's: it stays.
        made = False
    try:
        return subprocess.run(["wsl.exe", "-d", DISTRO, "-u", BUILD_USER, "--", "bash",
                               wsl_path(str(SCRIPT)), wsl_path(git_dir), commit,
                               str(TRIM_GB)]).returncode
    finally:
        if made:
            hold.unlink(missing_ok=True)


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
