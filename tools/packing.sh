# To be read with `.` by every pack script, from the repository's folder, with its OUT_DIR and COMMIT: what
# is packed, and whether players may have it. Sets out, commit, version, base and discord.
#
# What is packed comes from the commit alone, and so does whatever packs it. So the script that reads this
# ends here and goes on as the commit's own, in a folder with that commit and the recordings it names, where
# PACKING says which one it is.
#
# A version without release keys could never be updated, and one without the recordings is not the game.
# Such a one is packed only with UNRELEASED=1, to try it, and has another name, by which `aim-release`
# does not find it.
out=${1:?where to put the packages}
mkdir -p "$out"
out=$(cd "$out" && pwd)

if [ -z "${PACKING:-}" ]; then
  commit=$(git rev-parse --verify --short "${2:-HEAD}^{commit}")
  copy=$(mktemp -d)
  trap 'rm -rf "${copy:?}"' EXIT
  git archive -o "$copy/src.tar" "$commit"
  mkdir "$copy/src"
  # With the time of now: cargo takes a file that is older than what it has built for the same one.
  tar xmf "$copy/src.tar" -C "$copy/src"
  if [ -e assets/recorded.pack ] || [ -e assets/recorded ]; then
    "$copy/src/tools/recordings.sh" take assets "$copy/src/assets"
  fi
  CARGO_TARGET_DIR=${CARGO_TARGET_DIR:-$PWD/target} PACKING=$commit sh "$copy/src/tools/$(basename "$0")" "$out"
  exit
fi

commit=$PACKING
version=$(sed -n 's/^version = "\(.*\)"/\1/p' Cargo.toml | head -1)
# The game's number at Discord is the commit's, the same on every system: crates/app/src/discord.rs.
unset INSTAGIB_DISCORD_ID
discord=$(awk '/^const APPLICATION/ { on = 1 } on && /None =>/ { gsub(/[^0-9]/, ""); print; exit }' crates/app/src/discord.rs)
base=Instagib-Arena-$version-$commit

missing=
keys=$(awk '/^pub const KEYS/ { on = 1 } on { print } on && /;$/ { exit }' engine/update/src/names.rs |
  grep -oE '"(p256|ed25519):' | wc -l | tr -d ' ')
[ "$keys" -ge 2 ] || missing="no release key and spare in engine/update/src/names.rs"
[ -e assets/recorded.pack ] || missing="${missing:+$missing, and }no recordings"
if [ -n "$missing" ]; then
  if [ "${UNRELEASED:-}" != 1 ]; then
    echo "This cannot go to players: $missing. See docs/RELEASES.md. UNRELEASED=1 packs it to try it." >&2
    exit 1
  fi
  base=Instagib-Arena-$version-try-$commit
  echo "To try only: $missing" >&2
fi
