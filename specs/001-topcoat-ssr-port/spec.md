---
artifact: spec
feature: 001-topcoat-ssr-port
feat_code: DASH
status: draft
spec_version: 1
created: 2026-12-13
updated: 2026-12-13
pipeline_version: 1.0.10
model: alibaba-token-plan/deepseek-v4.1-flash-1017
---
# Feature Specification: topcoat SSR dashboard (Rust) replacing the Python dashboard

**Feature Branch**: `rpi-dash-001-topcoat-ssr-port`

**Feature Code (FEAT)**: `DASH`

**Created**: 2026-12-13

**Status**: Draft

**Input**: `docs/input/001-topcoat-ssr-port.md`

## User Scenarios & Testing *(mandatory)*

### User Story 1 - Control playback from a phone (Priority: P1)

As the person in the room, I want to open `http://<pi>:8080/` on my phone and
see what is playing, then pause/skip/seek/change volume and play a folder,
without waiting for a reload.

**Why this priority**: playback is the reason the box exists; the player page is
the only page always in use.

**Independent Test**: run the binary on the workstation with `MPD_HOST` pointing
at `tests`' stub server; load `/`, post each transport action, observe the
rendered now-playing block change.

**Acceptance Scenarios**:

1. **Given** MPD is playing a track, **When** I load `/`, **Then** the page shows
   state `play`, title, artist, elapsed/duration, and the queue window around
   the current song.
2. **Given** the page is open, **When** playback advances or I press pause,
   **Then** the now-playing block updates within 2 s without a full page reload.
3. **Given** no JavaScript at all, **When** I press `Next` on the transport
   form, **Then** the action still executes and I land back on `/` showing the
   new track.
4. **Given** MPD is down, **When** I load `/`, **Then** the page renders the rest
   of the dashboard and shows a player error strip instead of failing.

---

### User Story 2 - Library, browse and rescan (Priority: P2)

As the person maintaining the music library, I want counts of tracks/artists/
albums from minidlna's index, the state of the sound services, a folder browser
with breadcrumbs, and a rescan button.

**Why this priority**: it is how the library gets fixed when a folder is missing
from DLNA clients.

**Independent Test**: with `MINIDLNA_DB` pointing at a fixture sqlite file and
MPD pointed at the stub server, load `/library` and `/browse?path=...`.

**Acceptance Scenarios**:

1. **Given** minidlna's index exists, **When** I load `/library`, **Then** track,
   artist, album and byte totals are shown with source `minidlna-index`.
2. **Given** the index is unreadable, **When** I load `/library`, **Then** the
   counts come from the filesystem walk and the source is labelled
   `filesystem`.
3. **Given** I am at `/browse?path=Rock/Old`, **When** the page renders, **Then**
   folders and files of that level are listed with a breadcrumb and an `Up`
   action, and a file can be queued or a folder played with replace.
4. **Given** I press `Rescan`, **When** the action completes, **Then** the page
   reports success and the cached library stats are invalidated.

---

### User Story 3 - Bluetooth speakers and WiFi networks (Priority: P3)

As the person moving this box between networks and speakers, I want to see the
controller state, scan for and connect Bluetooth devices, and pick a WiFi
network, from the same dashboard.

**Why this priority**: replacing the phone-only workflows that otherwise need a
shell; needed less often than playback.

**Independent Test**: point the parsers at captured `bluetoothctl`/`nmcli`
output in unit tests and exercise the page against recorded fixtures.

**Acceptance Scenarios**:

1. **Given** the controller is powered, **When** I load `/bluetooth`, **Then**
   connected devices are listed first, then paired, then the rest, each with
   paired/connected/trusted badges.
2. **Given** I press `Scan`, **When** the discovery window ends, **Then** the
   page shows the devices found by that window.
3. **Given** I submit `connect` for `AA:BB:CC:DD:EE:FF`, **When** the action
   succeeds, **Then** the device shows as connected; a malformed address is
   rejected with a visible error and no subprocess runs.
4. **Given** I load `/wifi`, **When** the network list renders, **Then** the
   active network is marked, duplicates are collapsed to the strongest signal,
   and saved networks are labelled.

---

### User Story 4 - System vitals and undervoltage warning (Priority: P4)

As the owner of a Pi that browns out under a USB DAC load, I want temp, load,
memory, disk, uptime and the throttle word on one page, with a red banner when
undervoltage is happening *now*.

**Why this priority**: diagnostic, needed only when something is wrong.

**Independent Test**: unit-test the `/proc` parsers and throttle bit mapping;
render `/system` with a fixture throttle word.

**Acceptance Scenarios**:

1. **Given** `vcgencmd get_throttled` returns `throttled=0x50005`, **When** I
   load `/system`, **Then** the page shows a red banner stating undervoltage and
   throttling are happening now and have happened since boot.
2. **Given** sysfs has no `get_throttled` and `vcgencmd` is missing, **When** I
   load `/system`, **Then** the throttle block is omitted, not an error page.

---

### User Story 5 - One binary on the card (Priority: P1 for deployment)

As the person who flashes this card, I want the dashboard to be a single static
binary with a systemd unit, so the card carries no Python dashboard and no
runtime to patch.

**Why this priority**: this is the reason for the port; without it nothing else
lands on the Pi.

**Independent Test**: build the armv7 musl target on the workstation, copy the
binary to the Pi, run it directly, hit every page over the LAN.

**Acceptance Scenarios**:

1. **Given** `cargo zigbuild --target armv7-unknown-linux-musleabihf`, **When**
   the build finishes, **Then** the artifact is a static ELF 32-bit ARM binary
   with no dynamic dependencies.
2. **Given** the binary is running on the Pi as `pi-dashboard.service`, **When**
   I request `/`, **Then** the page renders and the unit reports `active`.
3. **Given** I run `dashboard/deploy.sh`, **When** it finishes, **Then** the Pi
   serves the new build and `/` shows the same content as the local build.

### Edge Cases

- MPD unreachable, or closing the connection mid-reply → page renders with an
  error strip; other panels unaffected.
- MPD volume is `-1` (mixer disabled) → volume control hidden, not clamped to 0.
- A track has no `Title` tag → title falls back to the file's basename.
- Non-UTF-8 tags (Latin-1 from 90s rips) → one replacement character, never a
  lost reply.
- Queue longer than the window (`playlistlength` in the thousands) → only a
  window of 200 around the current song is fetched; positions stay absolute.
- minidlna index locked by a running scan → fall back to the filesystem walk
  within the 2 s sqlite timeout.
- No ALSA playback control on the active card (common USB DAC) → hardware volume
  block hidden.
- Browse path with `..` → rejected with a visible error.
- `bluetoothctl` exits 0 but the reply contains `Failed to connect` → treated as
  a failure and surfaced.
- `nmcli` SSID containing `:` (escaped `\:`) → parsed as one SSID.
- WiFi connect over the air takes ~30 s → the request has its own longer timeout
  and the button reports progress state.
- Any missing tool (`amixer`, `bluetoothctl`, `nmcli`, `vcgencmd`) → 127-style
  "not found" surfaced in the panel, never a panic.

## Requirements *(mandatory)*

### Functional Requirements

**Runtime and configuration**

- **RPI-DASH-FR-001**: The service MUST be a single Rust binary built on topcoat
  0.12 with server-rendered HTML, served from `HOST`/`PORT` (default `0.0.0.0:8080`).
- **RPI-DASH-FR-002**: Configuration MUST come from the environment with the
  same names and defaults as today: `PI_DATA_DIR` (`/mnt/data`), `PI_MUSIC_DIR`
  (`/mnt/data/music`), `MINIDLNA_DB` (`/var/cache/minidlna/files.db`),
  `PI_DASH_HOST` (`0.0.0.0`), `PI_DASH_PORT` (`8080`), plus `MPD_HOST`
  (`127.0.0.1`) and `MPD_PORT` (`6600`).
- **RPI-DASH-FR-003**: Every subprocess MUST be spawned from an argv list
  (`std::process::Command`), never a shell string, with the same timeouts as the
  Python implementation (5 s default, 3 s service checks, 15 s minidlna restart,
  25 s Bluetooth connect/pair, 35 s WiFi connect).

**MPD**

- **RPI-DASH-FR-004**: The MPD client MUST speak the line protocol directly
  (greeting check, one command per connection, `OK`/`ACK` handling, 3 s timeout)
  and decode non-UTF-8 bytes lossily.
- **RPI-DASH-FR-005**: It MUST expose transport state, current song metadata
  (title falls back to basename), queue window of 200 around the current song,
  directory browse, volume set (clamped 0-100), seek, play-at-position, add
  path (optionally replacing the queue) and queue-whole-library.
- **RPI-DASH-FR-006**: Transport commands MUST be limited to an allowlist
  (`play`, `pause`, `stop`, `next`, `previous`, `toggle`, `clear`, `update`);
  `toggle` MUST map to the current state.
- **RPI-DASH-FR-007**: Browse/add paths MUST reject `..` segments.
- **RPI-DASH-FR-008**: Cover art MUST be fetched with MPD's `albumart` command
  for the current file and served with a content type guessed from the returned
  bytes, with a placeholder when absent.

**Host data**

- **RPI-DASH-FR-009**: System status MUST report hostname, primary IP, uptime,
  wall clock, kernel, Pi model, CPU temperature, load averages, memory
  (total/available/used), disk usage of `PI_DATA_DIR`, and the decoded throttle
  word (undervoltage/throttled/frequency-capped, now and since boot).
- **RPI-DASH-FR-010**: The throttle word MUST come from
  `/sys/devices/platform/soc/soc:firmware/get_throttled` when readable, else
  `vcgencmd get_throttled`, else be omitted.
- **RPI-DASH-FR-011**: Audio status MUST enumerate `/proc/asound/card*` cards
  (index, id, name, USB flag), resolve the default card from
  `/etc/asound.conf` then the first USB card, pick the mixer control by the
  preference order Master/PCM/Speaker/Headphone/Digital/Playback, and report
  level + mute; set level (clamped) and mute MUST return the re-read state.
- **RPI-DASH-FR-012**: Library status MUST read track/byte/artist/album totals
  from minidlna's sqlite index read-only with a 2 s timeout, cache the result
  for 30 s, fall back to a filesystem walk over `PI_MUSIC_DIR`, and report
  `minidlna`/`mpd`/`upmpdcli`/`smbd` service states.
- **RPI-DASH-FR-013**: Rescan MUST restart `minidlna` and invalidate the cache.

**Bluetooth and WiFi**

- **RPI-DASH-FR-014**: Bluetooth status MUST report controller availability,
  name, powered/discoverable/discovering, and the device list with
  paired/connected/trusted flags, ordered connected → paired → name.
- **RPI-DASH-FR-015**: Bluetooth actions MUST be limited to
  connect/disconnect/pair/trust/untrust/remove, require a strict MAC address, and
  treat `Failed`/`not available` in a zero-exit reply as a failure; scanning MUST
  clamp the window to 1-30 s; power on/off MUST be exposed.
- **RPI-DASH-FR-016**: WiFi status MUST report device, active SSID, signal,
  device state and IPv4 address; scan MUST dedupe by SSID keeping the strongest
  signal and label saved profiles; connect MUST accept `ssid` (≤64 chars) with
  an optional password and use the long timeout; disconnect MUST act on the
  wifi device.

**UI**

- **RPI-DASH-FR-017**: Pages `/`, `/library`, `/browse`, `/bluetooth`, `/wifi`,
  `/system` MUST be server-rendered and fully operable with JavaScript disabled
  (every action is a form POST that redirects back with a flash message).
- **RPI-DASH-FR-018**: Each volatile panel MUST expose a fragment endpoint that
  returns just that panel's markup; a small embedded script MUST poll the
  fragment every 2 s and swap it in place, pausing while the document is hidden.
- **RPI-DASH-FR-019**: The layout MUST be responsive: one column and a bottom
  tab bar below 900 px (44 px minimum tap targets), sidebar navigation with a
  card grid at and above 900 px.
- **RPI-DASH-FR-020**: The visual language MUST be a modern dark theme defined by
  semantic CSS custom properties only (Radix slate/blue/red/grass/amber), with
  no external stylesheet, font or script request — all assets embedded in the
  binary.
- **RPI-DASH-FR-021**: Failures MUST render as an inline error strip (or flash
  banner for actions) quoting the underlying message; they MUST NOT produce a
  blank page, a panic, or a 500 without content.

**Delivery**

- **RPI-DASH-FR-022**: The build MUST cross-compile a static
  `armv7-unknown-linux-musleabihf` binary on the workstation and ship it with a
  systemd unit that keeps the current hardening (`NoNewPrivileges`,
  `ProtectSystem=full`, `PrivateTmp`, restricted address families) and runs as
  root for `systemctl`/`bluetoothctl`/`amixer`.
- **RPI-DASH-FR-023**: `scripts/pi-sd-setup.sh` and `dashboard/deploy.sh` MUST
  deploy the binary and unit, and MUST no longer install a Python dashboard.
- **RPI-DASH-FR-024**: The Python implementation under `dashboard/` MUST be
  removed once the Rust implementation passes the parity tests.

### Key Entities

- **PlayerState**: state, volume, repeat/random/single/consume, elapsed,
  duration, bitrate, audio format, queue length, song position, error, track.
- **Track**: file, title, artist, album, track number, date.
- **QueueEntry**: file, title, artist, time, absolute MPD position.
- **BrowseLevel**: path, parent, directories, files.
- **AudioStatus**: cards, default card, control, level, muted.
- **LibraryStatus**: tracks, bytes, artists, albums, source, music_dir,
  scanned_at, services.
- **BluetoothStatus**: controller, devices.
- **WifiStatus**: ssid, signal, state, ip, device; networks with saved/active.
- **SystemStatus**: hostname, ip, uptime, time, kernel, model, cpu_temp, load,
  memory, disk, throttled.

## Success Criteria *(mandatory)*

### Measurable Outcomes

- **RPI-DASH-SC-001**: All six pages render and every documented action works
  against the stub MPD server plus captured tool output, verified by
  `cargo test` and a live run on the workstation.
- **RPI-DASH-SC-002**: Test coverage matches the Python suite's intent: at least
  35 unit tests spanning the MPD protocol, browse/queue parsing, `/proc`
  parsing, throttle bits, amixer parsing, minidlna queries, bluetoothctl and
  nmcli parsing, MAC validation and path cleaning.
- **RPI-DASH-SC-003**: The binary cross-compiles to a static armv7 musl ELF and
  starts, serves `/` and stays resident on the Pi 3B with resident memory below
  the Python server's measured footprint.
- **RPI-DASH-SC-004**: Now-playing state reaches the browser within 2 s of it
  changing on the server, with no full page reload.
- **RPI-DASH-SC-005**: No Python file is required to run, deploy or flash the
  dashboard.

## Assumptions

- Pi OS trixie armhf; `bluetoothctl`, `nmcli`, `amixer`, `vcgencmd`,
  `systemctl`, `sqlite` libraries and MPD are installed exactly as on the
  current card.
- The Pi stays on a trusted LAN or is reached over Tailscale; the dashboard
  keeps today's no-authentication model.
- MPD supports `albumart` (MPD ≥ 0.20); older servers degrade to the
  placeholder.
- The card keeps 32-bit armv7 for this feature; a 64-bit move is a separate
  feature.
