#!/bin/bash
# Whoever takes a version whose updater is broken is out of reach for good. So before a release, on
# all three systems: the very program out of the package says who it is there, and opens as a player's does. Then
# the version that is out takes this commit, and this commit takes a later one: those are builds of the same
# sources with keys of the trial's, for with ours nobody here could sign. `aim-release sign release` wants the notes
# this leaves beside the packages.
#
#   tools/try-release.sh PACKAGES [FROM]
#
# FROM is the commit that is out (aim-release status); before the first release there is none. Linux
# and Windows (under wine) run on the machine on-linux.sh uses, one after the other.
set -euo pipefail
out=$(cd "${1:?where the packages are}" && pwd)
cd "$(dirname "$0")/.."
. tools/place.sh
commit=$(git rev-parse --short HEAD)
version=$(sed -n 's/^version = "\(.*\)"/\1/p' Cargo.toml | head -1)
from=${2:+$(git rev-parse --short "$2")}
work=$(mktemp -d)
place=
# The packages have our recordings in them.
trap 'rm -rf "${work:?}"; drop_place "$place"' EXIT
mkdir "$work/src"
# With the time of now: cargo takes a file that is older than what it has built for the same one, and there
# the folder stays from one time to the next.
git archive HEAD | tar xm -C "$work/src"
if [ -n "$from" ]; then
  mkdir "$work/src/before"
  git archive "$from" | tar xm -C "$work/src/before"
fi

# there COMMANDS: on the other machine, in $place, with the package.
there() {
  scp -q "$package" "$host:instagib-native-build/$place/"
  ssh -n -o BatchMode=yes "$host" "set -eu; cd 'instagib-native-build/$place'; $1"
}

# asked SYSTEM: what the program in the package answers on that system, before it is anybody's. Then it is open for
# some seconds, in a window nobody sees and with a player's folder of its own, and has to close well, without a note
# of a crash.
asked() {
  case $1 in
    macos-arm64)
      ditto -x -k "$package" "$work/$1"
      local program="$work/$1/Instagib Arena.app/Contents/MacOS/Instagib Arena" home=$work/$1/home
      # Joined, for what $( ) starts goes on after an error.
      mkdir "$home" && "$program" --self-check && HOME=$home "$program" --low --hidden 6 >&2 &&
        ! find "$home" -name 'crash-*' | grep . >&2
      ;;
    linux-x64) there "tar xzf ./*.tar.gz; 'Instagib Arena/instagib-arena' --self-check
      mkdir home; export HOME=\$PWD/home XDG_CONFIG_HOME=\$PWD/home
      xvfb-run -a -s '-screen 0 1280x720x24' 'Instagib Arena/instagib-arena' --low --hidden 6 >&2
      ! find home -name 'crash-*' | grep . >&2" ;;
    windows-x64)
      there "python3 -m zipfile -e ./*.zip windows
        export WINEPREFIX=\$PWD/wine WINEDEBUG=-all WINEDLLOVERRIDES='mscoree,mshtml=' WGPU_BACKEND=vulkan DISPLAY=
        trap 'wineserver -k 2>/dev/null || true' EXIT
        wineboot -i >/dev/null 2>&1
        wine 'windows/Instagib Arena/Instagib Arena.exe' --self-check
        xvfb-run -a -s '-screen 0 1280x720x24' wine 'windows/Instagib Arena/Instagib Arena.exe' --low --hidden 6 >&2
        ! find wine -name 'crash-*' | grep . >&2" | tr -d '\r'
      ;;
  esac
}

rm -f "$out"/tried-*.json
for system in ${SYSTEMS:-macos linux windows}; do
  case $system in
    macos) name=macos-arm64 end=zip ;;
    linux) name=linux-x64 end=tar.gz ;;
    windows) name=windows-x64 end=zip ;;
  esac
  all=("$out/Instagib-Arena-$version-"*"$commit-$name.$end")
  [ -f "${all[0]}" ] && [ "${#all[@]}" = 1 ] || { echo "There is not one package of $commit for $name in $out" >&2; exit 1; }
  # A copy, so that what is asked, tried and noted is one and the same file.
  package=$work/$(basename "${all[0]}")
  cp "${all[0]}" "$package"
  sum=$(shasum -a 256 "$package" | cut -d' ' -f1)
  [ "$system" = macos ] || place=$(new_place)
  says=$(asked "$name")
  drop_place "$place"
  place=
  [ "$says" = "instagib $version $commit" ] ||
    { echo "The program for $name should be instagib $version $commit, and says: $says" >&2; exit 1; }
  echo "$name: the program in $(basename "$package") is $says, and it opens"
  case $system in
    macos) (cd "$work/src" && CARGO_TARGET_DIR=${CARGO_TARGET_DIR:-$OLDPWD/target} tools/try-update.sh macos ${from:+before}) ;;
    windows)
      LINUX_SRC=try-src LINUX_TARGET=try-target LINUX_ENV='export PATH="$b/mingw/usr/bin:$PATH" WINDRES=x86_64-w64-mingw32-windres
        export CARGO_TARGET_X86_64_PC_WINDOWS_GNU_LINKER=x86_64-w64-mingw32-gcc' \
        "$work/src/tools/on-linux.sh" tools/try-update.sh windows ${from:+before}
      ;;
    linux) LINUX_SRC=try-src LINUX_TARGET=try-target "$work/src/tools/on-linux.sh" tools/try-update.sh linux ${from:+before} ;;
  esac
  echo "{\"commit\":\"$commit\",\"package\":\"$sum\",\"from\":${from:+\"}${from:-null}${from:+\"}}" >"$out/tried-$name.json"
done
