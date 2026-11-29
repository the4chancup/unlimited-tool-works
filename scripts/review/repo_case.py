"""The temporary git repository the diff readers' tests (`removed_asserts_test.py`,
`stale_mentions_test.py`, `clones_test.py`) work in: `setUp` only makes the repository, and
each test commits its own base and edits the working copy."""

import subprocess
import tempfile
import unittest
from pathlib import Path


def git(repo: Path, *args: str) -> str:
    return subprocess.run(["git", *args], cwd=repo, check=True,
                          capture_output=True, text=True).stdout.strip()


class RepoCase(unittest.TestCase):
    def setUp(self) -> None:
        self.dir = tempfile.TemporaryDirectory()
        self.addCleanup(self.dir.cleanup)
        self.repo = Path(self.dir.name) / "repo"
        self.repo.mkdir()
        git(self.repo, "init", "-q")

    def write(self, name: str, text: str) -> None:
        path = self.repo / name
        path.parent.mkdir(parents=True, exist_ok=True)
        path.write_text(text, encoding="utf-8", newline="\n")

    def commit(self, files: dict[str, str]) -> str:
        """Writes `files` and commits them; returns the commit's hash."""
        for name, text in files.items():
            self.write(name, text)
        git(self.repo, "add", "-A")
        git(self.repo, "-c", "user.name=t", "-c", "user.email=t@example.invalid",
            "commit", "-q", "-m", "base")
        return git(self.repo, "rev-parse", "HEAD")
