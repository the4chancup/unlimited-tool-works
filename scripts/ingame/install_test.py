"""Tests of `install`: when it refuses to touch a game's test slot."""
import contextlib
import hashlib
import io
import sys
import tempfile
import unittest
from contextlib import redirect_stdout
from pathlib import Path
from unittest import mock

if sys.platform == "win32":
    import install

GAME = "t"
SLOT_NAME = "test_slot.cpk"
ORIGINAL = b"the slot's original bytes"
CPK = b"the compiled cpk"
SKIP = "game.py calls the Windows API at import"


@unittest.skipUnless(sys.platform == "win32", SKIP)
class Install(unittest.TestCase):
    def setUp(self):
        self.tmp = tempfile.TemporaryDirectory(ignore_cleanup_errors=True)
        self.scratch = Path(self.tmp.name).resolve()
        self.game_dir = self.scratch / "game"
        self.slot = self.game_dir / "download" / SLOT_NAME
        self.slot.parent.mkdir(parents=True)
        self.slot.write_bytes(ORIGINAL)
        self.cpk = self.scratch / "new.cpk"
        self.cpk.write_bytes(CPK)
        self.state = self.scratch / "state"
        self.original_sha = hashlib.sha256(ORIGINAL).hexdigest()

    def tearDown(self):
        self.tmp.cleanup()

    def under_scratch(self, *paths: Path) -> None:
        """Fails unless every path resolves under the scratch folder: a patch that did not
        take would point the script at a real game install."""
        for path in paths:
            self.assertTrue(Path(path).resolve().is_relative_to(self.scratch), path)

    @contextlib.contextmanager
    def sandbox(self):
        """One game in `GAMES` and `TEST_SLOTS`, its install folder and `STATE_DIR` under the
        scratch folder; fails first if any path the script can reach is not."""
        with (
            mock.patch.dict(install.GAMES, {GAME: {"dir": str(self.game_dir), "proc": "fake.exe"}},
                            clear=True),
            mock.patch.dict(install.TEST_SLOTS, {GAME: {"file": f"download/{SLOT_NAME}",
                                                       "original_sha256": self.original_sha}},
                            clear=True),
            mock.patch.object(install, "STATE_DIR", self.state),
        ):
            slot, _, kept, record = install.slot_files(GAME)
            self.under_scratch(slot, kept, record, self.cpk,
                               Path(install.GAMES[GAME]["dir"]), Path(install.STATE_DIR))
            yield

    def quiet(self, func, *args):
        with redirect_stdout(io.StringIO()):
            return func(*args)

    def test_install_refuses_over_a_slot_changed_by_hand(self):
        self.slot.write_bytes(b"changed by hand")
        with self.sandbox():
            _, _, kept, record = install.slot_files(GAME)
            with self.assertRaises(SystemExit) as err:
                install.install(GAME, self.cpk)
            self.assertIn("holds neither its original", str(err.exception))
            self.assertFalse(kept.exists())
            self.assertFalse(record.exists())
        self.assertEqual(self.slot.read_bytes(), b"changed by hand")

    def test_install_keeps_the_original_and_revert_restores_it(self):
        with self.sandbox():
            _, _, kept, record = install.slot_files(GAME)
            self.quiet(install.install, GAME, self.cpk)
            self.assertEqual(self.slot.read_bytes(), CPK)
            self.assertEqual(kept.read_bytes(), ORIGINAL)
            self.assertEqual(record.read_text(encoding="utf-8").strip(),
                             hashlib.sha256(CPK).hexdigest())
            self.quiet(install.revert, GAME)
            self.assertEqual(self.slot.read_bytes(), ORIGINAL)

    def test_install_refuses_over_a_slot_changed_by_hand_with_a_kept_original(self):
        with self.sandbox():
            self.quiet(install.install, GAME, self.cpk)
            self.slot.write_bytes(b"changed by hand")
            with self.assertRaises(SystemExit) as err:
                install.install(GAME, self.cpk)
            self.assertIn("holds neither its original", str(err.exception))
            self.assertEqual(self.slot.read_bytes(), b"changed by hand")

    def test_install_refuses_a_corrupt_kept_original(self):
        with self.sandbox():
            _, _, kept, _ = install.slot_files(GAME)
            self.quiet(install.install, GAME, self.cpk)
            kept.write_bytes(b"not the original")
            with self.assertRaises(SystemExit) as err:
                install.install(GAME, self.cpk)
            self.assertIn("is not the slot's original", str(err.exception))
            self.assertEqual(self.slot.read_bytes(), CPK)

    def test_revert_refuses_a_corrupt_kept_original(self):
        with self.sandbox():
            _, _, kept, _ = install.slot_files(GAME)
            self.quiet(install.install, GAME, self.cpk)
            kept.write_bytes(b"not the original")
            with self.assertRaises(SystemExit) as err:
                install.revert(GAME)
            self.assertIn("is not the slot's original", str(err.exception))
            self.assertEqual(self.slot.read_bytes(), CPK)

    def test_revert_refuses_over_a_slot_changed_since_the_install(self):
        with self.sandbox():
            self.quiet(install.install, GAME, self.cpk)
            self.slot.write_bytes(b"changed by hand")
            with self.assertRaises(SystemExit) as err:
                install.revert(GAME)
            self.assertIn("nor the CPK installed last", str(err.exception))
            self.assertEqual(self.slot.read_bytes(), b"changed by hand")

    def test_main_refuses_while_the_game_runs(self):
        with (self.sandbox(),
              mock.patch.object(install, "pids_of",
                                lambda proc: [1] if proc == "fake.exe" else [])):
            with self.assertRaises(SystemExit) as err:
                install.main(["install", GAME, str(self.cpk)])
            self.assertIn("close the game first", str(err.exception))
            self.assertEqual(self.slot.read_bytes(), ORIGINAL)


if __name__ == "__main__":
    unittest.main()
