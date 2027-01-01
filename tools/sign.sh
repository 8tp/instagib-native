#!/bin/sh
# The one place where what players run gets signed: called by every pack script, and today it signs
# nothing. docs/SIGNING.md says what is missing and what to write into the file below.
#
#   tools/sign.sh windows FILE.exe      the program, the setup program, and the one that removes it
#   tools/sign.sh mac-app APP           with the runtime Apple wants, sent in, and its answer stapled
#   tools/sign.sh mac-image IMAGE.dmg
#   tools/sign.sh is-on windows|mac     exit code 0 when it would sign
#
# Settings are names, never secrets: SIGNING, or ~/.config/instagib-native/signing.env. Without the
# file nothing is signed. With it, whatever goes wrong here stops the packing.
set -eu
file=${SIGNING:-$HOME/.config/instagib-native/signing.env}
if [ -r "$file" ]; then . "$file"; fi

windows_on() { [ -n "${AZURE_SIGNING_ACCOUNT:-}" ]; }
mac_on() { [ -n "${APPLE_IDENTITY:-}" ]; }

# Windows from this Mac: jsign sends only the file's hash to Azure and puts the signature in, with a
# time stamp. The token is good for an hour and comes from `az login`.
windows() {
  windows_on || return 0
  token=$(az account get-access-token --resource https://codesigning.azure.net --query accessToken -o tsv)
  STOREPASS=$token jsign --storetype TRUSTEDSIGNING --keystore "${AZURE_SIGNING_ENDPOINT:?}" \
    --storepass env:STOREPASS --alias "$AZURE_SIGNING_ACCOUNT/${AZURE_SIGNING_PROFILE:?}" \
    --name "Instagib Arena" --url https://instagib.win "$1"
}

# Sent to Apple, which looks at it for some minutes. The name is an entry `notarytool
# store-credentials` made in the keychain.
notarise() {
  xcrun notarytool submit "$1" --keychain-profile "${APPLE_NOTARY:?}" --wait
}

mac_app() {
  if ! mac_on; then
    # Apple silicon runs nothing without a seal; this one names nobody.
    codesign --force --sign - "$1"
    return
  fi
  codesign --force --options runtime --timestamp --sign "$APPLE_IDENTITY" "$1"
  box=$(mktemp -d)
  ditto -c -k --keepParent "$1" "$box/app.zip"
  notarise "$box/app.zip"
  rm -rf "${box:?}"
  xcrun stapler staple "$1"
  spctl --assess --type execute "$1"
}

mac_image() {
  mac_on || return 0
  codesign --force --timestamp --sign "$APPLE_IDENTITY" "$1"
  notarise "$1"
  xcrun stapler staple "$1"
}

case $1 in
  windows) windows "$2" ;;
  mac-app) mac_app "$2" ;;
  mac-image) mac_image "$2" ;;
  is-on) case $2 in windows) windows_on ;; mac) mac_on ;; *) exit 2 ;; esac ;;
  *) echo "tools/sign.sh: windows, mac-app, mac-image or is-on" >&2; exit 2 ;;
esac
