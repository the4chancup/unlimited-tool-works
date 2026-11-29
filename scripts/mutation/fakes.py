"""Fakes shared by the scripts' tests: `completed` builds a fake's
`CompletedProcess` shaped as the real call shapes it."""

import subprocess


def completed(
    args, kwargs: dict, returncode: int = 0, stdout: str = "", stderr: str = ""
) -> subprocess.CompletedProcess:
    """What `subprocess.run(args, **kwargs)` returns for a process that
    printed `stdout` and `stderr` and exited `returncode`, shaped as the real
    call shapes it: with `capture_output`, the output as text when the call
    passes `text=True` or an `encoding`, as bytes otherwise; without it, no
    output (None); with `check=True`, a nonzero code raises
    `CalledProcessError`. A fake of a `subprocess.run`-shaped call (an `ssh`,
    a `git`) builds its result here, so a call that stops asking for its
    output or its check fails as it would for real."""
    out = err = None
    if kwargs.get("capture_output"):
        as_text = kwargs.get("text") or kwargs.get("encoding")
        out, err = (stdout, stderr) if as_text else (stdout.encode(), stderr.encode())
    if kwargs.get("check") and returncode != 0:
        raise subprocess.CalledProcessError(returncode, args, out, err)
    return subprocess.CompletedProcess(args, returncode, out, err)
