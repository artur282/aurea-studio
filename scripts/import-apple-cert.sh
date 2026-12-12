#!/usr/bin/env bash
# Imports a base64 Developer ID .p12 into a temporary keychain for codesign.
# No-op when APPLE_CERTIFICATE_P12 is empty (unsigned build).
set -euo pipefail

if [[ -z "${APPLE_CERTIFICATE_P12:-}" ]]; then
  echo "APPLE_CERTIFICATE_P12 is empty; building without a Developer ID"
  exit 0
fi
: "${APPLE_CERTIFICATE_PASSWORD:?APPLE_CERTIFICATE_PASSWORD is required with APPLE_CERTIFICATE_P12}"
: "${RUNNER_TEMP:?RUNNER_TEMP is required}"

CERT="$RUNNER_TEMP/aurea-developer-id.p12"
KEYCHAIN="$RUNNER_TEMP/aurea-signing.keychain-db"
PASS="$APPLE_CERTIFICATE_PASSWORD"
export CERT APPLE_CERTIFICATE_P12
python3 - <<'PY'
import base64, os
with open(os.environ["CERT"], "wb") as handle:
    handle.write(base64.b64decode(os.environ["APPLE_CERTIFICATE_P12"]))
PY

security create-keychain -p "$PASS" "$KEYCHAIN"
security set-keychain-settings -lut 21600 "$KEYCHAIN"
security unlock-keychain -p "$PASS" "$KEYCHAIN"
security import "$CERT" -k "$KEYCHAIN" -P "$PASS" -T /usr/bin/codesign -T /usr/bin/security
security set-key-partition-list -S apple-tool:,apple:,codesign: -s -k "$PASS" "$KEYCHAIN" >/dev/null
security list-keychains -d user -s "$KEYCHAIN" $(security list-keychains -d user | tr -d '"')
security find-identity -v -p codesigning
