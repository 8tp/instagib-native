#!/bin/sh
# The Linux folder, packed, from a commit. Built on the machine on-linux.sh uses; it runs where glibc is
# 2.35 or newer, as on Ubuntu 22.04 and Debian 12.
#
#   tools/pack-linux.sh OUT_DIR [COMMIT]
#
# Nothing here goes anywhere but to OUT_DIR. Our recordings do not stay on that machine.
set -eu
cd "$(dirname "$0")/.."
. tools/packing.sh
name=$base-linux-x64
host=${HOST_LINUX:-k8plus}
place=instagib-native-build
work=$(mktemp -d)
trap 'ssh -n -o BatchMode=yes "$host" "rm -rf $place/recorded.pack $place/recorded $place/pack-src/assets/recorded.pack $place/pack-src/assets/recorded"; rm -rf "${work:?}"' EXIT

python3 tools/licences.py --check
folder="$work/Instagib Arena"
mkdir "$work/src" "$folder"
git archive "$commit" | tar x -C "$work/src"
ssh -n -o BatchMode=yes "$host" "mkdir -p $place"
[ ! -f "$recordings" ] || scp -rq "$recordings" "${recordings%.pack}" "$host:$place/"
LINUX_SRC=pack-src LINUX_TARGET=pack-target \
LINUX_ENV="export INSTAGIB_COMMIT=$commit INSTAGIB_PACKED=1; . tools/plain-paths.sh
  [ ! -f ../recorded.pack ] || mv ../recorded.pack ../recorded assets/" \
  "$work/src/tools/on-linux.sh" sh -c 'cargo build --quiet --release -p instagib &&
    strip --strip-debug -o "$CARGO_TARGET_DIR/release/instagib-small" "$CARGO_TARGET_DIR/release/instagib"
    # What it cannot start without. A weak one (w) is only used where it is there.
    newest=$(objdump -T "$CARGO_TARGET_DIR/release/instagib-small" | grep -v " w " | grep -o "GLIBC_2\.[0-9]*" |
      sort -t. -k2 -n | tail -1)
    [ "${newest#GLIBC_2.}" -le 35 ] || { echo "it wants $newest" >&2; exit 1; }
    # It says so itself when the recordings are not the ones this commit wants.
    "$CARGO_TARGET_DIR/release/instagib-small" --self-check'
built=$host:$place/pack-target/release
scp -q "$built/instagib-small" "$folder/instagib-arena"
tools/check-program.sh "$folder/instagib-arena" "$commit"
mkdir -p "$out/symbols"
scp -qC "$built/instagib" "$work/whole"
gzip -c "$work/whole" >"$out/symbols/$name.gz"
cp "$work/src/crates/app/src/ship/icon/instagib-256.png" "$folder/instagib-arena.png"
cp "$work/src/crates/app/src/ship/licences.txt" "$folder/Licences.txt"
# It starts the program beside it, wherever the folder is.
cat >"$folder/instagib-arena.desktop" <<'ENTRY'
[Desktop Entry]
Type=Application
Name=Instagib Arena
Comment=One shot, one kill
Exec=sh -c 'exec "$(dirname "$1")/instagib-arena"' sh %k
Icon=instagib-arena
StartupWMClass=instagib-arena
Categories=Game;
Terminal=false
ENTRY
chmod 755 "$folder/instagib-arena" "$folder/instagib-arena.desktop"
COPYFILE_DISABLE=1 tar cz --no-xattrs -C "$work" -f "$work/$name.tar.gz" "Instagib Arena"
mv -f "$work/$name.tar.gz" "$out/"
ls -l "$out/$name.tar.gz"
