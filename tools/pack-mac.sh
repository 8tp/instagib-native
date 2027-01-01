#!/bin/sh
# The Mac app from a commit, zipped and as an image. Apple silicon.
#
#   tools/pack-mac.sh OUT_DIR [COMMIT]
#
# CARGO_TARGET_DIR and JOBS (default 6) are taken as they are. Nothing here goes anywhere but to OUT_DIR.
set -eu
cd "$(dirname "$0")/.."
. tools/packing.sh
target=${CARGO_TARGET_DIR:-$PWD/target}
name=$base-macos-arm64
work=$(mktemp -d)
trap 'rm -rf "${work:?}"' EXIT

python3 tools/licences.py --check
# Always the same place, so that the next build can use this one's parts.
src=$target/pack-src
mkdir -p "$src" "$work/src" "$out/symbols"
git archive "$commit" | tar x -C "$work/src"
[ ! -f "$recordings" ] || cp -R "$recordings" "${recordings%.pack}" "$work/src/assets/"
rsync -rlpc --delete "$work/src/" "$src/"
. tools/plain-paths.sh
(cd "$src" && INSTAGIB_COMMIT=$commit INSTAGIB_PACKED=1 CARGO_TARGET_DIR=$target nice -n 15 \
  cargo build --quiet --release --target aarch64-apple-darwin -j "${JOBS:-6}" -p instagib)

bundle="$work/Instagib Arena.app"
app=$bundle/Contents
mkdir -p "$app/MacOS" "$app/Resources"
built=$target/aarch64-apple-darwin/release/instagib
tools/check-program.sh "$built" "$commit"
# It says so itself when the recordings are not the ones this commit wants.
"$built" --self-check
gzip -c "$built" >"$out/symbols/$name.gz"
cp "$built" "$app/MacOS/Instagib Arena"
strip -S "$app/MacOS/Instagib Arena" 2>/dev/null
cp "$src/crates/app/src/ship/icon/instagib.icns" "$app/Resources/Instagib.icns"
cp "$src/crates/app/src/ship/licences.txt" "$app/Resources/Licences.txt"
# Links into the game: on a Mac the app's own list says which, crates/app/src/schemes.rs.
schemes="<string>instagib</string>"
[ -z "$discord" ] || schemes="$schemes<string>discord-$discord</string>"
cat >"$app/Info.plist" <<PLIST
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0"><dict>
  <key>CFBundleName</key><string>Instagib Arena</string>
  <key>CFBundleDisplayName</key><string>Instagib Arena</string>
  <key>CFBundleIdentifier</key><string>win.instagib.native</string>
  <key>CFBundleExecutable</key><string>Instagib Arena</string>
  <key>CFBundleIconFile</key><string>Instagib</string>
  <key>CFBundlePackageType</key><string>APPL</string>
  <key>CFBundleShortVersionString</key><string>$version</string>
  <key>CFBundleVersion</key><string>$version</string>
  <key>CFBundleURLTypes</key><array><dict>
    <key>CFBundleURLName</key><string>win.instagib.native</string>
    <key>CFBundleURLSchemes</key><array>$schemes</array>
  </dict></array>
  <key>CFBundleDevelopmentRegion</key><string>en</string>
  <key>LSMinimumSystemVersion</key><string>12.0</string>
  <key>LSApplicationCategoryType</key><string>public.app-category.games</string>
  <key>GCSupportsGameMode</key><true/>
  <key>LSSupportsGameMode</key><true/>
  <key>NSHighResolutionCapable</key><true/>
</dict></plist>
PLIST
plutil -lint -s "$app/Info.plist"
tools/sign.sh mac-app "$bundle"
codesign --verify --strict "$bundle"
# Without the marks macOS puts on files: unpacked by another tool they would break the seal.
ditto -c -k --norsrc --noextattr --noqtn --keepParent "$bundle" "$work/$name.zip"
mv -f "$work/$name.zip" "$out/"
tools/macos-image/make.sh "$bundle" "$out/$name-image.dmg"
ls -l "$out/$name.zip" "$out/$name-image.dmg"
