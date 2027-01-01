#!/bin/sh
# The macOS image from a finished app. It opens no window: Finder is not asked.
#
#   tools/macos-image/make.sh "Instagib Arena.app" OUT.dmg
set -eu
app=$(cd "$1" && pwd) out=$2
here=$(cd "$(dirname "$0")" && pwd)
work=$(mktemp -d)
at=
trap '[ -z "$at" ] || hdiutil detach -quiet "$at" || true; rm -rf "${work:?}/tools" "${work:?}/image.dmg"; rmdir "$work/at" 2>/dev/null || true; rmdir "$work"' EXIT

python3 -m venv "$work/tools"
"$work/tools/bin/pip" install --quiet --disable-pip-version-check --require-hashes --no-deps -r "$here/requirements.txt"
"$work/tools/bin/dmgbuild" -s "$here/settings.py" -D app="$app" -D here="$here" "Instagib Arena" "$work/image.dmg" >/dev/null
"$here/../sign.sh" mac-image "$work/image.dmg"

# What comes out of it is the app that went in.
mkdir "$work/at"
hdiutil attach -quiet -readonly -nobrowse -noautoopen -mountpoint "$work/at" "$work/image.dmg"
at=$work/at
diff -r "$app" "$at/Instagib Arena.app"
codesign --verify --strict "$at/Instagib Arena.app"
[ "$(readlink "$at/Applications")" = /Applications ]
hdiutil detach -quiet "$at"
at=
mv -f "$work/image.dmg" "$out"
