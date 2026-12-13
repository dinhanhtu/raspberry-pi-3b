# Port the dashboard's rendering layer from topcoat SSR to Dioxus

**Slug**: `003-dioxus-port`
**Requested**: 2026-12-13
**Size**: large (`src/app/**` rewritten, `src/host/**` untouched,
`deploy/` gains a wasm build step)

## Problem

Every panel is server-rendered by topcoat (`#[page]`/`#[route]` in `src/app/`,
4.4k lines) and the interactive parts are patched with fetched fragments and
hand-written JS (`src/app/calibrate_js.rs`, `src/app/live_js.rs`). That split is
where the panel's remaining bugs live: a re-render that arrives while a slider
is being dragged resets it, a form post redraws the whole page, and every new
control costs a fragment route plus a JS handler.

I want the client to be a Rust component tree - Dioxus - so state, sliders and
live values are one reactive tree, and the server only serves data.

## Goal

`src/app/` becomes a Dioxus fullstack app: server-side rendering on first paint,
hydration on the client, server functions for everything the page currently
does with a form post or a fragment fetch. The Pi still serves one static
armv7-musl binary with the wasm bundle and the CSS compiled in, on `:8080`, over
the same tunnel and the same Basic-auth edge.

## Scope

1. Keep `src/host/**` exactly as it is: system, audio, calibration, library,
   MPD client, config. It has no framework in it, and its 125 tests carry over.
2. Replace `src/app/**` with Dioxus components per panel - now playing, queue,
   library, audio, Bluetooth, Wi-Fi, system, calibrate - and `#[server]`
   functions replacing `src/app/act/**`.
3. One Dioxus entry point serves the pages, the `/act/*` endpoints and the
   assets; no fragment routes (`/frag/*`) and no page-level JS files survive.
4. `deploy/deploy.sh` builds two artefacts: the wasm client (host, `dx` or
   `cargo build --target wasm32-unknown-unknown` + `wasm-bindgen`) and the
   static armv7-musl server that embeds it, then rolls out as it does now.

## Constraints

- The binary stays static armv7 musl: no glibc, no system wasm runtime, no Node
  on the card. The wasm is embedded in the binary, served from `:8080`.
- One 1 GB Pi 3B: SSR must not hold a render per connected client longer than
  the request, and the bundle has to stay small (target < 3 MB compressed,
  a phone on the LAN, not a CDN).
- Basic auth on the public hostname and no auth on the LAN stay as they are.
- `cargo test` stays green throughout: the host tests run unchanged, the app
  gets component tests where a component owns logic worth testing.
- No new runtime dependency on the card (no tokio thread per panel, no
  separately deployed wasm file to keep in sync with the binary).

## Risks to settle before the rewrite starts

1. Does `dioxus-fullstack`'s server side cross-compile to
   `armv7-unknown-linux-musleabihf` with zig as the linker? (`cargo zigbuild`)
2. Does the wasm client build without `dx` (plain cargo + wasm-bindgen), so the
   deploy script stays a single shell file?
3. How big is the hydrated bundle for these eight panels, and how long does a
   cold panel take to render on a Pi 3B?
4. Which Dioxus version, and does its router cover the existing paths
   (`/`, `/library`, `/calibrate`, `/act/*` as server functions)?

## Spike (2026-12-14, this host)

A throwaway crate (`dioxus 0.7.10`, features `fullstack` + `router`, one
component and one `#[server]` function) answered 1-4:

| question | result |
|---|---|
| server cross-builds for the card | yes - `cargo zigbuild --target armv7-unknown-linux-musleabihf --features server`, `ELF 32-bit ARM, statically linked, stripped`, 2.6 MB (pi-dash is 4.2 MB today) |
| wasm client without `dx` | yes - `cargo build --release --target wasm32-unknown-unknown --features web`, 1.9 MB before `wasm-bindgen` |
| packaging | nixpkgs already carries `wasm-bindgen-cli` 0.2.130 (the version in the lock) and `dioxus-cli` 0.7.10, so no `cargo install` in `deploy.sh` |
| router/server functions | `dioxus-router` and `dioxus-fullstack` compile for both targets; `#[server]` needs the `server` feature only on the server build |

So the constraint that matters - one static armv7-musl binary with the wasm
inside it - holds. What is left before the rewrite is measurement on the card
(cold render time, bundle over the LAN) and the migration order itself.