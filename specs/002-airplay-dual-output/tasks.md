---
artifact: tasks
feature: 002-airplay-dual-output
feat_code: AOUT
status: done
spec_version: 1
created: 2026-12-13
updated: 2026-12-13
pipeline_version: 1.0.10
model: alibaba-token-plan/deepseek-v4.1-flash-1017
description: "Task list for sending AirPlay to both outputs"
---

# Tasks: AirPlay to both outputs

**Input**: `specs/002-airplay-dual-output/spec.md`, `specs/002-airplay-dual-output/plan.md`

**Tests**: required (`require_tests_on_change: true`) — the new module's pure
helpers ship unit tests in the same change.

## Reuse Table

| Element | Decision | Target | Justification |
|---------|----------|--------|---------------|
| delay ring + gain | REUSE | `shape::Ring`, `shape::gain`, `shape::current()` | identical format, already tested |
| card release | EXTEND | `shape::restart()` → `shape::release()` | same generation bump, clearer name for the router |
| player spawn | EXTEND | `shape::spawn_aplay()` → `airplay::spawn_player(device)` | the `-D` device differs per sink |
| status plumbing | REUSE | `OnceLock<Arc<Inner>>` pattern from `shape.rs` | one convention only |
| MPD stop | REUSE | `mpc` CLI as `main.rs` already does | no new client code path |

## Phase 1 - Router (P1)

- [x] T001 `src/host/airplay.rs`: `Route`, `start`, capture loop over `arecord`,
      frame carry, session end from `airplay.state` (+ 3 s no-data watchdog),
      lazy sink open, error recording.
- [x] T002 `src/host/airplay.rs`: `spawn_player(device)` argv builder + unit tests
      (raw S16_LE 44100 stereo, `-D` differs per sink).
- [x] T003 `src/host/airplay.rs`: preemption helper (`preempt(route)`) —
      `shape::release()` + `mpc stop`; unit test asserts the command vector.
- [x] T004 `src/host/shape.rs`: `pub fn release()`.
- [x] T005 `src/host/mod.rs`: register `pub mod airplay;`.

## Phase 2 - Wiring and UI (P2)

- [x] T006 `src/config.rs`: `airplay_device`, `bt_sink`, `airplay` flag + tests.
- [x] T007 `src/main.rs`: start the router when configured.
- [x] T008 `src/app/frag/audio.rs`: AirPlay row (streaming/idle, sinks, error).

## Phase 3 - Provisioning (P1)

- [x] T009 `deploy/deploy.sh`: `snd-aloop` modules-load + modprobe + config report.
- [x] T010 `scripts/pi-sd-setup.sh`: modules-load file and `shairport-sync.conf`
      on the loopback (`output_device`, `output_rate`, `output_format`).
- [x] T011 Apply on the live Pi: module file, `shairport-sync.conf`, restart.

## Phase 4 - Verify

- [x] T012 `cargo test --quiet` and `cargo clippy --all-targets` clean.
- [x] T013 Deploy to the Pi; `/` and `/frag/audio` render.
- [x] T014 Live: MPD playing → AirPlay → two `aplay` processes, MPD stopped,
      panel `streaming`; stop → sinks gone, MPD plays again. Re-verified after
      the state-file switch: `1` + loopback audio → both sinks in 1 s, `0` →
      both gone in 1 s, written as the receiver's own user.
- [x] T015 `README.md`: dual-output section (how it works, what to check).