# To be read with `.` before a build that is packed: a program names the source files of every crate in
# it, and with them the account they lay in. They all lie under /build instead.
# Cargo's own way (`trim-paths`) is not in a stable version yet.
plain=/build
export RUSTFLAGS="${RUSTFLAGS:-} --remap-path-prefix=$HOME=$plain"
export CFLAGS="${CFLAGS:-} -ffile-prefix-map=$HOME=$plain"
export CXXFLAGS="${CXXFLAGS:-} -ffile-prefix-map=$HOME=$plain"
