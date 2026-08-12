#!/usr/bin/env bash
# Push the dashboard to a running Pi and restart it.
#
# A freshly flashed card already carries the dashboard (pi-sd-setup.sh copies it
# onto the data partition); this script is the iterate-without-reflashing path.
#
# Usage: ./deploy.sh [user@host]      (default travis@raspberrypi.local)

set -euo pipefail

TARGET="${1:-travis@raspberrypi.local}"
SRC="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
DEST="/mnt/data/dashboard"

echo "==> deploying $SRC -> $TARGET:$DEST"

# --delete keeps the Pi from serving stale static assets after a rename.
# The service file is installed separately, so it is excluded from the payload.
rsync -az --delete \
    --exclude '__pycache__' \
    --exclude '*.pyc' \
    --exclude 'deploy.sh' \
    --exclude 'tests' \
    --rsync-path="sudo mkdir -p $DEST && sudo rsync" \
    "$SRC/" "$TARGET:$DEST/"

echo "==> installing unit + restarting"
ssh "$TARGET" "sudo install -m0644 $DEST/pi-dashboard.service /etc/systemd/system/pi-dashboard.service &&
    sudo systemctl daemon-reload &&
    sudo systemctl enable --now pi-dashboard &&
    sudo systemctl restart pi-dashboard &&
    sleep 1 && systemctl is-active pi-dashboard"

HOST="${TARGET#*@}"
echo "==> http://${HOST}:8080"
