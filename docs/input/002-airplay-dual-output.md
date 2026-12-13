# AirPlay to both outputs, with the wired one delayed to match the Bluetooth one

**Slug**: `002-airplay-dual-output`
**Requested**: 2026-12-13
**Size**: medium (`src/host/airplay.rs` new, `shape.rs` one exported release,
`deploy/deploy.sh` and the cloud-init template, one panel row)

## Problem

MPD plays to both outputs: its `USB DAC` output is a `pipe` into
`/run/pi-dash/card.pcm`, where the pi-dash delay stage holds it for `delay_ms`
and applies `level` before `aplay -D default`; its `HOCO HC35` output is a
BlueALSA A2DP sink. The A2DP link lags about a second, which is why the stage
delays the wired path.

AirPlay does not. `shairport-sync` owns ALSA `default` directly, so on AirPlay:

- the FiiO BTR5 plays and the HOCO HC35 stays silent,
- the receiver and the delay stage fight over the card (the stage only lets go
  after 1.5 s of silence, so AirPlay often cannot open it at all),
- there is no way to delay the wired path to line it up with the speaker.

## Goal

One AirPlay session plays out of **both** the wired output and the Bluetooth
speaker, with the wired path delayed and levelled by the same live knobs the
MPD path uses, and without either player starving the other.

## Scope

1. `shairport-sync` outputs into an ALSA loopback (`snd-aloop`) instead of the
   card, at 44100 Hz S16_LE stereo — the format the stage already works in.
2. pi-dash captures that loopback, and for every AirPlay session:
   - takes the card from the delay stage and stops MPD, so the A2DP transport
     and `default` are free,
   - plays the stream to `default` through the delay line (`delay_ms`, `level`),
   - plays the same bytes to the Bluetooth speaker through
     `aplay -D bluealsa:DEV=<mac>,PROFILE=a2dp`,
   - releases both sinks after 1.5 s of silence so MPD can play again,
3. the audio panel shows whether AirPlay is streaming and any sink error,
4. flash and deploy both load `snd-aloop` and point `shairport-sync` at it.

## Constraints

- No new Rust dependency: capture is an `arecord` child, sinks are `aplay`
  children, exactly like the existing stage.
- The Pi's card (`default` → `/etc/asound.conf`) keeps following the existing
  card switch; the AirPlay path must never hard-code a card number.
- The Bluetooth sink device comes from configuration (the speaker MAC is not a
  constant of the program).
- A missing loopback card or a dead speaker must show as an error in the panel,
  never take the dashboard down.

## Out of scope

- Mixing MPD and AirPlay at the same time (AirPlay takes the output; MPD stops).
- AirPlay *video* mirroring (shairport-sync is audio only).
- More than one Bluetooth sink.