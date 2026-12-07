#!/bin/bash
# Builds and installs the cargo-mutants this project runs, 27.1.0+utw.1: the v27.1.0 tag with
# cargo_mutants_utw.patch applied (upstream's fix for name filters on struct-field deletion
# mutants, not in a release yet; DECISIONS.md, 2026-12-07). Run the same way on this PC (Git Bash)
# and on the VPS, so `driver.send`'s version check finds the same version on both.
# Usage: bash install_cargo_mutants.sh <patch> <new folder for the source>
set -euo pipefail
patch=$1
source=$2
if [ -e "$source" ]; then
    echo "$source exists: name a new folder" >&2
    exit 1
fi
git clone --quiet --branch v27.1.0 --depth 1 https://github.com/sourcefrog/cargo-mutants "$source"
git -C "$source" apply "$(realpath "$patch")"
cargo install --locked --path "$source"
cargo mutants --version
