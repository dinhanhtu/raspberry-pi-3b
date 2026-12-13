---
artifact: spec
feature: 002-airplay-dual-output
feat_code: AOUT
status: draft
spec_version: 1
created: 2026-12-13
updated: 2026-12-13
pipeline_version: 1.0.10
model: alibaba-token-plan/deepseek-v4.1-flash-1017
---
# Feature Specification: AirPlay to both outputs

**Feature Branch**: `rpi-dash-002-airplay-dual-output`

**Feature Code (FEAT)**: `AOUT`

**Created**: 2026-12-13

**Status**: Draft

**Input**: `docs/input/002-airplay-dual-output.md`

## User Scenarios & Testing *(mandatory)*

### User Story 1 - AirPlay from the iPad reaches the BTR5 and the HC35 (Priority: P1)

As the person in the room, I pick "RaspberryPi AirPlay" in the iPad's Control
Center and hear the music on the wired FiiO BTR5 **and** on the HOCO HC35
speaker at the same time, with no echo between them.

**Why this priority**: it is the whole point of the feature; today the speaker
stays silent on AirPlay.

**Independent Test**: with `/etc/asound.conf` pointing at the BTR5 and MPD
playing, start an AirPlay session from a client; observe two player processes on
the Pi (one on `default`, one on `bluealsa:DEV=<hc35>`), MPD stopped, and both
outputs audible.

**Acceptance Scenarios**:

1. **Given** MPD is playing, **When** AirPlay audio starts, **Then** MPD stops,
   the delay stage drops the card within 250 ms, and the AirPlay stream opens
   `default`.
2. **Given** an AirPlay session is streaming, **When** I check the Pi, **Then**
   an `aplay` on `default` and an `aplay` on `bluealsa:DEV=<hc35>,PROFILE=a2dp`
   both run, fed with the same bytes.
3. **Given** the wired output is delayed by `delay_ms`, **When** AirPlay plays,
   **Then** the wired sink lags the Bluetooth sink by the same `delay_ms` and
   `level` applies to the wired path only (the speaker's AVRCP volume is its own).
4. **Given** an AirPlay session ends, **When** the receiver reports it (its
   `sessioncontrol` hook writes `0` to `/run/pi-dash/airplay.state`), **Then**
   both sinks are gone, the card and the A2DP transport are released, and MPD
   can play again without a service restart.

   The receiver keeps streaming keep-alive noise between tracks, so an audio
   level test cannot tell "paused" from "quiet music"; only the receiver's own
   session state can. A 3 s gap with no capture data at all is still treated as
   a dead session, so a crashed receiver cannot hold the outputs.
5. **Given** the loopback card is missing or the speaker is disconnected,
   **When** AirPlay audio arrives, **Then** the panel shows the resulting error
   and the wired output still plays if it can be opened.

### User Story 2 - See AirPlay on the dashboard (Priority: P2)

As the person debugging a silent speaker, I want the audio panel to say whether
AirPlay is streaming and which sink failed.

**Why this priority**: the failure is otherwise invisible — the iPad shows
playing while the Pi stays silent.

**Independent Test**: POST nothing; load `/frag/audio` while an AirPlay session
runs and while it idles; the AirPlay row reads `streaming` and `idle`.

**Acceptance Scenarios**:

1. **Given** an AirPlay session streams, **When** the audio panel polls,
   **Then** it shows `AirPlay streaming` and both sink names.
2. **Given** no AirPlay session, **When** the panel polls, **Then** it shows
   `AirPlay idle`.
3. **Given** a sink died (speaker off), **When** the panel polls, **Then** the
   error text appears in the panel and the page still renders.

### Edge Cases

- AirPlay starts while MPD's stage holds the card open → preemption, no silence.
- AirPlay stops mid-frame → the loopback read never returns a partial frame;
  bytes are carried between reads.
- The speaker disconnects mid-session → the BT sink dies, the wired sink keeps
  playing, and the panel shows the BT error.
- `snd-aloop` is loaded but a second AirPlay client takes the loopback → the
  stream is whatever is written; last writer wins (documented, not handled).

## Requirements *(mandatory)*

- **FR-001**: `shairport-sync` MUST output into an ALSA loopback card, S16_LE,
  44100 Hz, 2 channels, so no resampling is introduced after the receiver.
- **FR-002**: pi-dash MUST capture that loopback and route each AirPlay session
  to the wired ALSA `default` **and** to the configured BlueALSA A2DP device.
- **FR-003**: The wired AirPlay path MUST apply `delay_ms` and `level` from
  `/var/lib/pi-dash/shape.conf`, live, sharing the knobs with the MPD path.
- **FR-004**: The Bluetooth path MUST pass bytes unchanged (the speaker's own
  volume is the control) and MUST NOT be delayed.
- **FR-005**: On the first AirPlay sample after idle, pi-dash MUST free the card
  (delay stage release) and stop MPD before opening its sinks.
- **FR-006**: When the receiver reports the session ended (`airplay.state` is
  not `1`), or no capture data has arrived for 3 s, both sinks MUST be stopped
  and the state reset, so MPD can own the outputs again with no restart.
  Audio level MUST NOT be used to detect the session end.
- **FR-007**: Sink failures MUST be recorded and rendered in the audio panel;
  they MUST never abort the server or the capture loop.
- **FR-008**: The loopback capture device and the Bluetooth sink device MUST be
  configurable (`PI_AIRPLAY_DEVICE`, `PI_BT_SINK`) with documented defaults.
- **FR-009**: Flash (`scripts/pi-sd-setup.sh`) and deploy (`deploy/deploy.sh`)
  MUST both load `snd-aloop` and point `shairport-sync` at the loopback, so a
  fresh card and a deployed box behave the same.

### Key Entities

- **AirPlay route** — capture device, Bluetooth sink, MPD host/port; the state
  the router needs to take over the outputs.
- **AirPlay status** — streaming flag, per-sink live flags, error text, frames
  routed; what the panel renders.

## Success Criteria *(mandatory)*

### Measurable Outcomes

- **SC-001**: With MPD playing and the speaker connected, starting AirPlay leaves
  both outputs playing within 2 s, with no service restart and no manual step.
- **SC-002**: `pgrep -x aplay` shows exactly two players during an AirPlay
  session (one per sink) and none 2 s after it ends.
- **SC-003**: `delay_ms` applied to AirPlay equals the MPD path's value at the
  same moment (same knob, read live).
- **SC-004**: `cargo test` and `cargo clippy --all-targets` pass with the new
  module, and the deployed binary still serves `/` and `/frag/audio`.