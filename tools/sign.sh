#!/bin/sh
# The one place where what players run gets signed: called by every pack script, and today it signs
# nothing. docs/SIGNING.md says what is missing and what to write into the file below.
#
#   tools/sign.sh windows FILE.exe      the program, the setup program, and the one that removes it
#   tools/sign.sh mac-app APP           with the runtime Apple wants, sent in, and its answer stapled
#   tools/sign.sh mac-image IMAGE.dmg
#
# Settings are names, never secrets: SIGNING, or ~/.config/instagib-native/signing.env. Without that file, or
# with none of a system's names in it, nothing of that system is signed, and every file is said to be so. Some
# of the names and not all, a file SIGNING leads to and that isn't there, or whatever else goes wrong: then the
# packing stops. Nobody finds out from a player that a release was not signed.
set -eu
file=${SIGNING:-$HOME/.config/instagib-native/signing.env}
if [ -n "${SIGNING:-}" ] || [ -e "$file" ]; then
  [ -f "$file" ] && [ -r "$file" ] || { echo "tools/sign.sh: cannot read $file" >&2; exit 1; }
  # Only what stands in there counts.
  unset AZURE_SIGNING_ENDPOINT AZURE_SIGNING_ACCOUNT AZURE_SIGNING_PROFILE APPLE_IDENTITY APPLE_NOTARY
  case $file in */*) . "$file" ;; *) . "./$file" ;; esac
fi

# all_of NAME...: 0 when each of them is set, 1 when none is.
all_of() {
  some= missing=
  for name in "$@"; do
    eval "value=\${$name:-}"
    if [ -n "$value" ]; then some=1; else missing="$missing $name"; fi
  done
  [ -n "$some" ] || return 1
  [ -z "$missing" ] || { echo "tools/sign.sh: $file is without$missing" >&2; exit 1; }
}
windows_on() { all_of AZURE_SIGNING_ENDPOINT AZURE_SIGNING_ACCOUNT AZURE_SIGNING_PROFILE; }
mac_on() { all_of APPLE_IDENTITY APPLE_NOTARY; }

# Whether there is a signature in it: what it is worth says `signtool verify`, which only Windows has.
has_signature() {
  python3 - "$1" <<'PYTHON'
import struct, sys
data = open(sys.argv[1], "rb").read()
head = struct.unpack_from("<I", data, 60)[0]
assert data[:2] == b"MZ" and data[head:head + 4] == b"PE\0\0", "no program for Windows"
# The list of parts comes sooner in a program of 32 bits. The fifth part is the certificates.
parts = head + 24 + {0x10B: 96, 0x20B: 112}[struct.unpack_from("<H", data, head + 24)[0]]
place, size = struct.unpack_from("<II", data, parts + 4 * 8)
sys.exit(0 if size and place + size <= len(data) else 1)
PYTHON
}

say() { echo "$(basename "$1"): $2"; }

# Windows from this Mac: jsign sends only the file's hash to Azure and puts the signature in, with a
# time stamp. The token is good for an hour and comes from `az login`.
windows() {
  if ! windows_on; then
    say "$1" "not signed, Windows warns about it"
    return
  fi
  token=$(az account get-access-token --resource https://codesigning.azure.net --query accessToken -o tsv)
  STOREPASS=$token jsign --storetype TRUSTEDSIGNING --keystore "$AZURE_SIGNING_ENDPOINT" \
    --storepass env:STOREPASS --alias "$AZURE_SIGNING_ACCOUNT/$AZURE_SIGNING_PROFILE" \
    --name "Instagib Arena" --url https://instagib.win "$1"
  has_signature "$1" || { echo "tools/sign.sh: there is no signature in $1" >&2; exit 1; }
  say "$1" "signed"
}

# Sent to Apple, which looks at it for some minutes. The name is an entry `notarytool
# store-credentials` made in the keychain.
notarise() {
  xcrun notarytool submit "$1" --keychain-profile "$APPLE_NOTARY" --wait
}

mac_app() {
  if ! mac_on; then
    # Apple silicon runs nothing without a seal; this one names nobody.
    codesign --force --sign - "$1"
    say "$1" "signed by nobody, macOS warns about it"
    return
  fi
  codesign --force --options runtime --timestamp --sign "$APPLE_IDENTITY" "$1"
  box=$(mktemp -d)
  # Whatever goes wrong: the game with our recordings is in there.
  trap 'rm -rf "${box:?}"' EXIT
  ditto -c -k --keepParent "$1" "$box/app.zip"
  notarise "$box/app.zip"
  xcrun stapler staple "$1"
  spctl --assess --type execute "$1"
  say "$1" "signed, and known to Apple"
}

mac_image() {
  if ! mac_on; then
    say "$1" "not signed, macOS warns about it"
    return
  fi
  codesign --force --timestamp --sign "$APPLE_IDENTITY" "$1"
  notarise "$1"
  xcrun stapler staple "$1"
  spctl --assess --type open --context context:primary-signature "$1"
  say "$1" "signed, and known to Apple"
}

case $1 in
  windows) windows "$2" ;;
  mac-app) mac_app "$2" ;;
  mac-image) mac_image "$2" ;;
  *) echo "tools/sign.sh: windows, mac-app or mac-image" >&2; exit 2 ;;
esac
