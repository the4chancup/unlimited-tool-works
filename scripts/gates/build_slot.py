"""The build slots: at most `LIMIT` builds at once on this machine, started in the order they
asked. Usage:
    python scripts/gates/build_slot.py <command...>    run the command in a slot
    python scripts/gates/build_slot.py --status        the builds running and waiting

A build is a command that compiles: the justfile's lines that do start with `{{build}}`, which
names this script on Windows and nothing elsewhere, and this PC's mutation lane takes a slot
for each shard it runs. A build waits while `LIMIT` builds run
or a build that asked earlier still waits, then holds its slot until it ends. A build started
inside a slot (a script's own `just` calls) takes none: the slot sets `HELD` in its children's
environment, so a build never waits on itself. `cargo fmt` compiles nothing and takes none.

`UTW_BUILD_NOW="<why>"` in the environment starts a time-sensitive build at once, past the
limit (a test build someone waits on): `<why>` is a sentence of at least
`NOW_MIN_REASON` characters, printed and kept in the build's record. The build still counts
while it runs, so the builds waiting behind it wait for it too.

Each build is a JSON record in `FOLDER`, written through a temp file and `os.replace`, and
removed when the build ends. A record whose process is gone (killed while it waited or ran)
is removed by the next build that reads it: a process is matched by its id and its start
time, so another process given the same id later is not taken for it. Whether a waiting
build may start is decided under the OS's lock on a file in `FOLDER`, so two builds never
both take the last slot. Records are read and removed under it too, since Windows removes no
file that another process is reading.
"""

import ctypes
import json
import os
import subprocess
import sys
import tempfile
import time
from contextlib import contextmanager
from pathlib import Path

LIMIT = 3
# One folder for the machine's builds, whichever worktree they run in.
FOLDER = Path(tempfile.gettempdir()) / "utw_build_slots"
NOW = "UTW_BUILD_NOW"
NOW_MIN_REASON = 30
HELD = "UTW_BUILD_SLOT"
POLL_SECONDS = 5
STILL_ACTIVE = 259


def process_start(pid: int) -> int | None:
    """When process `pid` started, in the system's own units, or None when no such process
    runs."""
    if os.name == "nt":
        kernel = ctypes.WinDLL("kernel32")
        kernel.OpenProcess.restype = ctypes.c_void_p
        kernel.GetExitCodeProcess.argtypes = [ctypes.c_void_p, ctypes.POINTER(ctypes.c_ulong)]
        kernel.GetProcessTimes.argtypes = [ctypes.c_void_p] + [ctypes.POINTER(ctypes.c_ulonglong)] * 4
        kernel.CloseHandle.argtypes = [ctypes.c_void_p]
        handle = kernel.OpenProcess(0x1000, False, pid)  # PROCESS_QUERY_LIMITED_INFORMATION
        if not handle:
            return None
        try:
            code = ctypes.c_ulong()
            times = [ctypes.c_ulonglong() for _ in range(4)]
            if not kernel.GetExitCodeProcess(handle, ctypes.byref(code)) or code.value != STILL_ACTIVE:
                return None
            if not kernel.GetProcessTimes(handle, *(ctypes.byref(t) for t in times)):
                return None
            return times[0].value
        finally:
            kernel.CloseHandle(handle)
    try:
        stat = Path(f"/proc/{pid}/stat").read_text(encoding="utf-8")
    except OSError:
        return None
    # The fields after the command's name, which is in brackets and may hold spaces: the state
    # first, the start time twentieth.
    fields = stat.rsplit(")", 1)[1].split()
    return None if fields[0] == "Z" else int(fields[19])


def try_lock(handle) -> bool:
    """Take the OS lock on `handle`'s first byte without waiting; False when another
    process holds it. The OS releases it when its process ends, killed or not."""
    handle.seek(0)
    try:
        if os.name == "nt":
            import msvcrt

            msvcrt.locking(handle.fileno(), msvcrt.LK_NBLCK, 1)
        else:
            import fcntl

            fcntl.flock(handle, fcntl.LOCK_EX | fcntl.LOCK_NB)
    except OSError:
        return False
    return True


def unlock(handle) -> None:
    handle.seek(0)
    if os.name == "nt":
        import msvcrt

        msvcrt.locking(handle.fileno(), msvcrt.LK_UNLCK, 1)
    else:
        import fcntl

        fcntl.flock(handle, fcntl.LOCK_UN)


@contextmanager
def decision():
    """The lock for one decision (a few milliseconds), held through `try_lock`: a
    holder killed inside it leaves no lock behind."""
    FOLDER.mkdir(parents=True, exist_ok=True)
    with open(FOLDER / ".lock", "a+b") as handle:
        while not try_lock(handle):
            time.sleep(0.05)
        try:
            yield
        finally:
            unlock(handle)


def write(record: dict) -> None:
    path = FOLDER / f"{record['id']}.json"
    tmp = path.with_suffix(".tmp")
    tmp.write_text(json.dumps(record, indent=1), encoding="utf-8", newline="\n")
    os.replace(tmp, path)


def records() -> list[dict]:
    """The live builds, oldest first; a dead one's record is removed on the way."""
    live = []
    for path in sorted(FOLDER.glob("*.json")):
        try:
            record = json.loads(path.read_text(encoding="utf-8"))
        except FileNotFoundError:  # its build ended while the folder was read
            continue
        if process_start(record["pid"]) == record["start"]:
            live.append(record)
        else:
            path.unlink(missing_ok=True)
    return live


def take(record: dict) -> bool:
    """Whether the waiting build `record` may start now, marking it running if so."""
    with decision():
        found = records()
        running = sum(r["state"] == "running" for r in found)
        first = next(r for r in found if r["state"] == "waiting")
        if running >= LIMIT or first["id"] != record["id"]:
            return False
        record["state"] = "running"
        write(record)
        return True


@contextmanager
def slot(name: str):
    """Hold a build slot for the `with` block, waiting for one first (the module's docstring)."""
    if os.environ.get(HELD):
        yield
        return
    reason = os.environ.get(NOW, "").strip()
    if reason and len(reason) < NOW_MIN_REASON:
        sys.exit(f"build slot: {NOW} must say in a sentence why this build cannot wait "
                 f"(at least {NOW_MIN_REASON} characters)")
    FOLDER.mkdir(parents=True, exist_ok=True)
    pid = os.getpid()
    record = {"id": f"{time.time_ns()}_{pid}", "pid": pid, "start": process_start(pid),
              "name": name, "cwd": os.getcwd(), "state": "running" if reason else "waiting"}
    if reason:
        record["now"] = reason
    write(record)
    try:
        if reason:
            print(f"build slot: started past the limit: {reason}", flush=True)
        elif not take(record):
            print(f"build slot: waiting, since {LIMIT} builds run or others asked first "
                  "(scripts/gates/build_slot.py --status)", flush=True)
            while not take(record):
                time.sleep(POLL_SECONDS)
            print("build slot: started", flush=True)
        os.environ[HELD] = record["id"]
        yield
    finally:
        os.environ.pop(HELD, None)
        with decision():
            (FOLDER / f"{record['id']}.json").unlink(missing_ok=True)


def status() -> None:
    with decision():
        found = records()
    if not found:
        print("no build runs or waits")
    for record in found:
        now = f" (past the limit: {record['now']})" if "now" in record else ""
        print(f"{record['state']}{now}  {record['cwd']}: {record['name']}")


def main(argv: list[str]) -> int:
    if argv == ["--status"]:
        status()
        return 0
    if not argv:
        sys.exit(__doc__)
    if argv[:2] == ["cargo", "fmt"]:
        return subprocess.run(argv, check=False).returncode
    with slot(" ".join(argv)):
        return subprocess.run(argv, check=False).returncode


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
