#!/bin/zsh
# Zip dist/mac-vitals with its installer, notarize it when credentials are present, and write SHA256SUMS.txt.
# Env: MAC_VITALS_SIGN_IDENTITY, and NOTARY_KEY_PATH NOTARY_KEY_ID NOTARY_ISSUER (App Store Connect API key).
set -euo pipefail
cd "$(dirname "$0")/.."
source scripts/lib.sh
[[ -x dist/mac-vitals ]] || { echo "no dist/mac-vitals; build it, copy it there and run scripts/sign.sh first"; exit 1; }
OUT=dist/release; STAGE=dist/stage/mac-vitals
rm -rf "$OUT" dist/stage; mkdir -p "$OUT" "$STAGE"
cp dist/mac-vitals install.sh co.jmtech.mac-vitals.plist README.md LICENSE THIRD-PARTY.txt "$STAGE/"
# The name has no version, so releases/latest/download/ always finds it.
ZIP="$OUT/mac-vitals-macos-arm64.zip"
ditto -c -k --norsrc --noextattr --keepParent "$STAGE" "$ZIP"
if [[ -n "${NOTARY_KEY_PATH:-}" && -n "${MAC_VITALS_SIGN_IDENTITY:-}" ]]; then
  echo "▸ Notarizing ${ZIP:t}"
  notarize "$ZIP"
else
  echo "▸ Skipping notarization (no Developer ID / API key)"
fi
(cd "$OUT" && shasum -a 256 *.zip > SHA256SUMS.txt)
echo "✓ $(ls $OUT | tr '\n' ' ')"
