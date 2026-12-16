#!/usr/bin/env bash
# Builds the signed release APK with the key kept outside the repo.
# One-time key (the store and key share one password, kept in the .pass file):
#   umask 077; head -c 24 /dev/urandom | base64 | tr -d '=+/' > ~/.android/pidash-release.pass
#   keytool -genkeypair -keystore ~/.android/pidash-release.jks -alias pidash -keyalg RSA -keysize 4096 \
#     -validity 36500 -dname "CN=Pi dash, O=ninosh.us" -storepass "$(cat ~/.android/pidash-release.pass)" \
#     -keypass "$(cat ~/.android/pidash-release.pass)"
set -euo pipefail
cd "$(dirname "$0")"
SDK=${PIDASH_SDK:-$PWD/.sdk/libexec/android-sdk} # the Nix SDK; an inherited ANDROID_HOME may point at one that is not there
export ANDROID_HOME=$SDK
export PIDASH_KEYSTORE=${PIDASH_KEYSTORE:-$HOME/.android/pidash-release.jks}
export PIDASH_STORE_PASS=${PIDASH_STORE_PASS:-$(cat "$HOME/.android/pidash-release.pass")}
export PIDASH_KEY_ALIAS=pidash
./gradlew -Pandroid.aapt2FromMavenOverride="$SDK/build-tools/36.0.0/aapt2" testDebugUnitTest lintRelease assembleRelease
APK=app/build/outputs/apk/release/app-release.apk
"$SDK/build-tools/36.0.0/apksigner" verify --verbose --print-certs "$APK" | grep -E "Verifies|Verified using|certificate DN"
echo "$APK"
