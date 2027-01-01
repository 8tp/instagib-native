#!/bin/sh
# Runs a command in a copy of the working tree on a Linux machine, without root
# there. For checks, tests and the Linux build.
#
#   tools/on-linux.sh cargo test -p ig-sim
#
# HOST_LINUX (default k8plus) is a Debian machine we can ssh to. Everything
# stays in its ~/instagib-native-build and is made on the first run.
# LINUX_SRC and LINUX_TARGET name the copy and the build folder there, for two
# at a time. Our recordings stay here, unless LINUX_RECORDINGS is set: whoever
# sets it takes care that they do not stay there.
set -eu
host=${HOST_LINUX:-k8plus}
src=${LINUX_SRC:-linux-src}
target=${LINUX_TARGET:-linux-target}
cd "$(dirname "$0")/.."

ssh -n -o BatchMode=yes "$host" "mkdir -p instagib-native-build/$src"
recorded='--exclude=/assets/recorded*'
[ -z "${LINUX_RECORDINGS:-}" ] || recorded=
rsync -a --delete --exclude '/target*' --exclude /.git --exclude node_modules \
  ${recorded:+"$recorded"} ./ "$host:instagib-native-build/$src/"

# Each word in quotes, so the remote shell sees the same ones.
words=
for word in "$@"; do
  words="$words '$(printf %s "$word" | sed "s/'/'\\\\''/g")'"
done

ssh -o BatchMode=yes "$host" sh -s <<REMOTE
set -eu
b=\$HOME/instagib-native-build
dev=\$b/linux-dev
lib=/usr/lib/x86_64-linux-gnu
if [ ! -e "\$dev/ready" ]; then
  mkdir -p "\$dev/deb"
  cd "\$dev/deb"
  apt-get download libasound2-dev libudev-dev >/dev/null
  for deb in *.deb; do dpkg-deb -x "\$deb" "\$dev"; done
  # They expect to be under /usr, beside the libraries that are there already.
  sed -i "s|^prefix=.*|prefix=\$dev/usr|; s|=/usr/|=\$dev/usr/|" "\$dev\$lib"/pkgconfig/*.pc
  ln -sf \$lib/libasound.so.2 "\$dev\$lib/libasound.so"
  ln -sf \$lib/libudev.so.1 "\$dev\$lib/libudev.so"
  touch "\$dev/ready"
fi
export RUSTUP_HOME="\$b/rustup" CARGO_HOME="\$b/cargo" CARGO_TARGET_DIR="\$b/$target"
export PATH="\$HOME/.cargo/bin:\$PATH" JOBS=${JOBS:-6} RUSTUP_TOOLCHAIN=stable
export PKG_CONFIG_PATH="\$dev\$lib/pkgconfig"
rustup component list --installed | grep -q clippy || rustup component add clippy >/dev/null 2>&1
cd "\$b/$src"
${LINUX_ENV:-true}
tools/on-shared.sh $words
REMOTE
