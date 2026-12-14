#!/usr/bin/env bash
# Let MPD play to a Bluetooth speaker, alongside whatever card it already uses.
#
# No sound server runs on the Pi: BlueALSA is what gives ALSA an A2DP *source*
# PCM per connected device, so the speaker is addressable as
# bluealsa:DEV=<mac>,PROFILE=a2dp and MPD opens it as just another ALSA output.
# When the ALSA equaliser is installed (deploy/deploy.sh does that) the output
# opens pidash_eq:<mac> instead: the same PCM with the dashboard's sound
# profile and tone trim in front of it.
# Two outputs enabled at once is how one track reaches the wired card and the
# speaker together.
#
# The output is written to /etc/mpd.d/ and pulled in by one `include` line in
# /etc/mpd.conf, so re-running rewrites a single file instead of editing the
# config in place, and a speaker that is switched off simply refuses its own
# output — the other outputs keep playing.
#
# Usage: ./scripts/pi-bt-output.sh "HOCO HC35" [user@host]
set -euo pipefail

NAME="${1:-}"
TARGET="${2:-travis@raspberrypi.local}"
[[ -n "$NAME" ]] || { echo "usage: $0 \"<bluetooth name>\" [user@host]" >&2; exit 64; }
[[ "$NAME" =~ ^[A-Za-z0-9\ _.:-]{1,64}$ ]] || { echo "unsupported characters in '$NAME'" >&2; exit 64; }

# The name crosses two shell parsers (this one and ssh's remote command), so it
# goes through printf %q rather than bare quotes: a space in "HOCO HC35" would
# otherwise split the remote command into `sudo NAME=HOCO HC35`.
printf -v quoted '%q' "$NAME"
echo "==> $TARGET: $NAME"
ssh "$TARGET" "sudo NAME=$quoted bash -s" <<'REMOTE'
set -uo pipefail
slug=$(printf '%s' "$NAME" | tr 'A-Z' 'a-z' | tr -cs 'a-z0-9' '-')

echo "==> resolving $NAME over Bluetooth"
mac=$(bluetoothctl devices | grep -iF "Device" | grep -iF "$NAME" | head -1 | awk '{print $2}')
[ -n "$mac" ] || { echo "not found: pair '$NAME' from the dashboard's Bluetooth tab first" >&2; exit 1; }
echo "    $mac"
for step in pair trust connect; do
    bluetoothctl --timeout 20 "$step" "$mac" >/dev/null 2>&1 || true
done
bluetoothctl info "$mac" | grep -qE '^[[:space:]]+Connected: yes' || {
    echo "could not connect to $mac — is '$NAME' switched on and in range?" >&2
    exit 1
}

device="bluealsa:DEV=$mac,PROFILE=a2dp"
if [ -e /usr/lib/ladspa/caps.so ] && [ -e /etc/alsa/conf.d/60-pi-dash-eq.conf ]; then
    device="pidash_eq:$mac"
    install -d -m 0755 /var/lib/pi-dash/eq
    amixer -q -D "$device" sget "00. 31 Hz" >/dev/null 2>&1 || true
    chmod 0666 "/var/lib/pi-dash/eq/bt-$mac.bin" 2>/dev/null || true
fi

echo "==> MPD output"
install -d /etc/mpd.d
cat > "/etc/mpd.d/bt-$slug.conf" <<CONF
# Written by scripts/pi-bt-output.sh — one output per Bluetooth speaker.
# mixer_type software: an A2DP link has no ALSA volume control of its own.
audio_output {
    type    "alsa"
    name    "$NAME"
    device  "$device"
    mixer_type "software"
}
CONF
grep -q '^include "/etc/mpd.d/\*\.conf"' /etc/mpd.conf ||
    printf '\ninclude "/etc/mpd.d/*.conf"\n' >>/etc/mpd.conf
systemctl restart mpd
sleep 1
mpc enable "$NAME" >/dev/null 2>&1 || true
mpc outputs
REMOTE