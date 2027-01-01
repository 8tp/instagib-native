# To be read with `.`: a place of its own on the machine on-linux.sh uses, for what has our recordings in it.
# They must not stay there, in a program as little as in their own files.
#
#   place=$(new_place); trap 'drop_place "$place"' EXIT      ~/instagib-native-build/$place
host=${HOST_LINUX:-k8plus}

# One that was left behind because the line broke goes with the first one of the next day.
new_place() {
  ssh -n -o BatchMode=yes "$host" 'set -eu
    mkdir -p instagib-native-build
    cd instagib-native-build
    find . -maxdepth 1 -name "pack-??????" -mtime +0 -exec rm -rf {} +
    mktemp -d pack-XXXXXX'
}

drop_place() {
  [ -z "$1" ] || ssh -n -o BatchMode=yes "$host" "rm -rf 'instagib-native-build/$1'" ||
    echo "Our recordings are still on $host, in ~/instagib-native-build/$1" >&2
}
