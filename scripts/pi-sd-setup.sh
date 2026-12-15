#!/usr/bin/env bash
# Raspberry Pi 3B SD Card Setup Script
# Flashes Pi OS Lite, configures WiFi, SSH, Tailscale, minidlna, Samba NAS.
# Music lives on a separate data partition — reflashing the OS won't touch it.
#
# Partition layout:
#   sda1: 512M  boot (FAT32) — from Pi OS image
#   sda2: 4GB   root (ext4)  — OS, gets reflashed
#   sda3: rest   data (ext4)  — music/NAS, survives reflash
#
# Usage: sudo ./pi-sd-setup.sh /dev/sdX [--os-only|--music-only|--config-only]
#   --os-only:     reflash OS partitions without touching the data partition
#   --music-only:  only re-sync music onto the data partition (no flashing).
#                  Resumable — rerun it after an interrupted copy.
#   --config-only: rewrite the boot-partition cloud-init only, no reflash.
#                  Fast path for changing WiFi/services on an already-flashed
#                  card that has not booted yet.
#
# Adjust variables below for different setups.

set -euo pipefail

# --- Configuration ---
DEVICE="${1:-}"
MODE="${2:-}"
OS_ONLY="$MODE"

REPO_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"

# Credentials are NOT tracked in this repo. Copy secrets.env.example to
# ~/.config/raspberry-pi-3b/secrets.env and fill it in, or point PI_SECRETS at
# another file. Sourced first so every default below can be overridden.
#
# sudo resets HOME to /root, so the invoking user's home is resolved from
# SUDO_USER — otherwise the file would silently go unread under sudo and the
# script would fall through to the "missing settings" error.
if [[ -n "${SUDO_USER:-}" ]]; then
    INVOKER_HOME="$(getent passwd "$SUDO_USER" | cut -d: -f6)"
else
    INVOKER_HOME="$HOME"
fi
PI_SECRETS="${PI_SECRETS:-$INVOKER_HOME/.config/raspberry-pi-3b/secrets.env}"
if [[ -f "$PI_SECRETS" ]]; then
    # shellcheck source=/dev/null
    source "$PI_SECRETS"
fi

PI_USER="${PI_USER:-travis}"
PI_PASS="${PI_PASS:-}"
PI_HOSTNAME="${PI_HOSTNAME:-raspberrypi}"

WIFI_1_SSID="${WIFI_1_SSID:-}"
WIFI_1_PASS="${WIFI_1_PASS:-}"
# Second network is optional — left empty it is omitted from network-config.
WIFI_2_SSID="${WIFI_2_SSID:-}"
WIFI_2_PASS="${WIFI_2_PASS:-}"
# Wireless regulatory domain. Without it the Pi's radio never associates.
WIFI_COUNTRY="${WIFI_COUNTRY:-VN}"

MUSIC_SRC="${MUSIC_SRC:-}"
MUSIC_EXCLUDE="${MUSIC_EXCLUDE:-}"

# 4 G left the running card at 95% full with only minidlna installed — adding
# mpd + samba does not fit. The data partition takes whatever is left, so this
# costs 4 G of music space on a 64 G card.
ROOT_SIZE_GB="${ROOT_SIZE_GB:-8}"
IMAGE_URL="${IMAGE_URL:-https://downloads.raspberrypi.com/raspios_lite_armhf/images/raspios_lite_armhf-2026-06-19/2026-06-18-raspios-trixie-armhf-lite.img.xz}"
IMAGE_FILE="${IMAGE_FILE:-/tmp/raspios.img.xz}"

# The dashboard ships on the data partition, so a freshly flashed card serves it
# on first boot without a separate deploy step. It is one static armv7 binary
# with its CSS and JS embedded: build it with
#   cargo zigbuild --release --target armv7-unknown-linux-musleabihf
PI_BINARY="$REPO_DIR/target/armv7-unknown-linux-musleabihf/release/pi-dash"
# The same unit deploy.sh installs, inlined into cloud-init below so the two
# cannot drift.
UNIT_SRC="$REPO_DIR/deploy/pi-dash.service"
[[ -f "$UNIT_SRC" ]] || {
    echo "missing $UNIT_SRC" >&2
    exit 1
}

# --- Validation ---
if [[ -z "$DEVICE" ]]; then
    echo "Usage: sudo $0 /dev/sdX [--os-only|--music-only]"
    echo "  --os-only:    reflash OS only, keep data partition intact"
    echo "  --music-only: re-sync music only, no flashing"
    echo ""
    echo "Available devices:"
    lsblk -d -o NAME,SIZE,MODEL | grep -v "loop\|zram\|nvme"
    exit 1
fi

if [[ $EUID -ne 0 ]]; then
    echo "Error: must run as root (sudo)"
    exit 1
fi

if mount | grep -q "$DEVICE"; then
    echo "Error: $DEVICE has mounted partitions. Unmount first."
    exit 1
fi

case "$MODE" in
    ""|--os-only|--music-only|--config-only) ;;
    *) echo "Error: unknown mode '$MODE'"; exit 1 ;;
esac

# --music-only never writes credentials, so it is exempt; every other mode
# generates cloud-init and would otherwise bake in an empty password.
if [[ "$MODE" != "--music-only" ]]; then
    MISSING=()
    for _var in PI_PASS WIFI_1_SSID WIFI_1_PASS; do
        [[ -n "${!_var}" ]] || MISSING+=("$_var")
    done
    if (( ${#MISSING[@]} )); then
        cat >&2 <<MSG
Error: missing required settings: ${MISSING[*]}

Credentials are not stored in this repo. Create them once:

  mkdir -p "$(dirname "$PI_SECRETS")"
  cp "$REPO_DIR/secrets.env.example" "$PI_SECRETS"
  chmod 600 "$PI_SECRETS"
  \$EDITOR "$PI_SECRETS"

Looked in: $PI_SECRETS  (override with PI_SECRETS=/path/to/file)
MSG
        exit 1
    fi
fi

# --- Music-only: no flashing, just top up the data partition ---
if [[ "$MODE" == "--music-only" ]]; then
    [[ -n "$MUSIC_SRC" ]] || { echo "Error: MUSIC_SRC is unset — set it in $PI_SECRETS" >&2; exit 1; }
    [[ -d "$MUSIC_SRC" ]] || { echo "Error: music source not found at $MUSIC_SRC" >&2; exit 1; }
    DATA_MNT="/tmp/pidata"
    mkdir -p "$DATA_MNT"
    mount "${DEVICE}3" "$DATA_MNT"
    trap 'sync; umount "$DATA_MNT" 2>/dev/null || true' EXIT
    mkdir -p "$DATA_MNT/music"
    echo "=== Music re-sync ==="
    echo "  from: $MUSIC_SRC"
    echo "  to:   ${DEVICE}3 (/mnt/data/music on the Pi)"
    df -h "$DATA_MNT" | tail -1
    # An interrupted copy leaves 0-byte files that minidlna indexes but cannot
    # serve (HTTP 416); drop them so this run fetches them properly.
    empty=$(find "$DATA_MNT/music" -type f -size 0 -print -delete | wc -l)
    [[ "$empty" -gt 0 ]] && echo "removed $empty zero-byte files from a previous run"
    # --partial keeps progress so an interrupted run resumes; --size-only avoids
    # re-reading gigabytes that already match.
    rsync -ah --info=progress2 --partial --size-only \
        --exclude="$MUSIC_EXCLUDE" "$MUSIC_SRC" "$DATA_MNT/music/"
    chown -R 998:998 "$DATA_MNT/music" 2>/dev/null || true
    echo "Now on card: $(find "$DATA_MNT/music" -type f | wc -l) files, $(du -sh "$DATA_MNT/music" | cut -f1)"
    echo "Put the card back in the Pi — minidlna indexes new files automatically."
    exit 0
fi

echo "=== Raspberry Pi SD Card Setup ==="
echo "Target device: $DEVICE"
lsblk "$DEVICE"
if [[ "$MODE" == "--config-only" ]]; then
    echo "Mode: CONFIG-ONLY (rewrite cloud-init, no reflash)"
elif [[ "$OS_ONLY" == "--os-only" ]]; then
    echo "Mode: OS-ONLY reflash (data partition preserved)"
else
    echo "Mode: FULL setup (all partitions erased)"
fi
echo ""
read -p "Continue? [y/N] " -n 1 -r
echo
[[ $REPLY =~ ^[Yy]$ ]] || exit 1

# --config-only rewrites the boot-partition cloud-init and nothing else, so
# steps 1-3 (download, flash, partition, format) are all skipped. Use it to
# iterate on the config without a ~5 minute reflash; cloud-init re-runs because
# step 4 clears /var/lib/cloud and seeds a fresh instance-id.
if [[ "$MODE" != "--config-only" ]]; then

# --- Step 1: Download image ---
if [[ -f "$IMAGE_FILE" ]]; then
    echo "[1/7] Image already downloaded at $IMAGE_FILE"
else
    echo "[1/7] Downloading Raspberry Pi OS Lite..."
    curl -L -o "$IMAGE_FILE" "$IMAGE_URL" --progress-bar
fi

# Record the existing data partition geometry: the dd below rewrites the MBR,
# which would otherwise drop the partition 3 entry and orphan the music.
if [[ "$OS_ONLY" == "--os-only" ]]; then
    DATA_KEEP_START=$(fdisk -l "$DEVICE" | grep "${DEVICE}3" | awk '{print $2}')
    DATA_KEEP_END=$(fdisk -l "$DEVICE" | grep "${DEVICE}3" | awk '{print $3}')
    if [[ -z "$DATA_KEEP_START" || -z "$DATA_KEEP_END" ]]; then
        echo "ERROR: --os-only needs an existing partition 3 on $DEVICE" >&2
        exit 1
    fi
    echo "Preserving data partition: sectors ${DATA_KEEP_START}-${DATA_KEEP_END}"
fi

# Full mode reformats partition 3. If it already holds a pidata filesystem the
# user almost certainly wants --os-only instead. This MUST run before the dd
# below: mkfs.ext4 prompts when it finds an existing filesystem, and under
# `set -e` that abort leaves a freshly flashed but completely unconfigured card
# (step 4 never runs, so no WiFi, no SSH, no services).
if [[ "$OS_ONLY" != "--os-only" ]]; then
    EXISTING_LABEL=$(blkid -s LABEL -o value "${DEVICE}3" 2>/dev/null || true)
    if [[ "$EXISTING_LABEL" == "pidata" ]]; then
        PROBE=$(mktemp -d)
        USED="unknown size"
        if mount -o ro "${DEVICE}3" "$PROBE" 2>/dev/null; then
            USED=$(du -sh "$PROBE" 2>/dev/null | cut -f1)
            umount "$PROBE"
        fi
        rmdir "$PROBE" 2>/dev/null || true
        echo ""
        echo "WARNING: ${DEVICE}3 already holds a 'pidata' filesystem ($USED in use)."
        echo "FULL mode reformats it and destroys that content."
        echo "To keep it and reflash only the OS, answer N and run:"
        echo "  sudo $0 $DEVICE --os-only"
        read -p "Erase the data partition anyway? [y/N] " -n 1 -r
        echo
        [[ $REPLY =~ ^[Yy]$ ]] || exit 1
    fi
fi

# --- Step 2: Flash OS ---
echo "[2/7] Flashing image to $DEVICE..."
xzcat "$IMAGE_FILE" | dd of="$DEVICE" bs=4M status=progress conv=fsync
sleep 2

# --- Step 3: Partition layout ---
echo "[3/7] Setting up partitions..."
BOOT_END=$(fdisk -l "$DEVICE" | grep "${DEVICE}1" | awk '{print $3}')
ROOT_START=$((BOOT_END + 1))
ROOT_SIZE_SECTORS=$((ROOT_SIZE_GB * 1024 * 1024 * 1024 / 512))
ROOT_END=$((ROOT_START + ROOT_SIZE_SECTORS - 1))
DATA_START=$((ROOT_END + 1))

if [[ "$OS_ONLY" == "--os-only" ]]; then
    # Recreate the OS partition, then restore the data partition entry at its
    # original sectors. Recreating a partition entry does not touch its content.
    echo -e "d\n2\nn\np\n2\n${ROOT_START}\n${ROOT_END}\nn\np\n3\n${DATA_KEEP_START}\n${DATA_KEEP_END}\nw" | fdisk "$DEVICE" || true
else
    # Create both OS and data partitions
    echo -e "d\n2\nn\np\n2\n${ROOT_START}\n${ROOT_END}\nn\np\n3\n${DATA_START}\n\nw" | fdisk "$DEVICE" || true
fi
sleep 1

# Resize OS partition filesystem
e2fsck -f -y "${DEVICE}2"
resize2fs "${DEVICE}2"

# Format data partition (only on full setup)
if [[ "$OS_ONLY" != "--os-only" ]]; then
    echo "Formatting data partition..."
    # -F: the guard above already got explicit consent. Without it mkfs stops
    # at "Proceed anyway?" on a card that has been set up before, and `set -e`
    # aborts the run after the OS is already flashed.
    mkfs.ext4 -F -L pidata "${DEVICE}3"
fi

fi  # end of the flash/partition/format block skipped by --config-only

# --- Step 4: Mount and configure ---
echo "[4/7] Configuring WiFi, SSH, user, Tailscale, minidlna, Samba..."
BOOT_MNT="/tmp/piboot"
ROOT_MNT="/tmp/piroot"
DATA_MNT="/tmp/pidata"
mkdir -p "$BOOT_MNT" "$ROOT_MNT" "$DATA_MNT"
mount "${DEVICE}1" "$BOOT_MNT"
mount "${DEVICE}2" "$ROOT_MNT"
mount "${DEVICE}3" "$DATA_MNT"

# Generate password hash
PASS_HASH=$(openssl passwd -5 -salt saltsalt "$PI_PASS")

# The shipped image already has cloud-init state from the pi-gen build, with
# per-instance semaphores marked done (users, packages, write_files, runcmd) for
# instance-id "nocloud" — which is also NoCloud's default. Left in place, the Pi
# treats the card as an already-provisioned instance and silently skips all of
# the config below. Clearing the state plus seeding a unique instance-id in
# meta-data forces a real first-boot run.
rm -rf "${ROOT_MNT:?}/var/lib/cloud"/*
INSTANCE_ID="${PI_HOSTNAME}-$(date +%Y%m%d%H%M%S)"

cat > "$BOOT_MNT/meta-data" << MDEOF
dsmode: local
instance-id: ${INSTANCE_ID}
local-hostname: ${PI_HOSTNAME}
MDEOF

# Write network-config
cat > "$BOOT_MNT/network-config" << NETEOF
network:
  version: 2

  ethernets:
    eth0:
      dhcp4: true
      optional: true

  wifis:
    wlan0:
      dhcp4: true
      optional: false
      regulatory-domain: ${WIFI_COUNTRY}
      access-points:
        "${WIFI_1_SSID}":
          password: "${WIFI_1_PASS}"
NETEOF

# An empty SSID would emit a "": block that makes netplan reject the whole file.
if [[ -n "$WIFI_2_SSID" ]]; then
    cat >> "$BOOT_MNT/network-config" << NETEOF2
        "${WIFI_2_SSID}":
          password: "${WIFI_2_PASS}"
NETEOF2
fi

# Enable SSH. Pi OS ships sshd installed but disabled; sshswitch.service turns it
# on only when this marker file exists on the boot partition.
touch "$BOOT_MNT/ssh"

# Write user-data (cloud-init)
cat > "$BOOT_MNT/user-data" << UDEOF
#cloud-config

hostname: ${PI_HOSTNAME}

ssh_pwauth: true

users:
- name: ${PI_USER}
  gecos: ${PI_USER}
  groups: sudo,audio,video,plugdev
  shell: /bin/bash
  lock_passwd: false
  passwd: ${PASS_HASH}
  sudo: ALL=(ALL) NOPASSWD:ALL

# Packages are NOT installed here: cloud-init's package module runs before the
# WiFi link is usable, so apt-get fails (exit 100). /opt/setup-services.sh below
# waits for DNS and installs them instead.

write_files:
- path: /etc/fstab.data
  permissions: '0644'
  content: |
    LABEL=pidata /mnt/data ext4 defaults,noatime 0 2
- path: /etc/minidlna.conf
  permissions: '0644'
  content: |
    media_dir=A,/mnt/data/music
    friendly_name=RaspberryPi Music
    inotify=yes
    port=8200
    db_dir=/var/cache/minidlna
    log_dir=/var/log/minidlna
- path: /etc/samba/smb.conf
  permissions: '0644'
  content: |
    [global]
    workgroup = WORKGROUP
    server string = RaspberryPi NAS
    security = user
    map to guest = never

    [music]
    path = /mnt/data/music
    browseable = yes
    read only = no
    valid users = ${PI_USER}

    [data]
    path = /mnt/data
    browseable = yes
    read only = no
    valid users = ${PI_USER}
- path: /etc/mpd.conf
  permissions: '0644'
  content: |
    music_directory     "/mnt/data/music"
    playlist_directory  "/var/lib/mpd/playlists"
    db_file             "/var/lib/mpd/tag_cache"
    state_file          "/var/lib/mpd/state"
    sticker_file        "/var/lib/mpd/sticker.sql"
    user                "mpd"
    bind_to_address     "0.0.0.0"
    port                "6600"
    auto_update         "yes"
    zeroconf_enabled    "yes"
    zeroconf_name       "RaspberryPi MPD"

    # USB DAC first. The Pi 3B's own 3.5mm jack is PWM off the SoC (~11 bits,
    # audible noise), so it is only the fallback when no USB card is present.
    # /etc/asound.conf pins card order; "default" follows it.
    #
    # A pipe, not an ALSA output: pi-dash reads this FIFO, holds the stream by
    # the delay set in its panel (so the wired speakers can be lined up with a
    # Bluetooth one) and applies that output's own level, then plays it to
    # "default". Neither the alsa nor the fifo output can do that - the fifo
    # plugin keeps its own read end and discards whatever a slow reader left.
    audio_output {
        type    "pipe"
        name    "USB DAC"
        command "cat > /run/pi-dash/card.pcm"
        format  "44100:16:2"
    }

    # One output per Bluetooth speaker (BlueALSA A2DP), written by
    # scripts/pi-bt-output.sh. The glob matches nothing until one is added.
    include "/etc/mpd.d/*.conf"
- path: /etc/upmpdcli.conf
  permissions: '0644'
  content: |
    # Presents MPD as a UPnP/OpenHome renderer, so the same control point that
    # browses minidlna can also target the Pi's own audio out.
    friendlyname = RaspberryPi Player
    mpdhost = 127.0.0.1
    mpdport = 6600
    ownqueue = 1
    openhome = 1
    checkcontentformat = 0
- path: /etc/tmpfiles.d/pi-dash.conf
  permissions: '0644'
  content: |
    d /run/pi-dash 0755 root root -
    p /run/pi-dash/card.pcm 0666 root root -
    f /run/pi-dash/airplay.state 0666 root root - 0
    d /var/lib/pi-dash 0755 root root -
- path: /etc/modules-load.d/pi-dash.conf
  permissions: '0644'
  content: |
    # ALSA loopback card: shairport-sync writes its playback end, the dashboard
    # reads the capture end (hw:Loopback,1,0) and fans it out to the wired card
    # and the Bluetooth speaker. Without it there is nothing to capture.
    snd-aloop
- path: /etc/shairport-sync.conf
  permissions: '0644'
  content: |
    // The Pi as an AirPlay speaker. mDNS advert is what an iPhone or iPad lists,
    // so the name here is the name in the AirPlay menu. Audio goes into an ALSA
    // loopback rather than straight at a card: one backend, one device, and a
    // Bluetooth speaker needs the wired output held back by about a second to
    // stop the echo. The dashboard reads the loopback and plays both, which is
    // the only place that delay exists.
    general =
    {
        name = "RaspberryPi AirPlay";
        output_backend = "alsa";
        // The software volume spans far more than is useful, so the iPad
        // slider only gets loud near the top. 30 dB keeps it usable mid-way.
        volume_range_db = 30.0;
    };
    alsa =
    {
        // Playback end of the loopback card; the capture end is hw:Loopback,1,0.
        output_device = "hw:Loopback,0,0";
        // Fixed and matching the loopback, so the router needs no resampling.
        output_rate = 44100;
        output_format = "S16";
    };
    // The dashboard's router holds the card and the A2DP transport only while a
    // sender session is up. Between tracks the receiver keeps streaming
    // keep-alive noise, so the audio level cannot tell; these hooks can. The
    // file is 0666 from /etc/tmpfiles.d/pi-dash.conf, and the dashboard's unit
    // has PrivateTmp, which is why this is not in /tmp.
    sessioncontrol =
    {
        run_this_before_play_begins = "/bin/sh -c \"echo 1 > /run/pi-dash/airplay.state\"";
        run_this_after_play_ends = "/bin/sh -c \"echo 0 > /run/pi-dash/airplay.state\"";
        wait_for_completion = "yes";
    };
- path: /etc/systemd/system/wifi-powersave-off.service
  permissions: '0644'
  content: |
    [Unit]
    Description=Turn WiFi power save off
    Documentation=https://github.com/travis/raspberry-pi-3b
    # The radio goes back to low power within seconds of an idle moment, and
    # multicast then arrives late or not at all: an iPad's browse for
    # _airplay._tcp.local times out and Control Center sits on "Loading..."
    # forever, even though the Pi can still see the iPad. The service is a
    # no-op on a box with no wlan0.
    After=sys-subsystem-net-devices-wlan0.device
    Wants=sys-subsystem-net-devices-wlan0.device

    [Service]
    Type=oneshot
    RemainAfterExit=yes
    ExecStart=-/sbin/iw dev wlan0 set power_save off

    [Install]
    WantedBy=multi-user.target
- path: /opt/alsa-pick-output.sh
  permissions: '0755'
  content: |
    #!/bin/bash
    # Point ALSA "default" at the USB DAC when one is present, else the Pi's own
    # analog jack. Runs before mpd every boot, so plugging or removing the DAC
    # is picked up by a reboot rather than needing hand-edited config.
    # /proc/asound/cardN/usbid exists only for USB cards — that is the probe.
    set -uo pipefail
    # nullglob: with no sound cards the card[0-9]* glob would otherwise stay
    # literal and PICK would become "[0-9]*", writing a bogus asound.conf.
    shopt -s nullglob
    PICK=""
    for c in /proc/asound/card[0-9]*; do
        [ -e "\$c/usbid" ] || continue
        PICK="\${c##*card}"
        break
    done
    if [ -z "\$PICK" ]; then
        for c in /proc/asound/card[0-9]*; do PICK="\${c##*card}"; break; done
        # bcm2835: numid=3 routes 1=analog jack, 2=HDMI. Only valid on the SoC card.
        amixer -c "\${PICK:-0}" cset numid=3 1 >/dev/null 2>&1 || true
    fi
    [ -n "\$PICK" ] || exit 0
    cat > /etc/asound.conf <<ASOUND
    pcm.!default { type plug
      slave.pcm "hw:\$PICK,0" }
    ctl.!default { type hw
      card \$PICK }
    ASOUND
    echo "alsa default -> card \$PICK"
- path: /etc/systemd/system/alsa-pick-output.service
  permissions: '0644'
  content: |
    [Unit]
    Description=Point ALSA default at the USB DAC if present
    Before=mpd.service
    Wants=sound.target
    After=sound.target

    [Service]
    Type=oneshot
    RemainAfterExit=yes
    ExecStart=/opt/alsa-pick-output.sh

    [Install]
    WantedBy=multi-user.target
- path: /etc/systemd/system/pi-dash.service
  permissions: '0644'
  content: |
$(sed 's/^/    /' "$UNIT_SRC")
- path: /opt/setup-services.sh
  permissions: '0755'
  content: |
    #!/bin/bash
    set -euo pipefail
    exec > >(tee -a /var/log/pi-setup.log) 2>&1

    # The Pi has no RTC and cloud-init runs before the WiFi link settles, so wait
    # for working DNS before touching apt.
    for _ in \$(seq 1 30); do
        getent hosts deb.debian.org >/dev/null 2>&1 && break
        sleep 10
    done

    # Mount data partition (idempotent: survives re-runs and --os-only reflashes)
    mkdir -p /mnt/data
    grep -q 'LABEL=pidata' /etc/fstab || cat /etc/fstab.data >> /etc/fstab
    mountpoint -q /mnt/data || mount /mnt/data
    mkdir -p /mnt/data/music

    # --force-confold keeps the minidlna.conf and smb.conf written above; without
    # it dpkg stops at an interactive conffile prompt and exits 1.
    export DEBIAN_FRONTEND=noninteractive
    for _ in 1 2 3; do apt-get update && break || sleep 15; done

    # Everything the Pi needs to serve and play music. upmpdcli is deliberately
    # NOT in this list: it is absent from the Debian/Raspbian archive, and
    # apt-get install fails atomically — one unlocatable package used to abort
    # this whole command, and with `set -e` that silently killed every step
    # below it (no mpd, no samba, no asound.conf, no dashboard). shairport-sync
    # is in the archive (4.3.7 on trixie) — it is what makes an iPhone or iPad
    # list the Pi as an AirPlay speaker.
    apt-get install -y -o Dpkg::Options::=--force-confold \
        minidlna samba curl mpd mpc alsa-utils python3 bluez shairport-sync \
        bluez-alsa-utils iw

    # Optional UPnP renderer. Without it the Pi still serves DLNA and plays via
    # MPD; it just cannot be *targeted* by a control point. Never fatal.
    apt-get install -y -o Dpkg::Options::=--force-confold upmpdcli \
        || echo "WARN: upmpdcli unavailable in the archive — skipping renderer"

    # The root partition is small; a full download cache is what fills it.
    apt-get clean

    # minidlna runs as its own user and needs a db dir it can write to; the
    # packaged /var/lib/minidlna stays root-owned and makes sqlite open fail.
    install -d -o minidlna -g minidlna /var/cache/minidlna
    # 0755/0644 from rsync keeps this readable by mpd (a different user) too.
    chown -R minidlna:minidlna /mnt/data/music

    # mpd needs the audio group for ALSA, and a state dir it owns.
    adduser mpd audio >/dev/null 2>&1 || true
    install -d -o mpd -g audio /var/lib/mpd /var/lib/mpd/playlists

    # Install Tailscale
    curl -fsSL https://tailscale.com/install.sh | sh
    # Set Samba password for user
    echo -e "${PI_PASS}\n${PI_PASS}" | smbpasswd -a -s ${PI_USER}
    # Enable services. bluetooth is what a speaker/headphone pairs through; it
    # ships disabled in Pi OS Lite even with bluez present.
    systemctl enable --now minidlna smbd nmbd tailscaled bluetooth
    # AirPlay audio goes into the loopback card; the dashboard plays the capture
    # end to ALSA "default" (the USB DAC or the jack, as alsa-pick-output set
    # it) and to the Bluetooth speaker.
    modprobe snd-aloop || true
    systemctl enable --now shairport-sync
    # AirPlay and the dashboard are both found over mDNS, and the radio drops
    # multicasts once it power-saves. Without this the Pi is invisible to an
    # iPad even though everything is running and the subnet matches.
    systemctl enable --now wifi-powersave-off.service
    # BlueALSA is the A2DP source a Bluetooth speaker is played to through a
    # plain ALSA PCM (no PulseAudio on this box); scripts/pi-bt-output.sh adds
    # the matching MPD output, one per speaker.
    systemctl enable --now bluealsa
    # alsa-pick-output must run before mpd so "default" points at the DAC.
    systemctl enable alsa-pick-output
    systemctl start alsa-pick-output || true
    systemctl enable --now mpd
    systemctl enable --now upmpdcli 2>/dev/null || true

    # Skipped rather than failed when the card was flashed without the binary.
    if [ -x /mnt/data/pi-dash ]; then
        systemctl enable --now pi-dash
    fi

    echo "=== Setup complete! ==="
    echo "Run 'sudo tailscale up' to authenticate."
    echo "minidlna: http://\$(hostname).local:8200"
    echo "NAS: smb://\$(hostname).local/music"
    echo "MPD: \$(hostname).local:6600  |  renderer: 'RaspberryPi Player'"
    echo "AirPlay: pick 'RaspberryPi AirPlay' on the iPhone/iPad"
    echo "Dashboard: http://\$(hostname).local:8080"

runcmd:
- bash /opt/setup-services.sh
UDEOF

# --- Step 5: Prepare data partition ---
echo "[5/7] Preparing data partition..."
mkdir -p "$DATA_MNT/music"

# The dashboard rides along on every mode, including --config-only and
# --os-only, so the card always carries the same revision as this repo.
if [[ -f "$PI_BINARY" ]]; then
    echo "        installing dashboard binary from $PI_BINARY"
    install -m 0755 "$PI_BINARY" "${DATA_MNT:?}/pi-dash"
else
    echo "        dashboard binary missing at $PI_BINARY"
    echo "        build it with: ./deploy/deploy.sh --build-only"
    echo "        (a flashed card without it has no dashboard until you deploy)"
fi

# --- Step 6: Copy music ---
if [[ -d "$MUSIC_SRC" ]] && [[ "$OS_ONLY" != "--os-only" ]]; then
    echo "[6/7] Copying music to data partition (this will take a while)..."
    rsync -ah --progress --exclude="$MUSIC_EXCLUDE" "$MUSIC_SRC" "$DATA_MNT/music/"
else
    if [[ "$OS_ONLY" == "--os-only" ]]; then
        echo "[6/7] Skipping music copy (--os-only mode, data preserved)"
    else
        echo "[6/7] Music source not found at $MUSIC_SRC, skipping."
    fi
fi

# --- Step 7: Cleanup ---
echo "[7/7] Syncing and unmounting..."
sync
umount "$BOOT_MNT"
umount "$ROOT_MNT"
umount "$DATA_MNT"
rmdir "$BOOT_MNT" "$ROOT_MNT" "$DATA_MNT" 2>/dev/null || true

echo ""
echo "=== Done! ==="
echo "Insert the SD card into the Pi 3B and power on."
echo "After boot (~3-5 min for first-time setup):"
echo "  1. SSH in: ssh ${PI_USER}@${PI_HOSTNAME}.local"
echo "  2. Authenticate Tailscale: sudo tailscale up"
echo "  3. minidlna status: http://${PI_HOSTNAME}.local:8200"
echo "     AirPlay: \"RaspberryPi AirPlay\" in the iPhone/iPad AirPlay menu"
echo "     Bluetooth speaker: ./scripts/pi-bt-output.sh \"<name>\" (plays beside the card)"
echo "  4. NAS access: smb://${PI_HOSTNAME}.local/music"
echo "  5. Connect foobar2000/VLC via UPnP — 'RaspberryPi Music'"
echo "  6. Dashboard: http://${PI_HOSTNAME}.local:8080"
echo ""
echo "First boot needs internet to install packages — allow 5-10 min on WiFi."
echo "If the Pi never appears on the network, put the card back in and check:"
echo "  <rootfs>/var/log/cloud-init.log   (empty/unchanged = it never booted)"
echo "  <rootfs>/var/lib/cloud/data/instance-id  (should be ${PI_HOSTNAME}-*)"
echo ""
echo "To reflash OS without losing music:"
echo "  sudo $0 $DEVICE --os-only"
