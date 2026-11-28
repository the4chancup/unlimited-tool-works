"""Tests of `saves`: when it refuses to touch the live saves, and what a put keeps."""
import io
import sys
import tempfile
import unittest
from contextlib import redirect_stdout
from pathlib import Path
from unittest import mock

if sys.platform == "win32":
    import saves

VERSION = "t"
EDIT = "EDIT00000000"
SYSTEM = "SYSTEM00000000"
SKIP = "saves.py calls the Windows shell at import"


@unittest.skipUnless(sys.platform == "win32", SKIP)
class Saves(unittest.TestCase):
    def setUp(self):
        self.tmp = tempfile.TemporaryDirectory(ignore_cleanup_errors=True)
        self.scratch = Path(self.tmp.name).resolve()
        self.folder = self.scratch / "live"
        self.folder.mkdir()
        self.edit = self.folder / EDIT
        self.system = self.folder / SYSTEM
        self.edit.write_bytes(b"live edit")
        self.system.write_bytes(b"live system")
        self.here = self.scratch / "here"
        self.here.mkdir()

    def tearDown(self):
        self.tmp.cleanup()

    def under_scratch(self, *paths: Path) -> None:
        """Fails unless every path resolves under the scratch folder: a patch that did not
        take would point the script at the real saves."""
        for path in paths:
            self.assertTrue(Path(path).resolve().is_relative_to(self.scratch), path)

    def call(self, *args: str, game_running: bool = False) -> None:
        """`saves.main()` for `saves.py <args>` with the live folder, the backup folder and
        the game's running state pointed at the scratch folder."""
        live = {VERSION: (self.folder, EDIT, [SYSTEM], "fake.exe")}
        with (
            mock.patch.object(saves, "LIVE", live),
            mock.patch.object(saves, "HERE", self.here),
            mock.patch.object(saves, "running", lambda _proc: game_running),
            mock.patch.object(sys, "argv", ["saves.py", *args]),
        ):
            touched = [Path(saves.LIVE[VERSION][0]), Path(saves.HERE)]
            if args[0] == "put":
                touched.append(Path(sys.argv[3]))
            if args[0] == "keep":
                touched.append(Path(saves.HERE) / f"saves_{VERSION}" / sys.argv[3])
            self.under_scratch(*touched)
            with redirect_stdout(io.StringIO()):
                saves.main()

    def test_put_refuses_when_the_live_edit_is_kept_nowhere(self):
        src = self.scratch / "new_edit"
        src.write_bytes(b"new edit")
        with self.assertRaises(AssertionError) as err:
            self.call("put", VERSION, str(src))
        self.assertIn("kept nowhere", str(err.exception))
        self.assertEqual(self.edit.read_bytes(), b"live edit")

    def test_put_after_keep_replaces_the_live_edit_and_keeps_the_old(self):
        self.call("keep", VERSION, "before")
        src = self.scratch / "new_edit"
        src.write_bytes(b"new edit")
        self.call("put", VERSION, str(src))
        self.assertEqual(self.edit.read_bytes(), b"new edit")
        self.assertEqual((self.here / f"saves_{VERSION}" / "before").read_bytes(), b"live edit")

    def test_backup_refuses_to_overwrite_an_existing_backup(self):
        backup = self.here / f"backup_{VERSION}"
        backup.mkdir()
        old = backup / "hashes.txt"
        old.write_text("old\n", encoding="utf-8")
        with self.assertRaises(AssertionError) as err:
            self.call("backup", VERSION)
        self.assertIn("never overwritten", str(err.exception))
        self.assertEqual(old.read_text(encoding="utf-8"), "old\n")

    def test_put_refuses_while_the_game_runs(self):
        self.call("keep", VERSION, "before")
        src = self.scratch / "new_edit"
        src.write_bytes(b"new edit")
        with self.assertRaises(AssertionError) as err:
            self.call("put", VERSION, str(src), game_running=True)
        self.assertIn("close the game first", str(err.exception))
        self.assertEqual(self.edit.read_bytes(), b"live edit")

    def test_restore_refuses_while_the_game_runs(self):
        self.call("backup", VERSION)
        self.edit.write_bytes(b"changed")
        with self.assertRaises(AssertionError) as err:
            self.call("restore", VERSION, game_running=True)
        self.assertIn("close the game first", str(err.exception))
        self.assertEqual(self.edit.read_bytes(), b"changed")

    def test_restore_refuses_when_a_backed_up_file_changed(self):
        self.call("backup", VERSION)
        (self.here / f"backup_{VERSION}" / EDIT).write_bytes(b"tampered")
        self.edit.write_bytes(b"changed")
        with self.assertRaises(AssertionError) as err:
            self.call("restore", VERSION)
        self.assertIn("the backup of", str(err.exception))
        self.assertEqual(self.edit.read_bytes(), b"changed")


if __name__ == "__main__":
    unittest.main()
