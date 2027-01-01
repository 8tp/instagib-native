#!/bin/sh
# Builds Windows programs from a commit, on a Linux machine, without root there.
# They come without line numbers for the debugger, which are three quarters of
# the size; SYMBOLS=1 puts the whole ones in OUT_DIR/symbols too.
#
#   tools/build-windows.sh OUT_DIR [COMMIT] [CARGO ARGS...]
#   tools/build-windows.sh /tmp/win HEAD -p instagib
#
# HOST_LINUX (default k8plus) is a Debian machine we can ssh to. Everything it needs stays in its
# ~/instagib-native-build and is made on the first run. With PACKED=1 the assets go into the program, and
# with them our recordings, which are not in the repository and do not stay on that machine.
set -eu
out=${1:?where to put the programs}
commit=${2:-HEAD}
if [ $# -gt 2 ]; then shift 2; else set -- -p instagib; fi
host=${HOST_LINUX:-k8plus}
cd "$(dirname "$0")/.."

git archive "$commit" | ssh -o BatchMode=yes "$host" '
  b=$HOME/instagib-native-build
  mkdir -p "$b" && rm -rf "$b/win-src" && mkdir "$b/win-src" && tar x -C "$b/win-src"'
scp -q tools/on-shared.sh "$host:instagib-native-build/"
if [ -n "${PACKED:-}" ] && [ -f assets/recorded.pack ]; then
  scp -rq assets/recorded.pack assets/recorded "$host:instagib-native-build/win-src/assets/"
fi

ssh -o BatchMode=yes "$host" sh -s -- "$(git rev-parse --short "$commit")" "${PACKED:-}" "$@" <<'REMOTE'
set -eu
export INSTAGIB_COMMIT=$1
[ -z "$2" ] || export INSTAGIB_PACKED=1
shift 2
b=$HOME/instagib-native-build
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
export RUSTUP_HOME="$b/rustup" CARGO_HOME="$b/cargo" CARGO_TARGET_DIR="$b/win-target"
export PATH="$b/mingw/usr/bin:$HOME/.cargo/bin:$PATH"
export CARGO_TARGET_X86_64_PC_WINDOWS_GNU_LINKER=x86_64-w64-mingw32-gcc
mkdir -p "$RUSTUP_HOME" "$CARGO_HOME"
rustup toolchain install stable --profile minimal -t x86_64-pc-windows-gnu --no-self-update 2>&1 | tail -1
trap 'rm -rf "$b/win-src/assets/recorded.pack" "$b/win-src/assets/recorded"' EXIT
cd "$b/win-src"
rm -f "$CARGO_TARGET_DIR"/x86_64-pc-windows-gnu/release/*.exe
. tools/plain-paths.sh
"$b/on-shared.sh" cargo +stable build --quiet --release --target x86_64-pc-windows-gnu "$@"
cd "$CARGO_TARGET_DIR/x86_64-pc-windows-gnu/release"
mkdir -p small
for exe in *.exe; do x86_64-w64-mingw32-strip --strip-debug -o "small/$exe" "$exe"; done
ls *.exe > small/list
REMOTE

mkdir -p "$out"
built=$host:instagib-native-build/win-target/x86_64-pc-windows-gnu/release
scp -q "$built/small/list" "$out/built.txt"
while read -r exe; do scp -q "$built/small/$exe" "$out/"; done < "$out/built.txt"
if [ -n "${SYMBOLS:-}" ]; then
  mkdir -p "$out/symbols"
  scp -qC "$built/*.exe" "$out/symbols/"
fi
ls -l "$out"
