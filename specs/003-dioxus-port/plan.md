---
artifact: plan
feature: 003-dioxus-port
feat_code: DIOX
status: draft
spec_version: 1
created: 2026-12-14
updated: 2026-12-14
pipeline_version: 1.0.10
model: alibaba-token-plan/deepseek-v4.1-flash-1017
---
# Implementation Plan: Dioxus client for the dashboard

**Branch**: `rpi-dash-003-dioxus-port` | **Date**: 2026-12-14 | **Spec**: `specs/003-dioxus-port/spec.md`

**Input**: `docs/input/003-dioxus-port.md`, `specs/003-dioxus-port/{spec.md,clarifications.md,research.md}`

Data model: none (no schema change; the host layer's structs are the shapes)
Contracts: see `contracts/internal.md` — RPI-DIOX-CT-001…004

## Summary

Replace `src/app/**` (topcoat SSR + 8 fragment routes + 2 hand-written JS files,
3 131 lines) with a Dioxus 0.7 fullstack app: server-rendered first paint,
hydrated component tree, `#[server]` functions per panel, and the microphone
recorder compiled into the wasm client. `src/host/**` and its 125 tests do not
move. Both front-ends live in one crate behind a cargo feature so the Pi keeps a
deployable build until the last panel has parity; then the topcoat feature is
deleted. The deploy path builds the wasm bundle with plain `cargo` +
`wasm-bindgen` (no `dx`), embeds it, and cross-compiles the same
static armv7-musl binary as today.

## Technical Context

**Language/Version**: Rust 1.100, edition 2024, two targets from one crate:
`armv7-unknown-linux-musleabihf` (server) and `wasm32-unknown-unknown` (client).
**Primary Dependencies**: `dioxus = "=0.7.10"` (features `router`, `fullstack`;
`server` on the server build, `web` on the client build), the `axum` version that
resolves with it (read from `Cargo.lock` in task INFRA-001, not guessed),
`tokio` (already present via topcoat), `serde`/`serde_json`, `wasm-bindgen`,
`wasm-bindgen-futures`, `web-sys` (`MediaRecorder`, `MediaDevices`,
`MediaStream`, `AudioContext`, `Blob`, `DataView`), `js_sys`.
**Storage**: none. The host layer reads `/proc`, the minidlna index and host
tools exactly as today.
**Testing**: `cargo test` on the host (host suite unchanged + app state tests),
`cargo test --target wasm32-unknown-unknown` for the client-side logic that has
no DOM, plus one headless-browser check per story at verify time.
**Target Platform**: Pi 3B, Debian trixie armhf; client: current Chrome/WebView.
**Performance Goals**: first paint from the server alone (no wasm wait); a panel
poll ≤ 1 host call every 2 s; hydration bundle under 3 MB compressed; cold load
over the LAN under 2 s on a phone.
**Constraints**: one static binary with the bundle inside; no Node on the card;
no external asset request; every host subprocess argv-only with today's
timeouts; files under 200 lines.
**Scale/Scope**: one box, one user, 7 pages, 31 actions, 8 live panels.

## Constitution Check

No `specs/constitution.md` in this repo; `.em-sdd/rules.json` is the gate.

| rule | plan |
|---|---|
| `file_max_lines: 200` | crate layout below keeps every file under it; panels split per page |
| `require_tests_on_change: true` | every task ships its tests in the same commit; app state logic tested without a DOM |
| `no_new_dependency_without_justification: true` | `dioxus`, `wasm-bindgen`, `web-sys` justified in Dependencies - and the port *removes* topcoat at the end |
| `comments: why_only` | component comments explain the draft-state rule, nothing else |
| `no_refactor_outside_scope` | `src/host/**` untouched; `deploy/` gains one build step |
| `lint_scope: changed_files_only` | `cargo fmt` + `clippy --all-targets` on both targets |

**Gate result: PASS.**

## Design Approach & Standards

- **Solution fit**: the failure being fixed is *ownership of control state*. HTML
  that the server re-renders cannot hold a value a finger is dragging, and the
  workaround (hold the swap while a pointer is down) is a race, not a rule. A
  component that owns its draft value makes the failure impossible by
  construction. Everything else in the app is kept: same URLs, same host layer,
  same CSS, same deploy shape.
- **Design patterns**

| pattern / anti-pattern | decision | reason |
|---|---|---|
| Signal-owned draft state (`Draft<T>`) | APPLY | the one structural fix for FR-007; one type, used by every control that can be touched before it is submitted |
| Feature-gated front-end swap | APPLY | keeps the Pi deployable through the migration (clarifications C1) - a build-time interface, not a runtime abstraction |
| Server function per panel | APPLY | one read shape per panel, shared with the form-post fallback by calling the same host function |
| God component / one giant `App` | AVOID | eight panels in one component is how the current files grew; one module per panel, each under 200 lines |
| Global mutable client state | AVOID | state lives in the page component that owns it; no cross-panel signal bus |
| Generic "fetch anything" client helper | SKIP | each panel has one typed function; a generic helper buys nothing and hides the types |

- **Status codes / interface semantics** (CT-001…004): pages and assets `200`;
  hashed asset match `immutable`, mismatch `no-cache`; form posts `303` with
  `?ok=`/`?err=`; server functions `200` with a typed result (`Err(String)` in
  the body, not a status); `/healthz` `200`; no `/frag/*` after the port.
- **C4**: `specs/003-dioxus-port/architecture.html`, rendered from
  `architecture.json` (17 elements, 12 relationships) - Context shows the user,
  the tunnel edge, the receiver and the host tools; Container shows the server,
  the wasm bundle and the temporary topcoat front-end; Component shows the host
  layer, the server functions, the form-post fallback, the hashed assets and the
  panel components; Code names the two places the reported bug is decided
  (`Draft<T>`, `calib::pairs`).

### Crate layout (every file < 200 lines)

```text
Cargo.toml            features: default = ["topcoat"], topcoat, dioxus-app, web, server
build.rs              copies the wasm-bindgen output (or empty placeholders) for include_bytes
src/main.rs           cfg-selects the front-end; server binds PI_DASH_HOST/PI_DASH_PORT
src/host/**           UNCHANGED (125 tests)

# --- shared by both front-ends ---
src/config.rs         UNCHANGED
src/exec.rs           UNCHANGED

# --- dioxus client + server ---
src/dx/main.rs        #[tokio::main] axum: dioxus::server::router + /act/* + assets + /art
src/dx/routes.rs      the seven page components registered in the router
src/dx/assets.rs      include_bytes! + fnv8 url() (same rule as today's assets.rs)
src/dx/api.rs         #[server] panel_* functions (CT-001) -> host layer
src/dx/act.rs         /act/<panel>/<action> form posts (CT-002) -> same host functions
src/dx/shell.rs       layout, nav, tab bar, error/flash strip
src/dx/draft.rs       Draft<T>: unsent value + server value, one reducer
src/dx/poll.rs        poll loop: 2 s, document.hidden pause, last-good value
src/dx/panel/{player,audio,bluetooth,wifi,system,library,browse}.rs
src/dx/panel/calibrate.rs        run state, per-speaker sliders (CT-004)
src/dx/recorder.rs               web-sys MediaRecorder + AudioContext decode
src/dx/recorder/pairs.rs         wasm-side wrapper over host::calib::pairs
assets/style.css      UNCHANGED
assets/icons/*        UNCHANGED
```

The preview/parity fixtures live under `specs/003-dioxus-port/parity/` and are
committed (they are the "before" of the port).

## File Changes

| file | action | change |
|---|---|---|
| `Cargo.toml` | MODIFY | dioxus dependencies + the four features; topcoat trimmed to a feature, deleted at the end |
| `build.rs` | CREATE | stage the wasm assets for `include_bytes!`, empty placeholders when absent (SSR-only build) |
| `src/main.rs` | MODIFY | `#[cfg(feature = "dioxus-app")]` dispatch; topcoat path untouched |
| `src/dx/**` | CREATE | the 15 files above |
| `src/app/**` | DELETE (last task) | 3 131 lines, 8 fragment routes, `calibrate.js`, `live.js` |
| `assets/calibrate.js` | DELETE | replaced by `src/dx/recorder.rs` |
| `assets/live.js` | DELETE | replaced by `src/dx/poll.rs` |
| `deploy/deploy.sh` | MODIFY | build wasm → `wasm-bindgen` → armv7 build; size gate 3 MB compressed |
| `scripts/pi-sd-setup.sh` | MODIFY | flash path ships the same binary (no behavioural change) |
| `specs/003-dioxus-port/parity/*.json` | CREATE | recorded expectations per page, captured from the topcoat build |

## Reuse Table

| Element | Decision | Target (inventory id) | Justification (required for NEW) |
|---------|----------|------------------------|-----------------------------------|
| host layer (system, audio, library, bluetooth, wifi, calib, airplay, mpd) | REUSE | `host_layer@src/host/` | framework-free, 125 tests, no behaviour change |
| platform helpers (`config`, `exec`) | REUSE | `exec@src/exec.rs`, `config@src/config.rs` | same argv/timeout contract |
| CSS, icons, manifest | REUSE | `style@assets/style.css`, `icons@assets/icon-*.png` | design must not change (FR-014) |
| asset URL hashing (`fnv8` + `?v=`) | EXTEND | `assets_url@src/app/assets.rs` | same rule, now over `include_bytes!` including the wasm |
| form-post action semantics (`/act/*`, `303 ?ok/?err`) | EXTEND | `act_routes@src/app/act/` | same paths and answers (CT-002), now validated per contract |
| MPD stub server for tests | REUSE | `mpd_stub@src/host/mpd/stub.rs` | server-function tests drive the same stub |
| systemd unit + hardening | REUSE | `unit@deploy/pi-dash.service` | unchanged |
| `Draft<T>` control state | NEW | — | no existing client state can outlive a refresh; the whole point of the port |
| panel poll loop (`poll.rs`) | NEW | — | replaces `assets/live.js`; visibility pause and last-good value are new rules |
| wasm recorder (`recorder.rs`) | NEW | — | replaces `assets/calibrate.js`; web-sys has no prior use in this repo |
| `build.rs` asset staging | NEW | — | nothing embeds a wasm bundle today |

## Build and deploy pipeline

```bash
# client (host toolchain target wasm32-unknown-unknown)
cargo build --release --target wasm32-unknown-unknown --no-default-features \
  --features dioxus-app,web
wasm-bindgen --target web --no-typescript \
  --out-dir target/wasm-assets target/wasm32-unknown-unknown/release/pi-dash.wasm
# server (embeds target/wasm-assets through build.rs)
cargo zigbuild --release --target armv7-unknown-linux-musleabihf \
  --no-default-features --features dioxus-app,server
gzip -c target/wasm-assets/pi-dash_bg.wasm | wc -c   # gate: < 3 MB
```

`wasm-bindgen-cli` 0.2.130 comes from nixpkgs (matches the lock); no `cargo
install`, no `dx`. The server binary serves the bundle itself, so nothing extra
is deployed.

## Testing strategy

- **Host suite**: unchanged, run on the host target; any failure is the port's.
- **App state (no DOM)**: `src/dx/draft.rs` and `src/dx/poll.rs` are pure
  reducers - `draft(server, typed)` returns the typed value, `poll_tick(hidden)`
  decides to skip. Unit tests cover: a poll never overwrites a draft; a submit
  clears it; hidden pauses, visible resumes; a failed poll keeps the last value.
- **Calibrate**: `host::calib::pairs` keeps its host tests and is the same
  function the wasm client runs; a wasm-target test feeds a synthetic take and
  asserts the pairs.
- **Contracts**: a test asserts every `/act/<panel>/<action>` path in CT-002 is
  mounted and answers `303` for a form post; `ServerFunction::collect()` is
  asserted to contain one function per panel in CT-001.
- **Parity (FR-017)**: `specs/003-dioxus-port/parity/` holds, per page, the
  recorded set of (form action paths, control names, headings, key labels) taken
  from the running topcoat build. A test renders the Dioxus page and asserts the
  same set - names and destinations, not markup.
- **Live**: deploy to the Pi, then headless checks at 390×844 for the three
  stories that involve a finger: drag survives the poll, `Set` does not
  navigate, and the measure page's recorder finds chirps in a played take.

## Complexity Tracking

| decision | simpler alternative | why rejected |
|---|---|---|
| cargo feature for two front-ends | a long branch | a branch leaves the Pi without a build to deploy while eight panels move; the feature keeps every step shippable |
| own asset handler instead of `serve_static_assets()` | use the framework's static serving | it serves from a `public` directory that `dx` produces; we build with plain cargo, so the bytes are embedded and hashed by us |
| `Draft<T>` instead of holding the poller | the current `pointerdown` hold | a hold is a race that a slow request or a second finger loses; the draft makes the value's owner explicit |
| recorder in web-sys | keep `calibrate.js` as one asset | a second language for the exact logic under test; the skill rule "no page-level JS files survive" is the port's goal |

## Dependencies

| dependency | why | cross-build check |
|---|---|---|
| `dioxus = "=0.7.10"` | the requested framework; `router` + `fullstack` | spike: both targets build |
| `axum` (resolved) | the router `dioxus::server::router` returns; we extend it | same lockfile as dioxus |
| `wasm-bindgen` / `wasm-bindgen-futures` | client ABI + promise bridging | `wasm-bindgen-cli` 0.2.130 in nixpkgs matches the lock |
| `web-sys` (5 APIs), `js_sys` | microphone capture and decode in the client | wasm-only, no server cost |
| `serde` / `serde_json` | already present; server-function bodies and CT-004 payload | unchanged |

## Risks

1. **Hydration mismatch** - server and client rendering the same tree with
   different initial data. Mitigation: the first render uses only the SSR-passed
   panel data (`use_server_future` persists it), polls start after mount.
2. **`dioxus` 0.7 API drift inside the 0.7 line** - pin `=0.7.10`; the spa is
   already documented in research.md.
3. **Bundle size on armv7** - gate in the deploy script; if over, drop
   `dioxus-router` for a hand-rolled match on `window.location` (one panel gain,
   ~200 KB).
4. **Recorder parity** - the reference is the current JS detector and its
   measured behaviour on the user's phone; the plan keeps `calib::pairs` (the
   tested implementation the phone's samples already feed) rather than
   re-deriving the algorithm.

## Phase 0/1 outcome

Research settled the framework API, the build shape, and the asset rule; nothing
is left to spike. The plan proceeds to tasks: foundation (feature flag + build
glue), then shell + player, then the panels in the order the user touches them,
then the recorder, then delete the old front-end.