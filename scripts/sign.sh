#!/bin/zsh
# Sign the program for distribution.   scripts/sign.sh dist/mac-vitals
# Identity: MAC_VITALS_SIGN_IDENTITY, else the first Developer ID in the keychain, else ad-hoc.
set -euo pipefail
source "${0:A:h}/lib.sh"
BIN=${1:?usage: sign.sh <program>}
ID=${MAC_VITALS_SIGN_IDENTITY:-$(security find-identity -v -p codesigning 2>/dev/null | awk -F'"' '/Developer ID Application/ {print $2; exit}')}
ts=(); [[ -n "$ID" ]] && ts=(--timestamp)
# The hardened runtime is required for notarization. The sensors need no entitlements under it.
step "Signing" codesign --force --options runtime --identifier co.jmtech.mac-vitals $ts --sign "${ID:--}" "$BIN"
step "Verifying signature" codesign --verify --strict --verbose=2 "$BIN"
echo "✓ $BIN (signed: ${ID:-ad-hoc})"
