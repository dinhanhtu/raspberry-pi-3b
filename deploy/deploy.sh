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
echo "serving on $(hostname).local:8080"
'