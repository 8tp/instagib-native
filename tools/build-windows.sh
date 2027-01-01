#!/bin/sh
# The Windows program of a commit, built on a Linux machine, without root there, and a zip of it with
# all it needs.
#
#   tools/build-windows.sh OUT_DIR [COMMIT]
#
# HOST_LINUX (default k8plus) is a Debian machine we can ssh to. What it needs stays in its
# ~/instagib-native-build and is made on the first run. The recordings aren't in the repository: they
# go into the zip from here when they are there.
set -eu
out=${1:?where to put the zip}
mkdir -p "$out"
out=$(cd "$out" && pwd)
host=${HOST_LINUX:-k8plus}
cd "$(dirname "$0")/.."
commit=$(git rev-parse --short "${2:-HEAD}")
version=$(git show "$commit:Cargo.toml" | sed -n 's/^version = "\(.*\)"/\1/p' | head -1)
name=Instagib-$version-$commit-windows-x64

git archive "$commit" | ssh -o BatchMode=yes "$host" '
  b=$HOME/instagib-native-build
  mkdir -p "$b" && rm -rf "${b:?}/src" && mkdir "$b/src" && tar x -C "$b/src"'

ssh -o BatchMode=yes "$host" sh -s <<'REMOTE'
set -eu
b=$HOME/instagib-native-build
room() { df --output=avail -BG "$HOME" | tail -1 | tr -dc 0-9; }
[ "$(room)" -ge 20 ] || { echo "only $(room) GB free on $(hostname)" >&2; exit 75; }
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
export RUSTUP_HOME="$b/rustup" CARGO_HOME="$b/cargo" CARGO_TARGET_DIR="$b/target"
export PATH="$b/mingw/usr/bin:$HOME/.cargo/bin:$PATH"
export CARGO_TARGET_X86_64_PC_WINDOWS_GNU_LINKER=x86_64-w64-mingw32-gcc
export CARGO_INCREMENTAL=0 CARGO_BUILD_JOBS="${JOBS:-8}" INSTAGIB_PACKED=1
# A program names the source files of every crate in it, and with them the account they lay in.
export RUSTFLAGS="--remap-path-prefix=$HOME=/build" CFLAGS="-ffile-prefix-map=$HOME=/build"
mkdir -p "$RUSTUP_HOME" "$CARGO_HOME"
rustup toolchain install stable --profile minimal -t x86_64-pc-windows-gnu --no-self-update 2>&1 | tail -1
cd "$b/src"
nice -n 15 cargo +stable build --quiet --release --target x86_64-pc-windows-gnu -p instagib
cd "$CARGO_TARGET_DIR/x86_64-pc-windows-gnu/release"
x86_64-w64-mingw32-strip --strip-debug -o small.exe instagib.exe
if strings -a -n 6 small.exe | grep -E '(/home/|/Users/)[^/\\]' | head -5 | grep .; then
  echo "the program says where it was built" >&2
  exit 1
fi
REMOTE

work=$(mktemp -d)
trap 'rm -rf "${work:?}"' EXIT
mkdir "$work/Instagib"
scp -q "$host:instagib-native-build/target/x86_64-pc-windows-gnu/release/small.exe" "$work/Instagib/Instagib.exe"
git archive "$commit" assets CREDITS.md | tar x -C "$work/Instagib"
mv "$work/Instagib/CREDITS.md" "$work/Instagib/Credits.txt"
[ ! -f assets/recorded.pack ] || cp assets/recorded.pack "$work/Instagib/assets/"
(cd "$work" && zip -qr9 "$name.zip" Instagib)
mv -f "$work/$name.zip" "$out/"
ls -l "$out/$name.zip"
