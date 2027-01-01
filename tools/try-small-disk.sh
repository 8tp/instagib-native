#!/bin/sh
# The updater on a disk that is full, a small one that is thrown away afterwards. No window opens and
# nobody has to be root. One test after the other: each of them fills it.
#
#   tools/try-small-disk.sh                      on a Mac or on Linux
#   tools/on-linux.sh tools/try-small-disk.sh    on Linux, from a Mac
set -eu
cd "$(dirname "$0")/.."
test=$(cargo test -p aim-update --features trial --test small_disk --no-run --message-format=json |
  sed -n 's/.*"executable":"\([^"]*small_disk[^"]*\)".*/\1/p' | tail -1)
work=$(mktemp -d)
mkdir "$work/disk"
if [ "$(uname)" = Darwin ]; then
  hdiutil create -quiet -size 64m -fs APFS -volname aim-small "$work/small.dmg"
  hdiutil attach -quiet -nobrowse -mountpoint "$work/disk" "$work/small.dmg"
  trap 'hdiutil detach -quiet "$work/disk" || true; rm -rf "${work:?}/small.dmg"; rmdir "$work/disk" "$work"' EXIT
  TMPDIR=$work/disk "$test" --ignored --nocapture --test-threads=1
else
  trap 'rmdir "$work/disk" "$work"' EXIT
  unshare -Urm sh -c "mount -t tmpfs -o size=${SMALL_DISK:-40m} tmpfs '$work/disk' &&
    TMPDIR='$work/disk' '$test' --ignored --nocapture --test-threads=1"
fi
