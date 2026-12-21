# Raspberry Pi 3B — Flash & Dashboard

Flash the card, then run the box:

| path | purpose |
|---|---|
| `scripts/pi-sd-setup.sh` | Flash Pi OS Lite, configure WiFi / SSH / minidlna / Samba / MPD / Tailscale / AirPlay / Bluetooth, install the dashboard |
| `scripts/pi-dlna-playlist.sh` | Rebuild `~/Music/pi-dlna.m3u8` from the live minidlna library |
| `scripts/lan-scan.sh` | Inventory the LAN by ARP; `--pi` hunts for this Pi |
| `scripts/agent-notify.sh` | Desktop notify helper (used by other agents too) |
| `scripts/ape-to-flac.sh` | Convert APE albums to FLAC before they go on the card |
| `scripts/sanitize-filenames.sh` | Strip filename characters Samba and minidlna choke on |
| `deploy/` | The dashboard binary: static armv7 build, systemd unit, rollout script |
| `src/`, `assets/` | Dashboard source - one Dioxus app (`src/dx/`): SSR `server` binary + `web` wasm client, bundle embedded; `assets/` holds the icons and `style.css` |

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
# AirPlay:   pick "RaspberryPi AirPlay" on the iPhone/iPad (shairport-sync)
#            needs AirPlay 2: ./scripts/pi-airplay2.sh (Debian ships AirPlay 1,
#            and iPadOS 18 no longer lists AirPlay 1 receivers at all)
# Bluetooth: pair from the dashboard's Bluetooth tab (bluetooth.service)
# Dashboard: http://raspberrypi.local:8080
```

## Phone, home screen and the tunnel

Three ways in, one app behind each:

| from | URL | auth |
|---|---|---|
| same Wi-Fi | `http://<lan-ip>:8080` | none |
| Tailscale, any network | `http://<tailscale-ip>:8080` | none |
| Tailscale, HTTPS | `https://<host>.<tailnet>.ts.net` | none, tailnet only |
| anywhere | `https://pi-dash.ninosh.us` | HTTP Basic |

The Wi-Fi address is on the System page; `tailscale status` prints the other two.

Only an **https** address installs a real app: on plain `http://` Chrome reports
`not-from-secure-origin` and "Add to home screen" can only make a shortcut that
reopens inside Chrome. The tailnet HTTPS name is the one that follows the phone -
direct over the LAN on the same Wi-Fi, over the tunnel when away:

```bash
ssh travis@raspberrypi.local 'sudo tailscale serve --bg http://127.0.0.1:8080'
tailscale serve status        # https://<host>.<tailnet>.ts.net (tailnet only)
```

Install from there in Chrome on Android: menu → **Install app**. The manifest
asks for `display: standalone`, so the icon opens without browser chrome and the
tab bar lands on the safe area. Chrome fetches the tailnet name through
MagicDNS, so Tailscale must be running on the phone. Icons live in
`assets/icon-{192,512,maskable}.png`; the manifest is served by the Dioxus
route layer (`src/dx/plumbing.rs`).

The public hostname is a Cloudflare Tunnel run on the Pi by
`cloudflared-pi-dash.service` (`/etc/cloudflared/config.yml`, tunnel `pi-dash`,
DNS CNAME `pi-dash.ninosh.us`). It is the only address that asks for a password:

```bash
sudo cat /etc/pi-dash.env          # PI_DASH_AUTH=user:password, PI_DASH_PUBLIC_HOST=...
sudo systemctl restart pi-dash     # after changing the password
```

The gate matches the request `Host`, so LAN and Tailscale requests are untouched
(tailnet members reach the dashboard without the password).
`/manifest.webmanifest`, the three icons and `/style.css` stay open on
the public host — Chrome fetches them for its installability check without the
credentials it already holds, and none of them carries data. Pages, `/frag/*` and
every action need the password. The workstation copy of the credentials is
`~/.config/raspberry-pi-3b/dashboard-auth` (mode 600).

## Find it on the network

```bash
./scripts/lan-scan.sh          # every host: IP / MAC / open ports
./scripts/lan-scan.sh --pi     # Raspberry Pi OUIs + pi-audio service fingerprint
```

## Dashboard

One static armv7 binary on `:8080` - status, library, MPD playback, volume,
Bluetooth. It is one Dioxus app built for two targets: the `server` binary
renders every page server-side and the `web` wasm client hydrates it in the
browser. The wasm bundle (CSS and JS included) is compiled into the binary, so
the Pi needs no interpreter and no libraries and nothing else is deployed. A
freshly flashed card carries the binary on the data partition and serves it on
first boot.

```bash
./scripts/build-wasm.sh --release   # the wasm client bundle (3 MB gzip budget)
cargo run --release         # local: http://127.0.0.1:8080 (embeds the bundle)
cargo test                  # parsers, MPD client, parity suite, route table
./deploy/deploy.sh          # bundle + armv7 cross-build, install, restart on the Pi
./deploy/deploy.sh --build-only   # the bundle and the armv7 musl binary, no deploy
```

The build is two artefacts: `build-wasm.sh` leaves the client bundle under
`target/wasm-bindgen/` and `build.rs` embeds it into the server binary, so the
bundle has to be built first — `deploy.sh` runs them in that order and fails the
deploy if the gzipped bundle is over 3 MB. The calibrate page records the mic
through the browser's `MediaRecorder`, which only runs on a secure origin: it
works on `localhost` and over the tailnet HTTPS name, but on a plain `http://`
LAN address the browser blocks the capture and the page shows an insecure-origin
warning.

Overrides (all optional): `PI_DATA_DIR`, `PI_MUSIC_DIR`, `MINIDLNA_DB`,
`MPD_HOST`, `MPD_PORT`, `PI_DASH_HOST`, `PI_DASH_PORT`, plus
`PI_DASH_AUTH`/`PI_DASH_PUBLIC_HOST` for the published hostname (see above). The
unit is `deploy/pi-dash.service`; it runs as root because the panels restart
minidlna and drive `bluetoothctl` and `amixer`. On the LAN there is no
authentication - anyone who reaches `:8080` can drive the player and the Wi-Fi
list - so keep the LAN open only where you trust the devices on it. Design and
scope: `specs/001-topcoat-ssr-port/` (original) and `specs/003-dioxus-port/`
(the Dioxus port).

## AirPlay

`./scripts/pi-airplay2.sh` builds AirPlay 2 (nqptp + shairport-sync) on the Pi;
the packaged receiver is AirPlay 1 only, which iPadOS 18 and later do not list.

Two things silently break discovery without reporting anything:

- **WiFi power save.** The radio drops mDNS multicasts between bursts, so the
  iPad's browse for `_airplay._tcp.local` times out and Control Center sits on
  "Loading…" although the Pi can still see the iPad. The flash template installs
  `wifi-powersave-off.service`; `pi-airplay2.sh` applies it to a Pi that is
  already flashed. Check with `iw dev wlan0 get power_save` (must say `off`).
- **A busy card.** AirPlay used to fight MPD for ALSA `default`. The receiver
  now plays into an ALSA loopback instead, and the dashboard takes the outputs
  over when a session starts (see *AirPlay to both outputs* below), so nothing
  has to be stopped by hand before sending AirPlay.

An AirPlay session ends on its own terms: the receiver's `sessioncontrol` hooks
write `1`/`0` to `/run/pi-dash/airplay.state`, which is what the dashboard
trusts. Between tracks the receiver keeps streaming keep-alive noise, so the
audio level cannot say whether anyone is listening.

The start hook is `deploy/pidash-play-begin`, not a bare `echo`: after marking
the session it waits `/var/lib/pi-dash/prime_ms` milliseconds (3000 by default,
0 turns it off) before the receiver plays. The router opens the Bluetooth player
in that gap and feeds it silence, so the speaker has woken before the first real
audio instead of coming in late and catching up over about 20 s.

It is an audio-only receiver: an iPad lists it as a sound output, and screen
mirroring to it is not supported by shairport-sync.

## Rebuild the DLNA playlist

```bash
./scripts/pi-dlna-playlist.sh          # writes ~/Music/pi-dlna.m3u8
./scripts/pi-dlna-playlist.sh out.m3u8 # custom path
```

## Choose the output, or play to two at once

The Player page's **Card output** lists every ALSA card: the active one is a
badge, every other one is a button that pins it in `/etc/asound.conf` and
restarts MPD (`POST /act/audio/card`). The BTR5 is a USB sound card
(`FiiO BTR5`, card 2), so it is picked there like any DAC — and it is the
BTR5's USB input, not its Bluetooth one, that carries the audio.

A Bluetooth speaker is not a card: it is an A2DP link, which on a box with no
PulseAudio is BlueALSA's job. The script gives MPD one output per speaker and
leaves it enabled beside the card, so the same track reaches both:

```bash
./scripts/pi-bt-output.sh "HOCO HC35" # pair, trust, connect, add the output
mpc outputs                          # USB DAC + HOCO HC35, both enabled
mpc disable "HOCO HC35"              # back to the wired card alone
```

A speaker that is switched off refuses its own output; the card keeps playing.
`/etc/mpd.d/*.conf` holds those outputs, pulled in by one `include` line in
`/etc/mpd.conf`, so the dashboard's card switch and `pi-bt-output.sh` never edit
the same file.

Each output then has its own level, which is what makes the pair usable:

- **Wired card** - MPD's card output is a `pipe` into `/run/pi-dash/card.pcm`,
  not an ALSA output. The dashboard's **Delay stage** reads that FIFO and both
  sets that output's level and holds it back by up to 2 s, so the wired
  speakers can be lined up with a Bluetooth one (A2DP lags by roughly a
  second). The delay is applied live: nothing restarts. When the stream goes
  quiet for 1.5 s the stage closes the card again, so AirPlay or another player
  can use it.
- **Bluetooth speaker** - each open A2DP link has an ALSA control on the
  `bluealsa` device; the Bluetooth panel lists one slider per link and pushes
  the level over AVRCP. The control exists only while the link is open.

MPD's own volume still scales the whole player; these two trims sit under it.
The unit and `deploy/deploy.sh` create `/run/pi-dash/card.pcm` (0666),
`/run/pi-dash/airplay.state` (0666, rewritten on every start so a receiver
restart cannot leave AirPlay owning the outputs) and `/var/lib/pi-dash` (the
saved knobs); all are also a `tmpfiles.d` entry so the FIFO exists before MPD
opens its pipe on boot.

### AirPlay to both outputs

The AirPlay receiver plays into an ALSA loopback (`snd-aloop`), and the
dashboard's router (`src/host/airplay.rs`) reads the capture end and writes the
same frames to two places:

| sink | level | delay |
|---|---|---|
| wired (`default` — USB DAC, else the jack) | the delay stage's level | the delay knob (1900 ms default) |
| Bluetooth (`bluealsa:DEV=<mac>,PROFILE=a2dp`) | the speaker's own AVRCP volume | none — it *is* the late one |

That delay is the point: a Bluetooth speaker reaches you about a second after
the wired one, and an ALSA `multi` cannot hold one branch back.

### Sound profiles and tone

Music / Movie / Night is one ten-band curve for every output, and each output
(the wired card, each Bluetooth speaker) adds its own sub-bass (31-63 Hz), mid
(250 Hz-4 kHz in full, 125 Hz and 8 kHz at half) and super-treble (16 kHz) trim
of up to 10 dB on top. It is the ALSA `equal` plugin (`libasound2-plugin-equal`,
the CAPS `Eq10` plugin; `deploy.sh` installs it): `asound.conf`'s default
goes through `pidash_eq_card`, and every Bluetooth output through
`pidash_eq:<mac>` (`deploy/alsa-pi-dash-eq.conf`), so MPD and the AirPlay router
play through it and a change moves a running stream. Each curve is shifted down
until no band boosts, so a profile trades loudness for shape and never clips.
Without the plugin the panel hides the controls and `asound.conf` stays the
plain card pin. The Pi starts on Music after every reboot; only the per-output
trims are kept, in `/var/lib/pi-dash/tone.conf`. Band files are in
`/var/lib/pi-dash/eq/`.

Three effects sit in front of every output, each a segmented choice in the
audio panel:

- **Reverb** (Off / Room / Hall / Cathedral): the CAPS `PlateX2` plate reverb.
- **Enhance** (Off / Light / Full): a BBE-style bass and treble exciter, the CAPS
  `SpiceX2` harmonic generator.
- **Spatial** (Off / Wide / Wider): a stereo widener, a `route` matrix that
  feeds each channel a little of the other with the sign flipped. It is not
  Dolby Atmos (no height channels, no object decoding); it only widens stereo,
  most audible on the wired output.

Reverb and Enhance are LADSPA plugins in one ALSA `ladspa` PCM. libasound cannot
stack that on the equaliser (itself a LADSPA stage: a crash, or "Slave PCM not
usable"), so while either is on it replaces the equaliser: the sound profile and
tone trims are bypassed, and Off brings them back. The last choice wins: picking
a sound profile or moving a tone trim turns Reverb and Enhance off, and picking
Reverb or Enhance leaves no profile selected. Reverb and Enhance share the one
`ladspa` PCM, so they stay on together, and Spatial works with every other
effect, the equaliser included.
Enhance scales the signal down a little for headroom, through the same matrix.

The effects are written into `asound.conf` (first line `# pi-dash fx: reverb=hall
space=wide`), which redefines the wired chain and, loaded after
`deploy/alsa-pi-dash-eq.conf`, `pidash_eq:<mac>`. LADSPA controls and the matrix
are fixed when a PCM opens and libasound reads its config once per process, so a
change reopens the delay stage and restarts MPD (its state file restores the
queue and position, with a gap of a second or two); an AirPlay session picks it
up when the next one starts. A hand-written `asound.conf` is never overwritten.

**AirPlay Boost** (Off / +6 / +10 / +14 dB) adds gain to AirPlay only, since the
sender's volume can only turn it down. The router applies it to the capture,
for the card and every speaker, through a look-ahead limiter (about 3 ms of
delay, ceiling 0.98 of full scale) so boosted peaks are turned down rather than
clipped. It is saved in `boost.conf`; Off is bit-exact and adds no delay. A
calibration chirp is never boosted.

While a sender session is up, AirPlay owns the outputs: the delay stage lets
the card go and MPD is stopped, so the A2DP transport is free. When the session
ends, both go back to MPD. A sink never blocks the router — each keeps at most
100 ms of frames and a stalled Bluetooth link drops its own frames (and is
re-opened) instead of freezing the wired speakers.

`PI_BT_SINK` lists the speakers — `;`-separated, because a BlueALSA device
string has commas of its own — defaulting to the HOCO HC35 that
`scripts/pi-bt-output.sh` gives MPD; set it empty for wired-only AirPlay. Each
entry may carry a panel label:

```bash
# /etc/pi-dash.env
PI_BT_SINK="HOCO@bluealsa:DEV=F6:40:D0:A0:46:10,PROFILE=a2dp;BTR5@bluealsa:DEV=00:11:22:33:44:55,PROFILE=a2dp"
```

Every speaker is its own `aplay` with its own bounded queue, so a speaker that
stalls or is switched off costs only its own frames. The panel lists one badge
per configured speaker, live or not. A speaker has to be connected
(`bluealsa-cli list-pcms` shows its `/a2dpsrc/sink`) before the router can open
it; a sink that will not open waits two seconds before the next attempt, so a
dead device is not re-forked on every frame and is picked up on its own once
it appears.

`PI_AIRPLAY_DEVICE` overrides the capture device (`hw:Loopback,1,0`).

### A card output that disappears

A USB DAC can leave the bus at any time — unplugged, switched off, or a
brown-out (`vcgencmd get_throttled` bit 0). `default` then names a card index
that no longer exists and *every* player fails with `cannot get card index`.
pi-dash re-pins `default` to the jack in three places, writing the same
`/etc/asound.conf` the Card output buttons write:

| when | where |
|---|---|
| at startup, before the delay stage opens the card | `boot.rs` |
| whenever the delay stage cannot open the device | `shape.rs` |
| whenever an AirPlay sink cannot open `default` | `airplay.rs` |

Only the dashboard's own config (one `slave.pcm "hw:N,0"`) or a missing one is
rewritten; a hand-written `asound.conf` is left alone, and the repair is a no-op
while the pinned card exists. A DAC that comes back is not re-pinned
automatically — press its button on the Card output row.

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
