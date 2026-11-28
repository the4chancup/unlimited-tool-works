"""Tests of `process_tree.py`: `python scripts/gates/process_tree_test.py`."""

import os
import subprocess
import sys
import tempfile
import threading
import time
import unittest
from pathlib import Path

import psutil

sys.path.insert(0, str(Path(__file__).resolve().parent))
from process_tree import kill_tree, stat_fields  # noqa: E402

# CONTRIBUTING.md "A test fails, it never hangs": one bound for every wait on another process.
BOUND = 120

# Every fixture process ignores SIGTERM, so only a kill that cannot be caught ends it, and
# sleeps an hour, so none ends by itself while a test waits for the kill.
IGNORE_TERM = "import signal; signal.signal(signal.SIGTERM, signal.SIG_IGN)\n"

# Run as `python chain.py <folder> <depth>`: writes its pid to `<folder>/<depth>`, starts the
# next level down while `depth` is above 1, then sleeps.
CHAIN = IGNORE_TERM + """import os, subprocess, sys, time
folder, depth = sys.argv[1], int(sys.argv[2])
if depth > 1:
    subprocess.Popen([sys.executable, __file__, folder, str(depth - 1)])
open(os.path.join(folder, f"{depth}.tmp"), "w").write(str(os.getpid()))
os.replace(os.path.join(folder, f"{depth}.tmp"), os.path.join(folder, str(depth)))
time.sleep(3600)
"""

# Run as `python orphan.py <folder>`, in a session of its own: starts a middle process that
# starts the last one, which moves to a process group of its own, as nextest's test
# processes do; the middle one then ends, so the last one's parent is gone. Writes the last
# one's pid to `<folder>/orphan` once the middle one has ended, then sleeps.
ORPHAN = IGNORE_TERM + """import os, subprocess, sys, time
folder, role = sys.argv[1], sys.argv[2:]
if role == ["last"]:
    os.setpgid(0, 0)
    time.sleep(3600)
elif role == ["middle"]:
    last = subprocess.Popen([sys.executable, __file__, folder, "last"], stdout=subprocess.DEVNULL)
    print(last.pid)
else:
    middle = subprocess.Popen([sys.executable, __file__, folder, "middle"],
                              stdout=subprocess.PIPE, text=True)
    pid = middle.communicate()[0].strip()
    open(os.path.join(folder, "orphan.tmp"), "w").write(pid)
    os.replace(os.path.join(folder, "orphan.tmp"), os.path.join(folder, "orphan"))
    time.sleep(3600)
"""


def script(folder: str, name: str, body: str) -> str:
    path = Path(folder) / name
    path.write_text(body, encoding="utf-8")
    return str(path)


def dead(pid: int) -> bool:
    """`pid` is gone or a zombie (killed, not yet reaped)."""
    try:
        return psutil.Process(pid).status() == psutil.STATUS_ZOMBIE
    except psutil.NoSuchProcess:
        return True


class KillTree(unittest.TestCase):
    def wait_for(self, path: Path, deadline: float) -> int:
        while not path.exists():
            self.assertLess(time.monotonic(), deadline, f"no {path.name} written")
            time.sleep(0.05)
        return int(path.read_text())

    def wait_dead(self, pid: int, what: str) -> None:
        deadline = time.monotonic() + BOUND
        while not dead(pid):
            self.assertLess(time.monotonic(), deadline, f"{what} survived the tree kill")
            time.sleep(0.05)

    def kill_within_bound(self, proc: subprocess.Popen) -> None:
        """`kill_tree(proc)` on a thread: a kill that only waits for `proc` would return once
        the fixture ends by itself, an hour on, past every bound."""
        thread = threading.Thread(target=kill_tree, args=(proc,), daemon=True)
        thread.start()
        thread.join(BOUND)
        self.assertFalse(thread.is_alive(), "kill_tree is still running")

    def end_all(self, proc: subprocess.Popen, *pids: int) -> None:
        """Ends `proc`, everything under it and `pids`, whatever the code under test did, then
        reaps `proc`: a failed test leaves nothing running."""
        tree = []
        try:
            tree = psutil.Process(proc.pid).children(recursive=True)
        except psutil.NoSuchProcess:
            pass
        for pid in {proc.pid, *pids, *(child.pid for child in tree)}:
            try:
                psutil.Process(pid).kill()
            except psutil.NoSuchProcess:
                pass
        proc.wait()

    def test_stat_fields_are_counted_after_a_command_name_holding_parens(self):
        stat = "1234 (a) (b) S 5678 90 4242 0 -1 4194304 100 0 0 0 20 0 1 0 25 0"
        self.assertEqual(stat_fields(stat)[:4], ["S", "5678", "90", "4242"])

    def test_without_a_session_of_its_own_the_whole_chain_dies_and_is_reaped(self):
        # Three levels, so a kill of the direct children alone leaves the last one. The
        # chain shares this process's group and session: a group or session kill would end
        # this test itself.
        with tempfile.TemporaryDirectory() as tmp:
            proc = subprocess.Popen([sys.executable, script(tmp, "chain.py", CHAIN), tmp, "3"])
            pids = []
            try:
                deadline = time.monotonic() + BOUND
                for depth in (2, 1):
                    pids.append(self.wait_for(Path(tmp) / str(depth), deadline))
                self.kill_within_bound(proc)
                self.assertIsNotNone(proc.returncode, "the process itself is reaped")
                for depth, pid in zip((2, 1), pids):
                    self.wait_dead(pid, f"level {depth}")
            finally:
                self.end_all(proc, *pids)

    @unittest.skipUnless(sys.platform == "linux", "sessions read from /proc")
    def test_in_a_session_of_its_own_a_process_whose_parent_ended_first_dies_too(self):
        with tempfile.TemporaryDirectory() as tmp:
            proc = subprocess.Popen([sys.executable, script(tmp, "orphan.py", ORPHAN), tmp],
                                    start_new_session=True)
            orphan = None
            try:
                deadline = time.monotonic() + BOUND
                orphan = self.wait_for(Path(tmp) / "orphan", deadline)
                # The premises: neither a walk down from `proc` nor a kill of `proc`'s group
                # reaches it, so only the session can.
                while os.getpgid(orphan) != orphan:
                    self.assertLess(time.monotonic(), deadline, "it never left the group")
                    time.sleep(0.05)
                self.assertNotEqual(psutil.Process(orphan).ppid(), proc.pid)
                self.assertEqual(os.getsid(orphan), proc.pid)
                self.kill_within_bound(proc)
                self.assertIsNotNone(proc.returncode, "the process itself is reaped")
                self.wait_dead(orphan, "the orphan")
            finally:
                self.end_all(proc, *([orphan] if orphan else []))


if __name__ == "__main__":
    unittest.main()
