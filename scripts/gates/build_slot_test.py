"""Tests for build_slot.py: the limit, the order of requests, a dead build's slot, the override
and a build started inside a slot."""

import os
import shutil
import subprocess
import sys
import tempfile
import unittest
from pathlib import Path
from unittest import mock

import build_slot

SCRIPT = Path(__file__).with_name("build_slot.py")
LONG_REASON = "the maintainer's test build for the tasks page's checks"


class BuildSlotTest(unittest.TestCase):
    def setUp(self) -> None:
        self.folder = Path(tempfile.mkdtemp())
        self.addCleanup(shutil.rmtree, self.folder, ignore_errors=True)
        patches = [
            mock.patch.object(build_slot, "FOLDER", self.folder),
            mock.patch.object(build_slot, "POLL_SECONDS", 0.05),
            mock.patch.dict(os.environ, {}, clear=False),
        ]
        for patch in patches:
            patch.start()
            self.addCleanup(patch.stop)
        os.environ.pop(build_slot.HELD, None)
        os.environ.pop(build_slot.NOW, None)

    def sleeper(self) -> subprocess.Popen:
        """A live process to stand for another build."""
        process = subprocess.Popen([sys.executable, "-c", "import time; time.sleep(60)"])
        self.addCleanup(process.wait)
        self.addCleanup(process.kill)
        return process

    def other(self, state: str, order: int, process: subprocess.Popen) -> dict:
        """Another build's record, `order` ordering it among the records (lower is older)."""
        record = {"id": f"{order:019d}_{process.pid}", "pid": process.pid,
                  "start": build_slot.process_start(process.pid), "name": "other",
                  "cwd": "elsewhere", "state": state}
        build_slot.write(record)
        return record

    def mine(self, order: int) -> dict:
        record = {"id": f"{order:019d}_{os.getpid()}", "pid": os.getpid(),
                  "start": build_slot.process_start(os.getpid()), "name": "mine",
                  "cwd": ".", "state": "waiting"}
        build_slot.write(record)
        return record

    def test_process_start_tells_a_live_process_from_an_ended_one(self) -> None:
        start = build_slot.process_start(os.getpid())
        self.assertIsNotNone(start)
        self.assertEqual(build_slot.process_start(os.getpid()), start)
        ended = subprocess.run([sys.executable, "-c", "import os; print(os.getpid())"],
                               capture_output=True, text=True, check=True)
        self.assertIsNone(build_slot.process_start(int(ended.stdout)))

    def test_a_build_waits_at_the_limit_and_starts_when_one_ends(self) -> None:
        processes = [self.sleeper() for _ in range(build_slot.LIMIT)]
        for order, process in enumerate(processes):
            self.other("running", order, process)
        record = self.mine(10)
        self.assertFalse(build_slot.take(record))
        processes[0].kill()
        processes[0].wait()
        self.assertTrue(build_slot.take(record))
        self.assertEqual(record["state"], "running")
        self.assertEqual(len(list(self.folder.glob("*.json"))), build_slot.LIMIT)

    def test_an_older_request_goes_first_until_its_process_dies(self) -> None:
        older = self.sleeper()
        self.other("waiting", 1, older)
        record = self.mine(2)
        self.assertFalse(build_slot.take(record))
        older.kill()
        older.wait()
        self.assertTrue(build_slot.take(record))

    def test_a_record_whose_id_now_names_another_process_is_dead(self) -> None:
        process = self.sleeper()
        record = self.other("running", 1, process)
        record["start"] += 1
        build_slot.write(record)
        self.assertEqual(build_slot.records(), [])
        self.assertEqual(list(self.folder.glob("*.json")), [])

    def test_a_slot_is_held_for_the_block_and_freed_after(self) -> None:
        with build_slot.slot("cargo test"):
            [record] = build_slot.records()
            self.assertEqual(record["state"], "running")
            self.assertEqual(os.environ[build_slot.HELD], record["id"])
        self.assertNotIn(build_slot.HELD, os.environ)
        self.assertEqual(list(self.folder.glob("*.json")), [])

    def test_a_build_ends_well_when_the_slots_folder_is_gone(self) -> None:
        with build_slot.slot("cargo test"):
            shutil.rmtree(self.folder)
        self.assertEqual(list(self.folder.glob("*.json")), [])

    def test_records_are_read_and_removed_under_the_lock(self) -> None:
        """Windows removes no file that another build is reading, so the two never overlap."""
        calls = []

        def noted(name: str, call):
            def run(*args, **kwargs):
                with open(self.folder / ".lock", "a+b") as handle:
                    free = build_slot.try_lock(handle)
                    if free:
                        build_slot.unlock(handle)
                calls.append((name, "free" if free else "held"))
                return call(*args, **kwargs)
            return run

        with mock.patch.object(build_slot, "records", noted("read", build_slot.records)), \
                mock.patch.object(Path, "unlink", noted("removed", Path.unlink)):
            with build_slot.slot("cargo test"):
                pass
            build_slot.status()
        self.assertEqual(calls, [("read", "held"), ("removed", "held"), ("read", "held")])

    def test_a_build_inside_a_slot_takes_none(self) -> None:
        for order in range(build_slot.LIMIT):
            self.other("running", order, self.sleeper())
        os.environ[build_slot.HELD] = "outer"
        with build_slot.slot("cargo test"):
            self.assertEqual(len(build_slot.records()), build_slot.LIMIT)

    def test_the_override_starts_past_the_limit_and_keeps_its_reason(self) -> None:
        for order in range(build_slot.LIMIT):
            self.other("running", order, self.sleeper())
        os.environ[build_slot.NOW] = LONG_REASON
        with build_slot.slot("cargo build"):
            mine = [r for r in build_slot.records() if r["pid"] == os.getpid()]
            self.assertEqual([(r["state"], r["now"]) for r in mine], [("running", LONG_REASON)])

    def test_the_override_refuses_a_short_reason(self) -> None:
        os.environ[build_slot.NOW] = "urgent"
        with self.assertRaises(SystemExit):
            with build_slot.slot("cargo build"):
                self.fail("started")
        self.assertEqual(list(self.folder.glob("*.json")), [])

    def test_an_override_build_counts_against_the_limit(self) -> None:
        for order in range(build_slot.LIMIT - 1):
            self.other("running", order, self.sleeper())
        now = self.other("running", 5, self.sleeper())
        now["now"] = LONG_REASON
        build_slot.write(now)
        self.assertFalse(build_slot.take(self.mine(10)))

    def test_a_holder_killed_inside_a_decision_leaves_no_lock(self) -> None:
        code = ("import sys, time; sys.path.insert(0, sys.argv[1]); import build_slot; "
                "from pathlib import Path; build_slot.FOLDER = Path(sys.argv[2]); "
                "cm = build_slot.decision(); cm.__enter__(); print('held', flush=True); "
                "time.sleep(60)")
        holder = subprocess.Popen(
            [sys.executable, "-c", code, str(SCRIPT.parent), str(self.folder)],
            stdout=subprocess.PIPE, text=True)
        self.addCleanup(holder.stdout.close)
        self.addCleanup(holder.wait)
        self.addCleanup(holder.kill)
        self.assertEqual(holder.stdout.readline().strip(), "held")
        with open(self.folder / ".lock", "a+b") as handle:
            self.assertFalse(build_slot.try_lock(handle), "a decision holds the OS's lock")
        holder.kill()
        holder.wait(timeout=120)
        with build_slot.decision():
            pass  # freed when its holder died: a lock left behind would wait forever here

    def test_cargo_fmt_takes_no_slot(self) -> None:
        with mock.patch.object(build_slot, "slot", side_effect=AssertionError("took a slot")), \
                mock.patch.object(build_slot.subprocess, "run") as run:
            run.return_value.returncode = 0
            self.assertEqual(build_slot.main(["cargo", "fmt", "--all"]), 0)

    def test_the_command_runs_in_its_slot_and_its_exit_code_is_kept(self) -> None:
        env = {**os.environ, "TMPDIR": str(self.folder), "TEMP": str(self.folder),
               "TMP": str(self.folder)}
        code = ("import os, sys; print(os.environ['UTW_BUILD_SLOT']); "
                "print(sum(n.endswith('.json') for n in os.listdir(sys.argv[1]))); sys.exit(3)")
        done = subprocess.run(
            [sys.executable, str(SCRIPT), sys.executable, "-c", code,
             str(self.folder / "utw_build_slots")],
            check=False, capture_output=True, text=True, env=env, timeout=120)
        self.assertEqual(done.returncode, 3, done.stderr)
        held, count = done.stdout.split()
        self.assertRegex(held, r"^\d+_\d+$")
        self.assertEqual(count, "1")
        self.assertEqual(list((self.folder / "utw_build_slots").glob("*.json")), [])


if __name__ == "__main__":
    unittest.main()
