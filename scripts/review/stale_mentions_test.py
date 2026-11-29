"""Tests of `stale_mentions.py`: `python scripts/review/stale_mentions_test.py`."""

import contextlib
import io
import os
import subprocess
import sys
import tempfile
import unittest
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))

import stale_mentions  # noqa: E402


def git(repo: Path, *args: str) -> str:
    return subprocess.run(["git", *args], cwd=repo, check=True,
                          capture_output=True, text=True).stdout.strip()


class StaleMentions(unittest.TestCase):
    """Each test commits its own base (`setUp` only makes the repository),
    edits the working copy, and runs `main` with its output captured (one
    test runs the script as a process instead)."""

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
        for name, text in files.items():
            self.write(name, text)
        git(self.repo, "add", "-A")
        git(self.repo, "-c", "user.name=t", "-c", "user.email=t@example.invalid",
            "commit", "-q", "-m", "base")
        return git(self.repo, "rev-parse", "HEAD")

    def run_main(self, *args: str) -> tuple[int, str]:
        out, err = io.StringIO(), io.StringIO()
        with contextlib.redirect_stdout(out), contextlib.redirect_stderr(err):
            code = stale_mentions.main(["stale_mentions.py", *args])
        return code, out.getvalue() + err.getvalue()

    def test_a_backticked_span_held_elsewhere_is_listed(self):
        # `new_format` leaves old.py's comment but keep.rs still says it; the
        # two-character span `xy` stays out (three is the floor).
        base = self.commit({
            "old.py": "# the `new_format` lands\n# the `xy` flag\n",
            "keep.rs": "// new_format still\n// xy still\n",
        })
        self.write("old.py", "")
        code, out = self.run_main(base, str(self.repo))
        self.assertEqual(code, 0)
        self.assertEqual(out,
                         "`new_format`\n"
                         "  keep.rs:1: // new_format still\n"
                         "1 mention still stands\n")

    def test_a_path_token_held_elsewhere_is_listed_bare(self):
        base = self.commit({
            "old.py": 'path = ROOT / "x" / "notes.toml"\n',
            "keep.md": "see notes.toml here\n",
        })
        self.write("old.py", "")
        code, out = self.run_main(base, str(self.repo))
        self.assertEqual(code, 0)
        self.assertEqual(out,
                         "notes.toml\n"
                         "  keep.md:1: see notes.toml here\n"
                         "1 mention still stands\n")

    def test_a_comment_lines_words_reach_prose_elsewhere(self):
        # `//` is a comment, `#[...]` an attribute: the line of it is code
        # and yields no phrase, so "cfg all feature x" is never extracted.
        base = self.commit({
            "old.rs": (
                "// the queue holds each job\n"
                "#[cfg(all(feature = \"x\", feature = \"y\"))]\n"
                "fn f() {}\n"
            ),
            "keep.py": "# the queue holds each job\nbathe queue holds each job\n",
            "junk.md": "cfg all feature x\n",
        })
        self.write("old.rs", "fn f() {}\n")
        code, out = self.run_main(base, str(self.repo))
        self.assertEqual(code, 0)
        # `bathe` gives "the queue holds each" no hit (a letter bounds it),
        # but the second phrase's own `queue` starts cleanly.
        self.assertEqual(out,
                         "\"the queue holds each\"\n"
                         "  keep.py:1: # the queue holds each job\n"
                         "\"queue holds each job\"\n"
                         "  keep.py:1: # the queue holds each job\n"
                         "  keep.py:2: bathe queue holds each job\n"
                         "2 mentions still stand\n")

    def test_a_docstring_lines_words_reach_prose_elsewhere(self):
        # The docstring is gone from the working copy: its lines are prose
        # because they are docstring lines at <base>.
        base = self.commit({
            "old.py": (
                "def f():\n"
                '    """keeps the whole thing warm for later\n'
                "    \"\"\"\n"
                "    return 1\n"
            ),
            "keep.md": "the whole thing warm\n",
        })
        self.write("old.py", "def f():\n    return 2\n")
        code, out = self.run_main(base, str(self.repo))
        self.assertEqual(code, 0)
        self.assertEqual(out,
                         "\"the whole thing warm\"\n"
                         "  keep.md:1: the whole thing warm\n"
                         "1 mention still stands\n")

    def test_a_function_name_s_words_reach_a_prose_line(self):
        # `def` and `fn` lines give their name's words: `drop_the_empty_teams`
        # yields "drop the empty teams", which keep.rs still states.
        base = self.commit({
            "old.py": "def drop_the_empty_teams(self):\n    pass\n",
            "old.rs": "fn take_the_long_path() {}\n",
            "keep.rs": ("// we drop the empty teams\n"
                        "// we take the long path\n"
                        "// def drop the empty\n"),
        })
        self.write("old.py", "")
        self.write("old.rs", "")
        code, out = self.run_main(base, str(self.repo))
        self.assertEqual(code, 0)
        self.assertEqual(out,
                         "\"drop the empty teams\"\n"
                         "  keep.rs:1: // we drop the empty teams\n"
                         "\"take the long path\"\n"
                         "  keep.rs:2: // we take the long path\n"
                         "2 mentions still stand\n")

    def test_a_phrase_reaches_an_underscored_test_name(self):
        # `[\s_]+` reads the `_` of `test_its_place_in_the_listing` as a word
        # break; "logs its place in" finds nothing and is left out.
        base = self.commit({
            "old.py": "# logs its place in the listing\nx = 1\n",
            "keep.py": "def test_its_place_in_the_listing():\n    pass\n",
        })
        self.write("old.py", "x = 1\n")
        code, out = self.run_main(base, str(self.repo))
        self.assertEqual(code, 0)
        self.assertEqual(out,
                         "\"its place in the\"\n"
                         "  keep.py:1: def test_its_place_in_the_listing():\n"
                         "\"place in the listing\"\n"
                         "  keep.py:1: def test_its_place_in_the_listing():\n"
                         "2 mentions still stand\n")

    def test_a_markdown_lines_words_are_prose(self):
        base = self.commit({
            "old.md": "the setting was renamed twice\n",
            "keep.py": "# setting was renamed twice\n",
        })
        self.write("old.md", "gone\n")
        code, out = self.run_main(base, str(self.repo))
        self.assertEqual(code, 0)
        self.assertEqual(out,
                         "\"setting was renamed twice\"\n"
                         "  keep.py:1: # setting was renamed twice\n"
                         "1 mention still stands\n")

    def test_a_mention_the_added_lines_restate_is_dropped(self):
        # The phrase moves lower in a.py and the span into b.py: the copy
        # each keeps elsewhere is not enough to list either.
        base = self.commit({
            "a.py": "# the cache stays warm\n# flag keeps `old_opt`\nx = 1\n",
            "b.py": "y = 2\n",
            "keep.md": "the cache stays warm\nold_opt\n",
        })
        self.write("a.py", "x = 1\n# the cache stays warm\n")
        self.write("b.py", "y = 2\nuses old_opt still\n")
        code, out = self.run_main(base, str(self.repo))
        self.assertEqual(code, 0)
        self.assertEqual(out, "no mention still stands\n")

    def test_a_hit_on_a_line_the_diff_added_is_not_listed(self):
        # b.py's added line states the phrase in other case, so no added
        # line holds it verbatim and the mention stands; the hit that line
        # still gives (-i) is the diff's own and stays out.
        base = self.commit({
            "a.py": "# the place it was put\nx = 1\n",
            "b.py": "y = 2\n",
            "keep.py": "# The Place It Was Put\n",
        })
        self.write("a.py", "x = 1\n")
        self.write("b.py", "y = 2\n# THE PLACE IT WAS PUT\n")
        code, out = self.run_main(base, str(self.repo))
        self.assertEqual(code, 0)
        self.assertEqual(out,
                         "\"the place it was\"\n"
                         "  keep.py:1: # The Place It Was Put\n"
                         "\"place it was put\"\n"
                         "  keep.py:1: # The Place It Was Put\n"
                         "2 mentions still stand\n")

    def test_twenty_hits_list_but_more_print_only_the_count(self):
        base = self.commit({
            "old.py": "# the rare phrase tag\n# the other rare tag\nx = 1\n",
            "keep.md": "".join(
                [f"the rare phrase tag {i}\n" for i in range(20)]
                + [f"the other rare tag {i}\n" for i in range(21)]
            ),
        })
        self.write("old.py", "x = 1\n")
        code, out = self.run_main(base, str(self.repo))
        self.assertEqual(code, 0)
        self.assertEqual(out,
                         "\"the rare phrase tag\"\n"
                         + "".join(f"  keep.md:{i + 1}: the rare phrase tag {i}\n"
                                   for i in range(20))
                         + "\"the other rare tag\"\n"
                         "  21 hits\n"
                         "2 mentions still stand\n")

    def test_a_code_line_yields_no_phrase(self):
        # A call's name words are not prose: the other file's statement is
        # left alone, and nothing is a mention.
        base = self.commit({
            "old.py": "x = compute_the_total_score(y)\n",
            "keep.md": "compute the total score\n",
        })
        self.write("old.py", "")
        code, out = self.run_main(base, str(self.repo))
        self.assertEqual(code, 0)
        self.assertEqual(out, "no mention still stands\n")

    def test_a_mention_two_removed_lines_share_is_kept_once(self):
        base = self.commit({
            "old.py": "# the rare phrase tag\n# the rare phrase tag\nx = 1\n",
            "keep.md": "the rare phrase tag\n",
        })
        self.write("old.py", "x = 1\n")
        code, out = self.run_main(base, str(self.repo))
        self.assertEqual(code, 0)
        self.assertEqual(out,
                         "\"the rare phrase tag\"\n"
                         "  keep.md:1: the rare phrase tag\n"
                         "1 mention still stands\n")

    def test_the_script_as_a_process_prints_each_line_as_utf8(self):
        # `main` reconfigures stdout to UTF-8: a pipe defaults to the
        # locale's encoding (cp1252 here), where `⚠` cannot print.
        base = self.commit({
            "old.py": "# keeps `⚠ mode` on\nx = 1\n",
            "keep.md": "the `⚠ mode` stays\n",
        })
        self.write("old.py", "x = 1\n")
        env = dict(os.environ, PYTHONIOENCODING="cp1252", PYTHONUTF8="0")
        script = str(Path(stale_mentions.__file__).resolve())
        run = subprocess.run([sys.executable, script, base], cwd=self.repo,
                             capture_output=True, env=env)
        self.assertEqual(run.returncode, 0)
        self.assertEqual(run.stdout.decode("utf-8"),
                         "`⚠ mode`\n"
                         "  keep.md:1: the `⚠ mode` stays\n"
                         "1 mention still stands\n")
        bad = subprocess.run([sys.executable, script], cwd=self.repo,
                             capture_output=True, env=env)
        self.assertEqual(bad.returncode, 1)

    def test_a_base_that_does_not_resolve_is_gits_error(self):
        self.commit({"t.py": "x = 1\n"})
        code, out = self.run_main("refs/none", str(self.repo))
        self.assertEqual(code, 1)
        self.assertIn("refs/none", out)

    def test_a_wrong_argument_count_prints_the_usage(self):
        for args in ((), ("a", "b", "c")):
            with self.subTest(args=args):
                code, out = self.run_main(*args)
                self.assertEqual(code, 1)
                self.assertIn("usage: stale_mentions.py <base> [<tree>]", out)


if __name__ == "__main__":
    unittest.main()
