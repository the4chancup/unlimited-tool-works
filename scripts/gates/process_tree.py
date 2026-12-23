"""Stopping a process and every process it started, for the scripts that put a time limit on
a run: the mutation passes' cargo and test processes, `run_tests.py`'s test binaries and
`temp_alias.py`'s script tests. Standard library only: the mutation scripts also run on the
VPS, which has no psutil."""

import os
import signal
import subprocess
from pathlib import Path


def stat_fields(stat: str) -> list[str]:
    """The fields of a `/proc/<pid>/stat` line after the command name, from the state on
    (`[state, ppid, pgrp, session, ...]`): the name can hold spaces and parentheses itself,
    so the fields are counted after the line's last `)`."""
    return stat[stat.rindex(")") + 1:].split()


def kill_session(pid: int) -> None:
    """SIGKILL to every process in the session `pid` leads, `pid` included. `pid` must not
    be reaped yet: a reaped pid can be reused by an unrelated session's leader. A process
    whose stat cannot be read or that exits first is skipped."""
    for stat in Path("/proc").glob("[0-9]*/stat"):
        try:
            if int(stat_fields(stat.read_text())[3]) == pid:
                os.kill(int(stat.parent.name), signal.SIGKILL)
        except OSError:
            continue


def descendants(pid: int) -> list[int]:
    """Every process under `pid` in `/proc`, each before its own descendants. A process whose
    stat cannot be read, or that exits first, is left out."""
    children: dict[int, list[int]] = {}
    for stat in Path("/proc").glob("[0-9]*/stat"):
        try:
            parent = int(stat_fields(stat.read_text())[1])
        except OSError:
            continue
        children.setdefault(parent, []).append(int(stat.parent.name))
    found: list[int] = []
    todo = [pid]
    while todo:
        for child in children.get(todo.pop(), []):
            found.append(child)
            todo.append(child)
    return found


def kill_tree(proc: subprocess.Popen) -> None:
    """Kill `proc` and every process it started, then reap `proc`, which must not be reaped
    yet: its pid could then name another process.

    On Windows `taskkill /T` follows each process's parent. On Linux, when `proc` leads a
    session of its own (`start_new_session`), every process in that session dies: this
    reaches one whose parent ended first, and nextest's test processes, which each sit in a
    process group of their own. Otherwise the tree is listed before anything dies, while
    each process still has its parent, and every process on the list is killed. Following
    parents, on Windows or in the listing, misses a process whose parent ended before the
    kill: only the session reaches one. A process-group kill is never used here, since a
    `proc` started without a group of its own shares the caller's."""
    if os.name == "nt":
        subprocess.run(["taskkill", "/F", "/T", "/PID", str(proc.pid)], check=False, capture_output=True)
    elif os.getsid(proc.pid) == proc.pid:
        kill_session(proc.pid)
    else:
        for pid in [proc.pid, *descendants(proc.pid)]:
            try:
                os.kill(pid, signal.SIGKILL)
            except ProcessLookupError:
                pass
    proc.wait()
