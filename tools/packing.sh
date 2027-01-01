# To be read with `.` by every pack script, from the repository's folder, with its OUT_DIR and COMMIT: what
# is packed, and whether players may have it. Sets out, commit, version, base, recordings and discord.
#
# A version without release keys could never be updated, and one without the recordings is not the game.
# Such a one is packed only with UNRELEASED=1, to try it, and has another name, by which `aim-release`
# does not find it.
out=${1:?where to put the packages}
mkdir -p "$out"
out=$(cd "$out" && pwd)
commit=$(git rev-parse --short "${2:-HEAD}")
version=$(git show "$commit:Cargo.toml" | sed -n 's/^version = "\(.*\)"/\1/p' | head -1)
# The pack, and beside it the folder of songs and voices that are played from their files.
recordings=$PWD/assets/recorded.pack
# The game's number at Discord is the commit's, the same on every system: crates/app/src/discord.rs.
unset INSTAGIB_DISCORD_ID
discord=$(git show "$commit:crates/app/src/discord.rs" 2>/dev/null |
  awk '/^const APPLICATION/ { on = 1 } on && /None =>/ { gsub(/[^0-9]/, ""); print; exit }')
base=Instagib-Arena-$version-$commit

missing=
keys=$(git show "$commit:engine/update/src/names.rs" |
  awk '/^pub const KEYS/ { on = 1 } on { print } on && /;$/ { exit }' | grep -oE '"(p256|ed25519):' | wc -l | tr -d ' ')
[ "$keys" -ge 2 ] || missing="no release key and spare in engine/update/src/names.rs"
{ [ -f "$recordings" ] && [ -d "${recordings%.pack}" ]; } || missing="${missing:+$missing, and }no assets/recorded.pack or the folder beside it"
if [ -n "$missing" ]; then
  if [ "${UNRELEASED:-}" != 1 ]; then
    echo "This cannot go to players: $missing. See docs/RELEASES.md. UNRELEASED=1 packs it to try it." >&2
    exit 1
  fi
  base=Instagib-Arena-$version-try-$commit
  echo "To try only: $missing" >&2
fi
# Of the same recordings on every system: compare these lines.
[ ! -f "$recordings" ] || echo "recordings $(cd "${recordings%.pack}" && { cat ../recorded.pack; find . -type f | sort | xargs cat; } | shasum -a 256 | cut -c1-16)"
