"""`just gates-remote`: `just gates` run on the mutants host (`STUDIO_MUTANTS_REMOTE`)
against the whole working tree, for while this machine should not carry the
load (the gates' build once crashed it under memory pressure).

The mutation driver's VPS lane builds on the same host, so the run first makes
the lane's hold (`mutants.VPS_HOLD`) and waits for the shard it is running
(`mutants.SHARD_UNIT`) to end. The hold names the run's process. A hold
already there stays when it was made by hand (empty) or by a run still going;
one naming a process that no longer runs was left by a run that ended without
deleting it (killed, or its deletion failed), so this run takes it over. The
run deletes the hold it made or took over when it ends.

The tree goes over as a snapshot (`mutants.snapshot`, `mutants.transfer`) into
the host's clone, so this refuses to start while other gates run there, or a
shard the lane started just before its hold landed is running —
the refusal's check through the unit's whole run (the `--wait --pipe` call)
and the `target/` removal under the remote lock
(`mutants.REMOTE_LOCK`, `mutants.remote_refusal`), so gates launched meanwhile
wait rather than racing the clone. The whole gates' build cache, the clone's
`target/`, is removed when they end (`remote_clean_target.sh`), since it held
the disk under the mutation runs' floor; `just remote` keeps it, so a crate's
reruns build incrementally. The gates run as the transient
service `mutants.GATES_UNIT`, memory-capped (`mutants.remote_memory_max`) and
CPU-idle like a driver shard (the host's production Fluxer instance comes
first), synchronously:
`systemd-run --wait --pipe` streams their output here and returns their exit
code. A dropped connection or a Ctrl+C ends the run here, not there — Rust
binaries ignore SIGPIPE, so the closed pipe never tells the unit: the run
below stops it once, best effort, and the next run's refusal waits for
whatever survives. Unlike a mutation run, a rerun loses nothing.

The host runs the justfile's own `gates` recipe, with `just` installed in
`~/.cargo/bin` at this machine's version (`cargo install --locked just@<version>`,
as cargo-mutants is), so the two never parse the justfile differently; a run
refuses when the versions differ.

`just remote <command>` runs one `cargo` or `just` command there instead of the
whole gates, the same way (`just remote cargo test -p save_editor`), for
crate-scoped runs while this machine should not carry them. Only those two
programs: the clone is a build tree, and anything else is a typo or belongs on
this machine.

`remote_gates.py --check` only asks whether the gates could start now, and
prints why not: the refusal above, with the lane's running shard left out,
since the gates wait for it. A pipeline asks before it starts them beside its
checkpoint (`bonsai.toml`, `[[pipeline.route]]`), so a remote that cannot take
them refuses the run before anything starts.
"""

import os
import shlex
import subprocess
import sys
import time
from pathlib import Path

import psutil

import mutants

GATES_JOB = f"{mutants.REMOTE_BASE}/gates.sh"
CLEAN_TARGET = Path(__file__).with_name("remote_clean_target.sh")
# The recipes `just remote just <recipe>` refuses: each reads the diff or the
# messages since a base, which the remote's HEAD — the snapshot commit —
# empties or misreads (`commit-messages` reads the snapshot's own message).
CHANGED_RECIPES = ("gates-changed", "test-changed", "commit-messages")


def main(command: list[str]) -> int:
    if command == ["--check"]:
        return check()
    if command and command[0] not in ("cargo", "just"):
        print(f"runs a cargo or just command, not {command[0]!r}")
        return 1
    if command[:1] == ["just"] and len(command) > 1 and command[1] in CHANGED_RECIPES:
        print(
            f"`just {command[1]}` reads the commits since a base, which the remote's "
            "snapshot commit makes meaningless: `just gates-remote` runs the whole "
            "gates there, `just remote cargo test -p <crate>` one crate's tests"
        )
        return 1
    # Quoted for the host's bash: a test filter or `-- --nocapture` passes through as typed.
    run_line = shlex.join(command) if command else "just gates"
    host = mutants.remote_host()
    if host is None:
        print("STUDIO_MUTANTS_REMOTE is not set")
        return 1
    # Before the lock's wait, as every entry point does: the run measures the
    # tree as it stood when its command started, whatever is edited meanwhile.
    tree = mutants.working_tree()
    hold = status_call(
        host,
        f"if [ -e {mutants.VPS_HOLD} ]; then echo kept $(cat {mutants.VPS_HOLD}); "
        f"else echo {os.getpid()} > {mutants.VPS_HOLD} && echo made; fi",
        capture_output=True, text=True,
    )
    if hold.returncode == 255:
        print(f"cannot reach {host}")
        return 1
    made = take_hold(host, hold.stdout)
    try:
        waiting = False
        while (
            shard := status_call(host, f"systemctl is-active --quiet {mutants.SHARD_UNIT}")
        ).returncode == 0:
            if not waiting:
                print(
                    "waiting for the mutation driver's VPS shard to end (its lane is held)",
                    flush=True,
                )
                waiting = True
            time.sleep(mutants.LOCK_POLL_SECONDS)
        if shard.returncode == 255:
            print(f"cannot reach {host}")
            return 1
        return run_on_host(host, tree, command, run_line)
    finally:
        if made:
            if status_call(host, f"rm -f {mutants.VPS_HOLD}").returncode != 0:
                print(
                    f"could not delete {mutants.VPS_HOLD} on {host}: the VPS lane takes "
                    "no new shard until it is deleted"
                )


def check() -> int:
    """`--check`: prints why the remote cannot take the gates now and returns 1, or returns
    0. An unset `STUDIO_MUTANTS_REMOTE` is such a refusal."""
    host = mutants.remote_host()
    if host is None:
        print("STUDIO_MUTANTS_REMOTE is not set")
        return 1
    # `remote_refusal` empties the host's tmp folder, so it runs under the remote lock, which
    # keeps the gates from placing work there meanwhile. A running shard of the driver's VPS
    # lane is no reason to refuse here: the gates hold the lane and wait for the shard, and
    # refusing would stop nearly every run made while the driver works.
    with mutants.run_lock(mutants.REMOTE_LOCK):
        refusal = mutants.remote_refusal(host, lane_shard=False)
    if refusal:
        print(f"the remote cannot take the gates now: {refusal}")
        return 1
    return 0


def take_hold(host: str, answer: str) -> bool:
    """Whether this run deletes the VPS lane's hold when it ends, from the hold call's
    `answer`: it made the hold, or the hold names a process of this machine that no longer
    runs and it takes the hold over, writing its own process there. A hold made by hand
    (empty), by a run still going, or one the takeover's write failed on stays."""
    word, _, owner = answer.strip().partition(" ")
    if word == "made":
        return True
    if not owner.isdigit() or psutil.pid_exists(int(owner)):
        return False
    left = f"{mutants.VPS_HOLD} on {host} names process {owner}, which no longer runs"
    if status_call(host, f"echo {os.getpid()} > {mutants.VPS_HOLD}").returncode != 0:
        print(f"{left}, and this run could not take it over: it stays", flush=True)
        return False
    print(f"{left}: this run takes it over", flush=True)
    return True


def status_call(host: str, remote: str, **kwargs) -> subprocess.CompletedProcess:
    """`mutants.ssh` for a short call, stopped after
    `mutants.POLL_CALL_TIMEOUT_SECONDS`: such a call once hung for hours with the
    link up, which ssh's keepalives never notice. A call stopped so reads as one
    that could not reach the host (exit 255)."""
    try:
        return mutants.ssh(host, remote, timeout=mutants.POLL_CALL_TIMEOUT_SECONDS, **kwargs)
    except subprocess.TimeoutExpired:
        return subprocess.CompletedProcess([host, remote], 255, stdout="", stderr="")


def run_on_host(host: str, tree: str, command: list[str], run_line: str) -> int:
    """`run_line` run on `host` against `tree`, under the remote lock (the
    module's docstring says how). Returns the run's exit code."""
    with mutants.run_lock(mutants.REMOTE_LOCK):
        # The refusal still covers a running shard: a lane that checked its hold
        # just before the hold landed can start one after the wait's last poll.
        refusal = mutants.remote_refusal(host)
        if refusal is not None:
            print(refusal)
            return 1
        local_just = subprocess.run(
            ["just", "--version"], check=True, capture_output=True, text=True
        ).stdout.strip()
        probe = status_call(host, "~/.cargo/bin/just --version", capture_output=True, text=True)
        if probe.returncode == 255:
            print(f"cannot reach {host}")
            return 1
        remote_just = probe.stdout.strip()
        if local_just != remote_just:
            print(
                f"just versions differ: local {local_just}, remote {remote_just or 'none'}; fix: "
                f"cargo install --locked just@{local_just.split()[-1]} on the remote"
            )
            return 1
        # The pre-wait tree, committed to `REMOTE_REF` here under the lock.
        mutants.snapshot(tree)
        remote_head, remote_tree = mutants.remote_state(host)
        if remote_tree == tree:
            print("remote tree up to date", flush=True)
        else:
            mutants.transfer(host, remote_head)
        job = (
            "set -e\n"
            ". ~/.cargo/env\n"
            # On disk, not the tmpfs `/tmp`, which counts against the unit's memory
            # (`mutants.REMOTE_TMPDIR`); the CLI tests write a sandbox export each.
            f'export TMPDIR="{mutants.REMOTE_TMPDIR}" && mkdir -p "$TMPDIR"\n'
            f"nice -n 19 ionice -c3 {run_line}\n"
        )
        # A file, not bash's stdin, which a test reading stdin would eat lines of.
        mutants.ssh(
            host,
            f"cat > {GATES_JOB}",
            # Bytes, not text: a CRLF in the script would break bash on the host.
            input=job.encode("utf-8"),
            check=True,
            timeout=mutants.POLL_CALL_TIMEOUT_SECONDS,
        )
        memory_max = mutants.remote_memory_max(host)
        print(f"running `{run_line}` on {host}", flush=True)
        # The `--wait --pipe` call is the unit's whole run: the remote lock
        # stays held through it, so other gates wait rather than racing the
        # clone mid-gates.
        interrupted = False
        try:
            run = mutants.ssh(
                host,
                f"sudo -n systemd-run --unit={mutants.GATES_UNIT} --uid=debian --wait --pipe "
                f"--collect -p MemoryMax={memory_max} -p MemorySwapMax=0 -p CPUWeight=idle "
                f'--working-directory="$HOME/studio-mutants/tree" /bin/bash {GATES_JOB} '
                "< /dev/null",
                # No bound: the call lasts as long as the gates do, which no
                # fixed bound fits. A dropped link ends it with ssh's 255 (below).
                timeout=None,
            )
            code = run.returncode
        except KeyboardInterrupt:
            interrupted, code = True, 130
        if interrupted or code == 255:
            # The unit may still run: its Rust binaries ignore SIGPIPE, so the
            # closed pipe never reached it. One stop call, best effort — on a
            # dropped link it may not get through either.
            print(
                f"{'interrupted' if interrupted else 'the link dropped'}; "
                f"stopping {mutants.GATES_UNIT} on {host}",
                flush=True,
            )
            try:
                mutants.ssh(
                    host,
                    f"sudo -n systemctl stop {mutants.GATES_UNIT}",
                    timeout=mutants.POLL_CALL_TIMEOUT_SECONDS,
                )
            except subprocess.TimeoutExpired:
                pass
        print(f"`{run_line}` on {host}: exit {code}")
        if not command:
            # The whole gates leave a 30 GB build cache, which put the disk under the mutation
            # runs' free floor, so the next pipeline was refused every time: a
            # cold build costs those gates a few minutes, a refusal a whole run. The removal
            # itself stays under the remote lock: it deletes `target/` under the clone a
            # launch's builds would write back into. A failure is printed, not
            # raised: the gates' own exit stands.
            # Bytes in and out, not `text=True`, which refuses the script's bytes.
            clean = mutants.ssh(
                host, "bash -s -- --delete", input=CLEAN_TARGET.read_bytes(),
                capture_output=True, timeout=mutants.TRANSFER_TIMEOUT_SECONDS,
            )
            if clean.returncode != 0:
                said = (clean.stdout + clean.stderr).decode(errors="replace").strip()
                print(
                    f"the cleanup of the clone's build cache on {host} failed "
                    f"(exit {clean.returncode}): {said}"
                )
    return code


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
