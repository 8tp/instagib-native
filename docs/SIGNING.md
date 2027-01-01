# Code signing

Windows and macOS warn about programs nobody has signed. Every pack script goes through one place for
this, [`tools/sign.sh`](../tools/sign.sh). It is off until `~/.config/instagib-native/signing.env`
exists, or another file that `SIGNING` names. This is separate from the key that signs updates
([RELEASES.md](RELEASES.md)): the updater goes by that key alone, before and after.

| | Signed |
|---|---|
| Windows | `Instagib Arena.exe`, before it goes into the zip and the setup program; the program that removes the game; the setup program |
| macOS | the app, before it goes into the zip and the image; the image. Both are sent to Apple and get its answer stapled on |
| Linux | nothing. The download page shows the SHA-256 of each file, out of the signed channel. `SHA256SUMS` in `target/parcel/` is for the owner and doesn't go up |

`signing.env` holds names and no secrets:

```sh
AZURE_SIGNING_ENDPOINT=eus.codesigning.azure.net
AZURE_SIGNING_ACCOUNT=…
AZURE_SIGNING_PROFILE=…
APPLE_IDENTITY="Developer ID Application: … (TEAMID)"
APPLE_NOTARY=instagib
```

With the first three Windows is on, with the last two macOS. Some of them and not all, or a file that isn't where
`SIGNING` says, stops the packing, and so does a program that can't be signed or has no signature afterwards. For
each program the pack scripts say what it is: `Instagib Arena.exe: signed`, or `not signed, Windows warns about it`.
Only when they say "signed" for all of a release may the website stop telling players about the warning
(`APP_SIGNED`).

The accounts and certificates can be the ones aimperion uses: they name who made a program, not which.

Without them: Windows shows "Windows protected your PC" at the first start of the setup program, and macOS
refuses to open the app until the player allows it under System Settings, Privacy & Security.

## Windows: Azure Artifact Signing

1. An Azure subscription, an Artifact Signing account, an identity check, and a certificate profile of
   the kind *Public Trust*. An individual must live in the United States or Canada; an organisation can
   be in more countries.
2. The role *Artifact Signing Certificate Profile Signer* for whoever packs. Jsign's documents call it
   *Code Signing Certificate Profile Signer*.
3. On the Mac: `brew install jsign azure-cli`, then `az login` before packing.

The signature names the person or company that was checked, by its legal name. Nothing else can be put
there. It does not end the SmartScreen warning on the first day: Microsoft says that goes once a file
has been downloaded often enough. The virus scanner's longer look at unknown files may get shorter;
nobody has measured it.

## macOS: Developer ID

1. Membership in the Apple Developer Program, and a certificate of the kind *Developer ID Application*
   in this Mac's keychain.
2. `xcrun notarytool store-credentials instagib`, once. The password stays in the keychain.

The first start then asks once whether to open a program from the internet, and no longer refuses.

## When it is on for the first time

- `signtool verify /pa /v` on a real Windows PC, for all three programs: `sign.sh` sees that there is a signature, and
  not what it is worth. And `spctl --assess -v` on a
  Mac for the app out of the image.
- One update from an unsigned version to a signed one on both systems (`tools/try-release.sh` uses
  builds without signatures).
- The game under Apple's hardened runtime: mouse, sound, a match. It has never run with it.
