#!/bin/sh
# The Windows zip, from a commit: one folder with one program in it, which has everything in itself. And
# the setup program, with the same in it.
#
#   tools/pack-windows.sh OUT_DIR [COMMIT]
#
# The program with its line numbers, to read a crash with, goes to OUT_DIR/symbols and is not for players.
# Nothing here goes anywhere but to OUT_DIR.
set -eu
cd "$(dirname "$0")/.."
. tools/packing.sh
name=$base-windows-x64
work=$(mktemp -d)
trap 'rm -rf "${work:?}"' EXIT

python3 tools/licences.py --check
PACKED=1 SYMBOLS=1 tools/build-windows.sh "$work/built" "$commit" -p instagib
tools/check-program.sh "$work/built/instagib.exe" "$commit"
folder="$work/Instagib Arena"
mkdir -p "$folder" "$out/symbols"
cp "$work/built/instagib.exe" "$folder/Instagib Arena.exe"
tools/sign.sh windows "$folder/Instagib Arena.exe"
git show "$commit:crates/app/src/ship/licences.txt" | sed 's/$/\r/' >"$folder/Licences.txt"
gzip -c "$work/built/symbols/instagib.exe" >"$out/symbols/$name.exe.gz"
(cd "$work" && zip -qr9 "$name.zip" "Instagib Arena")
mv -f "$work/$name.zip" "$out/"
tools/windows-setup/make.sh "$folder" "$version" "$out/$name-setup.exe"
ls -l "$out/$name.zip" "$out/$name-setup.exe"
