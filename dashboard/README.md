# Dashboard

Web UI served from the Pi itself on `:8080`. Stdlib Python only — no Flask, no
pip, no venv, nothing to install beyond `python3`, which Pi OS Lite already has.

## Panels

| panel | shows | reads from |
|---|---|---|
| Player | now playing, seek, prev/pause/next/stop, queue | MPD protocol on `127.0.0.1:6600` |
| Volume | MPD software volume + card hardware mixer, active output | MPD `setvol`, `amixer`, `/proc/asound` |
| Status | host, IP, uptime, CPU temp, load, memory, disk, undervoltage | `/proc`, `/sys`, `vcgencmd` |
| Library | track/artist/album counts, index age, service states | minidlna's sqlite index, `systemctl is-active` |
| Queue | window of the play queue, click to jump | MPD `playlistinfo START:END` |
| Browse | folder tree with breadcrumbs; play or append a folder | MPD `lsinfo` / `add` |
| Bluetooth | controller state, paired/connected devices, scan, connect | `bluetoothctl` |

MPD's mixer is `software` (see `/etc/mpd.conf`), so the player volume and the
card volume are independent. The card slider only appears when the active card
actually exposes a playback control — plenty of USB DACs expose none.

The Status panel escalates a *live* undervoltage to a red banner. The flags come
from `vcgencmd get_throttled`; the sysfs export does not exist on current Pi OS
kernels, so relying on it alone silently reported nothing.

## Theming and layout

Colours are [Radix Colors](https://www.radix-ui.com/colors) dark scales
(slate/blue/red/grass/amber), inlined as custom properties at the top of
`style.css` and consumed only through semantic aliases (`--bg`, `--card`,
`--elem`, `--line`, `--fg`, `--dim`, `--accent`, `--good`, `--bad`, `--warn`).

Radix **Themes** is deliberately not used: it is a React library needing a build
step and a few hundred KB of JS, which is the wrong trade on a 1 GHz Pi serving
a handful of panels. Radix **Colors** is pure CSS, so the palette comes along
and the runtime stays dependency-free. Retheming means editing the alias block.

The grid is `repeat(auto-fit, minmax(300px, 1fr))`, so it collapses to one
column on a phone with no horizontal scroll; `@media (pointer: coarse)` raises
tap targets to 44 px.

## Layout

```
server.py               HTTP routing, static files, JSON error envelope
api/mpd.py              MPD line protocol client
api/system.py           /proc + /sys vitals
api/library.py          minidlna sqlite index stats
api/audio.py            ALSA card inventory + amixer
api/bluetooth.py        bluetoothctl
api/shell.py            subprocess helper (argv lists only, never a shell)
static/                 index.html + app.js + style.css, no build step
tests/                  unittest, no dependencies
```

## Deploy

A freshly flashed card already carries the dashboard — `pi-sd-setup.sh` copies
it onto the data partition and cloud-init enables `pi-dashboard.service` on
first boot. Use `deploy.sh` to iterate without reflashing:

```bash
./deploy.sh                          # travis@raspberrypi.local
./deploy.sh travis@192.168.1.42      # explicit target
```

It rsyncs to `/mnt/data/dashboard`, installs the unit, and restarts the service.

## Run locally

```bash
python3 server.py --host 127.0.0.1 --port 8099
```

Point it at non-Pi paths for development:

```bash
PI_DATA_DIR=$HOME PI_MUSIC_DIR=$HOME/Music MINIDLNA_DB=/nonexistent \
  python3 server.py --port 8099
```

| variable | default | meaning |
|---|---|---|
| `PI_DATA_DIR` | `/mnt/data` | partition measured by the disk gauge |
| `PI_MUSIC_DIR` | `/mnt/data/music` | walked when the minidlna index is unreadable |
| `MINIDLNA_DB` | `/var/cache/minidlna/files.db` | index queried for library stats |
| `PI_DASH_HOST` / `PI_DASH_PORT` | `0.0.0.0` / `8080` | listen address |

## Tests

```bash
python3 -m unittest discover -s tests
```

52 tests, no network and no MPD required — `tests/stub_mpd.py` speaks enough of
the protocol to exercise the client, and the `bluetoothctl`/`amixer` parsers run
against captured output.

## API

| method | path | body |
|---|---|---|
| GET | `/api/all` | — (system + library + audio + player in one round trip) |
| GET | `/api/system` `/api/library` `/api/audio` `/api/player` `/api/player/queue` `/api/bluetooth` | — |
| GET | `/api/library/browse?path=<dir>` | — (one folder level; omit `path` for the root) |
| POST | `/api/player/command` | `{"command": "play\|pause\|toggle\|stop\|next\|previous\|clear\|update"}` |
| POST | `/api/player/volume` | `{"level": 0-100}` |
| POST | `/api/player/seek` | `{"seconds": N}` |
| POST | `/api/player/play` | `{"pos": N}` |
| POST | `/api/player/load` | — (queue the whole library) |
| POST | `/api/player/add` | `{"path": "<dir or file>", "replace": false}` — `replace` clears and plays |
| POST | `/api/audio/volume` | `{"level": 0-100}` |
| POST | `/api/audio/mute` | `{"muted": true\|false}` |
| POST | `/api/library/rescan` | — (restarts minidlna) |
| POST | `/api/bluetooth/scan` | `{"seconds": 1-30}` |
| POST | `/api/bluetooth/power` | `{"on": true\|false}` |
| POST | `/api/bluetooth/action` | `{"action": "connect\|disconnect\|pair\|trust\|untrust\|remove", "mac": "AA:BB:..."}` |

Errors come back as `{"error": "..."}` with 400 (bad request), 404, 502 (the
underlying tool refused) or 503 (MPD unreachable).

## Exposure

The service runs as root — `systemctl restart minidlna`, `bluetoothctl` and
`amixer` on the shared card all need it — and it listens on the LAN with **no
authentication**. That is the same trust level as minidlna (`:8200`) and the
Samba share already on this box, so keep the Pi off untrusted networks, or reach
it over Tailscale and drop `:8080` at the router.

What keeps it contained: the route table is fixed, every subprocess is invoked
with an argv list rather than a shell string, MPD commands are checked against
an allowlist, Bluetooth addresses must match a strict MAC pattern, volumes are
clamped to 0-100, and static files are resolved with `realpath` and rejected
unless they land inside `static/`.
