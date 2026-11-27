"""`just test-wsl [test ...]`: script tests run on Linux from Windows, in WSL's Ubuntu 22.04,
as CI's Linux job runs them: the tests named (paths from the repository's root), or every
script test `just test` runs.

They run on this tree's files as they stand, edits included, through the build user's Python
with CI's packages (`~/gates/venv`, which `scripts/release/wsl/setup.sh` makes once) and
`temp_alias.py`, as `just test` runs them, with cargo's tools on the PATH (a test that runs
`rustfmt` needs it). Every test runs even after one fails; the exit code is 1 when any failed.
It runs in the main tree alone, since some tests run git and WSL's git cannot follow a
worktree's `.git` link: git on Windows writes it as a Windows path (`C:/...`), and the relative
form newer git can write needs a repository extension 22.04's git refuses.
"""

import re
import shlex
import subprocess
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[1] / "release"))
from wsl_release import BUILD_USER, DISTRO, SETUP, wsl_path  # noqa: E402

ROOT = Path(__file__).resolve().parents[2]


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


def is_worktree(root: Path) -> bool:
    """Whether `root` is a worktree, whose `.git` is a file naming its git folder."""
    return (root / ".git").is_file()


def main(tests: list[str]) -> int:
    if is_worktree(ROOT):
        print(f"wsl_tests: {ROOT} is a worktree, whose git link WSL's git cannot follow: "
              "run it in the main tree", file=sys.stderr)
        return 2
    # A path typed on Windows may use `\` (tab completion does), which Linux reads as part
    # of a name.
    tests = [test.replace("\\", "/") for test in tests]
    tests = tests or script_tests((ROOT / "justfile").read_text(encoding="utf-8"))
    missing = [test for test in tests if not (ROOT / test).is_file()]
    if missing:
        print(f"wsl_tests: no such test: {', '.join(missing)}", file=sys.stderr)
        return 1
    script = bash_script(wsl_path(str(ROOT)), tests)
    # On stdin, not as `bash -c`'s argument: wsl.exe rebuilds its arguments into one command
    # line, which mangles a script's quotes and `$`.
    return subprocess.run(
        ["wsl.exe", "-d", DISTRO, "-u", BUILD_USER, "--", "bash", "-s"],
        input=script.encode("utf-8"),
    ).returncode


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
