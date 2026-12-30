"""Tests for `changelog_tools.py`: python scripts/gates/temp_alias.py scripts/gates/changelog_tools_test.py"""

import contextlib
import io
import tempfile
import unittest
from pathlib import Path
from unittest import mock

import changelog_tools

CHANGELOG = """# Changelog

## [Unreleased]

### New

- **The Compiler and Ruleset editor**: a texture can be a JPEG XL file.
- **Save editor**: the Compiler is named in this entry's text, not its label.
- **Updates**: the dialog has an Update now button, which the
  **Export upgrader** does not own: a bold word inside an entry is no label.

### Minor fixes

- **export upgrader**: the progress line counts one upgrade as one export.


## [0.0.1] - 2026-11-03

- **The Compiler**: an entry a release already carries is history.
"""


@mock.patch.object(changelog_tools, "UNPRESENTED", ("The Compiler", "Export upgrader"))
class UnpresentedEntries(unittest.TestCase):
    def test_an_unreleased_entry_labelled_with_an_unpresented_tool_is_listed(self):
        self.assertEqual(
            changelog_tools.unpresented_entries(CHANGELOG),
            [(7, "The Compiler and Ruleset editor"), (14, "export upgrader")],
        )

    def test_a_changelog_without_such_entries_lists_nothing(self):
        clean = CHANGELOG.replace("The Compiler and Ruleset editor", "Ruleset editor").replace(
            "**export upgrader**", "**Help**"
        )
        self.assertEqual(changelog_tools.unpresented_entries(clean), [])


class WrongGaps(unittest.TestCase):
    def test_each_version_with_other_than_two_blank_lines_above_it_is_listed(self):
        versions = "# Changelog\n\n## [0.0.4]\n\n- a{}## [0.0.3]\n\n- b{}## [0.0.2]\n\n- c\n"
        for first, second, expected in [
            (2, 2, []),
            (1, 2, [(7, 1)]),
            (2, 1, [(12, 1)]),
            (0, 3, [(6, 0), (12, 3)]),
        ]:
            text = versions.format("\n" * (first + 1), "\n" * (second + 1))
            self.assertEqual(changelog_tools.wrong_gaps(text), expected, (first, second))

    def test_the_check_fails_on_a_wrong_gap_alone(self):
        for changelog, outcome, said in [
            (CHANGELOG, 0, ""),
            (
                CHANGELOG.replace("\n\n\n## [0.0.1]", "\n\n## [0.0.1]"),
                1,
                "CHANGELOG.md:16: blank lines above this version: 1, and there must be 2\n",
            ),
        ]:
            with (
                contextlib.redirect_stdout(io.StringIO()) as out,
                tempfile.TemporaryDirectory() as folder,
                mock.patch.object(changelog_tools, "ROOT", Path(folder)),
                mock.patch.object(changelog_tools, "UNPRESENTED", ()),
            ):
                (Path(folder) / "CHANGELOG.md").write_text(changelog, encoding="utf-8")
                self.assertEqual((changelog_tools.main(), out.getvalue()), (outcome, said))


class UnreleasedLength(unittest.TestCase):
    def test_the_section_is_counted_from_its_heading_to_its_last_line_of_text(self):
        self.assertEqual(changelog_tools.unreleased_length(CHANGELOG), 12)

    def test_without_the_section_nothing_is_counted(self):
        released = CHANGELOG.replace("## [Unreleased]", "## [0.0.2] - 2026-11-18")
        self.assertEqual(changelog_tools.unreleased_length(released), 0)

    def test_the_check_fails_one_line_past_the_limit_and_not_at_it(self):
        for most, outcome in [(12, 0), (11, 1)]:
            with (
                tempfile.TemporaryDirectory() as folder,
                mock.patch.object(changelog_tools, "ROOT", Path(folder)),
                mock.patch.object(changelog_tools, "UNPRESENTED", ()),
                mock.patch.object(changelog_tools, "MOST_LINES", most),
            ):
                (Path(folder) / "CHANGELOG.md").write_text(CHANGELOG, encoding="utf-8")
                self.assertEqual(changelog_tools.main(), outcome, most)


if __name__ == "__main__":
    unittest.main()
