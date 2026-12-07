"""`just test-wsl [test ...]`: script tests run on Linux from Windows, in WSL's Ubuntu 22.04,
as CI's Linux job runs them: the tests named (paths from the repository's root), or every
script test `just test` runs.

They run on this tree's files as they stand, edits included, through the build user's Python
with CI's packages (`~/gates/venv`, which `scripts/release/wsl/setup.sh` makes once) and
`temp_alias.py`, as `just test` runs them, with cargo's tools on the PATH (a test that runs
`rustfmt` needs it). Every test runs even after one fails; the exit code is 1 when any failed.
In a worktree it first rewrites the worktree's `.git` link to name the git folder by a
relative path, since some tests run git, and WSL's git cannot follow the Windows path
(`C:/...`) that git on Windows writes there. Both gits follow the relative form, as they do a
submodule's link. Newer git's own relative form is no help: it needs a repository extension
that the git of Ubuntu 22.04 refuses. The link stays relative after the run; `git worktree move` does
not rewrite it, so a worktree moved afterwards needs `git worktree repair`.

While the tests run, `.tmp/wsl_tests.running` in the tree names the run's pid, and
`scripts/commit.py` commits and merges nothing in that tree: tests that read HEAD failed when
a merge moved it under them. A killed run leaves the file behind, naming a pid that no
longer runs, which `commit.py` ignores.
"""

import os
import re
import shlex
import subprocess
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[1] / "release"))
from wsl_release import BUILD_USER, DISTRO, SETUP, wsl_path  # noqa: E402

ROOT = Path(__file__).resolve().parents[2]
# Present in the tree tested while a run reads it, naming the run's pid: `commit.py` refuses a
# commit or merge there meanwhile, since the tests that read HEAD fail when it moves under them.
RUNNING_NAME = Path(".tmp") / "wsl_tests.running"
RUNNING = ROOT / RUNNING_NAME


def script_tests(justfile: str) -> list[str]:
    """The script tests the `test` recipe of `justfile` (its text) runs, in its order."""
    recipe = re.search(r"^test:\n((?:[ \t]+.*\n)+)", justfile, re.MULTILINE)
    if recipe is None:
        raise SystemExit("wsl_tests: the justfile has no `test` recipe")
    return re.findall(r"\{\{script_test\}\} (\S+)", recipe.group(1))


def bash_script(root: str, tests: list[str]) -> str:
    """The bash script that runs `tests` in the WSL tree `root`, each after a `== <test>`
    line, and ends with the failed ones: exit 2 when the build user has no gates venv. Bash
    reads it from its stdin, so no test reads that stdin: it would read the script's rest."""
    lines = [
        'venv="$HOME/gates/venv/bin/python3"',
        f'[ -x "$venv" ] || {{ echo "no gates venv for {BUILD_USER}: run {SETUP}"; exit 2; }}',
        'export PATH="$HOME/.cargo/bin:$PATH"',
        f"cd {shlex.quote(root)} || exit 2",
        "failed=()",
    ]
    for test in tests:
        quoted = shlex.quote(test)
        lines += [f"echo '== {test}'",
                  f'"$venv" scripts/gates/temp_alias.py {quoted} < /dev/null || failed+=({quoted})']
    lines += ['[ ${#failed[@]} -eq 0 ] && { echo "test-wsl: all passed"; exit 0; }',
              'echo "test-wsl: failed: ${failed[*]}"', "exit 1"]
    return "\n".join(lines) + "\n"


def relink(root: Path) -> None:
    """Make the `.git` link of the worktree `root` name its git folder by a path relative to
    `root`, when it names it by an absolute one. A main tree, whose `.git` is a folder, and a
    link already relative are left alone. A git folder on another drive has no relative path:
    SystemExit."""
    link = root / ".git"
    if not link.is_file():
        return
    target = link.read_text(encoding="utf-8").removeprefix("gitdir:").strip()
    if not Path(target).is_absolute():
        return
    try:
        relative = Path(os.path.relpath(target, root)).as_posix()
    except ValueError:
        raise SystemExit(f"wsl_tests: {root}'s git folder {target} is on another drive, "
                         "so its link has no relative form and its tests cannot run in WSL")
    # Through a temporary file: a link cut short would leave the worktree with no git.
    temporary = link.with_name(".git.wsl_tests")
    temporary.write_text(f"gitdir: {relative}\n", encoding="utf-8", newline="\n")
    os.replace(temporary, link)
    print(f"wsl_tests: {link} now names its git folder as {relative}, which WSL's git follows",
          flush=True)


def main(tests: list[str]) -> int:
    # A path typed on Windows may use `\` (tab completion does), which Linux reads as part
    # of a name.
    tests = [test.replace("\\", "/") for test in tests]
    tests = tests or script_tests((ROOT / "justfile").read_text(encoding="utf-8"))
    missing = [test for test in tests if not (ROOT / test).is_file()]
    if missing:
        print(f"wsl_tests: no such test: {', '.join(missing)}", file=sys.stderr)
        return 1
    relink(ROOT)
    script = bash_script(wsl_path(str(ROOT)), tests)
    RUNNING.parent.mkdir(exist_ok=True)
    RUNNING.write_text(f"{os.getpid()}\n", encoding="utf-8")
    try:
        # On stdin, not as `bash -c`'s argument: wsl.exe rebuilds its arguments into one
        # command line, which mangles a script's quotes and `$`.
        return subprocess.run(
            ["wsl.exe", "-d", DISTRO, "-u", BUILD_USER, "--", "bash", "-s"],
            input=script.encode("utf-8"),
        ).returncode
    finally:
        RUNNING.unlink(missing_ok=True)


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
