---
artifact: tasks
feature: 003-dioxus-port
feat_code: DIOX
status: draft
spec_version: 1
created: 2026-12-14
updated: 2026-12-14
pipeline_version: 1.0.10
model: unknown
---
# Tasks: Dioxus client for the dashboard

**Input**: `specs/003-dioxus-port/{spec.md,plan.md,research.md,contracts/internal.md,testcases.json}`

**Prerequisites**: plan.md (required), contracts/internal.md (required for every `[CT:*]` task), spec.md

**Organization**: phases follow the user stories; US5 (one static binary) gates the deploy, US2 is the
bulk of the port and is split per page group. Every task names the files it touches, and a file over
200 lines is a split signal.

**Progress (recorded findings)**:

- The current front-end is `src/app/**` (~3.4k lines of `topcoat`), the host layer is `src/host/**`
  (5.4k lines, 125 tests, framework-free) and it does not move.
- `deploy/deploy.sh` already cross-compiles one static armv7-musl binary with `zig cc`; the port keeps
  that path and adds the wasm artefact in front of it.
- The two reported defects (a poll reverting a held control, a page reload on `Set`) are reproduced
  by the existing build; the fix is structural, not a patch.
- **Path deviation (recorded in INFRA-001)**: the port cannot live in `src/app/` while the topcoat
  app owns `src/app.rs`, so the Dioxus half is `src/dx/` for the overlap. INFRA-005 renames it to
  `src/app/` as it deletes the old front-end; every later task's `src/app/<file>` means
  `src/dx/<file>` until then.
- **Measured (INFRA-001)**: `dioxus = "=0.7.10"` resolves with `axum 0.8.9` and `wasm-bindgen
  0.2.130`. Both halves compile: `--no-default-features --features server` (host) and `--target
  wasm32-unknown-unknown --features web`. The host layer's deps moved behind a `host` feature so a
  wasm build no longer pulls `rusqlite`/`libc`/`tokio`.
- **Measured (INFRA-002)**: release client is 1.6 MB on disk (wasm 1 483 554 bytes, 399 792 gzipped)
  against the 3 MB budget; `wasm-bindgen` is `0.2.130` from nixpkgs, the same version the crate
  resolves to, and `scripts/build-wasm.sh` refuses a CLI of another version. `strip = true` takes
  the `target_features` section with it, so the client build turns it off (the Pi binary keeps it).
  The deploy script gains the wasm step in INFRA-005, not before: until then the default build has
  the `server` feature off and embeds nothing, so building a bundle for it would be waste.
- **Measured (INFRA-003)**: 7 page fixtures plus their `data-live` fragments under `parity/`, and
  `parity/actions.json` names all 27 `POST /act/*` paths plus the one `GET`; 20 of the 27 appear in
  the captured HTML, the rest (5 `calibrate`, `player/play`, `wifi/connect`) are emitted into a form
  at request time. The plan's "31 routes" was an estimate: 27 is what the source registers.

## Reuse Table

| Element | Decision | Target (inventory id) | Justification (required for NEW) |
|---------|----------|------------------------|-----------------------------------|
| host layer (`system`, `audio`, `library`, `bluetooth`, `wifi`, `calib`, `airplay`, `mpd`) | REUSE | `host_layer@src/host/` | framework-free, 125 tests; FR-002 forbids changes |
| `exec`/`config` helpers | REUSE | `exec@src/exec.rs`, `config@src/config.rs` | same argv/timeout and env contract |
| design tokens, icons, manifest | REUSE | `style@assets/style.css`, `icons@assets/icon-*.png` | FR-014, design must not change |
| asset URL hashing | EXTEND | `assets_url@src/app/assets.rs` | same `?v=<hash>` rule, now over `include_bytes!` incl. the wasm |
| `/act/*` form-post semantics | EXTEND | `act_routes@src/app/act/` | same paths and 303 answers (CT-002), validated per contract |
| MPD stub for tests | REUSE | `mpd_stub@src/host/mpd/stub.rs` | both surfaces test against it |
| systemd unit + `deploy.sh` cross-build | REUSE | `unit@deploy/pi-dash.service`, `deploy@deploy/deploy.sh` | unchanged rollout, one extra build step |
| `Draft<T>` control state | NEW | — | no existing client state can outlive a refresh |
| panel poll hook (`live.rs`) | NEW | — | replaces `assets/live.js`; visibility pause and last-good value are new rules |
| wasm recorder (`recorder.rs`) | NEW | — | replaces `assets/calibrate.js`; `web-sys` has no prior use here |
| `build.rs` bundle staging | NEW | — | nothing embeds a wasm bundle today |

## Phase 1: Setup (Shared Infrastructure)

**Purpose**: declare the two targets, teach the build to embed the client bundle, and record what
"parity" means before anything moves.

- [x] RPI-DIOX-INFRA-001 [US5] Add the `dioxus`/`web`/`server` features and deps to `Cargo.toml`, keeping `topcoat` default until the port lands; pin `dioxus = "=0.7.10"` and take `axum` from the resolved lock (~10m, ~12k tok, human ~1h)
- [x] RPI-DIOX-INFRA-002 [P] [US5] Build glue for the client bundle: `scripts/build-wasm.sh` (`cargo build --target wasm32-unknown-unknown --features web` + `wasm-bindgen --target web`), `build.rs` that embeds `target/wasm-bindgen/` bytes and substitutes empty placeholders for a host-only build, and `src/app/assets.rs` hashing each embedded asset into `?v=<sha8>` (~20m, ~18k tok, human ~2.5h)
- [x] RPI-DIOX-INFRA-003 [P] [US2] Capture parity fixtures from the current topcoat build into `specs/003-dioxus-port/parity/<page>.json`: form action paths, field names, headings, labels, `data-*`-free assertions, one file per page (~10m, ~8k tok, human ~1h)

**Phase estimate**: ~3 tasks, ~13m AI time, ~38k tokens, human ~4.5h

---

## Phase 2: Foundational (Blocking Prerequisites)

**Purpose**: the shell, the two action surfaces and the page routes. Nothing in Phase 3+ can be
verified before these exist.

**⚠️ CRITICAL**: no panel task starts before Phase 2 is green.

- [x] RPI-DIOX-BE-001 [CT:RPI-DIOX-CT-002] `src/app/act/mod.rs`: the 31 `POST /act/<panel>/<action>` routes, parsing form fields, calling the host layer and answering `303 /<page>?ok=<msg>` or `?err=<msg>`; a stub host layer (`src/app/act/stub.rs` behind `cfg(test)`) drives the tests (~25m, ~28k tok, human ~3.5h)
      *Landed under `src/dx/act/`: 29 routes (player 6, audio 7, bluetooth 4, calibrate 8, library 1, wifi 3) merged in front of the SSR fallback. The acceptance rules are pure and tested in `src/dx/act/rules.rs` (that is the `cfg(test)` stub's job, without a stub: a refusal never reaches the host layer), the destination rules are shared with topcoat in `src/reply.rs`, `src/model::Reply` is the measurement contract both front-ends write, `src/scans.rs` moved up so the rescan/scan cache is shared, and `host::calib::wake_for` holds the wake estimate once. Verified live: every route answers 303 + `?err=` (or JSON) against a stub PATH, no page navigates, unknown action and `GET` on an action answer 405.*
- [x] RPI-DIOX-BE-002 [CT:RPI-DIOX-CT-001] `src/app/data.rs`: the `#[server]` read functions (`player`, `queue`, `library`, `browse`, `bluetooth`, `wifi`, `system`, `audio`, `calibrate`) and their result structs, plus `src/app/reply.rs` for the ok/error envelope (~18m, ~20k tok, human ~2.5h)
      *Landed under `src/dx/`: the nine reads in `api.rs` (`panel_*`), the envelope in `read.rs` (`Read<T> { value, error }`, `error` skipped when absent) and the payloads in `read.rs` + `read/{audio,bluetooth,wifi,library,calib}.rs`. The payloads are wire structs, not the host structs: the wasm client is built without the `host` feature and cannot see `crate::host`/`crate::mpd` at all, so each panel's shape is filled on the Pi by a `From`/`new` whose struct literal spells every field - a field added to a host struct breaks that mapping until the wire shape carries it. `poll::keep_read` is the client rule (a read carrying a message keeps the last good value and shows the message); `poll::keep` was dropped with it. Verified over the wire: all nine answer 200 at `POST /api/panel_<name><sig-hash>` with the envelope, `panel_player`/`panel_queue`/`panel_browse` return `error: "Connection refused (os error 111)"` beside a default value when MPD is absent, and CT-001 (one registered read per panel) is a test. Both targets clippy-clean and `cargo fmt` clean; the read structs are still dead code on the wasm side until the panels of FE-002..FE-011 consume them.*
- [x] RPI-DIOX-BE-003 [CT:RPI-DIOX-CT-003] `src/app/routes.rs`: the page routes `/`, `/library`, `/browse`, `/bluetooth`, `/wifi`, `/system`, `/calibrate`, the artwork and `chirps.wav` passthroughs, the PWA manifest/icon and the Basic-auth layer over every route including `/assets/*` (~15m, ~16k tok, human ~2h)
      *Landed under `src/dx/`: `/` (redirect), `/system`, a `not ported yet` catch-all, the manifest/icons/stylesheet/bundle assets, and the Basic-auth layer over the finished router. The gate is proven on both hosts (401/200/401 on the published host, ungated on the LAN, assets ungated, bundle gated). The byte routes landed with BE-002: `GET /art` (the cover of the playing file, `?placeholder` for the drawn one, placeholder on an empty library - verified 200 `image/svg+xml` with MPD down) and `GET /act/calibrate/chirps.wav` (verified 200 `audio/wav`, 3 545 684 bytes, RIFF); both sit behind the same gate (401 unauthenticated on the published host, 200 with credentials, 200 on the LAN). The sniff and the placeholder moved to `src/media.rs` so the topcoat route and the port share them. All seven page routes answer: `/` and `/system` render their panel, and `/library`, `/browse`, `/bluetooth`, `/wifi` and `/calibrate` answer the `not ported yet` notice under their own title until their panel lands (FE-005..FE-011); `/browse/<path>` stays the notice until FE-009.*
- [x] RPI-DIOX-FE-001 [US2] `src/app/shell.rs`: sidebar above 900 px, bottom tab bar below it, the design tokens moved to `src/app/style/` unchanged, the insecure-origin banner, and the `data-live`-free layout the panel components mount into (~15m, ~16k tok, human ~2h)
      *Landed as `src/dx/shell.rs` over the existing `assets/style.css`: sidebar above 900 px, tab bar (`display: grid`) below it at 390x844, no horizontal overflow.*
- [x] RPI-DIOX-QA-001 [P] [CT:RPI-DIOX-CT-001..003] assert both surfaces against the fixtures: every action path answers 303 and never navigates a page, every page route renders its panel, the auth matrix holds on both hosts (~12m, ~12k tok, human ~1.5h)
      *Landed as `src/dx/parity.rs`, five tests driving the served router in process (no socket, no browser, no Pi) against the fixtures under `specs/003-dioxus-port/parity/`: every page route answers 200 with its own title **as an `h1`/`h2` element** (the nav says every page's name on every page, so a word-search would pass a page that never rendered it), and each claimed heading must be one the fixture owes the page; every action path the fixture recorded - plus the two chirp routes added after it - answers GET 405 and never a page; the 13 routes whose rule refuses an empty body answer 303 to `/<page>?err=<reason>` with no document; `/act/calibrate/measure` answers `application/json` with `ok:false` and a reason for an unusable take; `chirps.wav` answers the fixture's bytes as `audio/wav`; and the gate holds on both hosts (401 + `www-authenticate` on the published host for pages and the bundle, 200 with credentials, nav assets ungated, LAN open). The other 16 actions are checked as routes only: their rule acts on a missing field (a mute that defaults to unmuted, a rescan, a capture), so posting one in a test would do it to the machine running `cargo test`; BE-001's live sweep covers their answer shape. Suite: 165 host tests, wasm test build clean.*

**Phase estimate**: ~5 tasks, ~17m AI time, ~92k tokens, human ~11.5h

---

## Phase 3: US2 - the player page (Priority: P1)

**Goal**: `/` is the most-used page; it proves the port.

- [x] RPI-DIOX-FE-002 [US2] [CT:RPI-DIOX-CT-003] `src/app/panels/player.rs`: artwork with the `(uri, art)`-keyed refetch so a volume change never re-requests the image, title/artist/album/progress, and the seek row (~15m, ~18k tok, human ~2h)
- [x] RPI-DIOX-FE-003 [US2] `src/app/panels/player_controls.rs`: play/pause, next/prev, shuffle/repeat, MPD volume, the in-place "Now playing" swap and the queue list with its add/remove (~15m, ~18k tok, human ~2h)
- [x] RPI-DIOX-QA-002 [US2] [CT:RPI-DIOX-CT-002] parity test for `/` against `parity/player.json`, and a network-log test proving a volume change sends one action request and no `/art` request (~10m, ~10k tok, human ~1h)
      *The `/` capture landed as `parity/root.json`; `parity::the_player_page_is_the_page_the_fixture_recorded` checks it: the `<title>`, the manifest link, no insecure-origin warning, the five player form actions and six field names (each must be one the capture recorded, so the test cannot invent one), `#mpd-level`, and the shell's six links - the capture's seventh is the audio panel's "measure these delays with the phone" (FE-005). The four `/frag/*` paths the topcoat build polled now answer 404 through an explicit route: the port reads live data with server functions, and a stale tab must be told the fragment is gone instead of being handed the `not ported yet` notice in place of its panel.*
      *The network log was taken live - throwaway server, stub MPD with a playing track, headless Chromium, one poll beat (2 s) after the action: 1 `/art` at load; a drag alone sends nothing (it only holds the draft); pressing Set sends exactly one `POST /act/player/volume`; after it, 0 `/art` requests and the cover's `src` unchanged (`/art?v=6240981472244410669`); the slider keeps 55 across a poll, the badge reads `MPD 55`, the stub logged `setvol 55`, and no reload happened (a `window` marker survived and `location.href` never changed). The committed guard for the no-refetch rule is `panel::player::now::cover_src` with `the_cover_url_changes_only_with_the_file`: it fails if the URL starts carrying the volume, the clock or the transport state. Observed and left alone: the client's fetch follows the action's 303 into `GET /`, so each action also downloads the page it is standing on; a fetch-shaped answer (204 + the flash) would remove that render, and it is a change to the action protocol rather than to this parity contract.*

**Phase estimate**: ~3 tasks, ~13m AI time, ~46k tokens, human ~5h

---

## Phase 4: US1 - a held control keeps its value (Priority: P1)

**Goal**: the reported bug. The value of a control is client state; a poll only updates the
server's copy.

- [x] RPI-DIOX-FE-004 [US1] `src/app/controls.rs`: `Draft<T>` (server value + optional unsent draft), the number field that carries `name`, the range without `step`, and `mod tests` proving a poll tick does not clear a draft and that a submitted value clears it (~15m, ~16k tok, human ~2h)
      *Landed as the state machine in `src/dx/draft.rs` with those tests; the inputs that use it arrive with the audio panel (FE-005).*
- [x] RPI-DIOX-FE-005 [US1] [CT:RPI-DIOX-CT-002] `src/app/panels/audio.rs`: outputs list, per-speaker `delay_ms`/`volume`, the route hold ("Set delay" starts the dance, the panel shows the run), and `Move`/`Stop` as in-place actions (~20m, ~22k tok, human ~3h)
      *Landed as `src/dx/panel/audio.rs`, mounted on `/` and `/system` where the topcoat build mounts it: the card badges (the pinned one a badge, the others posts that pin it), the mixer bar with volume/mute, the delay stage's level and delay, one row per speaker the router lists (its on/off and its own `delay_ms`, bounded by the host's `max_delay_ms`), MPD's outputs, and the AirPlay state with the run's frame count and its reason sentence. `read/audio.rs` grew `Output` and the delay max; `api::panel_audio` reads MPD's outputs, and an MPD that will not answer costs the panel that list rather than the card. The route hold and `Move`/`Stop` are not on this panel in the capture - the `/frag/audio` fragment posts the seven actions this panel posts and no others. The parity gate renders the panel with `dioxus::ssr::render_element` against a read that has one of every row (a machine with no Bluetooth speaker has no sink row to post from; the capture's page was the Pi's, which had two) and checks both directions: every action and field the fragment recorded is on the panel, and the panel posts to nothing the capture never posted. `HAS` now owes "Card output" on both pages and `/` carries the capture's seventh link. Verified live on a throwaway server with headless Chromium at 390x844: dragging the delay range moved its number field to 1800 with the draft held and no reload (a `window` marker survived, `location.pathname` never changed), and the card lays out without overflow.*

**Phase estimate**: ~2 tasks, ~11m AI time, ~38k tokens, human ~5h

---

## Phase 5: US2 - the remaining pages (Priority: P1)

**Goal**: every page and every action of the current build, in place.

- [x] RPI-DIOX-FE-006 [P] [US2] `src/app/panels/bluetooth.rs`: adapter state, scan, pair, connect/disconnect, trust, remove, the per-device toggles (~15m, ~18k tok, human ~2h)
      *Landed as `src/dx/panel/bluetooth.rs` and mounted where the topcoat build mounts it: `/bluetooth` is the panel, and the page keeps nothing of its own but the flash banner the shell already shows. The card's badges are the adapter's name, its power and, when they hold, scanning and advertising; the power form flips them, the scan form holds its length in a signal (a `select` keeps no state across a re-render) and both post through `post::act` + `settle` instead of navigating. Each speaker with an open link gets a row seeded from `read.level` through `Draft<i64>`, so a 10 s poll cannot pull a slider back; each device gets the buttons its state allows - Connect/Disconnect, Pair when unpaired, Trust/Untrust, Remove as the danger one - as `name="action"` submits that post the pressed action. Verified live on this host's own adapter (`travis`, powered, 12 known devices): the select held 15 s across a poll with the page's JS marker alive, and Scan posted `seconds=5&next=%2Fbluetooth`, took the 303, and left the DOM and URL in place. `parity::the_bluetooth_page_is_the_page_the_fixture_recorded` holds the page to the three field names the power and scan rows send and to the fixture's recorded actions, and `parity::the_bluetooth_panel_posts_the_forms_the_capture_recorded` renders the panel with one of every row (a connected, trusted speaker; a device seen once and never paired; two levels, one of them absent) and checks every recorded field and every posted action both ways - the per-device controls cannot be gated on a page, because a machine with no bluez has no device to act on.*
- [x] RPI-DIOX-FE-007 [P] [US2] `src/app/panels/wifi.rs`: current link, scan list, join with SSID/password, forget (~12m, ~14k tok, human ~1.5h)
      *Landed as `src/dx/panel/wifi.rs`, mounted on `/wifi` as the topcoat build composes it: the panel card (the state and device badges, the SSID over its address, the signal meter with its word and percent, `Disconnect` when the link is up) over the page's `Networks` card, both from one 15 s answer - a scan's result is cached on the host, so a scan and the next poll read the same cache. Scan and disconnect post through `post::act` and never navigate, because a scan blanks the link the browser is reading over. Each network row is its own component keyed by SSID, so a password being typed lives in the row's own signal and a poll cannot take it back; `forget` is not in the capture at all - the topcoat build has no forget route or button, so the port has none either. Verified live on this host's link (`Vinova-HN 5G`, 192.168.88.101): `Scan networks` posted `scan=1&next=%2Fwifi`, took the 303, the page kept its JS marker and URL, and the next poll listed the 22 networks the rescan found; a password typed into a row was still there after a full poll. `parity::the_wifi_page_is_the_page_the_fixture_recorded` holds the page to the scan form and the `next`/`scan` fields, and `parity::the_wifi_panels_post_the_forms_the_capture_recorded` renders both cards with one of every row - a connected link, an open active network, a saved secured one and an unjoined one - against every recorded action, field and heading, with the join form held to `WIFI_ROW_FORMS`/`WIFI_ROW_FIELDS` because the capture's page drew the empty networks card.*
- [x] RPI-DIOX-FE-008 [P] [US2] `src/app/panels/system.rs`: hostname, uptime, load, memory, disk, temperature, the service toggles, restart/shutdown with their confirm step (~15m, ~16k tok, human ~2h)
      *Landed as `src/dx/panel/system.rs`, mounted on `/system` as the topcoat build composes it: the vitals card (the Pi's clock and day, the six stats - temperature with its warn/bad tone, load, uptime, memory and disk with their free hint, address - the two pressure meters, the throttle sentences and the model/kernel/hostname line) over the audio card. The poll is the topcoat panel's own 3 s (it had been 2) and a failed read keeps the last good value with the host's message above it. The task text's service toggles and restart/shutdown with a confirm step are not in the capture at all - `parity/system.json` records the vitals fragment with no form and no button, and the topcoat build has no such route - so the port has none; the gate says so (`the_system_page_is_the_page_the_fixture_recorded` fails if `/system` posts anywhere the capture never did, and requires the vitals fragment to have no form). `the_vitals_card_is_the_card_the_capture_recorded` renders `rendered_panel()` against a read with a 72.5 °C CPU and every throttle flag set - states a healthy host never reports - and checks the six stat labels, all five throttle sentences, the two meters, the heading and the footer line. Verified: `cargo fmt --check`, `cargo clippy` (only the 7 dead-code warnings already in `format.rs`/`host/library.rs`), `cargo test` 176 passed, wasm `cargo check`, `./scripts/build-wasm.sh --debug` (this shell has no `rustup` and no `wasm-bindgen`, so it ran under `nix shell nixpkgs#wasm-bindgen-cli nixpkgs#lld` with a `rustup` stub that reports the installed target). Live on :8098 at 390x844: `/system` renders System + Card output, a `window.__probe` marker survived 10 s with the URL unchanged, 3 `POST /api/panel_system*` polls (≈3 s) and the load average changed in place (5.61 9.54 8.02 -> 5.51 9.39 7.99); screenshot `/tmp/system-390.png`. The panel has no action of its own to press; the audio card under it was proven in FE-005.*
- [x] RPI-DIOX-FE-009 [P] [US2] `src/app/panels/library.rs` + `src/app/panels/browse.rs`: the minidlna/MPD library listing, the directory browser with its `path` cleaning, and "play this folder" (~18m, ~20k tok, human ~2.5h)
      *Landed as `src/dx/panel/library.rs` and `src/dx/panel/browse.rs`, mounted on `/library` and `/browse` as the topcoat build composes them. The library card is the capture's fragment (source badge and scan sentence, the four stats, the four service badges, the Rescan form, the folder chips and the music directory) polled at the topcoat panel's own 15 s; the browser is one level of `lsinfo` read once, not polled, as the topcoat page was. Folders, crumbs, Up and Player are plain links, so walking down is a page load; Queue and Play now post `/act/player/add` through `post::act` + `settle` from the button's `onclick` (a named submit button cannot be read from `onsubmit`) and leave the list where it is. Three things the port had to change on the wire: the library read now carries the folder chips (`LibraryRead.folders`), the scan time travels as the sentence the Pi worked out (`scanned`) because `SystemTime::now()` panics in the wasm build, and `api::panel_browse` keeps the topcoat fallback - when MPD will not list, the level is the music directory's own folders beside the warn banner. The `path` is read from the page's raw query (`level_path`, via `format::query_value`), not from a route field: the router decodes a whole query before splitting it on `&`, so `?path=Rock%20%26%20Roll` arrived as "Rock " (found by a route round-trip test, then dropped with the field). `client::browse` already cleans the path (`clean_path`, `..` refused) on the server. The task text's "play this folder" is "Queue this folder" in the topcoat markup and shows only below the root, so the capture (a root level) has no such button; the gate holds it to the capture's action and fields instead. The gate: `/library` and `/browse` answer with the recorded title, headings and forms; the library card and a rendered folder level are held both ways to the fixtures' forms, fields, buttons and headings, with chips and crumbs checked for the capture's escaping. Also fixed on the way: `host::library::music_dir_entries` cached one listing for every caller, so the 60-chip card and the 500-entry fallback truncated each other (and a second directory got the first's list) - it now caches the whole listing keyed by its directory. The crumbs run together ("musicRock & RollOld") because the topcoat markup has no separator and the stylesheet adds none; carried over unchanged. Live (stub MPD, `PI_DASH_PORT=8098`, 390x844, no horizontal overflow): `/library` polled `panel_library` once in 17 s with `window.__probe` intact; Rescan posted `next=%2Flibrary` (intercepted, so the host's systemctl stayed untouched) with the URL unchanged; on `/browse?path=Rock%20%26%20Roll%2FOld` Play now posted `/act/player/add` (`path`, `next`, `replace=1`), reached the stub as `clear`+`add "Rock & Roll/Old/two.flac"`, and the URL, the card's DOM and the probe were unchanged. Verified: `cargo clippy --all-targets` (server) clean, `cargo test` 182 passed, wasm `cargo check`, `./scripts/build-wasm.sh --debug` (2.4 MB gzipped; this shell needs a `rustup` stub and `nixpkgs#lld` on PATH); `cargo fmt --check` differs only in `build.rs`, which was already unformatted.*
- [x] RPI-DIOX-QA-003 [US2] parity tests for `/bluetooth`, `/wifi`, `/system`, `/library`, `/browse` against their fixtures, plus the `/frag/*` 404 assertion (~12m, ~10k tok, human ~1.5h)
      *The five page gates and the host-row render gates landed with FE-006 to FE-009 in `src/dx/parity.rs`; what was still missing was the 404 assertion for these pages, since the existing one only walked the player fixture's fragments. `the_fragments_the_phase_two_pages_polled_answer_404` now pins, per page, the fragments its capture recorded (bluetooth, wifi, library one each, system three, browse none - a changed capture fails the test instead of silently shrinking it), asserts the page answers 200 and that every recorded fragment path, query included, answers 404 and is not a document. Live on `PI_DASH_PORT=8098`: the five pages 200, the five fragment paths 404; `/wifi` at 390x844 kept its marker and its path across a full poll and drew its two cards (no Wi-Fi button was pressed: Scan drops the dev host's own link).*

**Phase estimate**: ~5 tasks, ~18m AI time, ~78k tokens, human ~9.5h

---

## Phase 6: US3 - the measurement recorder in the client (Priority: P2)

**Goal**: the recorder and the correlation run on the phone, one implementation for both targets.

- [x] RPI-DIOX-BE-004 [P] [US3] [CT:RPI-DIOX-CT-004] `src/app/act/calibrate.rs`: `POST /act/calibrate/measure` taking `{label, rate, pairs, delta_ms}`, recomputing the median from `pairs`, rejecting a mismatch, and calling the host's `record` (~12m, ~12k tok, human ~1.5h)
      *Landed in the port's route, `src/dx/act/calibrate.rs` (the topcoat `src/app/act/calibrate.rs` keeps its samples payload until the cutover, so today's deploy is untouched): `/act/calibrate/measure` takes `{label, rate, pairs, delta_ms}` and no samples. The rule is `Take::median` in the new `src/dx/act/measurement.rs`: rate one of `calib::RATES`, pairs non-empty, finite and in the order they were heard, then the median is recomputed from the gaps (the upper median, as the topcoat route takes it) and a `delta_ms` more than 1 ms away is refused naming the median it found; only then does the route check the label belongs to the open run (`record` ignores one that does not, which would answer ok for a delay thrown away) and call `calib::record`. Every refusal is `ok:false` + `err` at 200, as before. The correlator in `host::calib` is now unused by a server-only build (the client runs it in FE-010), so the module carries a `cfg_attr(not(topcoat), allow(dead_code))` instead of 9 warnings. Gates: three rule tests in `measurement.rs` (median beats a reflection, a mismatch/NaN/slack, empty/backwards/NaN/odd-rate takes) and `the_measure_route_answers_data_and_a_take_it_cannot_use_is_a_message` (empty, mismatched, no-run), 186 passed. Live on :8098: empty and mismatched takes `ok:false` with the reason, the old `samples` body 422, and after `begin` a take with the right median answered `{ok:true, arrivals_ms:[120,640], delta_ms:520, chirps:2}`, a mismatched claim and an unknown label were refused, `cancel` 303 back to `/calibrate`. No panel in this task, so no browser run.*
- [x] RPI-DIOX-FE-010 [P] [US3] `src/app/recorder.rs`: `MediaRecorder` capture, in-bundle decode and downsample to the analysis rate, the named errors for insecure origin / missing constructor / denied permission, and the release of every stream and context on stop (~20m, ~24k tok, human ~3h)
      *Landed as `src/dx/recorder.rs` with `recorder/{capture,decode,signal}.rs`, not `src/app/recorder.rs` (the topcoat tree keeps `assets/calibrate.js` until the cutover). `capture::open()` checks `navigator.mediaDevices` and `MediaRecorder` by property lookup (web-sys would hand back an undefined cast that only throws at the first call) before it asks for the microphone, so a browser that cannot record never takes the stream; it asks for the same constraints the JS did (no echo cancelling, noise suppression or gain, one channel) and picks the first of webm/opus, webm, ogg/opus, mp4 the phone can record. `Recording::stop()` flushes the last chunk, releases the tracks, and `decode::take` has the browser decode the blob, folds the channels to one, cuts at 30 s and renders it at 4 kHz through an `OfflineAudioContext` (the browser's resampler is the low-pass; nothing is written here) into a `Take { samples: Vec<i16>, rate: 4000 }`. `Fault` names each cause - `InsecureOrigin`, `NoRecorder`, `Denied(<browser error name>)`, `Recorder`, `Decode` - and the first three say the way out (the chirp file and a recorder app). `Recording` releases tracks, recorder and callbacks in `Drop` as well, so a take abandoned by a panel that is left still turns the microphone off; the decode `AudioContext` closes on every path. The arithmetic (container choice, mono fold, 30 s cut, frame count, PCM clip) is `signal.rs`, shared by both targets and tested on the host (8 tests, plus the fault wording); the browser half only compiles under `web`, and the module carries `#![allow(dead_code)]` until FE-011's panel is its caller - that panel will also need a server-side `open`, as `post::act` has, because the same component renders on the Pi. Adds `js-sys`, `wasm-bindgen`, `wasm-bindgen-futures` and `web-sys` as `web`-only dependencies; they are the crates dioxus-web already links, so `Cargo.lock` gains edges and no package, and the wasm-bindgen CLI check is unchanged. Live proof on `PI_DASH_PORT=8098` with a throwaway probe route (removed before the commit) in headless Chromium at 390x844: a real recording of about 5.5 s came back as 21 840 samples at 4000 Hz with a non-zero peak, the constraints reaching `getUserMedia` were exactly the five above, the track was `live` while recording and `ended` after stop and after a dropped `Recording`, one `AudioContext` was decoded with and closed, the page's URL and a `window` marker survived, a refused prompt read `NotAllowedError` by name, with `MediaRecorder` deleted the fault was named and `getUserMedia` was never called, and at `http://192.168.88.101:8098` (not a secure context, `mediaDevices` undefined) the fault named the address. Not run: a take decoded from a phone's own mp4 (Safari), which this host has no engine for.*
- [x] RPI-DIOX-FE-011 [US3] `src/app/panels/calibrate.rs`: start/stop/apply/cancel, the detected pairs and median shown live, tap-anywhere stop, and the `chirps.wav` link (~15m, ~18k tok, human ~2h)
      *Landed as `src/dx/panel/calibrate.rs` with `calibrate/{bench,mic,steps}.rs`, not `src/app/panels/calibrate.rs` (the topcoat page and `assets/calibrate.js` stay until the cutover). `steps.rs` is the script's flow in Rust, with its messages kept word for word: measure runs begin, solo, one stream per speaker and a take per speaker; apply and Start over hand the outputs back; a chirp press opens the microphone and the second press, caught by a wrapper over the whole card, stops the stream and measures the take; a picked file is decoded by the bundle's own `recorder::file`. The page does the correlation now: the detector moved from `host/calib.rs` to the ungated `src/chirp.rs` (the host keeps a two-argument `pairs` for topcoat) so the wasm bundle runs the same code as the Pi, and it posts `{label, rate, pairs, delta_ms}` to the route BE-004 made, with the median in `chirp::median_gap` shared by both ends. `post::reply`/`reply_json` read the JSON answers (`serde_json` is now an optional `web` dependency for that one parse). `Bench` holds the signals the steps write (phase, log, per-speaker state, result rows, open run, held microphone, a run epoch so Start over invalidates a step in flight). The gate is `parity.rs::the_calibrate_card_is_the_page_the_capture_recorded`: the one form `/act/calibrate/cancel` with its `next` field, every id the script wrote into, the four buttons, the `chirps.wav` link, a disabled Apply and the placeholder row, and the empty state with no controls; plus two `speakers()` tests (a run keeps listing the speakers it began with) and two `median_gap` tests. fmt (only the old `build.rs` diff), clippy warning-free on `server`, 201 server tests and 131 topcoat tests green, wasm check and `build-wasm.sh --debug` build. Live on a throwaway server (port 8098, 390x844, one speaker HOCO, no hardware): the page hydrates with a JS probe intact; picking a two-copy take 40 ms apart posts `begin`, `solo`, `measure {label, rate:4000, pairs:[[4200,4240]], delta_ms:40}` and the table, the speaker state and the log read `40 ms late`; Apply posts `/act/calibrate/apply` and the log says the wired output now waits 40 ms; Start over posts `cancel next=/calibrate` and the table returns to `nothing measured yet`; no navigation after the probe, no horizontal overflow. Not run live: the Chirp press and the tap-anywhere stop, which drive the audio output and the microphone.*
- [x] RPI-DIOX-QA-004 [US3] tests for `calib::pairs` on both targets (host + `wasm32`), the empty-take case, and the measure endpoint's median validation (~10m, ~10k tok, human ~1h)

**Phase estimate**: ~4 tasks, ~15m AI time, ~64k tokens, human ~7.5h

---

## Phase 7: US4 - live data without fragments (Priority: P2)

**Goal**: a 2 s poll per visible panel, no navigation, no lost values.

- [x] RPI-DIOX-FE-012 [US4] [CT:RPI-DIOX-CT-001] `src/app/live.rs`: a poll hook (interval, `document.visibilityState` pause, one in-flight request, failures keeping the last value with a stale marker), wired into each panel (~15m, ~16k tok, human ~2h)
      *Landed as `src/dx/poll.rs` (gating rules with tests) plus `src/dx/panel/system.rs`'s loop: measured 2 requests in 5.2 s while visible, 0 in 4.6 s while hidden, no stacking.*
- [x] RPI-DIOX-QA-005 [US4] tests for the poll gating: hidden pauses, a failed poll keeps the last value, a slow poll does not stack, and the stale marker clears on recovery (~10m, ~10k tok, human ~1h)

**Phase estimate**: ~2 tasks, ~10m AI time, ~26k tokens, human ~3h

---

## Phase 8: US5 - one static binary, deployed as today (Priority: P1)

**Goal**: the front-end swap and the rollout.

- [x] RPI-DIOX-INFRA-004 [US5] `deploy/deploy.sh`: build the wasm bundle, then the armv7-musl binary with the bundle embedded, print the compressed bundle size and fail over the 3 MB budget, copy to the Pi, restart the unit and roll back on a failed status check (~20m, ~20k tok, human ~3h)
- [x] RPI-DIOX-INFRA-005 [US5] delete the topcoat front-end (`src/app/{act,frag,page,assets}`, the `topcoat` deps, the `index.html`/CSS copies it owns), make the dioxus build the default, and remove every now-dead module and comment (~15m, ~14k tok, human ~2h)
- [ ] RPI-DIOX-INFRA-006 [US5] verify on the Pi: static ELF32 ARM artifact, unit active, the page-only and asset auth matrix, a phone-sized render of each page, and the bundle gate's number recorded in the task (~15m, ~10k tok, human ~1.5h)
  - Bundle gate (recorded): wasm 3,383,071 bytes raw, **865,463 bytes gzipped** (3.4M on disk), under the 3 MB gzip budget; `build.rs` embeds it (11 files, non-dev STAMP) into the server binary.
  - Verified in-process: page-only vs asset auth matrix (`src/auth.rs` tests `same_host`, `only_the_install_plumbing_is_ungated` + the published-host gate; part of the 207-test pass) and each page's SSR body (parity suite).
  - **Pending hardware** (no Pi reachable, `zig`/`cargo-zigbuild` absent on the dev host): on-device static ELF32 ARM artifact, `pi-dash.service` active, and a real phone-sized browser render of each page. Run `./deploy/deploy.sh` from a host with the cross toolchain against the Pi to close these.
- [x] RPI-DIOX-QA-006 [US5] the full gate: `cargo fmt --check`, `clippy -D warnings` on host and wasm32, `cargo test` both targets, the parity suite, and the recorded EC1..EC9 sweep (~15m, ~12k tok, human ~2h)

**Phase estimate**: ~4 tasks, ~17m AI time, ~56k tokens, human ~7.5h

---

## Phase 9: Polish

- [x] RPI-DIOX-DOC-001 [US5] update `README.md` and `dashboard/README.md` for the two-artefact build, the new code map and the mic/secure-origin caveat; delete the topcoat-specific instructions (~8m, ~6k tok, human ~40m)

**Phase estimate**: ~1 task, ~2m AI time, ~6k tokens, human ~0.7h

---

## Feature total

~29 tasks, ~2h06m AI time, ~444k tokens, human ~59h, plus pipeline overhead (spec/plan/tasks
+45k tokens) and a ×1.3 buffer for the two-target build's first-time friction: **~3h AI,
~640k tokens**.

## Order and risk

1. Phase 1-2 first: the build glue and the two action surfaces decide whether the rest is cheap.
2. Phase 8's infrastructure task (INFRA-004) can be written early against a stub panel; it is the
   one that can strand a deploy, so it lands before the panels are called done.
3. `topcoat` stays default until INFRA-005, so a broken port never costs the deployed panel.
4. Riskiest unknowns, in order: `wasm-bindgen` on the pinned toolchain (Phase 1), the armv7 build
   with dioxus's server stack (Phase 2 BE-003's `main`), Safari's `MediaRecorder` + `AudioContext`
   on the phone (Phase 6), the artwork refetch keying (Phase 3).