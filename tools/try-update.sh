#!/bin/bash
# The whole way of an update with the real game: the version before this one finds this one on a server of
# this script's, fetches it on the first page and puts it in place when it closes; this one does the same
# with a later one; of one that cannot start nothing stays; one that breaks as soon as it is open makes way
# for the one before it, and leaves a note; and in the end everything goes. The keys are made for this and
# thrown away; nothing talks to our real server.
#
#   tools/try-update.sh linux|windows|macos [FROM]
#
# FROM is the source of the version before; without it this one plays both parts. Linux wants xvfb, Windows
# is wine on Linux, and on a Mac no window is seen. tools/try-release.sh does all three.
set -euo pipefail
system=$1
cd "$(dirname "$0")/.."
from=$(cd "${2:-.}" && pwd)
target=${CARGO_TARGET_DIR:-$PWD/target}
work=$(cd "$(mktemp -d)" && pwd -P)
server=
tidy() {
  [ -z "$server" ] || { kill "$server" && wait "$server"; } 2>/dev/null || true
  [ "$system" != windows ] || wineserver -k 2>/dev/null || true
  rm -rf "${work:?}"
}
trap tidy EXIT

version=$(sed -n 's/^version = "\(.*\)"/\1/p' Cargo.toml | head -1)
later() { echo "${version%.*}.$((${version##*.} + $1))"; }
before=0.0.0
[ "$from" = "$PWD" ] || before=$(sed -n 's/^version = "\(.*\)"/\1/p' "$from/Cargo.toml" | head -1)

built=$target/debug exe=
place="Instagib Arena/instagib-arena"
end=tar.gz
export XDG_CONFIG_HOME=$work/player
player=$work/player/instagib-arena
case $system in
  windows)
    export CARGO_BUILD_TARGET=x86_64-pc-windows-gnu WGPU_BACKEND=vulkan WINEDEBUG=-all WINEPREFIX=$work/wine
    export WINEDLLOVERRIDES='mscoree,mshtml='
    built=$target/$CARGO_BUILD_TARGET/debug exe=.exe place="Instagib Arena/Instagib Arena.exe" end=zip
    player=$WINEPREFIX/drive_c/users/$(id -un)/AppData/Local/Instagib\ Arena
    ;;
  macos)
    place="Instagib Arena.app/Contents/MacOS/Instagib Arena" end=zip
    player=$work/player/Library/Application\ Support/Instagib\ Arena
    ;;
esac

# make NAME VERSION BUILD: the game from the folder we are in, as `app-NAME`.
make() {
  INSTAGIB_PACKED=1 INSTAGIB_COMMIT=$3 INSTAGIB_TRIAL_VERSION=$2 cargo build -q -p instagib --features trial
  cp "$built/instagib$exe" "$work/app-$1"
}
cargo build -q -p aim-update --features trial --bin serve
cp "$built/serve$exe" "$work/"
make this "$version" abcdef2
make later "$(later 1)" abcdef3
make last "$(later 3)" abcdef5
if [ "$before" = 0.0.0 ]; then
  make before "$before" abcdef1
else
  # Two copies of one source would be taken for one another in the same folder.
  (cd "$from" && built=$target/before${built#"$target"} && export CARGO_TARGET_DIR="$target/before" &&
    make before "$before" abcdef1)
fi

licences=$PWD/crates/app/src/ship/licences.txt
cd "$work"
# lay FOLDER PROGRAM: a whole game, as a player has it.
lay() {
  mkdir -p "$1/$(dirname "$place")"
  cp "$2" "$1/$place"
  chmod 755 "$1/$place"
  if [ "$system" = macos ]; then
    local bundle="$1/Instagib Arena.app"
    mkdir -p "$bundle/Contents/Resources"
    cp "$licences" "$bundle/Contents/Resources/Licences.txt"
    printf '%s' '<plist version="1.0"><dict><key>CFBundleExecutable</key><string>Instagib Arena</string>' \
      '<key>CFBundleIdentifier</key><string>win.instagib.trial</string></dict></plist>' >"$bundle/Contents/Info.plist"
    codesign --force --sign - "$bundle" 2>/dev/null
  else
    # It replaces only a folder that is one of ours, and knows it by this file.
    cp "$licences" "$1/Instagib Arena/Licences.txt"
  fi
}
# package NAME PROGRAM
package() {
  lay "pack-$1" "$2"
  case $system in
    macos) ditto -c -k --norsrc --noextattr --noqtn --keepParent "pack-$1/Instagib Arena.app" "$1.zip" ;;
    windows) (cd "pack-$1" && python3 -m zipfile -c "../$1.zip" "Instagib Arena") ;;
    *) tar cz -C "pack-$1" -f "$1.tar.gz" "Instagib Arena" ;;
  esac
  rm -rf "pack-$1"
}
package this app-this
package later app-later
package last app-last
# It answers, and is no game.
case $system in
  windows) cp serve.exe broken ;;
  *) printf '#!/bin/sh\nexit 1\n' >broken ;;
esac
package broken broken
lay . app-before
mkdir player
rm app-*
[ "$system" != windows ] || DISPLAY='' wineboot -i >/dev/null 2>&1

run() { if [ "$system" = windows ]; then wine "$@"; else "$@"; fi; }
is() { run "$work/$place" --version 2>/dev/null | tr -d '\r'; }

# offer VERSION BUILD NAME: the only release there is from now on.
offer() {
  [ -z "$server" ] || { kill "$server"; wait "$server" 2>/dev/null || true; }
  : >said.txt
  # Not by `run`: that would be a shell of its own around the server, and only the shell would be stopped.
  local on=env
  [ "$system" != windows ] || on=wine
  "$on" "./serve$exe" "$1" "$2" "$3.$end" >said.txt 2>/dev/null &
  server=$!
  until [ -s said.txt ]; do sleep 0.1; done
  AIM_TRIAL=$(tr -d '\r' <said.txt)
  export AIM_TRIAL
}

# open_for SECONDS: the game, in a window nobody sees. Waits for whoever works on when it has closed.
open_for() {
  local on=(env HOME="$work/player") code=0
  [ "$system" = macos ] || on=(xvfb-run -a -s '-screen 0 1280x720x24')
  [ "$system" != windows ] || on+=(wine)
  "${on[@]}" "$work/$place" --low --hidden "$1" >errors.txt 2>&1 || code=$?
  for _ in $(seq 120); do
    sleep 0.25
    pgrep -f "${work##*/}.(Instagib Arena|player)|Instagib Arena.updates" >/dev/null || break
  done
  return $code
}

# play SECONDS VERSION: it is open that long, and that version must be in place afterwards.
play() {
  open_for "$1" || { cat errors.txt; exit 1; }
  local now
  now=$(is)
  echo "$system, after $1 s: $now; $(tail -1 "$player/updates/last.txt" 2>/dev/null | tr -d '\r' || true)"
  case $now in *"$2"*) ;; *) echo "it should be $2"; cat errors.txt "$player/updates/last.txt"; exit 1 ;; esac
}

# It fetches 4 MB in a second at most, so that nobody's line is full: engine/update/src/fetch.rs.
long=${PLAY:-$(($(wc -c <"this.$end") / 4000000 + 12))}
offer "$version" abcdef2 this
play "$long" "$version"
offer "$(later 1)" abcdef3 later
play "$long" "$(later 1)"
offer "$(later 2)" abcdef4 broken
play "$long" "$(later 1)"
offer "$(later 3)" abcdef5 last
play "$long" "$(later 3)"
# It answered well for itself, and now it breaks at each start.
! ls "$player/crashes" 2>/dev/null | grep '^crash-' || { echo "a note of nothing"; exit 1; }
starts=0
while [ "$(is)" = "instagib $(later 3) abcdef5" ]; do
  starts=$((starts + 1))
  [ "$starts" -le 5 ] || { echo "$(later 3) stays, and does not run"; cat "$player/updates/last.txt"; exit 1; }
  INSTAGIB_TRIAL_BREAKS=1 open_for 4 || true
done
case $(is) in *"$(later 1)"*) ;; *) echo "it is $(is) now"; exit 1 ;; esac
echo "$system: $(later 3) broke at $starts starts, and $(later 1) is back"
grep -h "^panic" "$player"/crashes/crash-*.txt | cut -c1-120 | sort | uniq -c
play 6 "$(later 1)"

[ "$system" = macos ] && export HOME="$work/player"
run "$work/$place" --forget all
[ ! -e "$player" ] || { echo "left behind:"; find "$player"; exit 1; }
left=$(find "Instagib Arena"* -name '.*')
[ -z "$left" ] || { echo "left beside the program: $left"; exit 1; }
echo "$system: $before took $version, that took $(later 1), $(later 2) did not come in, and nothing is left"
