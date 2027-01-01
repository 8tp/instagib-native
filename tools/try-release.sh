#!/bin/bash
# Whoever takes a version whose updater is broken is out of reach for good. So before a release, on
# all three systems: the version that is out takes this commit, and this commit takes a later one.
# `aim-release sign release` wants the notes this leaves beside the packages.
#
#   tools/try-release.sh PACKAGES [FROM]
#
# FROM is the commit that is out (aim-release status); before the first release there is none. Linux
# and Windows (under wine) run on the machine on-linux.sh uses, one after the other.
set -euo pipefail
out=$(cd "${1:?where the packages are}" && pwd)
cd "$(dirname "$0")/.."
commit=$(git rev-parse --short HEAD)
from=${2:+$(git rev-parse --short "$2")}
work=$(mktemp -d)
trap 'rm -rf "${work:?}"' EXIT
mkdir "$work/src"
# With the time of now: cargo takes a file that is older than what it has built for the same one, and there
# the folder stays from one time to the next.
git archive HEAD | tar xm -C "$work/src"
if [ -n "$from" ]; then
  mkdir "$work/src/before"
  git archive "$from" | tar xm -C "$work/src/before"
fi

note() { echo "{\"commit\":\"$commit\",\"from\":${from:+\"}${from:-null}${from:+\"}}" >"$out/tried-$1.json"; }
rm -f "$out"/tried-*.json

for system in ${SYSTEMS:-macos linux windows}; do
  case $system in
    macos) (cd "$work/src" && CARGO_TARGET_DIR=${CARGO_TARGET_DIR:-$OLDPWD/target} tools/try-update.sh macos ${from:+before}) ;;
    windows)
      LINUX_SRC=try-src LINUX_TARGET=try-target LINUX_ENV='export PATH="$b/mingw/usr/bin:$PATH" WINDRES=x86_64-w64-mingw32-windres
        export CARGO_TARGET_X86_64_PC_WINDOWS_GNU_LINKER=x86_64-w64-mingw32-gcc' \
        "$work/src/tools/on-linux.sh" tools/try-update.sh windows ${from:+before}
      ;;
    linux) LINUX_SRC=try-src LINUX_TARGET=try-target "$work/src/tools/on-linux.sh" tools/try-update.sh linux ${from:+before} ;;
  esac
  case $system in macos) note macos-arm64 ;; linux) note linux-x64 ;; windows) note windows-x64 ;; esac
done
