#!/bin/sh
# The setup program from a folder that holds "Instagib Arena.exe" and Licences.txt, on the machine
# on-linux.sh uses: Debian's own makensis, unpacked there without root.
#
#   tools/windows-setup/make.sh FILES VERSION COMMIT OUT.exe
#
# Twice, so that the program that removes the app can be signed between: it lies inside the other.
set -eu
files=$(cd "$1" && pwd) version=$2 commit=$3 out=$(cd "$(dirname "$4")" && pwd)/$(basename "$4")
cd "$(dirname "$0")"
. ../place.sh
# NSIS follows a link and empties what it leads to. The remover is never updated.
if grep -in '^ *RMDir.*/r' setup.nsi; then
  echo "setup.nsi: a folder with what is in it is the app's to remove, crates/app/src/ship/forget.rs" >&2
  exit 1
fi
work=$(mktemp -d)
own=
trap 'rm -rf "${work:?}"; drop_place "$own"' EXIT

own=$(new_place)
place=instagib-native-build/$own
ssh -n -o BatchMode=yes "$host" "mkdir '$place/files'"
scp -q setup.nsi side.bmp ../../crates/app/src/ship/icon/instagib.ico "$host:$place/"
scp -qC "$files/Instagib Arena.exe" "$files/Licences.txt" "$host:$place/files/"

make() {
  ssh -n -o BatchMode=yes "$host" "set -eu
    nsis=\$HOME/instagib-native-build/nsis
    if [ ! -x \$nsis/usr/bin/makensis ]; then
      mkdir -p \$nsis/deb && cd \$nsis/deb
      apt-get download nsis nsis-common >/dev/null
      for deb in *.deb; do dpkg-deb -x \$deb ..; done
    fi
    cd \$HOME/$place
    NSISDIR=\$nsis/usr/share/nsis nice -n 15 \$nsis/usr/bin/makensis -V2 -WX -DFILES=files \
      -DVERSION=$version -DCOMMIT=$commit -DOUT=instagib-arena.exe -DREMOVER=remove.exe $1 setup.nsi"
}

make ""
remover="$work/Remove Instagib Arena.exe" setup="$work/$(basename "$out")"
scp -q "$host:$place/remove.exe" "$remover"
../sign.sh windows "$remover"
scp -q "$remover" "$host:$place/remove.exe"
make -DSIGNED
scp -q "$host:$place/instagib-arena.exe" "$setup"
../sign.sh windows "$setup"
mv -f "$setup" "$out"
