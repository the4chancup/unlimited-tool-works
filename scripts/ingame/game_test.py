"""Tests of `game`: the launch's refusal of an install whose CPK list names a missing CPK."""
import os
import struct
import sys
import tempfile
import unittest
from pathlib import Path
from unittest import mock

if sys.platform == "win32":
    import game

SKIP = "game.py calls the Windows API at import"


def cpk_list(*names: str) -> bytes:
    """A DpFileList.bin laid out as the cup's PES 2021 install holds it: a 16-byte header with the
    count, then one 48-byte entry per CPK, its name padded with zeros."""
    entries = b"".join(name.encode("ascii").ljust(48, b"\0") for name in names)
    return struct.pack("<II", 0, len(names)) + b"\0" * 8 + entries


@unittest.skipUnless(sys.platform == "win32", SKIP)
class MissingCpks(unittest.TestCase):
    def setUp(self):
        self.tmp = tempfile.TemporaryDirectory(ignore_cleanup_errors=True)
        self.install = Path(self.tmp.name)
        self.download = self.install / "download"
        self.download.mkdir()

    def tearDown(self):
        self.tmp.cleanup()

    def put(self, *names: str) -> None:
        for name in names:
            (self.download / name).write_bytes(b"cpk")

    def test_names_each_listed_cpk_the_folder_lacks(self):
        (self.download / "DpFileList.bin").write_bytes(
            cpk_list("4cc_01_db.cpk", "4cc_57_midcup.cpk", "4cc_90_test.cpk"))
        self.put("4cc_01_db.cpk")
        self.assertEqual(game.missing_cpks(str(self.install)), ["4cc_57_midcup.cpk", "4cc_90_test.cpk"])

    def test_every_listed_cpk_present_lacks_none(self):
        (self.download / "DpFileList.bin").write_bytes(cpk_list("4cc_01_db.cpk", "4cc_90_test.cpk"))
        self.put("4cc_01_db.cpk", "4cc_90_test.cpk", "4cc_99_unlisted.cpk")
        self.assertEqual(game.missing_cpks(str(self.install)), [])

    def test_an_install_with_no_list_lacks_none(self):
        self.assertEqual(game.missing_cpks(str(self.install)), [])

    def test_launch_refuses_before_starting_anything(self):
        (self.download / "DpFileList.bin").write_bytes(cpk_list("4cc_90_test.cpk"))
        install = {"dir": str(self.install), "exe": "PES2021.exe", "sider": None, "proc": "pes2021.exe"}
        with mock.patch.object(game, "pids_of", return_value=[]), \
                mock.patch.object(game.time, "sleep"), \
                mock.patch.object(game.subprocess, "Popen") as popen:
            with self.assertRaises(SystemExit) as refused:
                game.cmd_launch(install)
        self.assertIn("4cc_90_test.cpk", str(refused.exception))
        popen.assert_not_called()

    def test_launch_starts_an_install_that_lacks_none(self):
        (self.download / "DpFileList.bin").write_bytes(cpk_list("4cc_90_test.cpk"))
        self.put("4cc_90_test.cpk")
        install = {"dir": str(self.install), "exe": "PES2021.exe", "sider": None, "proc": "pes2021.exe"}
        # No game runs before the launch; once started, it shows its window at the first look.
        with mock.patch.object(game, "pids_of", side_effect=[[], [4321]]), \
                mock.patch.object(game, "main_window", return_value=(0x10, "PES2021")), \
                mock.patch.object(game, "client_rect", return_value=(0, 0, 1280, 720)), \
                mock.patch.object(game.time, "sleep"), \
                mock.patch.object(game.subprocess, "Popen") as popen:
            game.cmd_launch(install)
        popen.assert_called_once()
        self.assertEqual(popen.call_args.args[0], [f"{self.install}/PES2021.exe"])


if __name__ == "__main__":
    unittest.main()
