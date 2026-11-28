#!/bin/bash
# `just gates` on one commit in WSL, as the build user (`scripts/gates/wsl_gates.py` starts it),
# in a clone of its own on WSL's disk: a build under /mnt/c is far slower, and the clone keeps
# its `target/` between runs.
# usage: wsl_gates.sh <git dir> <commit> <trim GB>
set -euo pipefail
gitdir=$1 commit=$2 trim_gb=$3
setup="run scripts/release/wsl/setup.sh as root (its first lines say how)"
[ -f "$HOME/.cargo/env" ] || { echo "gates-wsl: no Rust for $(whoami): $setup"; exit 2; }
. "$HOME/.cargo/env"
# The gates' Python is the venv with CI's packages; ~/bin holds the build's Python.
export PATH="$HOME/gates/venv/bin:$HOME/bin:$PATH" CARGO_BUILD_JOBS=4
[ -x "$HOME/gates/venv/bin/python3" ] || { echo "gates-wsl: no gates venv for $(whoami): $setup"; exit 2; }
[ -x "$HOME/.cargo/bin/just" ] || { echo "gates-wsl: no just for $(whoami): $setup"; exit 2; }
dir=$HOME/gates/utw
mkdir -p "$(dirname "$dir")"
# One run at a time: a second would move the clone under the first's gates.
exec 9>"$dir.lock"
flock -n 9 || { echo "gates-wsl: another run holds $dir; start this one when it ends"; exit 2; }
# A temp folder of the gates' own, emptied here under the lock: the tests leave files in it,
# which would pile up in /tmp, where `just test-wsl` runs as this user too.
tmp=$HOME/gates/tmp
rm -rf "$tmp"
mkdir -p "$tmp"
export TMPDIR=$tmp
if [ ! -d "$dir/.git" ]; then
    git clone --quiet --no-checkout "$gitdir" "$dir"
fi
cd "$dir"
# The checkpoint refs too: `just pipeline` gates the commit its checkpoint just moved
# refs/checkpoints/gated to, which an amend of main's HEAD meanwhile leaves on no branch.
git fetch --quiet "$gitdir" '+refs/heads/*:refs/remotes/source/*' \
    '+refs/checkpoints/*:refs/remotes/source-checkpoints/*'
# The commit's files alone, with no leftover of an earlier run (a gate reads every file
# under crates/ and docs/), and target/ kept for its builds; past trim_gb its caches and
# older builds go, as `just pipeline` trims its trees; as there, a failed trim stops nothing.
git checkout --quiet --force --detach "$commit"
git clean -ffdxq -e /target/
python3 scripts/builds/clear_caches.py --over "$trim_gb" main ||
    echo "gates-wsl: the trim of target/ failed; the gates run without it"
echo "gates-wsl: commit $(git rev-parse --short HEAD), $(nproc) cores"
start=$(date +%s)
set +e
just gates
code=$?
set -e
echo "gates-wsl: exit $code after $(( $(date +%s) - start )) s; target/ $(du -sh target 2>/dev/null | cut -f1)"
exit $code
