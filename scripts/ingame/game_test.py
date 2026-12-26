"""Tests of `game`: the launch's refusal of an install whose CPK list names a missing CPK, its hold of
a Fox game to two CPUs, `close` waiting for the game to end, and `pad-serve` closing AntiMicroX before
it plugs the pad in."""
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

    def test_launch_starts_an_install_that_lacks_none_and_holds_a_fox_game_to_its_cpus(self):
        (self.download / "DpFileList.bin").write_bytes(cpk_list("4cc_90_test.cpk"))
        self.put("4cc_90_test.cpk")
        for name, held in (("PES2017", False), ("PES2018", True), ("PES2019", True), ("PES2020", True),
                           ("PES2021", True)):
            install = {"dir": str(self.install), "exe": f"{name}.exe", "sider": None, "proc": f"{name.lower()}.exe"}
            # No game runs before the launch; once started, it shows its window at the first look.
            with self.subTest(name), \
                    mock.patch.object(game, "pids_of", side_effect=[[], [4321]]), \
                    mock.patch.object(game, "main_window", return_value=(0x10, name)), \
                    mock.patch.object(game, "client_rect", return_value=(0, 0, 1280, 720)), \
                    mock.patch.object(game.time, "sleep"), \
                    mock.patch.object(game.psutil, "Process") as process, \
                    mock.patch.object(game.subprocess, "Popen") as popen:
                game.cmd_launch(install)
                popen.assert_called_once()
                self.assertEqual(popen.call_args.args[0], [f"{self.install}/{name}.exe"])
                if held:
                    process.assert_called_once_with(4321)
                    process.return_value.cpu_affinity.assert_called_once_with([2, 3])
                else:
                    process.assert_not_called()


@unittest.skipUnless(sys.platform == "win32", SKIP)
class ClosesTheGame(unittest.TestCase):
    def close(self, looks_alive: int) -> list[list[str]]:
        """`cmd_close` on a game still listed at `looks_alive` looks after it is killed, on a clock
        that only the waits move; returns the commands it ran."""
        clock = [0.0]
        looks = iter([[77]] * (1 + looks_alive))

        def pids_of(name):
            return next(looks, []) if name == "pes2017.exe" else []

        with mock.patch.object(game, "pids_of", side_effect=pids_of), \
                mock.patch.object(game.time, "monotonic", side_effect=lambda: clock[0]), \
                mock.patch.object(game.time, "sleep", side_effect=lambda s: clock.__setitem__(0, clock[0] + s)), \
                mock.patch.object(game.subprocess, "run") as run, mock.patch("builtins.print"):
            game.cmd_close({"proc": "pes2017.exe"})
        return [call.args[0] for call in run.call_args_list]

    def test_one_slow_to_end_is_killed_once_and_given_its_time(self):
        self.assertEqual(self.close(looks_alive=5), [["taskkill", "/PID", "77", "/F"]])

    def test_one_that_never_ends_is_reported(self):
        with self.assertRaises(SystemExit) as stopped:
            self.close(looks_alive=1000)
        self.assertIn("pes2017.exe still running", str(stopped.exception))


@unittest.skipUnless(sys.platform == "win32", SKIP)
class ClosesAntiMicroX(unittest.TestCase):
    def close(self, running: list[list[int]]) -> list[list[str]]:
        """`close_antimicrox` against AntiMicroX's pids at each look (`running`, in order; the
        last one repeats); returns the taskkill commands it ran."""
        looks = iter(running)
        last = []

        def pids_of(name):
            nonlocal last
            self.assertEqual(name, "antimicrox.exe")
            last = next(looks, last)
            return last

        with mock.patch.object(game, "pids_of", side_effect=pids_of), \
                mock.patch.object(game.time, "sleep"), \
                mock.patch.object(game.subprocess, "run") as run:
            game.close_antimicrox()
        return [call.args[0] for call in run.call_args_list]

    def test_nothing_runs_nothing_is_closed(self):
        self.assertEqual(self.close([[]]), [])

    def test_one_that_closes_when_asked_is_not_ended(self):
        self.assertEqual(self.close([[812], []]), [["taskkill", "/PID", "812"]])

    def test_one_slow_to_close_when_asked_is_given_its_time(self):
        # Still running at two looks after the ask, gone at the third, within the wait.
        self.assertEqual(self.close([[812], [812], [812], []]), [["taskkill", "/PID", "812"]])

    def test_one_that_ignores_the_ask_is_ended(self):
        # Still running at every look until the forced end.
        with mock.patch.object(game, "ANTIMICROX_CLOSE_SECONDS", 0):
            commands = self.close([[812], [812], [812], []])
        self.assertEqual(commands, [["taskkill", "/PID", "812"], ["taskkill", "/PID", "812", "/F"]])

    def test_one_that_survives_its_end_stops_the_pad(self):
        with mock.patch.object(game, "ANTIMICROX_CLOSE_SECONDS", 0), \
                self.assertRaises(SystemExit) as stopped:
            self.close([[812]])
        self.assertIn("AntiMicroX", str(stopped.exception))

    def test_pad_serve_closes_it_before_plugging_the_pad_in(self):
        order = []
        vgamepad = mock.Mock()
        vgamepad.VX360Gamepad.side_effect = lambda: order.append("pad") or sys.exit(0)
        with mock.patch.dict(sys.modules, {"vgamepad": vgamepad}), \
                mock.patch.object(game, "close_antimicrox", side_effect=lambda: order.append("close")), \
                mock.patch.object(game, "xinput_slots", return_value=set()), \
                self.assertRaises(SystemExit):
            game.cmd_pad_serve()
        self.assertEqual(order, ["close", "pad"])


if __name__ == "__main__":
    unittest.main()
