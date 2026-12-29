#!/usr/bin/env bash
# Builds the signed release APK with the key android/release.sh documents; the key stays outside the repo.
set -euo pipefail
cd "$(dirname "$0")"
SDK=${PIDASH_SDK:-$PWD/.sdk/libexec/android-sdk} # the Nix SDK; an inherited ANDROID_HOME may point at one that is not there
export ANDROID_HOME=$SDK
export PIDASH_KEYSTORE=${PIDASH_KEYSTORE:-$HOME/.android/pidash-release.jks}
export PIDASH_STORE_PASS=${PIDASH_STORE_PASS:-$(cat "$HOME/.android/pidash-release.pass")}
export PIDASH_KEY_ALIAS=pidash
VERSION_CODE=$(($(date +%s) / 60)) # Android only updates in place to an equal or higher code
./gradlew -PpidashVersionCode="$VERSION_CODE" -Pandroid.aapt2FromMavenOverride="$SDK/build-tools/36.0.0/aapt2" testDebugUnitTest lintRelease assembleRelease
APK=app/build/outputs/apk/release/app-release.apk
"$SDK/build-tools/36.0.0/apksigner" verify --verbose --print-certs "$APK" | grep -E "Verifies|Verified using|certificate DN"
echo "versionCode $VERSION_CODE"
echo "$APK"
