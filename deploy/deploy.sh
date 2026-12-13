#!/usr/bin/env bash
# Cross-build the dashboard for the Pi and roll it out over SSH.
#
# The binary is static armv7 (musl), so the card's armhf userland needs no Rust
# and no libraries: the whole dashboard is one file, CSS and JS included.
#
# Usage: ./deploy/deploy.sh [user@host]   (default travis@raspberrypi.local)
#        ./deploy/deploy.sh --build-only  (just produce the armv7 binary)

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
ssh "$TARGET" '
set -e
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
sudo install -d -m 0755 /etc/systemd/system/shairport-sync.service.d
printf "[Service]\nExecStartPre=-/bin/sh -c \"echo 0 > /run/pi-dash/airplay.state\"\n" \
    | sudo tee /etc/systemd/system/shairport-sync.service.d/pi-dash.conf >/dev/null
sudo systemctl daemon-reload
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
sleep 1
systemctl is-active pi-dash.service
curl -fsS http://127.0.0.1:8080/ | grep -q "<title>pi-dash"
if ! aplay -l 2>/dev/null | grep -q Loopback; then
    echo "warning: no Loopback card — AirPlay fan-out will report arecord errors" >&2
fi
echo "serving on $(hostname).local:8080"
'