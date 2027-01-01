#!/bin/sh
# Installs, installs over it, refuses while the game is open, and removes: the finished setup program under
# Wine, in a Windows of its own on the machine on-linux.sh uses. Nobody sees a window, and the game finds no
# server.
#
#   tools/try-setup.sh Instagib-Arena-…-windows-x64-setup.exe Instagib-Arena-…-windows-x64.zip
set -eu
setup=$1 zip=$2
host=${HOST_LINUX:-k8plus}
place=instagib-native-build/try-setup
ssh -n -o BatchMode=yes "$host" "rm -rf '$place' && mkdir -p '$place'"
scp -q "$setup" "$host:$place/setup.exe"
scp -q "$zip" "$host:$place/app.zip"
ssh -o BatchMode=yes "$host" sh -s "$place" <<'REMOTE'
set -eu
cd "$1"
here=$PWD
trap 'WINEPREFIX=$here/wine wineserver -k 2>/dev/null || true; rm -rf "$here"' EXIT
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

mkdir -p "$app/.instagib-update/new" "$player/updates/copies"
echo old >"$app/Instagib Arena.exe"
echo mine >"$player/settings.json"
wine setup.exe /S
cmp "$app/Instagib Arena.exe" "$game"
cmp "$app/Licences.txt" "Instagib Arena/Licences.txt"
[ ! -e "$app/.instagib-update" ] || fail "an update that waited is still there"
[ -e "$menu" ] || fail "nothing in the Start menu"
wine reg query "$key" /v UninstallString >/dev/null || fail "not among the installed apps"
wine "$app/Instagib Arena.exe" --self-check | grep '^instagib ' || fail "what is installed does not start"
echo "it installs, over an older one too"

mkdir -p "$app/.instagib-update/new"
wine setup.exe /S
[ ! -e "$app/.instagib-update" ] && [ -e "$player/updates" ] || fail "an update that waited, with a game that knows the word"
echo "an update that waited goes first"

opened "$app/Instagib Arena.exe"
[ "$(code wine setup.exe /S)" = 3 ] || fail "it installs while the game is open"
wine "$app/Remove Instagib Arena.exe" /S
sleep 8
[ -e "$app/Instagib Arena.exe" ] || fail "it removes a game that is open"
echo "an open game stays"
closed
wine reg query "$links" >/dev/null || fail "links do not lead to the game"

echo mine >"$player/settings.json"
echo me >"$player/session.json"
wine "$app/Remove Instagib Arena.exe" /S
gone "$app" || fail "left behind: $(ls -A "$app")"
gone "$menu" || fail "still in the Start menu"
# The folder goes first, the entry last.
listed() { for _ in $(seq 50); do wine reg query "$key" >/dev/null 2>&1 || return 1; sleep 0.2; done; }
! listed || fail "still among the installed apps"
! wine reg query "$links" >/dev/null 2>&1 || fail "links still lead to where the game was"
[ "$(cat "$player/settings.json")" = mine ] || fail "the player's settings are gone"
[ ! -e "$player/session.json" ] && [ ! -e "$player/updates" ] || fail "the sign-in or the updater's files stay"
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
mkdir -p "$player/held" "$player/other"
cp "$game" "$player/held/held.exe"
xvfb-run -a wine "$player/held/held.exe" --hidden 60 --low >/dev/null 2>&1 &
sleep 8
answer=$(removed)
[ "$answer" = 5 ] || fail "a file that stays is not said: $answer"
[ -e "$player/held/held.exe" ] || fail "nothing was held"
[ ! -e "$player/settings.json" ] && [ ! -e "$app/Instagib Arena.exe" ] || fail "one held file keeps the rest"
[ ! -e "$player/other" ] || fail "a folder stays for nothing"
echo "a file that is held is said, and the rest goes"
closed

rm -rf "$app" "$player"
mkdir -p "$player"
echo mine >"$player/settings.json"
wine setup.exe /S
wine "$app/Remove Instagib Arena.exe" /S /ALL
gone "$app" && gone "$player" || fail "with everything, something is left"
echo "with everything, nothing is left"
REMOTE
