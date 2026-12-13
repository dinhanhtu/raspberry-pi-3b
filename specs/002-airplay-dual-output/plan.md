---
artifact: plan
feature: 002-airplay-dual-output
feat_code: AOUT
status: draft
spec_version: 1
created: 2026-12-13
updated: 2026-12-13
pipeline_version: 1.0.10
model: alibaba-token-plan/deepseek-v4.1-flash-1017
---
# Implementation Plan: AirPlay to both outputs

**Branch**: `rpi-dash-002-airplay-dual-output` | **Date**: 2026-12-13 | **Spec**: `specs/002-airplay-dual-output/spec.md`

**Input**: `docs/input/002-airplay-dual-output.md`

## Summary

Move `shairport-sync` off the card and onto an ALSA loopback, then add a second
router thread to the pi-dash binary that drains that loopback and fans it out to
the wired card (through the existing delay/level knobs) and to the BlueALSA A2DP
device. AirPlay preempts MPD: the stage releases the card, MPD is stopped, and
both sinks are opened lazily on the first samples.

```mermaid
flowchart LR
  airplay[iPad AirPlay] --> shair[shairport-sync]
  shair -->|hw:Loopback,0,0 44100 S16| loop[[snd-aloop cable]]
  loop -->|hw:Loopback,1,0 via arecord| router[pi-dash airplay.rs]
  router -->|delay + level| wired[aplay -D default]
  router -->|passthrough| bt[aplay -D bluealsa:DEV=HC35]
  mpd[MPD pipe output] -->|FIFO| stage[shape.rs delay stage]
  stage -->|delay + level| wired
  router -. first sample .-> release[shape::release + mpc stop]
```

## Technical Context

**Language/Version**: Rust 2024, topcoat 0.12.1 (unchanged).
**New dependencies**: none — `arecord` and `aplay` children, like `shape.rs`.
**Storage**: `/var/lib/pi-dash/shape.conf` reused for knobs; no new state file.
**Testing**: `cargo test` — pure helpers (sink argv, preemption decision, status
transitions, frame carry) plus the existing ring/gain tests.
**Target Platform**: Pi 3B, armv7 musl static binary; `snd-aloop` from the stock
kernel (`CONFIG_SND_ALOOP=m`, verified loaded: card 3 `Loopback`).
**Constraints**: 200-line soft limit per file; `shape.rs` stays untouched apart
from one exported `release()`.

## Constitution Check

- Correctness before cleverness: one reader, one delay line, two sinks; every
  failure is recorded, never fatal.
- No new dependency: shelling out to `arecord`/`aplay` matches the existing
  stage and keeps the musl static build free of ALSA headers.
- Tests on change: every pure function in the new module is unit-tested.

## Project Structure

```text
src/host/airplay.rs        NEW  capture + fan-out + status        (~210 lines)
src/host/mod.rs            edit register the module
src/host/shape.rs          edit pub fn release()                  (+6 lines)
src/config.rs              edit airplay_device, bt_sink           (+8 lines)
src/main.rs                edit start the router                  (+6 lines)
src/app/frag/audio.rs      edit the AirPlay row                   (+14 lines)
deploy/deploy.sh           edit modules-load.d/snd-aloop, config check
scripts/pi-sd-setup.sh     edit shairport-sync.conf → loopback, modules-load
README.md                  edit AirPlay dual-output section
```

## Phase 0 - Research (done)

- `shairport-sync` 5.6 here is built **ALSA only** (`-V` → `…-ALSA-…`), so the
  `pipe` backend is unavailable; the loopback card avoids a 10-minute rebuild.
- `snd-aloop` is loadable and already gives card 3 `Loopback` with
  `hw:Loopback,0,0`/`hw:Loopback,1,0` pairing.
- `alsa { output_rate = 44100; output_format = "S16"; }` are real keys
  (`audio.c: get_rate_settings/get_format_settings` read them from the backend
  stanza).
- The stage already releases the card within 100 ms of a `generation` bump
  (`shape::restart()`), so preemption needs no new mechanism.

## Phase 1 - Router

`host/airplay.rs`:

- `pub struct Route { capture: String, bt: Option<String>, mpd_host, mpd_port }`
  built from `Config`.
- `start(route)` → one std thread: spawn `arecord -q -t raw -f S16_LE -r 44100
  -c 2 -D <capture> -`, read 8 KiB chunks, carry partial frames.
- First chunk after idle: `shape::release()`, `mpc stop` (args from the route),
  then open sinks: wired `aplay` (delay ring primed from `shape::current()`),
  Bluetooth `aplay` when configured. Sinks are opened lazily and re-opened when
  they exit.
- Session end is the receiver's word, not the audio level:
  `sessioncontrol.run_this_before_play_begins` writes `1`,
  `run_this_after_play_ends` writes `0` to `/run/pi-dash/airplay.state`
  (0666, recreated by the unit's `ExecStartPre`, zeroed by a
  `shairport-sync.service.d` drop-in on receiver restart). State ≠ 1, or 3 s
  without capture data → kill both sinks, clear the ring, mark idle.
  Silence was tried first and failed: between tracks the receiver streams
  keep-alive noise (RMS ≈ −40 dBFS), and its dither defeats a zero test.
- `Status { streaming, wired, bt, error, frames }` behind the same
  `OnceLock`/`Mutex` pattern as `shape.rs`; `status()` is lock-brief.

## Phase 2 - Wiring and UI

- `config.rs`: `airplay_device` (default `hw:Loopback,1,0`),
  `bt_sink` (`PI_BT_SINK`, default = the HOCO device string), `airplay: bool`
  (`PI_AIRPLAY`, default on when the capture device exists).
- `main.rs`: `host::airplay::start(...)` next to the stage, before the server.
- `frag/audio.rs`: one row — `AirPlay` badge `streaming`/`idle`, sink names,
  error text.
- `shape.rs`: `pub fn release()` = the generation bump `restart()` already does.

## Phase 3 - Provisioning and deploy

- `deploy/deploy.sh`: write `/etc/modules-load.d/pi-dash.conf` (`snd-aloop`),
  `modprobe snd-aloop`, and report whether `shairport-sync` still points at the
  card (a warning, not a failure — the router works with any capture device).
- `scripts/pi-sd-setup.sh`: same module file in cloud-init; `shairport-sync.conf`
  gains `output_device = "hw:Loopback,0,0"`, `output_rate = 44100`,
  `output_format = "S16"`.
- Live box: apply both changes, restart `shairport-sync`, verify the advert.

## Phase 4 - Verify

Static: `cargo test --quiet`, `cargo clippy --all-targets`.
Live: MPD playing → start AirPlay from the iPad → `pgrep -x aplay` shows two
players, `mpc status` shows stopped, `/frag/audio` shows streaming, both outputs
audible; stop AirPlay → sinks gone in ≤2 s, MPD plays again.

## Risks

- Loopback capture latency: shairport-sync writes into a 64 KiB-per-cable ring;
  if the router stalls, the receiver blocks rather than dropping audio.
- Two writers to the loopback (two AirPlay clients) interleave; out of scope,
  documented.
- The Bluetooth A2DP link takes ~1 s to establish after `mpc stop`; the first
  AirPlay second may reach the wired output only. Accepted (the delay line
  primes 1.9 s anyway).