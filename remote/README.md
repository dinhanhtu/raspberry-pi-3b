# Pi dashboard remote

A native Android remote for the Pi dashboard: plain Java, no WebView, no libraries. It talks to the dashboard's `/native/*` reads and its form routes (`/act/*`, posted with `x-pi-fetch: 1`), so it needs no em-pi or PC in between.

Four tabs, each with its own tint from the dashboard's palette (light or dark with the phone):

- **Player**: cover, title, seek bar, prev / play-pause / next / stop, volume, shuffle and repeat. Polls every 1.5 s while it is on screen and moves the position on its own between polls.
- **Queue**: the playing song is marked; tap to jump, x to remove, Clear, and saved queues (restore, forget, save the current one).
- **Library**: search, or browse folders; Add or Play (replace the queue) on any file or folder.
- **Speakers**: MPD outputs, the wired level and delay, and for each Bluetooth speaker its AirPlay-mix switch, delay and own volume; the card volume and mute.

Every control shows what the Pi says, and keeps what you just set for 3 s so a poll cannot snap a slider back.

## Finding the Pi

It looks on start, and again on Retry, in this order and takes the first that answers `/health`:

1. The Pi on the phone's own Wi-Fi (`Lan`): the last good address first, then a sweep of the phone's /24 on port 8080.
2. `https://raspberrypi-1.tail433491.ts.net`: Tailscale Serve.
3. `http://100.89.17.83:8080`: the tailnet IP.
4. `https://pi-dash.ninosh.us`: the Cloudflare Tunnel, last because it is behind HTTP Basic. A 401 on `/health` counts as an answer; the app then asks for the user and password once, keeps them in private storage, and sends them to that host only. A refused password is asked for again.

The Pi is plain http on the LAN and the tailnet, so cleartext is allowed, except for `ninosh.us` and `ts.net` which are forced to https.

## Build

On NixOS, with the Nix SDK (`nix-build sdk.nix -o .sdk` once):

```sh
SDK=$PWD/.sdk/libexec/android-sdk
echo "sdk.dir=$SDK" > local.properties
ANDROID_HOME=$SDK ./gradlew --offline -Pandroid.aapt2FromMavenOverride=$SDK/build-tools/36.0.0/aapt2 testDebugUnitTest assembleDebug lintDebug lintRelease
```

The APK is `app/build/outputs/apk/debug/app-debug.apk`; install it with `adb install -r`. `./release.sh` builds the signed release APK (`app/build/outputs/apk/release/app-release.apk`) with the key kept outside the repo; it is the key `android/release.sh` documents, so both apps share one signature.

## Test against a local server

The model tests read real answers saved in `app/src/test/resources`. To see the app on a server on this machine, run `pi-dash` (see the repo README) with a throwaway `mpd`, then:

```sh
adb reverse tcp:8099 tcp:8099
adb shell am start -n us.ninosh.pidashremote/.MainActivity --es origin http://127.0.0.1:8099
```

The `origin` extra skips the search and is honoured by debuggable builds only. Use a stub `amixer` on the `PATH` of that server so it never touches the host's mixer.
