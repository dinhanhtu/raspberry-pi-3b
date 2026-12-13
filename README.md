# Raspberry Pi 3B — Flash & Dashboard

Flash the card, then run the box:

| path | purpose |
|---|---|
| `scripts/pi-sd-setup.sh` | Flash Pi OS Lite, configure WiFi / SSH / minidlna / Samba / MPD / Tailscale, install the dashboard |
| `scripts/pi-dlna-playlist.sh` | Rebuild `~/Music/pi-dlna.m3u8` from the live minidlna library |
| `scripts/lan-scan.sh` | Inventory the LAN by ARP; `--pi` hunts for this Pi |
| `scripts/agent-notify.sh` | Desktop notify helper (used by other agents too) |
| `scripts/ape-to-flac.sh` | Convert APE albums to FLAC before they go on the card |
| `scripts/sanitize-filenames.sh` | Strip filename characters Samba and minidlna choke on |
| `deploy/` | The dashboard binary: static armv7 build, systemd unit, rollout script |
| `src/`, `assets/` | Dashboard source - topcoat SSR server, embedded CSS and JS |

## Credentials (once)

WiFi and login details are **not** in this repo:

```bash
mkdir -p ~/.config/raspberry-pi-3b
cp secrets.env.example ~/.config/raspberry-pi-3b/secrets.env
chmod 600 ~/.config/raspberry-pi-3b/secrets.env
$EDITOR ~/.config/raspberry-pi-3b/secrets.env
```

`pi-sd-setup.sh` refuses to flash without `PI_PASS`, `WIFI_1_SSID` and
`WIFI_1_PASS`. Override the location with `PI_SECRETS=/path/to/file`.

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
# Dashboard: http://raspberrypi.local:8080
```

## Find it on the network

```bash
./scripts/lan-scan.sh          # every host: IP / MAC / open ports
./scripts/lan-scan.sh --pi     # Raspberry Pi OUIs + pi-audio service fingerprint
```

## Dashboard

One static armv7 binary on `:8080` - status, library, MPD playback, volume,
Bluetooth. Every panel is rendered server-side (topcoat SSR) and the CSS and JS
are compiled in, so the Pi needs no interpreter and no libraries. A freshly
flashed card carries the binary on the data partition and serves it on first
boot.

```bash
cargo run --release         # local: http://127.0.0.1:8080
cargo test                  # parsers, MPD client, route table
./deploy/deploy.sh          # cross-build, install and restart on the Pi
./deploy/deploy.sh --build-only   # just the armv7 musl binary
```

Overrides (all optional): `PI_DATA_DIR`, `PI_MUSIC_DIR`, `MINIDLNA_DB`,
`MPD_HOST`, `MPD_PORT`, `PI_DASH_HOST`, `PI_DASH_PORT`. The unit is
`deploy/pi-dash.service`; it runs as root because the panels restart minidlna
and drive `bluetoothctl` and `amixer`. There is no authentication - anyone on
the LAN can drive the player and the Wi-Fi list, so keep it off untrusted
networks. Design and scope: `specs/001-topcoat-ssr-port/`.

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

## License

[PolyForm Noncommercial 1.0.0](LICENSE): free to use, modify and share for any noncommercial purpose. Commercial use needs a separate license.
