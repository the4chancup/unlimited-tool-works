"""Tests of `page_diff`: which lines of two rules pages it reads, and what it prints of each that
the other page lacks. The sentences are those of the 4cc's rules and of Tag Team Cup 7's page."""
import subprocess
import sys
import tempfile
import unittest
from pathlib import Path

SCRIPT = Path(__file__).resolve().with_name("page_diff.py")

CARD = "Players in this category may use 1 additional card and an additional A position"
CARD_AND_STYLE = "Players in this category may use 1 additional skill and COM card and an additional A position"
SQUAD = "Each team must have exactly 23 players in their squad."
PITCH = "A team can only at most field on the pitch two golds and three silvers."
TOUCH = "S02: Double Touch"


def page(*rules: str, heading: str = "Height Rules") -> str:
    """A page as the wiki gives it: its headings listed first, then the section and the next one."""
    return "\n".join(["Contents", heading, "Other", "", heading, *rules, "Other", "The end."])


class PageDiff(unittest.TestCase):
    def setUp(self):
        tmp = tempfile.TemporaryDirectory()
        self.addCleanup(tmp.cleanup)
        self.root = Path(tmp.name)

    def run_on(self, cup: str, base: str, *, end: str = "Other", base_start: str = "Height Rules") -> subprocess.CompletedProcess:
        for name, text in (("cup.txt", cup), ("base.txt", base)):
            (self.root / name).write_bytes(text.encode("utf-8"))
        return subprocess.run(
            [sys.executable, "-B", str(SCRIPT), "cup.txt", "Height Rules", end, "base.txt", base_start, "Other"],
            capture_output=True, encoding="utf-8", timeout=120, check=False, cwd=self.root)

    def found(self, cup: str, base: str) -> list[str]:
        done = self.run_on(cup, base)
        self.assertEqual((done.returncode, done.stderr), (0, ""))
        count, *lines = [line for line in done.stdout.splitlines() if line]
        self.assertTrue(count.endswith(f" {len(lines)} differences"), count)
        return lines

    def test_a_reworded_line_shows_the_words_that_differ(self):
        self.assertEqual(self.found(page(SQUAD, CARD_AND_STYLE), page(SQUAD, CARD)), [
            "CHANGED  Players in this category may use 1 additional {+skill and COM+} card and an additional A position"])
        self.assertEqual(self.found(page(SQUAD, CARD), page(SQUAD, CARD_AND_STYLE)), [
            "CHANGED  Players in this category may use 1 additional [-skill and COM-] card and an additional A position"])

    def test_a_line_only_one_page_has_is_new_or_gone(self):
        self.assertEqual(self.found(page(SQUAD, PITCH), page(TOUCH, SQUAD)), [f"NEW      {PITCH}", f"GONE     {TOUCH}"])

    def test_a_rule_reworded_beside_its_old_words_is_still_shown(self):
        self.assertEqual(self.found(page(CARD, CARD_AND_STYLE), page(CARD)), [
            "CHANGED  Players in this category may use 1 additional {+skill and COM+} card and an additional A position"])

    def test_equal_sections_differ_in_nothing_whatever_their_spacing_and_surroundings(self):
        cup = page(SQUAD, CARD).replace("The end.", PITCH)
        base = page(f"  {SQUAD}", "", CARD.replace(" ", "\t")).replace("Contents", TOUCH)
        self.assertEqual(self.found(cup, base), [])

    def test_the_count_leaves_out_the_headings_whose_names_may_differ(self):
        done = self.run_on(page(SQUAD, CARD, PITCH), page(SQUAD, heading="Player  Heights"), base_start="Player Heights ")
        self.assertEqual((done.returncode, done.stderr), (0, ""))
        self.assertEqual(done.stdout.splitlines()[0], "3 lines of the page and 1 of its base read, 2 differences")
        self.assertNotIn("Heights", done.stdout)

    def test_a_heading_the_page_lacks_is_named_and_nothing_compared(self):
        for cup, end, missing in ((page(SQUAD), "Trick Cards", "no line `Trick Cards` after its last `Height Rules`"),
                                  (SQUAD, "Other", "no line `Height Rules`")):
            done = self.run_on(cup, page(SQUAD), end=end)
            self.assertEqual((done.returncode, done.stdout), (2, ""))
            self.assertEqual(done.stderr.strip(), f"page_diff: cup.txt has {missing}")


if __name__ == "__main__":
    unittest.main()
