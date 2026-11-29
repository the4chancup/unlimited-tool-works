#!/bin/bash
# Removes the VPS clone's build cache, ~/studio-mutants/tree/target, when `just gates-remote`'s
# whole gates end, or by hand (RUNBOOK "The scratch folder"): only the gates and `just remote`
# build there, while the mutation driver's VPS lane builds in each job's own copy of the tree
# under ~/studio-driver. Nothing else is touched.
# Runs on the host: `ssh <host> "bash -s" < scripts/mutation/remote_clean_target.sh` for a dry run,
# `ssh <host> "bash -s -- --delete" < scripts/mutation/remote_clean_target.sh` to remove. Refuses
# while the gates run, or while a cargo or rustc process of the user builds in the clone's tree
# (a driver shard's builds elsewhere, under ~/studio-driver, and does not count).
set -u
TARGET="$HOME/studio-mutants/tree/target"
[ -d "$TARGET" ] || { echo "no $TARGET"; exit 0; }
[ -f "$TARGET/CACHEDIR.TAG" ] || { echo "$TARGET has no CACHEDIR.TAG; not a cargo target"; exit 1; }
if systemctl is-active --quiet studio-gates; then
  echo "studio-gates is running; nothing done"; exit 1
fi
TREE=$(readlink -f "$HOME/studio-mutants/tree")
for pid in $(pgrep -u "$(id -u)" -x cargo; pgrep -u "$(id -u)" -x rustc); do
  # A process that ends between the listing and the read is skipped.
  cwd=$(readlink -f "/proc/$pid/cwd" 2>/dev/null) || continue
  case "$cwd" in
    "$TREE"|"$TREE/"*)
      echo "a cargo or rustc process is building in $TREE; nothing done"; exit 1 ;;
  esac
done
du -sh "$TARGET"
if [ "${1:-}" = "--delete" ]; then
  rm -rf -- "$TARGET"
  echo "removed $TARGET"
else
  echo "would remove $TARGET"
fi
df -h "$HOME" | tail -1
