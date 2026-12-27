#!/usr/bin/env bash
# Signs an APK with the key of the owner: sign-apk.sh <unsigned.apk> <signed.apk>
#
# The key comes from the environment, so that no secret is on a command line. Without any key,
# nothing is written; with only a part of it, the script fails.
set -euo pipefail

unsigned=$1
signed=$2
tools="${ANDROID_HOME:?}/build-tools/${BUILD_TOOLS:?}"

if [ -z "${ANDROID_KEYSTORE_BASE64}${ANDROID_KEYSTORE_PASSWORD}${ANDROID_KEY_ALIAS}${ANDROID_KEY_PASSWORD}" ]; then
  echo "No signing key: the APK stays unsigned."
  exit 0
fi
for name in ANDROID_KEYSTORE_BASE64 ANDROID_KEYSTORE_PASSWORD ANDROID_KEY_ALIAS ANDROID_KEY_PASSWORD; do
  if [ -z "${!name}" ]; then
    echo "The secret $name is missing." >&2
    exit 1
  fi
done

umask 077
private=$(mktemp -d)
trap 'rm -rf "$private"' EXIT
base64 --decode <<<"$ANDROID_KEYSTORE_BASE64" >"$private/keystore"

# apksigner reads the passwords from the environment, but takes the alias only as an argument:
# Java reads that one from a file.
cat >"$private/arguments" <<END
-jar "$tools/lib/apksigner.jar" sign
--ks "$private/keystore" --ks-pass env:ANDROID_KEYSTORE_PASSWORD
--ks-key-alias "$ANDROID_KEY_ALIAS" --key-pass env:ANDROID_KEY_PASSWORD
--out "$private/signed.apk" "$private/aligned.apk"
END
"$tools/zipalign" -P 16 4 "$unsigned" "$private/aligned.apk"
java "@$private/arguments"
"$tools/apksigner" verify --print-certs "$private/signed.apk"
mv "$private/signed.apk" "$signed"
chmod 644 "$signed"
