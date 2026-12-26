#!/usr/bin/env bash
# Cross-build the dashboard for the Pi and roll it out over SSH.
#
# The binary is static armv7 (musl), so the card's armhf userland needs no Rust
# and no libraries: the whole dashboard is one file — the wasm client bundle is
# built first and embedded into it, CSS and JS included.
#
# Usage: ./deploy/deploy.sh [user@host]   (default travis@raspberrypi.local)
#        ./deploy/deploy.sh --build-only  (bundle + armv7 binary, no deploy)

set -euo pipefail

BUILD_ONLY=""
if [[ "${1:-}" == "--build-only" ]]; then
    BUILD_ONLY=1
    shift
fi
TARGET="${1:-travis@raspberrypi.local}"
REPO="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
TRIPLE="armv7-unknown-linux-musleabihf"
BIN="$REPO/target/$TRIPLE/release/pi-dash"

need() {
    command -v "$1" >/dev/null 2>&1 || {
        echo "missing $1${2:+ — $2}" >&2
        exit 1
    }
}
need cargo "install Rust"
need zig "zig 0.17.x on PATH (cargo-zigbuild uses it as the linker)"
need cargo-zigbuild "cargo install cargo-zigbuild"
if [[ -z "$BUILD_ONLY" ]]; then
    need ssh
    need rsync
fi

cd "$REPO"

# The client half first: build.rs embeds whatever it leaves in
# target/wasm-bindgen into the server binary, so the bundle has to exist before
# the armv7 build below. build-wasm.sh also enforces the 3 MB gzipped budget and
# exits non-zero if the bundle is over it, failing the deploy here.
echo "==> client bundle"
./scripts/build-wasm.sh --release

echo "==> tests"
cargo test --quiet

echo "==> building $TRIPLE"
cargo zigbuild --release --target "$TRIPLE"
# ELF magic + EM_ARM (0x28) from the header: file(1) is not guaranteed present.
elf_magic=$(od -An -tx1 -N4 "$BIN" | tr -d ' \n')
elf_machine=$(od -An -tx1 -j18 -N2 "$BIN" | tr -d ' \n')
if [[ "$elf_magic" != "7f454c46" || "$elf_machine" != "2800" ]]; then
    echo "not an armv7 ELF ($elf_magic / $elf_machine): $BIN" >&2
    exit 1
fi
if [[ -n "$BUILD_ONLY" ]]; then
    echo "==> binary: $BIN ($(stat -c %s "$BIN") bytes)"
    exit 0
fi

echo "==> deploying to $TARGET"
rsync -az "$BIN" "$TARGET:/tmp/pi-dash.new"
rsync -az deploy/pi-dash.service "$TARGET:/tmp/pi-dash.service"
rsync -az deploy/alsa-pi-dash-eq.conf "$TARGET:/tmp/alsa-pi-dash-eq.conf"
rsync -az deploy/pidash-play-begin "$TARGET:/tmp/pidash-play-begin"
ssh "$TARGET" '
set -e
# Keep the binary that is running now; a failed start below rolls back to it.
if [ -f /mnt/data/pi-dash ]; then sudo cp -a /mnt/data/pi-dash /mnt/data/pi-dash.prev; fi
sudo install -m 0755 /tmp/pi-dash.new /mnt/data/pi-dash
sudo install -m 0644 /tmp/pi-dash.service /etc/systemd/system/pi-dash.service
# The FIFO has to exist before mpd opens its pipe output on the next boot;
# the dashboard recreates it too, but this keeps the boot order independent.
sudo install -d -m 0755 /run/pi-dash
sudo install -d -m 0755 /var/lib/pi-dash
if [ ! -p /run/pi-dash/card.pcm ]; then sudo rm -f /run/pi-dash/card.pcm; sudo mkfifo -m 0666 /run/pi-dash/card.pcm; fi
# mkfifo mode is masked by the umask; MPD writes here as its own user.
sudo chmod 0666 /run/pi-dash/card.pcm
# airplay.state is written by the receiver (its own user) and read by the
# dashboard, whose unit has PrivateTmp and a root-only /run/pi-dash.
printf "d /run/pi-dash 0755 root root -\np /run/pi-dash/card.pcm 0666 root root -\nf /run/pi-dash/airplay.state 0666 root root - 0\nd /var/lib/pi-dash 0755 root root -\n" | sudo tee /etc/tmpfiles.d/pi-dash.conf >/dev/null
sudo systemd-tmpfiles --create /etc/tmpfiles.d/pi-dash.conf
# A receiver restart ends whatever session it was in: without this the state
# file could keep saying "AirPlay owns the outputs" with nothing playing.
# Wi-Fi can come up minutes after boot (a phone hotspot, a slow router) and a receiver
# started before wlan0 has an address finds no MAC and advertises device id 0000... for the
# whole run. Wait for the address, bounded so a wired Pi still starts.
sudo install -d -m 0755 /etc/systemd/system/shairport-sync.service.d
printf "[Service]\nExecStartPre=-/usr/bin/timeout 60 /bin/sh -c \"until ip -4 -o addr show dev wlan0 | grep -q .; do sleep 1; done\"\nExecStartPre=-/bin/sh -c \"echo 0 > /run/pi-dash/airplay.state\"\n" \
    | sudo tee /etc/systemd/system/shairport-sync.service.d/pi-dash.conf >/dev/null
# The receiver start hook wakes the Bluetooth speakers before audio flows (see
# deploy/pidash-play-begin). The wait defaults to 3 s once, then belongs to the user.
sudo install -m 0755 /tmp/pidash-play-begin /usr/local/bin/pidash-play-begin
rm -f /tmp/pidash-play-begin
if [ ! -e /var/lib/pi-dash/prime_ms ]; then echo 3000 | sudo tee /var/lib/pi-dash/prime_ms >/dev/null; fi
sudo sed -i "s#^\(\s*run_this_before_play_begins = \).*#\1\"/usr/local/bin/pidash-play-begin\";#" /etc/shairport-sync.conf
sudo systemctl daemon-reload
# Sound profiles and tone: ALSA equal plugin (CAPS Eq10). The dashboard falls
# back to a plain asound.conf without it, so a failed install never mutes the Pi.
if [ ! -e /usr/lib/ladspa/caps.so ] || [ ! -e /usr/share/alsa/alsa.conf.d/equal.conf ]; then
    sudo env DEBIAN_FRONTEND=noninteractive apt-get install -y libasound2-plugin-equal \
        || echo "warning: libasound2-plugin-equal not installed — no sound profiles" >&2
fi
sudo install -d -m 0755 /etc/alsa/conf.d /var/lib/pi-dash/eq
sudo install -m 0644 /tmp/alsa-pi-dash-eq.conf /etc/alsa/conf.d/60-pi-dash-eq.conf
rm -f /tmp/alsa-pi-dash-eq.conf
# MPD plays each Bluetooth output through that speaker equaliser. Its band
# file is made here, world-writable, because MPD runs as its own user.
if [ -e /usr/lib/ladspa/caps.so ]; then
    mpd_changed=0
    for f in /etc/mpd.d/bt-*.conf; do
        [ -e "$f" ] || continue
        if grep -qE "bluealsa:DEV=[0-9A-Fa-f:]+,PROFILE=a2dp" "$f"; then
            sudo sed -i -E "s#bluealsa:DEV=([0-9A-Fa-f:]+),PROFILE=a2dp#pidash_eq:\1#" "$f"
            mpd_changed=1
        fi
        mac=$(sed -n "s/.*pidash_eq:\([0-9A-Fa-f:]*\).*/\1/p" "$f" | head -1)
        if [ -n "$mac" ]; then
            sudo amixer -q -D "pidash_eq:$mac" sget "00. 31 Hz" >/dev/null 2>&1 || true
            sudo chmod 0666 "/var/lib/pi-dash/eq/bt-$mac.bin" 2>/dev/null || true
        fi
    done
    if [ "$mpd_changed" = 1 ]; then sudo systemctl restart mpd; fi
fi
# The AirPlay router captures the loopback card, so the module has to be there
# before the dashboard opens it. modules-load.d keeps it across reboots.
printf "snd-aloop\n" | sudo tee /etc/modules-load.d/pi-dash.conf >/dev/null
sudo modprobe snd-aloop 2>/dev/null || true
# The Python server this replaces; it would fight for port 8080.
sudo systemctl disable --now pi-dashboard.service 2>/dev/null || true
sudo systemctl daemon-reload
# enable --now would leave an already-running old binary in place.
sudo systemctl enable pi-dash.service
sudo systemctl restart pi-dash.service
rm -f /tmp/pi-dash.new /tmp/pi-dash.service
# A start that fails, or a server that does not serve its own page, is rolled
# back to the binary saved above so the Pi is never left on a dead deploy. The
# listener opens a few seconds after the unit is active on a loaded Pi (it
# cycles the audio pipe first), so the page is asked for until it answers.
ok=1
systemctl is-active --quiet pi-dash.service || ok=0
if [ "$ok" = 1 ]; then
    ok=0
    for _ in $(seq 1 20); do
        if curl -fsS http://127.0.0.1:8080/ 2>/dev/null | grep -q "<title>pi-dash"; then
            ok=1
            break
        fi
        sleep 1
    done
fi
if [ "$ok" != 1 ]; then
    echo "pi-dash did not come up — rolling back" >&2
    if [ -f /mnt/data/pi-dash.prev ]; then
        sudo install -m 0755 /mnt/data/pi-dash.prev /mnt/data/pi-dash
        sudo systemctl restart pi-dash.service || true
        echo "rolled back to the previous binary" >&2
    else
        echo "no previous binary to roll back to" >&2
    fi
    exit 1
fi
sudo rm -f /mnt/data/pi-dash.prev
if ! aplay -l 2>/dev/null | grep -q Loopback; then
    echo "warning: no Loopback card — AirPlay fan-out will report arecord errors" >&2
fi
echo "serving on $(hostname).local:8080"
'