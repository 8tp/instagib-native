#!/bin/sh
# Stops packing when there is something in a program that players must not get, or something missing.
#
#   tools/check-program.sh PROGRAM COMMIT
set -eu
program=${1:?which program} commit=${2:?built from which commit}
# The release tool refuses one that doesn't say so.
if ! LC_ALL=C grep -aqF "$commit" "$program"; then
  echo "$program doesn't say that it was built from $commit" >&2
  exit 1
fi
# A trial build takes its keys and its server from outside.
if LC_ALL=C grep -aq AIM_TRIAL "$program"; then
  echo "$program is a trial build" >&2
  exit 1
fi
# A build without INSTAGIB_PACKED looks for the maps and sounds in a folder that no player has.
if [ "$(wc -c <"$program")" -lt 40000000 ]; then
  echo "$program has no assets in it" >&2
  exit 1
fi
# Whose computer it was built on is nobody's business. A module of ours may be called `home`.
if paths=$(LC_ALL=C strings -a -n 6 "$program" | sed 's|/src/home/|/src/|g' | grep -aE '(/Users/|/home/|:.Users.)[^/\\]'); then
  echo "$program says where it was built:" >&2
  echo "$paths" | cut -c1-160 | sort | uniq -c | sort -rn | head >&2
  exit 1
fi
