"""Tests for history_words.py: each word hits, the comment and docstring wheres print."""

import contextlib
import io
import tempfile
import unittest
from pathlib import Path
from unittest import mock

import history_words
from history_words import hits_in


class HitsInTest(unittest.TestCase):
    def words(self, path: str, text: str) -> list[str]:
        return [word for word, _, _, _ in hits_in(path, text)]

    def test_each_word_of_the_list_hits_its_input(self):
        # One input per word of WORDS, plus one per pattern alternative a wrong
        # version could drop: a word or alternative gone from the dict fails.
        table = {
            "phase": ["// the phase's window"],
            "ruling": ["// the same ruling's half"],
            "finding": ["// the finding's row"],
            "decision": ["// the decision's date"],
            "slice": ["// the slice's tests"],
            "review": [
                "// the review",
                "// two reviews",
                "// reviewed by hand",
                "// the reviewer",
                "// two reviewers",
            ],
            "converge": ["// converges at the close"],
            "lead": ["// the lead's list", "// the side-lead's target"],
            "maintainer": ["// the maintainer's save"],
            "brief": ["// the brief's shape"],
            "incident": ["// the incident cost"],
            "once": [
                "// it once dropped the file",
                "// it once ran",
                "// once let it",
                "// once hit the bound",
                "// once lost it",
                "// once took it",
                "// once made it",
                "// once cost it",
                "// once broke it",
            ],
            "skipped": [
                "// the file was skipped",
                "// held until a round",
                "// held until the review",
                "// held until the slice",
            ],
        }
        self.assertEqual(set(table), set(history_words.WORDS))
        for word, lines in table.items():
            for line in lines:
                self.assertIn(
                    word, self.words("crates/x/src/lib.rs", line), f"{word}: {line}"
                )

    def test_a_docstring_line_hits_too(self):
        text = '"""Reads the phase table."""\n'
        self.assertEqual(
            hits_in("scripts/x.py", text),
            [("phase", "docstring", 1, "Reads the phase table.")],
        )

    def test_converge_and_its_near_misses(self):
        self.assertEqual(
            self.words("crates/x/src/lib.rs", "// converge fixtures"), ["converge"]
        )
        self.assertEqual(self.words("crates/x/src/lib.rs", "// leading edge"), [])
        self.assertEqual(self.words("crates/x/src/lib.rs", "// convergence"), [])

    def test_a_code_line_yields_nothing(self):
        self.assertEqual(
            self.words("crates/x/src/lib.rs", 'let s = "the phase";'), []
        )
        self.assertEqual(
            self.words("Cargo.toml", 'note = "the review"'), []
        )


class MainTest(unittest.TestCase):
    def printed(self, files: dict[str, str]) -> tuple[int, list[str]]:
        """`main`'s exit code and printed lines on a tree holding only `files`,
        `tracked_files` and `ROOT` faked (`sys.stdout` is a TextIOWrapper, not a
        StringIO, so `main`'s `reconfigure` call lands)."""
        with tempfile.TemporaryDirectory() as root:
            for path, text in files.items():
                target = Path(root) / path
                target.parent.mkdir(parents=True, exist_ok=True)
                target.write_text(text, encoding="utf-8")
            out = io.TextIOWrapper(io.BytesIO(), encoding="utf-8", newline="")
            with mock.patch.object(history_words, "ROOT", Path(root)), \
                    mock.patch.object(
                        history_words.comment_refs, "tracked_files",
                        lambda: list(files)), \
                    contextlib.redirect_stdout(out):
                code = history_words.main()
            out.flush()
            return code, out.buffer.getvalue().decode("utf-8").splitlines()

    def test_a_comment_and_a_docstring_hit_print_with_their_where(self):
        code, lines = self.printed(
            {
                "crates/x/src/lib.rs": "// the phase's window\n",
                "scripts/x.py": '"""Reads the phase table."""\n',
            }
        )
        self.assertEqual(code, 0)
        at = list(history_words.WORDS).index("phase")
        self.assertEqual(lines[at], "     2 phase")
        self.assertEqual(
            lines[len(history_words.WORDS) + 1:],
            [
                "phase comment crates/x/src/lib.rs:1: // the phase's window",
                "phase docstring scripts/x.py:1: Reads the phase table.",
            ],
        )

    def test_no_hit_prints_the_counts_alone(self):
        code, lines = self.printed({"crates/x/src/lib.rs": "// a plain comment\n"})
        self.assertEqual(code, 0)
        self.assertEqual(
            lines,
            [f"     0 {word}" for word in history_words.WORDS] + [""],
        )


if __name__ == "__main__":
    unittest.main()
