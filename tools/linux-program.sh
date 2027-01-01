#!/bin/sh
# The Linux program for pack-linux.sh, on the machine that builds it: on-linux.sh starts this there, in a
# place that nobody has built in before. Leaves instagib-small, for players, and instagib, with its line
# numbers, in CARGO_TARGET_DIR/release.
set -eu
built=${CARGO_TARGET_DIR:?}/release
# Should it have been built in all the same: nothing of the last time is taken for this one's.
rm -rf "$built"
[ ! -e assets/recorded.pack ] || tools/recordings.sh check assets
cargo build --quiet --release -p instagib
strip --strip-debug -o "$built/instagib-small" "$built/instagib"
# What it cannot start without. A weak one (w) is only used where it is there.
objdump -T "$built/instagib-small" >"$built/symbols.txt"
newest=$(grep -v ' w ' "$built/symbols.txt" | grep -o 'GLIBC_2\.[0-9]*' | sort -t. -k2 -n | tail -1)
if [ "${newest#GLIBC_2.}" -gt 35 ]; then
  echo "it wants $newest" >&2
  exit 1
fi
# It says so itself when the recordings are not the ones this commit wants.
"$built/instagib-small" --self-check
