# Research - 003-dioxus-port

**Question**: which client architecture removes the two reported failures (a
live refresh that reverts a control the user is touching, a page reload on every
`Set`) while keeping one static armv7-musl binary on a 1 GB Pi 3B?

## Alternatives considered

| approach | what it gives | why not chosen |
|---|---|---|
| **Dioxus 0.7 fullstack** (chosen) | Rust component tree on both sides: SSR for the first paint, hydration, `#[server]` functions, signals so a control owns its value | wasm bundle on the card, and a macro-heavy API to learn - accepted |
| Leptos SSR + islands | also Rust, SSR + hydrate, same server-function shape | different macro and island model, and its armv7-musl fullstack server was not verified here; the decision would rest on an unmeasured claim |
| keep topcoat, fix the client JS (status quo + `hx-*`) | cheapest: hold the panel on `pointerdown`, stop swapping a node under a finger | the state still lives in HTML that is replaced; every new control costs a fragment route plus a handler (that is how the panel got here) |
| Next/React SSR | biggest ecosystem | Node on the card or a second runtime to keep in sync - violates the one-binary constraint |
| SPA on the Pi's JSON API | simple client | first paint becomes a blank document; slow on a phone over Tailscale; loses the no-JS fallback |

## Dioxus 0.7 facts confirmed from the 0.7 docs (context7: `/dioxuslabs/docsite`)

- Features are `dioxus/server` and `dioxus/web` (the 0.6 `dioxus/axum` name is
  gone); `fullstack` + `router` is the base feature set.
- `dioxus::serve(|| async { dioxus::server::router(app) })` hands back an
  `axum::Router` that a custom `main` can extend before binding.
- The router is documented as the equivalent of
  `.register_server_functions().serve_static_assets().fallback(get(render_handler).with_state(RenderHandleState::new(cfg, app)))`,
  so each piece can be mounted by hand - which is what embedding the wasm
  without `dx` needs.
- `ServerFunction::collect()` yields `(method, path)` per function, so the
  server-function routes can be asserted in a test.
- `dioxus::launch` reads `IP`/`PORT`; a custom `main` binds whatever it likes.

## Spike (this host, 2026-12-14, recorded in `docs/input/003-dioxus-port.md`)

| question | result |
|---|---|
| server on the card | `cargo zigbuild --target armv7-unknown-linux-musleabihf --features server` → static ELF32 ARM, 2.6 MB (today's binary 4.2 MB) |
| wasm without `dx` | `cargo build --release --target wasm32-unknown-unknown --features web` → 1.9 MB pre-`wasm-bindgen` |
| tooling in nixpkgs | `wasm-bindgen-cli` 0.2.130 (the lock's version), `dioxus-cli` 0.7.10 - `dx` is optional, not required |
| router + server functions | both compile for both targets |

## Asset delivery

Today the app names each asset's bytes in its URL (`src/app/assets.rs`,
`?v=<fnv8>`) because a page left mounted across a deploy kept running old
script. The wasm bundle is the same hazard at a larger scale - a stale
`app.js`/`app_bg.wasm` pair against a new server is exactly the mismatch that
breaks hydration. The port keeps that rule for every asset whoever built it:

- `assets/app.js`, `assets/app_bg.wasm`, `assets/style.css` served as
  `/assets/<name>?v=<fnv8 of the bytes>`, `immutable` on a matching `v`, `no-cache`
  otherwise;
- the hashed URL appears in the SSR document, so a reload after a deploy picks
  the new pair.

## Control state

The two managed-skill findings that shaped the design, both learned in this repo:

- a fragment swap that retires the node a finger is on kills the gesture: the
  fix must be that the node is never replaced, not that the poller checks first;
- the slider must not carry the field name (a range's typed twin does), and the
  range must have no `step` so a typed millisecond is not snapped.

In Dioxus the first becomes structural - a control renders from a signal that
only its own `oninput` writes, and the poll writes a *different* signal. The
component reads `draft.unwrap_or(server)`, so a refresh cannot move the control.
The second stays a markup rule.

## Left unverified (carried into the plan as tasks, not assumptions)

- the axum version dioxus 0.7.10 resolves to on this lockfile (read `Cargo.lock`
  in the first task rather than pinning a guess);
- the size of the eight-panel bundle after `wasm-bindgen` (the gate is 3 MB
  compressed, measured in the deploy task);
- cold render time of a hydrated panel on the Pi 3B (measured on the card).