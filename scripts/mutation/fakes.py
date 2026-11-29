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
    `CalledProcessError`. An `input` of the wrong kind raises `TypeError`
    (text is the right kind for a call that passes `text=True` or an
    `encoding`, bytes otherwise): the real call fails on it too, and on
    Windows it hangs, its writer thread dead and the child left waiting for
    its input. A fake of a `subprocess.run`-shaped call (an
    `ssh`, a `git`) builds its result here, so a call that stops asking for its
    output or its check, or sends the wrong kind of input, fails as it would
    for real."""
    as_text = bool(kwargs.get("text") or kwargs.get("encoding"))
    data = kwargs.get("input")
    if data is not None and isinstance(data, bytes) == as_text:
        raise TypeError(
            f"input is {type(data).__name__}, but the call reads "
            f"{'text' if as_text else 'bytes'}"
        )
    out = err = None
    if kwargs.get("capture_output"):
        out, err = (stdout, stderr) if as_text else (stdout.encode(), stderr.encode())
    if kwargs.get("check") and returncode != 0:
        raise subprocess.CalledProcessError(returncode, args, out, err)
    return subprocess.CompletedProcess(args, returncode, out, err)
