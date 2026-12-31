#!/bin/bash
# Sur un runner GitHub macOS jetable, après préparation de release.local.json.
set -euo pipefail
: "${APPLE_CERTIFICATE:?}" "${APPLE_CERTIFICATE_PASSWORD:?}" "${APPLE_SIGNING_IDENTITY:?}"
: "${APPLE_TEAM_ID:?}" "${APPLE_ID:?}" "${APPLE_PASSWORD:?}" "${TAURI_SIGNING_PRIVATE_KEY:?}"
[[ "$APPLE_TEAM_ID" =~ ^[A-Z0-9]{10}$ && "$APPLE_SIGNING_IDENTITY" == "Developer ID Application: "* ]]
[[ "$GITHUB_ACTIONS" == true && "$RUNNER_OS" == macOS ]]
umask 077
work="$(mktemp -d "$RUNNER_TEMP/hellophotons.XXXXXXXX")"
keychain="$work/signing.keychain-db"
cleanup() {
  security delete-keychain "$keychain" || true
  rm -f "$work/certificate.p12" "$work/result.json"
  rmdir "$work" || true
}
trap cleanup EXIT
password="$(openssl rand -hex 32)"
security create-keychain -p "$password" "$keychain"
security set-keychain-settings -lut 7200 "$keychain"
security unlock-keychain -p "$password" "$keychain"
printf '%s' "$APPLE_CERTIFICATE" | base64 -D > "$work/certificate.p12"
security import "$work/certificate.p12" -k "$keychain" -P "$APPLE_CERTIFICATE_PASSWORD" -T /usr/bin/codesign
rm "$work/certificate.p12"
unset APPLE_CERTIFICATE APPLE_CERTIFICATE_PASSWORD
security set-key-partition-list -S apple-tool:,apple:,codesign: -s -k "$password" "$keychain" >/dev/null
security list-keychains -d user -s "$keychain"

# Tauri signe et notarise le .app avant de constituer l’archive de mise à jour.
(cd app && npm run tauri build -- --bundles app --config src-tauri/release.local.json)
bundle=target/release/bundle
image="$bundle/dmg/HelloPhotons.dmg"
python3 scripts/macos_dmg.py "$1" "$bundle/macos/HelloPhotons.app" "$image" --distribution
xcrun notarytool submit "$image" --wait --timeout 30m --output-format json \
  --apple-id "$APPLE_ID" --password "$APPLE_PASSWORD" --team-id "$APPLE_TEAM_ID" > "$work/result.json"
[[ "$(plutil -extract status raw "$work/result.json")" == Accepted ]]
xcrun stapler staple "$image"
xcrun stapler validate "$image"
