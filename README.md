# Raspberry Pi 3B — Flash & Dashboard

Two things only:

| path | purpose |
|---|---|
| `scripts/pi-sd-setup.sh` | Flash Pi OS Lite, configure WiFi / SSH / minidlna / Samba / MPD / Tailscale |
| `scripts/pi-dlna-playlist.sh` | Rebuild `~/Music/pi-dlna.m3u8` from the live minidlna library |
| `scripts/agent-notify.sh` | Desktop notify helper (used by other agents too) |
| `dashboard/` | Web UI — minidlna status, MPD playback control, volume, Bluetooth |

## Flash a card

```bash
# new card — full setup (erases data partition)
sudo ./scripts/pi-sd-setup.sh /dev/sdX

# re-flash OS, keep music
sudo ./scripts/pi-sd-setup.sh /dev/sdX --os-only

# rewrite cloud-init only (fast, card not booted yet)
sudo ./scripts/pi-sd-setup.sh /dev/sdX --config-only

# add/update music only (no flash)
sudo ./scripts/pi-sd-setup.sh /dev/sdX --music-only
```

## After first boot (~5-10 min on WiFi)

```bash
ssh travis@raspberrypi.local
sudo tailscale up          # authenticate
# minidlna:  http://raspberrypi.local:8200
# MPD:       raspberrypi.local:6600  (UPnP renderer: "RaspberryPi Player")
# NAS:       smb://raspberrypi.local/music
# Dashboard: http://raspberrypi.local:8080   (once deployed)
```

## Rebuild the DLNA playlist

```bash
./scripts/pi-dlna-playlist.sh          # writes ~/Music/pi-dlna.m3u8
./scripts/pi-dlna-playlist.sh out.m3u8 # custom path
```

## Partition layout

| partition | size | label | content |
|---|---|---|---|
| sda1 | 512 M | bootfs | Pi OS boot + cloud-init |
| sda2 | 4 G | rootfs | OS |
| sda3 | rest | pidata | music (survives --os-only) |

## Hardware

Pi 3B, USB DAC preferred (ALSA auto-picks on boot), 3.5 mm jack fallback.
