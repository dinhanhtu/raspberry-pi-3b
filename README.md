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
| `dashboard/` | Web UI on `:8080` — status, library, MPD playback, volume, Bluetooth |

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

A freshly flashed card serves it on first boot. To push changes to a running Pi:

```bash
./dashboard/deploy.sh                        # travis@raspberrypi.local
python3 -m unittest discover -s dashboard/tests
```

See `dashboard/README.md` for the API, the local-dev env vars, and the
no-authentication caveat.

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
