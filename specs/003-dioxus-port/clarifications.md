# Clarifications - 003-dioxus-port

Three decisions the spec leaves to plan time. Each is answered here so the plan
is not built on a guess; none blocks the spec gate.

## C1 - How the port lands without leaving the Pi without a working build

The spec's P1 stories (SSR first paint, no-wasm fallback, the same URLs) can be
met either by rewriting `src/app/**` in one branch, or by keeping the current
topcoat buildable while the Dioxus app grows.

**Answer**: one crate, two front-ends behind a cargo feature. `default =
["topcoat"]` keeps today's binary; `--features dioxus` builds the ported app and
switches the deploy which front-end is compiled in. The port is declared done
when every page and action has moved and the feature is the only one left; the
topcoat front-end is then deleted in the same change that flips the default.
Nothing runtime mixes the two servers.

## C2 - Where the microphone catcher lives

`assets/calibrate.js` (19 KB) captures with `MediaRecorder`, decodes at 4 kHz
with `AudioContext`, finds the chirps and posts the pairs. FR-011 says this
belongs in the wasm client.

**Answer**: in Rust, in the wasm bundle, through web-sys (`MediaRecorder`,
`MediaDevices`, `AudioContext::decode_audio_data`, `DataView`), with
`wasm-bindgen-futures` for the promise-returning calls. No separate JS asset
survives. The one unavoidable JS-shaped part - event callbacks for
`dataavailable`/`stop` - is a `Closure` in the same module, not a script file.

## C3 - What the no-JS form posts point at

FR-010 requires each action to work as a plain form POST. Dioxus server
functions answer on their own generated endpoint, which is not a stable URL.

**Answer**: the server mounts the action routes at their current paths
(`/act/<panel>/<action>`) as ordinary POST handlers that parse the form body and
call the same host-layer function the server function calls. The Dioxus client
posts to the server function; the no-wasm fallback posts to `/act/...` and gets a
redirect with a flash query parameter. Both paths share one implementation, so
there is one behaviour to test, not two.