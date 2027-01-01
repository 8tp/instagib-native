#!/bin/sh
# Builds Windows programs from a commit, on a Linux machine, without root there.
# They come without line numbers for the debugger, which are three quarters of
# the size; SYMBOLS=1 puts the whole ones in OUT_DIR/symbols too.
#
#   tools/build-windows.sh OUT_DIR [COMMIT] [CARGO ARGS...]
#   tools/build-windows.sh /tmp/win HEAD -p instagib
#
# HOST_LINUX (default k8plus) is a Debian machine we can ssh to. Everything it needs stays in its
# ~/instagib-native-build and is made on the first run. For pack-windows.sh it builds the folder it lies in,
# which packing.sh made from that commit: the assets go into the program, and with them our recordings, which
# are not in the repository and do not stay on that machine.
set -eu
out=${1:?where to put the programs}
commit=${2:-HEAD}
if [ $# -gt 2 ]; then shift 2; else set -- -p instagib; fi
mkdir -p "$out"
out=$(cd "$out" && pwd)
cd "$(dirname "$0")/.."
. tools/place.sh
work=$(mktemp -d)
own=
trap 'rm -rf "${work:?}"; drop_place "$own"' EXIT

if [ -n "${PACKING:-}" ]; then
  own=$(new_place)
  src=$own/src target=$own/target commit=$PACKING
  COPYFILE_DISABLE=1 tar c --no-xattrs -f "$work/src.tar" .
else
  src=win-src target=win-target commit=$(git rev-parse --verify --short "$commit^{commit}")
  git archive -o "$work/src.tar" "$commit"
fi
# With the time of now: cargo takes a file that is older than what it has built for the same one.
ssh -o BatchMode=yes "$host" "set -eu
  mkdir -p instagib-native-build && cd instagib-native-build
  rm -rf './$src' && mkdir -p '$src' && tar xm -C '$src'" <"$work/src.tar"

ssh -o BatchMode=yes "$host" sh -s -- "$src" "$target" "$commit" "${PACKING:+packed}" "$@" <<'REMOTE'
set -eu
b=$HOME/instagib-native-build
src=$b/$1 target=$b/$2
export INSTAGIB_COMMIT=$3
if [ "$4" = packed ]; then
  export INSTAGIB_PACKED=1
  shift
fi
shift 3
gcc=$b/mingw/usr/bin/x86_64-w64-mingw32-gcc
if [ ! -x "$gcc" ]; then
  mkdir -p "$b/deb" "$b/mingw"
  cd "$b/deb"
  apt-get download gcc-mingw-w64-x86-64-win32 gcc-mingw-w64-x86-64-win32-runtime \
    gcc-mingw-w64-base mingw-w64-x86-64-dev mingw-w64-common \
    binutils-mingw-w64-x86-64 >/dev/null
  for deb in *.deb; do dpkg-deb -x "$deb" "$b/mingw"; done
  lib=$b/mingw/usr/x86_64-w64-mingw32/lib
  printf '#!/bin/sh\nexec %s-win32 -B%s -L%s "$@"\n' "$gcc" "$lib" "$lib" > "$gcc"
  chmod +x "$gcc"
fi
export RUSTUP_HOME="$b/rustup" CARGO_HOME="$b/cargo" CARGO_TARGET_DIR="$target"
export PATH="$b/mingw/usr/bin:$HOME/.cargo/bin:$PATH"
export CARGO_TARGET_X86_64_PC_WINDOWS_GNU_LINKER=x86_64-w64-mingw32-gcc
mkdir -p "$RUSTUP_HOME" "$CARGO_HOME"
rustup toolchain install stable --profile minimal -t x86_64-pc-windows-gnu --no-self-update 2>&1 | tail -1
cd "$src"
built=$target/x86_64-pc-windows-gnu/release
rm -rf "${built:?}"/*.exe "${built:?}/small"
[ ! -e assets/recorded.pack ] || tools/recordings.sh check assets
. tools/plain-paths.sh
tools/on-shared.sh cargo +stable build --quiet --release --target x86_64-pc-windows-gnu "$@"
cd "$built"
mkdir small
for exe in *.exe; do x86_64-w64-mingw32-strip --strip-debug -o "small/$exe" "$exe"; done
ls *.exe > small/list
REMOTE

built=$host:instagib-native-build/$target/x86_64-pc-windows-gnu/release
scp -q "$built/small/list" "$out/built.txt"
while read -r exe; do scp -q "$built/small/$exe" "$out/"; done < "$out/built.txt"
if [ -n "${SYMBOLS:-}" ]; then
  mkdir -p "$out/symbols"
  scp -qC "$built/*.exe" "$out/symbols/"
fi
ls -l "$out"
