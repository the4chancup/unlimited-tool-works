#!/bin/bash
# `just gates` on one commit in WSL, as the build user (`scripts/gates/wsl_gates.py` starts it),
# in a clone of its own on WSL's disk: a build under /mnt/c is far slower, and the clone keeps
# its `target/` between runs.
# usage: wsl_gates.sh <git dir> <commit>
set -euo pipefail
gitdir=$1 commit=$2
. "$HOME/.cargo/env"
# The gates' Python is the venv with CI's packages; ~/bin holds the build's python3 and Node.
export PATH="$HOME/gates/venv/bin:$HOME/bin:$PATH" CARGO_BUILD_JOBS=4
dir=$HOME/gates/utw
if [ ! -d "$dir/.git" ]; then
    mkdir -p "$(dirname "$dir")"
    git clone --quiet --no-checkout "$gitdir" "$dir"
fi
cd "$dir"
git fetch --quiet "$gitdir" '+refs/heads/*:refs/remotes/source/*'
git checkout --quiet --detach "$commit"
echo "gates-wsl: commit $(git rev-parse --short HEAD), $(nproc) cores"
start=$(date +%s)
set +e
just gates
code=$?
set -e
echo "gates-wsl: exit $code after $(( $(date +%s) - start )) s; target/ $(du -sh target 2>/dev/null | cut -f1)"
exit $code
