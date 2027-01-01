#!/bin/sh
# Which recordings belong to this commit: tools/recordings.sha256 has the name and the SHA-256 of each. They
# are not in the repository themselves, so whoever packs the game takes the ones on that list and no others.
#
#   tools/recordings.sh write             those in assets/ are the right ones. Look at `git diff`, and commit it
#   tools/recordings.sh check ASSETS      a folder of assets has all of them and nothing else
#   tools/recordings.sh take ASSETS TO    copies them from one to the other, and checks the copies
set -eu
export LC_ALL=C
list=$(cd "$(dirname "$0")" && pwd)/recordings.sha256
sum='shasum -a 256'
! command -v sha256sum >/dev/null || sum=sha256sum

# As the list has them. A link counts as something else, wherever it leads to, and so does a name that a
# shell or another system reads in its own way.
here() (
  cd "$1"
  if [ ! -e recorded.pack ] || [ ! -e recorded ]; then
    echo "recordings: no recorded.pack, or no folder beside it, in $1" >&2
    exit 1
  fi
  odd=$(find recorded.pack recorded ! -name .DS_Store \( ! -type d ! -type f -o -name '*[!A-Za-z0-9._-]*' \))
  if [ -n "$odd" ]; then
    printf 'recordings: a link, or no plain name:\n%s\n' "$odd" >&2
    exit 1
  fi
  find recorded.pack recorded -type f ! -name .DS_Store | sort | xargs $sum
)

check() {
  found=$(here "$1")
  [ "$found" != "$(cat "$list")" ] || return 0
  echo "recordings: $1 is not what tools/recordings.sha256 says:" >&2
  echo "$found" | diff "$list" - | grep '^[<>]' | sed 's/^< [0-9a-f]* /  missing or another one:/; s/^> [0-9a-f]* /  there:/' | head -20 >&2
  echo "If these are the right ones: tools/recordings.sh write, and commit the list." >&2
  exit 1
}

case ${1:-} in
  write)
    cd "$(dirname "$0")/.."
    found=$(here assets)
    echo "$found" >"$list"
    ;;
  check) check "$2" ;;
  take)
    check "$2"
    while read -r _ name; do
      mkdir -p "$3/$(dirname "$name")"
      cp "$2/$name" "$3/$name"
    done <"$list"
    check "$3"
    ;;
  *) echo "tools/recordings.sh: write, check or take" >&2; exit 2 ;;
esac
