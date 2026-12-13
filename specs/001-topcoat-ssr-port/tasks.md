---
artifact: tasks
feature: 001-topcoat-ssr-port
feat_code: DASH
status: implemented
spec_version: 1
created: 2026-12-13
updated: 2026-12-13
pipeline_version: 1.0.10
model: alibaba-token-plan/deepseek-v4.1-flash-1017
description: "Task list for the topcoat SSR dashboard port"
---

# Tasks: topcoat SSR dashboard (Rust)

**Input**: `specs/001-topcoat-ssr-port/spec.md`, `specs/001-topcoat-ssr-port/plan.md`

**Tests**: required — `.em-sdd/rules.json` sets `require_tests_on_change: true`; each
parser task ships its unit tests in the same commit.

**Organization**: grouped by user story; each story is demonstrable on its own.

## Reuse Table

| Element | Decision | Target (inventory id) | Justification (required for NEW) |
|---------|----------|------------------------|-----------------------------------|
| host tool parsers | EXTEND | `mpd_client`, `audio_status`, `bluetooth_status`, `wifi_status`, `system_status`, `library_status` (all under `dashboard/api/`) | behaviour preserved; tests re-authored in Rust |
| systemd unit | REUSE | `pi-dashboard.service@dashboard/pi-dashboard.service` | same sandbox |
| deploy script | REUSE | `deploy@dashboard/deploy.sh` | extended with a build step |
| CSS tokens | REUSE | `style@dashboard/static/style.css` | aliases kept |
| fragment poller | NEW | — | nothing existing swaps a panel without a reload |
| in-process sqlite | NEW | — | `sqlite3` CLI absent on the card |

## Phase 1 — Foundation

- [ ] RPI-DASH-INFRA-001 Create the crate (`Cargo.toml` pinned `topcoat = "=0.12.1"`,
  `tokio`, `rusqlite` bundled, `serde`), module skeleton, `main.rs` reading `HOST`/`PORT`
  from `PI_DASH_HOST`/`PI_DASH_PORT`, and the empty `module_router!` app that serves `/`.
  (~5m, ~5k tok, human ~30m)
- [ ] RPI-DASH-BE-002 `config.rs`: `Config::from_env` with `PI_DATA_DIR`, `PI_MUSIC_DIR`,
  `MINIDLNA_DB`, `MPD_HOST`, `MPD_PORT`; defaults matching the Python server; unit tests for
  default and override paths. (~7m, ~11k tok, human ~45m)
- [ ] RPI-DASH-BE-003 `exec.rs`: argv-only runner with timeout, 127/124 mapping, `service_active`;
  unit tests against `true`/`false`/missing binary/`sleep`. (~7m, ~11k tok, human ~45m)
- [ ] RPI-DASH-FE-004 `assets/style.css` design tokens + shell components (card, tile, badge,
  pill, banner, bars, nav, tab bar) and `src/ui/mod.rs` with layout helpers; visual baseline
  screenshot. (~11m, ~12k tok, human ~2h)
- [ ] RPI-DASH-FE-005 App shell page (`src/app.rs` layout): sidebar ≥900 px, top bar + bottom
  tabs below, host chip, nav highlighting; renders on `/`. (~11m, ~12k tok, human ~2h)

**Phase estimate**: 5 tasks, ~41m AI, ~51k tokens, human ~5h

## Phase 2 — Player (US1)

- [ ] RPI-DASH-BE-006 `mpd/mod.rs`: connection, greeting check, `command()` with quoting,
  `OK`/`ACK`, lossy UTF-8, 3 s timeout; stub MPD server; tests for greeting failure, ACK,
  quoting, timeout. (~15m, ~22k tok, human ~3h)
- [ ] RPI-DASH-BE-007 `mpd/client.rs`: `player`, `queue` (200 window around current, absolute
  positions), `simple` (allowlist + toggle mapping), `set_volume` clamp, `seek`, `play_pos`,
  `add` (replace), `load_library`, `browse`, path cleaning; tests for queue window math,
  browse accumulator reset, `..` rejection, allowlist. (~15m, ~22k tok, human ~3h)
- [ ] RPI-DASH-BE-008 `mpd` cover art: `albumart` with byte-exact binary reply, content-type
  sniff, `/frag/art` route with cache headers and placeholder fallback; tests for the binary
  reply parser. (~11m, ~12k tok, human ~2h)
- [ ] RPI-DASH-FE-009 Player page + fragments: now-playing hero, progress form, transport row,
  MPD + card volume sliders, queue window, error strip when MPD is down; fragment routes
  `/frag/player`, `/frag/queue`, `/frag/audio`. (~15m, ~22k tok, human ~3h)
- [ ] RPI-DASH-FE-010 `assets/live.js` poller (2 s interval per `data-live` element, pauses on
  `document.hidden`, keeps form focus) + wiring in the layout. (~5m, ~5k tok, human ~30m)

**Phase estimate**: 5 tasks, ~61m AI, ~83k tokens, human ~11h

## Phase 3 — Library + Browse (US2)

- [ ] RPI-DASH-BE-011 `host/library.rs`: read-only minidlna sqlite query with 2 s busy timeout,
  30 s cache, filesystem fallback, `scanned_at`, four service states, `rescan`; tests with a
  temp sqlite fixture and a temp music dir. (~15m, ~22k tok, human ~3h)
- [ ] RPI-DASH-FE-012 Library page + `/frag/library`: stat tiles, source badge, service pills,
  rescan action with flash. (~11m, ~12k tok, human ~2h)
- [ ] RPI-DASH-FE-013 Browse page + `/browse` + `/act/browse/add`: breadcrumb, up row, folder
  play / file add forms, empty-state message. (~11m, ~12k tok, human ~2h)

**Phase estimate**: 3 tasks, ~37m AI, ~46k tokens, human ~7h

## Phase 4 — Bluetooth + WiFi (US3)

- [ ] RPI-DASH-BE-014 `host/bluetooth.rs`: controller/device parsing with badges ordering,
  `devices Paired` + `paired-devices` fallback, MAC validation, actions with
  Failed-text detection, scan clamp, power; tests over captured output. (~15m, ~22k tok, human ~3h)
- [ ] RPI-DASH-FE-015 `/bluetooth` page + `/frag/bluetooth` + `/act/bluetooth/*` forms (power,
  scan window, per-device actions). (~11m, ~12k tok, human ~2h)
- [ ] RPI-DASH-BE-016 `host/wifi.rs`: device detection, active network, state, IPv4, scan with
  escaped-colon parsing + dedupe + saved flag, connect (≤64 SSID, 35 s), disconnect; tests over
  captured output. (~15m, ~22k tok, human ~3h)
- [ ] RPI-DASH-FE-017 `/wifi` page + `/frag/wifi` + `/act/wifi/*` forms with inline password
  field for secured networks. (~11m, ~12k tok, human ~2h)

**Phase estimate**: 4 tasks, ~52m AI, ~68k tokens, human ~10h

## Phase 5 — System vitals (US4)

- [ ] RPI-DASH-BE-018 `host/system.rs`: `/proc` + `/sys` parsers, primary IP, disk usage, memory,
  load, temp, model, kernel, throttle word (sysfs → vcgencmd → none) with bit decoding; tests over
  captured files/vcgencmd text. (~15m, ~22k tok, human ~3h)
- [ ] RPI-DASH-BE-019 `host/audio.rs`: card inventory, `asound.conf` default card, preferred
  control pick, level/mute read, set level/mute returning re-read state; tests over amixer text
  and fake `/proc/asound`. (~11m, ~12k tok, human ~2h)
- [ ] RPI-DASH-FE-020 `/system` page + `/frag/system`: vitals tiles, memory/disk bars, red/amber
  throttle banner, card-volume card with mute toggle. (~11m, ~12k tok, human ~2h)

**Phase estimate**: 3 tasks, ~37m AI, ~46k tokens, human ~7h

## Phase 6 — Delivery + verification (US5)

- [ ] RPI-DASH-INFRA-021 `scripts/build-armv7.sh`: cached zig 0.17.1 + rustup target +
  `cargo zigbuild`, asserts `ELF 32-bit ARM` static output; documented in README. (~7m, ~11k tok, human ~45m)
- [ ] RPI-DASH-INFRA-022 Rewrite `dashboard/pi-dashboard.service` for the binary, rewrite
  `dashboard/deploy.sh` (build → scp → install unit → restart), update `scripts/pi-sd-setup.sh`
  to ship the prebuilt binary instead of the Python tree. (~11m, ~12k tok, human ~2h)
- [ ] RPI-DASH-INFRA-023 Delete `dashboard/` Python + static frontend and update `README.md`,
  `dashboard/README.md` (routes, env vars, exposure note, build/deploy). (~7m, ~11k tok, human ~45m)
- [ ] RPI-DASH-QA-024 Verification pass: `cargo test`, `cargo clippy -- -D warnings`, `cargo fmt
  --check`; local live run with stub MPD + fake paths; curl every page/fragment/action incl.
  error paths; Chromium screenshots at 1280×800 and 390×844; armv7 build artifact check.
  (~13m, ~13k tok, human ~1.5h)
- [ ] RPI-DASH-QA-025 Pi acceptance (blocked until the Pi answers on LAN/Tailscale): copy the
  binary, run the unit, hit every page from the phone, confirm RSS below the Python server's
  and the now-playing fragment updating within 2 s. (~11m, ~12k tok, human ~2h)

**Phase estimate**: 5 tasks, ~49m AI, ~59k tokens, human ~7h

## Feature total

~22 tasks, ~278m AI (~4.6h), ~353k tokens, human ~47h. Pipeline overhead (single-stack)
+45k tokens. Buffer ×1.5 for first-time framework integration → **~600k tokens, ~7h AI**.
## Implementation status (2026-12-13)

Verified on the workstation (x86_64 release, plus the armv7 musl build):

- `cargo fmt --check`, `cargo clippy --all-targets -- -D warnings`, `cargo test` — green (69 tests).
- Every route answers 200: pages `/`, `/library`, `/browse`, `/bluetooth`, `/wifi`, `/system`;
  fragments `/frag/{now,queue,library,audio,bluetooth,wifi,system}`; `/live.js`, `/style.css`, `/art`.
- `/system` clock and date match the host (`clock_gettime`, no deprecated `time_t` alias);
  folder chips sort case-insensitively (`Alpha`, `beta`, `Zulu` — `sort_by_cached_key`).
- `deploy/deploy.sh --build-only` emits a 3.79 MB static armv7 ELF; EM_ARM is checked from the
  ELF header, so `file(1)` is not required.
- The cloud-init `user-data` parses, and its `pi-dash.service` block is the expansion of
  `deploy/pi-dash.service` (byte-identical after YAML parse), so flash and deploy cannot drift.
- The Python dashboard and its tests are gone (`dashboard/`), per the cutover tasks.

Open: **RPI-DASH-QA-025** — hardware acceptance is blocked. The Pi's LAN name no longer resolves
(`raspberrypi.local` fails, `192.168.0.104:22` refuses) and Tailscale SSH wants a browser login;
the host is otherwise online over Tailscale (`raspberrypi-1`). After authenticating, run
`./deploy/deploy.sh <pi-address>`. The Python tree is still on the card at `/mnt/data/dashboard`,
so `systemctl enable --now pi-dashboard` is the rollback.

### RPI-DASH-QA-025 — hardware acceptance (done)

Deployed to the Pi over Tailscale (`./deploy/deploy.sh 100.89.17.83`, armv7 musl, 3.79 MB static):

- `pi-dash` enabled + active, `pi-dashboard` disabled; rollback tree still at `/mnt/data/dashboard`.
- All six pages, every `/frag/*`, `/live.js`, `/style.css`, `/art` — 200; 0.31–1.76 s per response
  over Tailscale.
- Real host data: 48.3 °C, load, 753 MB free (18%), 24.8 GB free (48%), Raspberry Pi 3 Model B Rev 1.2,
  kernel 6.18.34+rpt-rpi-v7; clock matches the Pi's `date` (GMT).
- Library from minidlna's index: 794 tracks, 23.3 GB, 184 artists, 140 albums, 24 folder chips;
  services minidlna/mpd/smbd active, upmpdcli inactive (matches the unit states on the box).
- Wi-Fi panel shows the live association (SSID, address, 57% signal), card output 96% PCM,
  Bluetooth adapter reported off with Power on available.
- Actions ran against real hardware: queueing `Compilations` filled `/frag/queue` with 10 real tracks
  and tags; an MPD volume change (73 → 74 → 73) appeared in `/frag/now` on the next poll; an
  out-of-range volume produced the `volume outside 0-100` banner.
- RSS 4.4 MB resident (`ps -C pi-dash`), against the Python server's interpreter-sized footprint.

Two defects surfaced only on hardware and are fixed in `2b91b84`: the chip/list/danger/check classes
had no CSS (folder chips rendered as one run-on paragraph), and `deploy.sh` used `enable --now`,
which left the previously running binary serving after a rebuild — it now restarts the unit.

### RPI-DASH-QA-026 — phone, home screen, public hostname (done)

- Manifest + icons served from the binary: `/manifest.webmanifest`,
  `/icon-192.png`, `/icon-512.png`, `/icon-maskable.png`; `layout::shell` carries
  the manifest link, the apple-touch icon and the standalone meta tags.
  Chrome over the public HTTPS URL reports `Page.getAppManifest` with no errors,
  `display: kStandalone`, three icons, and **no** installability errors, so the
  Android home-screen install produces a standalone app rather than a bookmark.
- Access paths verified on real hardware: `http://100.89.17.83:8080` (Tailscale)
  and the LAN address from the System page answer 200 with no auth; the public
  hostname answers 401 without credentials and 200 with them.
- `https://pi-dash.ninosh.us` is a Cloudflare Tunnel (`pi-dash`, id
  `7aa889c8-9183-432d-bbe3-93e0809c65d7`) run on the Pi by
  `cloudflared-pi-dash.service`; ingress in `/etc/cloudflared/config.yml`,
  credentials `/etc/cloudflared/<id>.json` (0600).
- The Basic-auth gate (`src/app/auth.rs`) matches the request `Host`, so LAN and
  Tailscale stay passwordless; `/frag/*`, pages and actions are gated, while the
  manifest, icons, stylesheet and poller are exempt because Chrome's
  installability fetch omits the credentials it holds.
