#!/bin/sh
# Installs, installs over it, is stopped in the middle, runs twice at once, brings a broken program and an older
# one, refuses while the game is open, and removes: the finished setup program under Wine, in a Windows of its own
# on the machine on-linux.sh uses. Nobody sees a window, and the game finds no server.
#
#   tools/try-setup.sh Instagib-Arena-…-windows-x64-setup.exe Instagib-Arena-…-windows-x64.zip
set -eu
setup=$1 zip=$2
. "$(dirname "$0")/place.sh"
work=$(mktemp -d)
own=
# What goes there has our recordings in it.
trap 'rm -rf "${work:?}"; drop_place "$own"' EXIT
mkdir "$work/broken"
echo "MZ, and nothing that could start" >"$work/broken/Instagib Arena.exe"
echo nobody >"$work/broken/Licences.txt"
"$(dirname "$0")/windows-setup/make.sh" "$work/broken" 9.9.9 abcdef9 "$work/broken.exe"
own=$(new_place)
place=instagib-native-build/$own
scp -q "$setup" "$host:$place/setup.exe"
scp -q "$work/broken.exe" "$host:$place/"
scp -q "$zip" "$host:$place/app.zip"
ssh -o BatchMode=yes "$host" sh -s "$place" <<'REMOTE'
set -eu
cd "$1"
here=$PWD
trap 'chmod -R u+w "$here"; WINEPREFIX=$here/wine wineserver -k 2>/dev/null || true; rm -rf "$here"' EXIT
export WINEPREFIX=$here/wine WINEDEBUG=-all WINEDLLOVERRIDES='mscoree,mshtml=' WGPU_BACKEND=vulkan DISPLAY=
python3 -m zipfile -e app.zip .
wineboot -i >/dev/null 2>&1
local=$WINEPREFIX/drive_c/users/$(id -un)/AppData/Local
app="$local/Programs/Instagib Arena"
player="$local/Instagib Arena"
game="Instagib Arena/Instagib Arena.exe"
menu="$(dirname "$local")/Roaming/Microsoft/Windows/Start Menu/Programs/Instagib Arena.lnk"
key='HKCU\Software\Microsoft\Windows\CurrentVersion\Uninstall\Instagib Arena'
links='HKCU\Software\Classes\instagib'
fail() { echo "$1" >&2; exit 1; }
code() { "$@" >/dev/null 2>&1 && echo 0 || echo $?; }
# A removal goes on as a copy of itself, which the first program does not wait for.
gone() { for _ in $(seq 100); do [ -e "$1" ] || return 0; sleep 0.2; done; return 1; }
# The game with a window on a screen that is none, until wineserver ends it.
opened() {
  rm -f "$player/running"
  xvfb-run -a wine "$@" --window --low --server ws://127.0.0.1:9/ws/instagib >/dev/null 2>&1 &
  for _ in $(seq 150); do [ ! -e "$player/running" ] || break; sleep 0.2; done
  [ -e "$player/running" ] || fail "the game did not open"
  sleep 2
}
closed() { wineserver -k; wait; }

# The way back from a version that has yet to show that it runs. Nobody but the game ends that.
waits="$app/.instagib-update"
mkdir -p "$waits/old"
echo "{}" >"$waits/journal.json"
echo "the one before" >"$waits/old/Instagib Arena.exe"
way_back() { [ "$(cat "$waits/old/Instagib Arena.exe")" = "the one before" ] && [ -e "$waits/journal.json" ]; }
tidy() { way_back && [ ! -e "$waits/setup" ] && [ ! -e "$waits/lock" ]; }

echo old >"$app/Instagib Arena.exe"
mkdir -p "$player"
echo mine >"$player/settings.json"
wine setup.exe /S
cmp "$app/Instagib Arena.exe" "$game"
cmp "$app/Licences.txt" "Instagib Arena/Licences.txt"
tidy || fail "it took a way back, or left something: $(find "$waits")"
[ -e "$menu" ] || fail "nothing in the Start menu"
wine reg query "$key" /v UninstallString >/dev/null || fail "not among the installed apps"
wine "$app/Instagib Arena.exe" --self-check | grep '^instagib ' || fail "what is installed does not start"
echo "it installs, over an older one too, and takes no way back"

# Whole, and another one than the setup program brings.
cp "$game" before.exe
echo >>before.exe
cp before.exe "$app/Instagib Arena.exe"
answer=$(code wine broken.exe /S)
[ "$answer" = 6 ] || fail "a program that does not start is not said: $answer"
cmp "$app/Instagib Arena.exe" before.exe && cmp "$app/Licences.txt" "Instagib Arena/Licences.txt" ||
  fail "a broken one took its place"
tidy || fail "something of the broken one is left, or the way back is gone"
echo "a broken one stays out"

# The same program that says it is newer.
version=$(wine "$game" --version | cut -d' ' -f2)
python3 -c 'import sys; a, b, old = sys.argv[1:]
bytes = open(a, "rb").read().replace(old.encode(), b"9" + old.encode()[1:])
open(b, "wb").write(bytes)' "$game" newer.exe "$version"
cp newer.exe "$app/Instagib Arena.exe"
answer=$(code wine setup.exe /S)
[ "$answer" = 7 ] || fail "an older one is not said: $answer, over $(wine "$app/Instagib Arena.exe" --version)"
cmp "$app/Instagib Arena.exe" newer.exe && tidy || fail "an older one took its place"
wine setup.exe /S /OLDER
cmp "$app/Instagib Arena.exe" "$game" || fail "nobody can go back"
echo "an older one only goes in when it is asked to"

# Programs that don't say their version: each takes ten seconds and then fails. What stands in the file counts.
slow() {
  cat >slow.nsi <<NSI
SilentInstall silent
RequestExecutionLevel user
OutFile "$1"
VIProductVersion "$2"
VIAddVersionKey "FileVersion" "$2"
VIAddVersionKey "ProductVersion" "$2"
VIAddVersionKey "FileDescription" "slow"
VIAddVersionKey "LegalCopyright" "nobody"
Section
Sleep 10000
SetErrorLevel 1
SectionEnd
NSI
  # make.sh has put it there.
  NSISDIR=$HOME/instagib-native-build/nsis/usr/share/nsis "$HOME/instagib-native-build/nsis/usr/bin/makensis" -V1 slow.nsi
}
slow slow-newer.exe 99.0.0.0
slow slow-older.exe 0.0.0.1
cp slow-newer.exe "$app/Instagib Arena.exe"
answer=$(code wine setup.exe /S)
[ "$answer" = 7 ] && cmp "$app/Instagib Arena.exe" slow-newer.exe && tidy ||
  fail "a newer one that does not answer is replaced: $answer"
echo "a newer one that does not answer stays too"

# While the first one waits for the answer, its files lie ready. The second one gives up and leaves them alone.
cp slow-older.exe "$app/Instagib Arena.exe"
wine setup.exe /S &
first=$!
for _ in $(seq 300); do [ ! -e "$waits/setup/Instagib Arena.exe" ] || break; sleep 0.1; done
# It writes them out and asks its own program before that one.
sleep 3
second=$(code wine setup.exe /S)
[ "$second" = 3 ] || fail "the second setup did not give up: $second"
wait "$first" || fail "the second setup took the files of the first one: $?"
cmp "$app/Instagib Arena.exe" "$game" && tidy || fail "the first setup left something else"
echo "a setup that gives up takes nothing of the one that is at work"

# Ignored, a write over that size fails, as it does on a full disk.
cp before.exe "$app/Instagib Arena.exe"
answer=$(trap '' XFSZ; ulimit -f 20000; code wine setup.exe /S)
[ "$answer" != 0 ] || fail "half a program is not said"
cmp "$app/Instagib Arena.exe" before.exe && way_back || fail "it did not fit, and the game is another one"
echo "without room it changes nothing, and says $answer"

wine setup.exe /S &
first=$!
second=$(code wine setup.exe /S)
wait "$first" && first=0 || first=$?
case "$first $second" in "0 0" | "0 3" | "3 0") ;; *) fail "two at once say $first and $second" ;; esac
cmp "$app/Instagib Arena.exe" "$game" && tidy || fail "two at once left something else"
echo "of two at once one waits, or says so: $first and $second"

cp before.exe "$app/Instagib Arena.exe"
begun=$(date +%s%N)
wine setup.exe /S
long=$((($(date +%s%N) - begun) / 1000000))
stopped=0
for tenths in 2 4 6 8 10 11 12 13 14 15; do
  seconds=$(awk "BEGIN { print $long * $tenths / 10000 }")
  cp before.exe "$app/Instagib Arena.exe"
  wine setup.exe /S >/dev/null 2>&1 &
  sleep "$seconds"
  kill -9 $! 2>/dev/null || true
  wineserver -k || true
  wait
  if cmp -s "$app/Instagib Arena.exe" before.exe; then
    [ ! -e "$waits/setup" ] || stopped=$((stopped + 1))
  else
    cmp "$app/Instagib Arena.exe" "$game" || fail "stopped after $seconds seconds it left half a program"
  fi
done
[ "$stopped" -gt 0 ] || fail "it was never stopped in the middle"
wine setup.exe /S
cmp "$app/Instagib Arena.exe" "$game"
tidy || fail "what was stopped is still there, or the way back is gone"
echo "stopped in the middle $stopped times, the program was whole each time"

opened "$app/Instagib Arena.exe"
[ "$(code wine setup.exe /S)" = 3 ] || fail "it installs while the game is open"
wine "$app/Remove Instagib Arena.exe" /S
sleep 8
[ -e "$app/Instagib Arena.exe" ] || fail "it removes a game that is open"
echo "an open game stays"
closed
wine reg query "$links" >/dev/null || fail "links do not lead to the game"

# What the updater knows of the server is for every copy of the game, and so stays as long as the player does.
echo mine >"$player/settings.json"
echo me >"$player/session.json"
mkdir -p "$player/updates/copies/another"
echo "its way back" >"$player/updates/copies/another/kept"
echo seen >"$player/updates/state.json"
wine "$app/Remove Instagib Arena.exe" /S
gone "$app" || fail "left behind: $(ls -A "$app")"
gone "$menu" || fail "still in the Start menu"
# The folder goes first, the entry last.
listed() { for _ in $(seq 50); do wine reg query "$key" >/dev/null 2>&1 || return 1; sleep 0.2; done; }
! listed || fail "still among the installed apps"
! wine reg query "$links" >/dev/null 2>&1 || fail "links still lead to where the game was"
[ "$(cat "$player/settings.json")" = mine ] || fail "the player's settings are gone"
[ ! -e "$player/session.json" ] || fail "the sign-in stays"
[ -e "$player/updates/state.json" ] && [ -e "$player/updates/copies/another/kept" ] || fail "it took what another copy needs"
echo "it goes, and leaves the player's own"

# In its own folder it can be waited for, and only itself is left behind. It knows that word only without
# quotes, and Wine would put some around a name with a space.
in_windows=$(winepath -w "$app" | tr -d '\r')
printf '"%s\\Remove Instagib Arena.exe" /S /ALL _?=%s\r\nexit %%errorlevel%%\r\n' "$in_windows" "$in_windows" >remove.bat
removed() { code wine cmd /c remove.bat; }
wine setup.exe /S
opened "$game"
answer=$(removed)
[ "$answer" = 3 ] || fail "another copy that is open is no reason to wait: $answer"
[ -e "$app/Instagib Arena.exe" ] && [ -e "$player/settings.json" ] || fail "it began while another copy was open"
closed
echo "another copy that is open stays, and so does everything of the player's"

# A file that nobody can remove: a program that runs. A hidden run knows no player's folder. What lies behind
# a link stays, but Wine can't make one: engine/update/src/removal/tests.rs tries that on a real Windows.
holds() {
  mkdir -p "$(dirname "$1")"
  cp "$game" "$1"
  xvfb-run -a wine "$1" --hidden 90 --low >/dev/null 2>&1 &
  sleep 8
}
waits_again() {
  mkdir -p "$waits/old"
  echo "{}" >"$waits/journal.json"
  echo "the one before" >"$waits/old/Instagib Arena.exe"
}
# Nobody is there to say that it should go on all the same, so the game is back with all it needs, and can go later.
waits_again
mkdir -p "$player/other"
holds "$player/held/held.exe"
answer=$(removed)
[ "$answer" = 5 ] || fail "a file that stays is not said: $answer"
[ -e "$player/held/held.exe" ] || fail "nothing was held"
[ ! -e "$player/settings.json" ] && [ ! -e "$player/other" ] || fail "one held file keeps the rest"
cmp "$app/Instagib Arena.exe" "$game" && [ ! -e "$app/Instagib Arena.removed.exe" ] && way_back ||
  fail "the game is not as it was: $(find "$app")"
wine reg query "$key" >/dev/null 2>&1 || fail "nobody can remove it any more"
closed
echo "a file that is held is said, and the game stays"

# What is held is beside the game, and by then the player's own has gone. It goes on from there the next time.
holds "$waits/held.exe"
answer=$(removed)
[ "$answer" = 5 ] && [ -e "$waits/held.exe" ] || fail "a file beside the game that stays is not said: $answer"
[ ! -e "$app/Instagib Arena.exe" ] && [ -e "$app/Instagib Arena.removed.exe" ] && [ -e "$app/Licences.txt" ] ||
  fail "nobody can go on from there: $(ls -A "$app")"
wine reg query "$key" >/dev/null 2>&1 || fail "nobody can go on any more"
closed
answer=$(removed)
[ "$answer" = 0 ] && [ "$(ls -A "$app")" = "Remove Instagib Arena.exe" ] && ! listed && [ ! -e "$player" ] ||
  fail "it does not go the second time: $answer, $(ls -A "$app")"
echo "a removal that did not get through goes on the next time"

# The program itself can't go, and then the player can still ask for it: nobody may take a file out of there.
# It may be one that does not run, so its way back stays as long as the program does.
# As long as the remover tries, nobody installs anything there.
wine setup.exe /S
waits_again
chmod a-w "$app"
removed >answer &
sleep 1
second=$(code wine setup.exe /S)
wait $!
answer=$(cat answer)
[ "$second" = 3 ] || fail "a setup does not wait for the remover: $second"
[ "$answer" = 5 ] && [ -e "$app/Instagib Arena.exe" ] || fail "a program that stays is not said: $answer"
way_back || fail "the program stays, and its way back is gone"
wine reg query "$key" >/dev/null 2>&1 || fail "nobody can remove it any more"
chmod u+w "$app"
answer=$(removed)
[ "$answer" = 0 ] && [ ! -e "$app/Instagib Arena.exe" ] && ! listed || fail "it does not go the second time: $answer"
[ "$(ls -A "$app")" = "Remove Instagib Arena.exe" ] || fail "left behind: $(ls -A "$app")"
echo "a program that can't go is said, and can be removed later"

# The power went after the program was out of its place, or when it had just gone.
wine setup.exe /S
waits_again
mkdir -p "$player"
echo mine >"$player/settings.json"
mv "$app/Instagib Arena.exe" "$app/Instagib Arena.removed.exe"
answer=$(removed)
[ "$answer" = 0 ] && [ "$(ls -A "$app")" = "Remove Instagib Arena.exe" ] && ! listed && [ ! -e "$player" ] ||
  fail "what was begun is not brought to an end: $answer, $(ls -A "$app")"
wine setup.exe /S
rm "$app/Instagib Arena.exe"
answer=$(removed)
[ "$answer" = 0 ] && [ "$(ls -A "$app")" = "Remove Instagib Arena.exe" ] && ! listed ||
  fail "the last of it stays: $answer, $(ls -A "$app")"
echo "a removal that was stopped goes on"

# Something has taken the program, and with it whoever knows what else there is.
wine setup.exe /S
rm "$app/Instagib Arena.exe"
mkdir -p "$player"
echo mine >"$player/settings.json"
answer=$(removed)
[ "$answer" = 5 ] && [ -e "$player/settings.json" ] && ! listed || fail "what stays is not said: $answer"
wine setup.exe /S
rm "$app/Instagib Arena.exe"
waits_again
answer=$(removed)
[ "$answer" = 5 ] && way_back && ! listed || fail "a way back that stays is not said: $answer"
echo "without the program it says that something stays"

rm -rf "$app" "$player"
mkdir -p "$player"
echo mine >"$player/settings.json"
wine setup.exe /S
wine "$app/Remove Instagib Arena.exe" /S /ALL
gone "$app" && gone "$player" || fail "with everything, something is left"
echo "with everything, nothing is left"
REMOTE
