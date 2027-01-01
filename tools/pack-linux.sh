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
. tools/place.sh
name=$base-linux-x64
work=$(mktemp -d)
place=
trap 'rm -rf "${work:?}"; drop_place "$place"' EXIT

python3 tools/licences.py --check
folder="$work/Instagib Arena"
mkdir "$folder"
place=$(new_place)
LINUX_SRC=$place/src LINUX_TARGET=$place/target LINUX_RECORDINGS=1 \
LINUX_ENV="export INSTAGIB_COMMIT=$commit INSTAGIB_PACKED=1; . tools/plain-paths.sh" \
  tools/on-linux.sh tools/linux-program.sh
built=$host:instagib-native-build/$place/target/release
scp -q "$built/instagib-small" "$folder/instagib-arena"
tools/check-program.sh "$folder/instagib-arena" "$commit"
mkdir -p "$out/symbols"
scp -qC "$built/instagib" "$work/whole"
gzip -c "$work/whole" >"$out/symbols/$name.gz"
cp crates/app/src/ship/icon/instagib-256.png "$folder/instagib-arena.png"
cp crates/app/src/ship/licences.txt "$folder/Licences.txt"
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
