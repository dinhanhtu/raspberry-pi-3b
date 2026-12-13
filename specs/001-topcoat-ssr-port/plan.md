---
artifact: plan
feature: 001-topcoat-ssr-port
feat_code: DASH
status: draft
spec_version: 1
created: 2026-12-13
updated: 2026-12-13
pipeline_version: 1.0.10
model: alibaba-token-plan/deepseek-v4.1-flash-1017
---
# Implementation Plan: topcoat SSR dashboard (Rust)

**Branch**: `rpi-dash-001-topcoat-ssr-port` | **Date**: 2026-12-13 | **Spec**: `specs/001-topcoat-ssr-port/spec.md`

**Input**: `docs/input/001-topcoat-ssr-port.md`

Data model: none (stateless service; reads `/proc`, the minidlna sqlite index and host tools, writes nothing)
Contracts: see "Contracts" below — RPI-DASH-CT-001…006 are internal interfaces; no external API surface remains

## Summary

Replace `dashboard/` (stdlib Python + vanilla-JS SPA) with one static Rust binary:
**topcoat 0.12 server-rendered pages**, host integrations ported module-for-module
from the Python code (MPD line protocol, `/proc`/`/sys`/`vcgencmd`, `amixer`,
minidlna sqlite, `bluetoothctl`, `nmcli`), a modern dark UI, and 2 s fragment
polling for live panels. Cross-compiled **armv7 musl static** on the workstation,
shipped by the existing systemd unit and flash script.

## Technical Context

**Language/Version**: Rust 1.99+ (tested 1.100.1), edition 2024. Framework: `topcoat = "=0.12.1"`
(features `router`, `view`, `serve`; default features minus asset/tailwind).
**Primary Dependencies**: `topcoat` (+`topcoat-router`, `topcoat-view`),
`tokio`, `rusqlite` (bundled, read-only minidlna query), `serde`/`serde_json` (test fixtures only).
**Storage**: none. Reads minidlna's sqlite index read-only; no writes outside the host tools it invokes.
**Testing**: `cargo test` — unit tests per parser plus an in-process stub MPD server
(`src/mpd/stub.rs` behind `#[cfg(test)]`), plus a live smoke run (`curl` + headless Chromium screenshots).
**Target Platform**: Raspberry Pi 3B, Debian trixie **armhf** (armv7); binary is
`armv7-unknown-linux-musleabihf`, statically linked (verified: ELF32 ARM, no dynamic section).
**Project Type**: single-binary web service (SSR).
**Performance Goals**: any page < 300 ms over LAN; fragment poll ≤ 1 sqlite query
(hits the 30 s cache) and ≤ 2 subprocesses.
**Constraints**: ≤ ~15 MB RSS target; no JS framework; no CDN; blocking host IO must
not starve the async runtime; every subprocess argv-only; same timeouts as Python.
**Scale/Scope**: one box, one user, 6 pages, 4 panels with live fragments.

## Constitution Check

No `specs/constitution.md` in this repo; the repo's `.em-sdd/rules.json` is the gate:

- `file_max_lines: 200` → module split below keeps every file under it.
- `require_tests_on_change: true` → every parser module ships unit tests in the same file.
- `no_new_dependency_without_justification: true` → `rusqlite` justified: the
  minidlna query is the only sqlite consumer and the `sqlite3` CLI is not on the card;
  `bundled` avoids any system sqlite/libsqlite3-dev on the Pi **and** cross-compiles
  cleanly via zig (verified in the spike).
- `comments: why_only`, `no_refactor_outside_scope`, `lint_scope: changed_files_only`.

**Gate result: PASS** (no violations; see Dependency Justification).

## Design Approach & Standards

### Crate layout (every file < 200 lines)

```
Cargo.toml                 crate `pi-dash`, libcdylib-free, profile.dev opt-level=1
build.rs                   none (no tailwind, no asset bundle)
src/main.rs                config from env -> topcoat::start
src/config.rs              Config::from_env (all PI_*/MPD_* keys, defaults)
src/exec.rs                argv runner with timeout -> Output{code,text}; service_active
src/mpd/mod.rs             Conn: greeting, command(), reply parsing, quoting
src/mpd/client.rs          player/queue/browse/simple/volume/seek/play_pos/add/albumart
src/mpd/stub.rs            #[cfg(test)] scripted TCP server
src/host/system.rs         /proc + /sys + vcgencmd + disk + throttle bits
src/host/audio.rs          /proc/asound inventory, asound.conf, amixer
src/host/library.rs        minidlna sqlite (+fallback walk), 30 s cache, services
src/host/bluetooth.rs      bluetoothctl parsing + actions
src/host/wifi.rs           nmcli parsing + actions
src/ui/mod.rs              layout pieces: shell, card, badge, banner, bars, format helpers
src/ui/player.rs           now-playing hero, transport, queue window, volumes
src/ui/library.rs          stat cards, services, rescan
src/ui/browse.rs           breadcrumb, folder/file rows
src/ui/bluetooth.rs        controller, device rows, scan/power forms
src/ui/wifi.rs             current network, network list, connect form
src/ui/system.rs           vitals grid, throttle banner
src/app.rs                 module_router!, config in context, layout
src/app/{player,library,browse,bluetooth,wifi,system}.rs   pages
src/app/frag.rs            fragment routes (one per live panel)
src/app/act.rs             POST action routes + redirect with flash
assets/style.css           design tokens + components (~450 lines)
assets/live.js             ~40-line fragment poller
```

Conventions: handlers stay thin (read config from `Cx`, call the host module in
`spawn_blocking`, render a view). Parsers are pure functions over `&str`/`&[u8]`
so they are unit-testable without the hardware.

### Contracts

| id | contract |
|---|---|
| RPI-DASH-CT-001 | `exec::run(argv: &[&str], timeout: Duration) -> Output { code: i32, text: String }`; missing binary → code 127 + `"prog: not found"`; timeout → 124. |
| RPI-DASH-CT-002 | `mpd::Conn::command(&str, &[&str]) -> Result<Vec<(String,String)>, MpdError>`; `MpdError` carries the `ACK` text; binary replies exposed as `albumart() -> Option<Vec<u8>>`. |
| RPI-DASH-CT-003 | `host::*::status()` returns a `serde::Serialize` struct; hosts never panic and never spawn a shell. |
| RPI-DASH-CT-004 | Page routes: `GET /`, `/library`, `/browse?path=`, `/bluetooth`, `/wifi`, `/system`. Fragment routes: `GET /frag/{player,queue,audio,library,bluetooth,wifi,system,art}` returning HTML (or image bytes for `art`). |
| RPI-DASH-CT-005 | Action routes: `POST /act/...` with `application/x-www-form-urlencoded`; always answer `303` to `/page?ok=…` or `?err=…` (URL-encoded message), never JSON. |
| RPI-DASH-CT-006 | Fragments are rendered by the same view functions as the pages; the poller swaps `[data-live=<name>]` by `outerHTML`. |

### UI specification (modern dark)

- **Tokens** (CSS custom properties only): `--bg #0f1116`, `--card #171a22`,
  `--elem #212633`, `--line #2b3140`, `--fg #e7eaf0`, `--dim #98a2b3`,
  `--accent #4c8dff`, `--good #45c46b`, `--bad #ff5f56`, `--warn #f5a524`;
  radius 16 px cards / 10 px controls; 8 px spacing scale; system font stack,
  `font-variant-numeric: tabular-nums` for every number.
- **Shell**: desktop ≥ 900 px → fixed 220 px sidebar (host chip: name, IP, temp,
  uptime) + content grid `repeat(auto-fit, minmax(320px, 1fr))`; below 900 px →
  sticky top bar + bottom tab bar (Player / Library / Browse / Bluetooth / More),
  single column, 44 px tap targets.
- **Player page**: hero card with 96 px cover art (`/frag/art`, placeholder glyph
  when absent), title, artist · album, tabular elapsed/duration, progress bar as a
  form (range → seek), transport row (prev / 56 px play-pause / next / stop),
  MPD volume slider, "card volume" slider (hidden when no mixer control), queue
  card with 200-row window, current row highlighted with an accent left border.
- **Library**: 4 stat tiles (tracks, artists, albums, size) + source badge,
  service pills (minidlna/mpd/upmpdcli/smbd) + "Scan finished" timestamp +
  Rescan button.
- **Browse**: breadcrumb (`Music / Rock / …`), `Up` row, folder rows with a
  `Play` action, file rows with duration and `Add`.
- **Bluetooth**: power switch, scan button (window select 4/8/15 s), device rows
  with paired/connected/trusted chips and Connect/Disconnect/Pair/Trust/Remove.
- **WiFi**: current SSID + signal bars + IP; scan button; network rows with
  saved/active chips and an inline connect form (password field appears for
  secured networks).
- **System**: tiles for temp, load, memory bar, disk bar, uptime, kernel, model;
  red banner when undervoltage/throttle is happening now, amber when only since
  boot.
- **Errors**: `?err=` flash renders an inline bad-coloured banner; the panel that
  failed keeps its last-known markup with an "unavailable" strip.

### Build pipeline (verified in spike)

```bash
# toolchain (host): zig 0.17.1 tarball + rustup stable + cargo-zigbuild from crates.io
# note: nixpkgs' cargo-zigbuild pins the read-only nix zig store path and fails
cargo zigbuild --release --target armv7-unknown-linux-musleabihf
# -> target/armv7-unknown-linux-musleabihf/release/pi-dash  (static ELF32 ARM)
```
`scripts/build-armv7.sh` scripts this (downloads/caches zig under `~/.cache/pi-dash-toolchain`),
`dashboard/deploy.sh` calls it and scp's the binary + unit, and
`scripts/pi-sd-setup.sh` ships the prebuilt binary onto the data partition.

### Testing strategy

- Pure parsers: table-driven unit tests with captured real output (bluetoothctl,
  nmcli, amixer, /proc, vcgencmd, sqlite fixture) — mirrors the 52 Python tests.
- MPD: stub TCP server replays scripted replies, so greeting/ACK/binary/queue-window
  behaviour is tested without MPD.
- Live: start the binary on the workstation with fake paths and the stub MPD,
  `curl` every route including error paths, then Chromium screenshots at
  1280×800 and 390×844 for the visual check.

### Risks

1. **topcoat API drift** — pinned `=0.12.1`; module_router + view macros already used in `~/Develop/pcnode`.
2. **Cross-build** — verified end-to-end in the spike (topcoat + rusqlite bundled → static ELF32 ARM).
3. **Album art parsing** — MPD sends `binary: N`; needs byte-exact read after a line read. Falls back to placeholder.
4. **Pi unreachable right now** — deploy verification deferred until the Pi is back on the LAN/Tailscale; workstation verification covers everything else.

## Reuse Table

| Element | Decision | Target (inventory id) | Justification (required for NEW) |
|---------|----------|------------------------|-----------------------------------|
| MPD line-protocol client | EXTEND | `mpd_client@dashboard/api/mpd.py` | protocol behaviour (greeting, ACK, quoting, replies) reused verbatim; language changes |
| `amixer` / `bluetoothctl` / `nmcli` parsing | EXTEND | `audio_status@dashboard/api/audio.py`, `bluetooth_status@dashboard/api/bluetooth.py`, `wifi_status@dashboard/api/wifi.py` | parsers keep the same regexes and preference order |
| `/proc` + `/sys` + `vcgencmd` vitals | EXTEND | `system_status@dashboard/api/system.py` | same paths, same throttle-bit decoding |
| minidlna sqlite stats | EXTEND | `library_status@dashboard/api/library.py` | same query, same 30 s cache and filesystem fallback |
| systemd unit + hardening | REUSE | `pi-dashboard.service@dashboard/pi-dashboard.service` | same user, same sandbox directives, `ExecStart` points at the binary |
| deploy flow | REUSE | `deploy@dashboard/deploy.sh` | same rsync/unit-install/restart shape, build step added |
| Radix palette and semantic tokens | REUSE | `style@dashboard/static/style.css` | alias block kept; components rebuilt |
| subprocess argv runner | EXTEND | `run@dashboard/api/shell.py` | same argv-only contract and timeouts |
| fragment poller | NEW | — | no existing client code refreshes a panel without a full reload; ~40-line `assets/live.js` |
| minidlna query in-process | NEW | — | the `sqlite3` CLI is not installed on the card and would add a subprocess per poll; `rusqlite` bundled instead |

## Dependency Justification

- `topcoat` — the requested framework; brings tokio + routing/views.
- `rusqlite` (`bundled`, `read-only` use) — minidlna index stats; no sqlite dev
  package needed on the Pi, cross-compiles with zig.
- `tokio` — process + runtime, already implied by topcoat.
- `serde` — form/query extractors (topcoat re-uses serde) and test fixtures.

## Phase 0/1 outcome

No research spikes left open: toolchain, framework API, and target artifact were
verified before planning. Proceed to tasks.