#!/usr/bin/env bash
# Sign an Android test build again, with the lasting test key, so that it installs over the last one.
# Usage: ANDROID_TEST_KEY=<key file in Base64> builds/sign_android.sh <file.apk>
# Needs ANDROID_HOME. builds/make_test_key.ps1 makes the key.
set -euo pipefail

apk="$1"
tools="$(find "$ANDROID_HOME/build-tools" -mindepth 1 -maxdepth 1 | sort -V | tail -1)"
folder="$(mktemp -d)"
trap 'rm -rf "$folder"' EXIT

# The password is no secret. The whole key file is.
(umask 077 && base64 --decode <<< "$ANDROID_TEST_KEY" > "$folder/key.pfx")
unset ANDROID_TEST_KEY
"$tools/apksigner" sign --ks "$folder/key.pfx" --ks-type PKCS12 --ks-pass pass:slagfall-test \
  --out "$folder/signed.apk" "$apk"
"$tools/zipalign" -c -P 16 4 "$folder/signed.apk"
mv "$folder/signed.apk" "$apk"
"$tools/apksigner" verify --print-certs "$apk"
