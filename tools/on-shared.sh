#!/bin/sh
# Runs a build on a machine with other work on it: last in line, six jobs at
# most, nothing kept for a debugger, and only while the disk has room. With less
# than 25 GB free it does not start, and under 15 GB it stops with all it began.
# on-linux.sh and build-windows.sh run theirs through this.
#
#   JOBS=4 tools/on-shared.sh cargo test -p ig-sim
set -eu
to_start=${ROOM_TO_START:-25}
to_go_on=${ROOM_TO_GO_ON:-15}

room() { df --output=avail -BG "$HOME" | tail -1 | tr -dc 0-9; }

if [ "$(room)" -lt "$to_start" ]; then
  echo "on-shared: $(room) GB free on $(hostname), a build starts with $to_start" >&2
  exit 75
fi
jobs=${JOBS:-6}
[ "$jobs" -le 6 ] || jobs=6
export CARGO_BUILD_JOBS="$jobs" CARGO_INCREMENTAL=0
export CARGO_PROFILE_DEV_DEBUG="${CARGO_PROFILE_DEV_DEBUG:-0}"

# In a group of its own: a compiler goes on when only cargo is stopped.
setsid nice -n 15 "$@" &
build=$!
(
  while sleep 2 >/dev/null 2>&1; do
    [ "$(room)" -lt "$to_go_on" ] || continue
    echo "on-shared: under $to_go_on GB free on $(hostname), stopped" >&2
    kill -- "-$build"
    break
  done
) &
watch=$!
code=0
wait "$build" || code=$?
kill "$watch" 2>/dev/null || true
exit "$code"
