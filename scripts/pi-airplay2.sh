#!/usr/bin/env bash
# Build AirPlay 2 on the Pi, replacing the distribution's AirPlay 1 receiver.
#
# Debian's shairport-sync is built as "classic" AirPlay only (its version string
# carries no AirPlay2 feature), and iOS/iPadOS 18 and later stopped listing
# AirPlay 1 receivers at all - the iPad simply never shows "RaspberryPi AirPlay"
# however correct /etc/shairport-sync.conf is.
#
# AirPlay 2 additionally needs nqptp, the timing daemon that listens on the PTP
# ports 319/320, so both are built from source here. Neither is packaged in
# Debian 13, hence the compile.
#
# Usage: ./scripts/pi-airplay2.sh [user@host]
set -euo pipefail

TARGET="${1:-travis@raspberrypi.local}"
echo "==> building AirPlay 2 on $TARGET (nqptp + shairport-sync, ~10 min on a Pi 3B)"

ssh "$TARGET" sudo bash -s <<'REMOTE'
set -euo pipefail
export DEBIAN_FRONTEND=noninteractive

# mDNS is how an iPad finds the receiver: with the radio in power save, its
# browse for _airplay._tcp.local times out and Control Center stays on
# "Loading..." however correct the advert is. The flash path installs
# wifi-powersave-off.service; this covers a Pi that is already flashed.
iw dev wlan0 set power_save off
if command -v nmcli >/dev/null 2>&1; then
  con=$(nmcli -t -f NAME,TYPE con show --active | awk -F: '$2 ~ /wireless/ {print $1; exit}')
  [ -n "$con" ] && nmcli connection modify "$con" 802-11-wireless.powersave 2
fi
iw dev wlan0 get power_save

echo "==> build dependencies"
apt-get update -qq
# trixie moved systemd headers into systemd-dev; the guide warns to check the
# dry run first, since installing it over a backported system can break it.
apt-get install -y --dry-run --no-install-recommends systemd-dev >/dev/null
apt-get install -y --no-install-recommends \
  build-essential git autoconf automake libtool pkg-config \
  libpopt-dev libconfig-dev libasound2-dev avahi-daemon libavahi-client-dev \
  libssl-dev libsoxr-dev libplist-dev libsodium-dev uuid-dev libgcrypt-dev \
  xxd libplist-utils libavutil-dev libavcodec-dev libavformat-dev systemd-dev

echo "==> nqptp (PTP timing for AirPlay 2)"
rm -rf /usr/local/src/nqptp
git clone --quiet https://github.com/mikebrady/nqptp.git /usr/local/src/nqptp
cd /usr/local/src/nqptp
autoreconf -fi >/dev/null
./configure --with-systemd-startup >/dev/null
make -j"$(nproc)" >/dev/null
make install >/dev/null
systemctl enable nqptp >/dev/null 2>&1 || true
systemctl restart nqptp
nqptp -V | head -1

echo "==> shairport-sync 5.6 with AirPlay 2"
# The packaged binary is AirPlay 1; removing the package also removes its unit,
# and make install then supplies the one that matches this build. The config in
# /etc is a conffile, so it survives the removal.
apt-get remove -y shairport-sync >/dev/null
rm -rf /usr/local/src/shairport-sync
git clone --quiet --branch 5.6 --depth 1 \
  https://github.com/mikebrady/shairport-sync.git /usr/local/src/shairport-sync
cd /usr/local/src/shairport-sync
autoreconf -fi >/dev/null
./configure --sysconfdir=/etc --with-alsa --with-soxr --with-avahi \
  --with-ssl=openssl --with-metadata --with-systemd-startup --with-airplay-2 \
  >/dev/null
make -j"$(nproc)" >/dev/null
make install >/dev/null
systemctl daemon-reload
systemctl enable shairport-sync >/dev/null 2>&1 || true
systemctl restart shairport-sync
sleep 2

echo "==> versions"
/usr/local/bin/shairport-sync -V | tail -1
nqptp -V | sed -n 1p

echo "==> service state"
systemctl is-active nqptp shairport-sync
echo "==> advertisement (AirPlay 2 adds _airplay._tcp next to _raop._tcp)"
avahi-browse -rt _airplay._tcp 2>/dev/null | grep -E "^=|txt =|port =|address = \[" | head -6 || true
avahi-browse -rt _raop._tcp 2>/dev/null | grep -E "^=" | head -2 || true
echo "==> ports (319/320 belong to nqptp)"
ss -ulpn | grep -E ":319|:320" || echo "nqptp not listening - check journalctl -u nqptp"
REMOTE