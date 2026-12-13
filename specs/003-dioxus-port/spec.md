---
artifact: spec
feature: 003-dioxus-port
feat_code: DIOX
status: draft
spec_version: 1
created: 2026-12-14
updated: 2026-12-14
pipeline_version: 1.0.10
model: alibaba-token-plan/deepseek-v4.1-flash-1017
---
# Feature Specification: Dioxus client for the dashboard, replacing topcoat SSR + fragment polling

**Feature Branch**: `rpi-dash-003-dioxus-port`

**Feature Code (FEAT)**: `DIOX`

**Created**: 2026-12-14

**Status**: Draft

**Input**: `docs/input/003-dioxus-port.md`

## User Scenarios & Testing *(mandatory)*

### User Story 1 - A control I am touching stays where I put it (Priority: P1)

As the person holding a phone in one hand, I want a slider or number field to
keep my value while the panel's live data refreshes, so setting a per-speaker
delay or a volume does not get reverted under my thumb.

**Why this priority**: this is the reported bug that motivates the port - a
fragment that arrives mid-drag re-renders the input and the browser snaps it
back to the server's value.

**Independent Test**: run the binary with a stub host layer, load `/audio`, drag
`delay_ms` with a synthetic pointer sequence while the live poll ticks, and
assert the input's value follows the pointer and the submitted value is the one
dragged.

**Acceptance Scenarios**:

1. **Given** the audio panel is open, **When** a live refresh arrives while a
   range input is being dragged, **Then** the input keeps the dragged value and
   the rest of the panel updates.
2. **Given** I typed `850` into a delay field, **When** the 2 s refresh runs,
   **Then** the field still shows `850`, and pressing `Set` submits `850`.
3. **Given** a form posts an action, **When** the action succeeds, **Then** only
   the components that own the changed data re-render; the page URL, scroll
   position and any other field's value are unchanged.

---

### User Story 2 - Every existing page and action still works (Priority: P1)

As the person using the dashboard, I want the same seven pages at the same URLs
with the same actions, so the port is invisible in use.

**Why this priority**: a port that loses an action is a regression, and the
actions are the product.

**Independent Test**: drive all 31 actions against the stub host layer and
assert the resulting state; compare each page against the current build's
markup semantics.

**Acceptance Scenarios**:

1. **Given** the dashboard is running, **When** I request `/`, `/library`,
   `/browse`, `/bluetooth`, `/wifi`, `/system` and `/calibrate`, **Then** each
   returns server-rendered HTML containing that panel's content in the first
   response, before any wasm runs.
2. **Given** JavaScript is disabled, **When** I load `/` and press `Next`,
   **Then** the action still executes and the page renders the new track
   (progressive enhancement: actions are form POSTs that also work as server
   functions).
3. **Given** the action set of the current build (player 6, audio 7, bluetooth
   4, calibrate 10, library 1, wifi 3), **When** I post each one with valid
   input, **Then** each returns the same effect and the same success/error shape
   it does today.
4. **Given** MPD, `bluetoothctl`, `nmcli`, `amixer` or `vcgencmd` is missing,
   **When** I load the page that uses it, **Then** that panel shows its error
   strip and the other panels render normally.

---

### User Story 3 - The measurement page runs in the client bundle (Priority: P2)

As the person calibrating speakers, I want the chirp recorder, the streaming
measurement and the per-speaker sliders to be one client-side program, so a
measurement run cannot be interrupted by a page refresh.

**Why this priority**: it is the most interactive page and the one that today
carries 19 KB of hand-written JS plus five fragment routes.

**Independent Test**: with a fake `MediaRecorder`/`AudioContext` in a headless
browser, load `/calibrate`, start a run, feed a synthetic recording, and assert
the posted pairs and the rendered results.

**Acceptance Scenarios**:

1. **Given** a phone on a secure origin, **When** I press `Start` on the measure
   page, **Then** the microphone opens once and the run continues until I press
   `Stop`, with the stream holding the outputs for the whole run.
2. **Given** a take with five chirps, **When** the run stops, **Then** the
   detected pairs are computed in the client bundle and posted to the server,
   and one frame of the page shows the median per speaker with its spread.
3. **Given** the page is open on an insecure origin (`http://192.168.0.104:8080`),
   **When** the component finds no `mediaDevices`, **Then** it renders an error
   naming the secure-context cause and no microphone call is attempted.

---

### User Story 4 - Live panels without fragment polling (Priority: P2)

As the person watching the dashboard, I want now-playing, queue, system and
Bluetooth panels to refresh themselves from the server's data, not by swapping
pre-rendered HTML.

**Why this priority**: it removes the `/frag/*` surface (8 routes) that the port
exists to delete, while keeping the 2 s freshness the panels have today.

**Independent Test**: point the server at a stub MPD that changes state, open
`/`, and assert the rendered title changes within 2 s with no navigation.

**Acceptance Scenarios**:

1. **Given** `/` is open and MPD advances to the next track, **When** the poll
   interval elapses, **Then** the title/artist/progress update without a reload.
2. **Given** the tab is hidden, **When** ten poll intervals pass, **Then** no
   request is sent; a request is sent within one interval of the tab becoming
   visible.
3. **Given** the server stops answering, **When** a poll fails, **Then** the
   panel keeps its last values and shows a stale/error marker rather than
   blanking.

---

### User Story 5 - One static binary, deployed as it is today (Priority: P1)

As the person who flashes and deploys this card, I want the Dioxus build to
produce one static armv7-musl binary with the wasm and CSS inside it, deployed
by the same script.

**Why this priority**: without it nothing lands on the Pi.

**Independent Test**: run `deploy/deploy.sh` against the Pi, then request `/`
through the LAN address and through the tunnel hostname.

**Acceptance Scenarios**:

1. **Given** a clean checkout, **When** I run `deploy/deploy.sh`, **Then** it
   builds the wasm client, embeds it, cross-compiles the armv7-musl binary, and
   rolls out to the Pi with the unit `active`.
2. **Given** the deployed binary, **When** I request any page with the network
   offline after first load, **Then** no page requests an external stylesheet,
   font, script or CDN.
3. **Given** the card, **When** the dashboard has been up for a day, **Then**
   resident memory stays below the 64 MB the topcoat build uses, and a cold page
   load over the LAN finishes in under 2 s on a phone.

### Edge Cases

- Hydration never runs (wasm blocked, old browser) → the server-rendered page
  stays readable and its forms still post; nothing is left in a loading state.
- A server function returns an error → the component shows the message inline
  and keeps the values it had; no blank panel, no panic, no bare 500.
- A slider is dragged but not submitted, then the poll arrives → the slider
  keeps the dragged value until the form is submitted or the panel is left.
- Two clients change the same setting → the second poll shows the stored value;
  the next action wins, no lost-update ambiguity between two open tabs.
- Microphone permission denied, or a take with zero detected chirps → visible
  message, the run stops, the outputs are released.
- `MediaRecorder` missing but `mediaDevices` present (older WebView) → the
  recorder reports it by name instead of throwing.
- A run is stopped and AirPlay starts → the hold releases and the receiver takes
  the outputs (already implemented server-side; the client must not fight it).
- Bundle larger than the 3 MB budget → the deploy fails loudly rather than
  shipping a slow first paint.
- `basic auth` on the public host and no auth on the LAN → unchanged, including
  for server functions and assets.

## Requirements *(mandatory)*

### Functional Requirements

**Framework and build**

- **RPI-DIOX-FR-001**: `src/app/**` MUST be a Dioxus 0.7 fullstack application
  (SSR + hydration) with the router serving `/`, `/library`, `/browse`,
  `/bluetooth`, `/wifi`, `/system`, `/calibrate`, and it MUST keep the current
  URL scheme.
- **RPI-DIOX-FR-002**: `src/host/**` MUST stay framework-free and unchanged in
  behaviour; its 125 tests MUST keep passing without modification beyond the
  renames the port forces.
- **RPI-DIOX-FR-003**: Every current action MUST become a `#[server]` function
  with the same inputs, side effects and result: player `command`, `volume`,
  `seek`, `play`, `add`, `load`; audio `volume`, `mute`, `level`, `delay`,
  `sink`, `output`, `card`; bluetooth `volume`, `power`, `scan`, `action`;
  calibrate `begin`, `solo`, `play`, `chirps.wav`, `chirps/start`,
  `chirps/stop`, `measure`, `apply`, `cancel`; library `rescan`; wifi `scan`,
  `connect`, `disconnect`.
- **RPI-DIOX-FR-004**: The server MUST be a single static
  `armv7-unknown-linux-musleabihf` binary with the wasm client, the CSS, the
  icons and the manifest embedded; it MUST serve the client bundle and the
  server functions itself, with no Node, python or separate asset directory on
  the card.
- **RPI-DIOX-FR-005**: `deploy/deploy.sh` MUST build both artefacts
  (`wasm32-unknown-unknown` + `wasm-bindgen`, then the armv7 build), MUST fail
  when the compressed bundle exceeds 3 MB, and MUST keep its current rollout,
  restart and health-check steps.
- **RPI-DIOX-FR-006**: The build MUST NOT require `dx` or any tool outside the
  NixOS-provided set (`cargo-zigbuild`, `wasm-bindgen-cli`, the rust targets);
  `dx` MAY be used by a developer but not by the deploy path.

**Client behaviour**

- **RPI-DIOX-FR-007**: A control's value MUST be client state: a live refresh or
  a re-render MUST NOT overwrite an input the user has changed and not
  submitted, and a drag MUST NOT be interrupted by a network round trip.
- **RPI-DIOX-FR-008**: Live data (player, queue, system, bluetooth, audio,
  wifi, calibrate status) MUST come from server functions polled at 2 s,
  paused while `document.hidden`, resumed on visibility, and MUST keep the last
  good values with an error marker when a poll fails.
- **RPI-DIOX-FR-009**: The fragment surface MUST be gone: no `/frag/*` route,
  no HTML partials, no `innerHTML` swap, and no page-level `<script src>`
  bundle besides the Dioxus wasm loader.
- **RPI-DIOX-FR-010**: Actions MUST still work without wasm: each action MUST
  be reachable as a plain form POST on the page that owns it, and MUST answer
  with a redirect and a flash message when posted without the client runtime.
- **RPI-DIOX-FR-011**: The microphone recorder MUST live in the wasm client
  (web-sys `MediaRecorder`/`AudioContext`), replacing `assets/calibrate.js`; it
  MUST detect chirps, expose a start/stop streaming run, post the pairs, and
  report an insecure origin (`mediaDevices` absent) by name.
- **RPI-DIOX-FR-012**: The player page MUST keep its artwork route, its
  progress display and its queue window, and MUST NOT refetch the queue on every
  volume change.
- **RPI-DIOX-FR-013**: Basic auth MUST apply to the public host the same way it
  does now, and every server function and the wasm bundle MUST sit behind the
  same edge rules (no auth on the LAN).

**Visual and layout**

- **RPI-DIOX-FR-014**: The visual language, tokens, responsive breakpoints and
  PWA manifest MUST be the current ones; the port MUST NOT change the design.
- **RPI-DIOX-FR-015**: A panel that fails MUST render an inline error strip
  quoting the underlying message, never a blank page or a 500 without content.

**Verification**

- **RPI-DIOX-FR-016**: The app MUST carry component tests for the logic it owns
  (form state, poll backoff, chirp pairing, error rendering) and keep
  `cargo test` green; the host suite stays the source of truth for host data.
- **RPI-DIOX-FR-017**: Parity MUST be checked per panel against a recorded
  response of the current build, so a ported page can be diffed rather than
  eyeballed.

### Key Entities

- **Panel state**: player, queue, audio sinks, bluetooth devices, wifi
  networks, system vitals, calibrate run - each a client signal fed by one
  server function returning the same struct the host layer already produces.
- **Form draft**: the per-control client value (delay, level, volume, seek,
  SSID, password) that outlives a refresh until submitted.
- **Recorder**: microphone stream, recording chunks, decoded samples at 4 kHz,
  detected chirps, pairs, per-speaker median and spread.
- **Bundle**: wasm client bytes + wasm-bindgen glue + CSS + icons, embedded in
  the binary and served with the right content types.

## Success Criteria *(mandatory)*

### Measurable Outcomes

- **RPI-DIOX-SC-001**: All seven pages render in the first response with wasm
  blocked, and all 31 actions succeed both as server functions and as plain
  form posts.
- **RPI-DIOX-SC-002**: A drag on any range input survives ten live refreshes;
  the submitted value equals the dragged value, verified by a browser test.
- **RPI-DIOX-SC-003**: Reaction to a state change on the server arrives at the
  open page within 2 s, with zero full-page reloads during five minutes of use.
- **RPI-DIOX-SC-004**: The deployed binary is a static armv7-musl ELF, the
  compressed client bundle is under 3 MB, and a cold load over the LAN is under
  2 s on a phone.
- **RPI-DIOX-SC-005**: Resident memory after a day stays under the topcoat
  build's 64 MB, and no page requests an external asset.
- **RPI-DIOX-SC-006**: `cargo test` covers the app's own logic and the host
  suite unchanged; `clippy --all-targets` is clean on both targets.

## Assumptions

- `dioxus 0.7.10` stays the version for the port (the spike built it for both
  targets); a newer major is a separate feature.
- The card stays 32-bit armv7, and `wasm-bindgen-cli` 0.2.130 from nixpkgs
  matches the lock, so the deploy script needs no `cargo install`.
- The phone browser is a current Chrome/WebView with wasm and `MediaRecorder`;
  the measurement page is only usable on a secure origin, which the tunnel
  hostname provides.
- The host layer keeps its current process timeouts and CLI tools; the port does
  not change how the Pi is driven.