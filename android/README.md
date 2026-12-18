# Pi dashboard app

A WebView shell that opens the Pi dashboard straight from the Pi, with no em-pi or PC in between.

It asks the addresses in `Addresses.CANDIDATES` at once (`/health`, 1.5 s) and opens the most preferred one that answers:

1. `https://raspberrypi-1.tail433491.ts.net`: Tailscale Serve, https. Needs Tailscale on the phone. The only one where the calibrate page can use the microphone, because a page must be https for that.
2. `http://10.96.13.94:8080`: the Pi's LAN lease on the home Wi-Fi. Edit it if the router hands out another.
3. `http://100.89.17.83:8080`: the Pi's tailnet IP, for a phone on Tailscale without MagicDNS.
4. `https://pi-dash.ninosh.us`: the Cloudflare Tunnel, from any network. It is last because it is the only one behind HTTP Basic: a 401 on `/health` counts as the Pi answering, and the app asks for the user and password once (a dialog) and keeps them in its private storage. A refused password is asked for again.

It asks again whenever the app comes to the front, so a move between Wi-Fi and mobile data picks the way in again. The last page is kept and reopened. Links off the Pi go to the phone's browser.

## Build

On NixOS, with the Nix SDK (`nix-build sdk.nix -o .sdk` once):

```sh
SDK=$PWD/.sdk/libexec/android-sdk
echo "sdk.dir=$SDK" > local.properties
ANDROID_HOME=$SDK ./gradlew -Pandroid.aapt2FromMavenOverride=$SDK/build-tools/36.0.0/aapt2 testDebugUnitTest assembleDebug lintRelease
```

The APK is `app/build/outputs/apk/debug/app-debug.apk`; install it with `adb install -r`.
