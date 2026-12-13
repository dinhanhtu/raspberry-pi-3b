# Contracts — topcoat SSR dashboard

Internal interfaces only; the service exposes no JSON API and no client SDK.

## RPI-DASH-CT-001 — subprocess runner

```rust
pub struct Output { pub code: i32, pub text: String }
pub fn run(argv: &[&str], timeout: Duration) -> Output;
pub fn service_active(unit: &str) -> String; // active | inactive | failed | unknown
```
- argv only, never a shell; `text` is stdout followed by stderr.
- Missing program → `code = 127`, `text = "<prog>: not found"`.
- Timeout → `code = 124`, `text = "<prog>: timed out after Ns"`.
- Never panics; any other spawn error → `code = 1` with the OS error text.

## RPI-DASH-CT-002 — MPD client

```rust
pub struct Conn { /* one connection per command, 3 s timeout */ }
impl Conn {
    pub fn new(host: &str, port: u16) -> Result<Conn, MpdError>;   // checks "OK MPD" greeting
    pub fn command(&mut self, cmd: &str, args: &[&str]) -> Result<Vec<(String, String)>, MpdError>;
    pub fn albumart(&mut self, uri: &str) -> Result<Option<Vec<u8>>, MpdError>; // binary reply
}
pub struct MpdError(pub String); // carries the ACK text without the "ACK " prefix
```
- Reader is byte-based and decoded lossily, so Latin-1 tags cannot kill a reply.
- `albumart` handles `size: N` then `binary: N` + N bytes + `OK`.

## RPI-DASH-CT-003 — host status structs

`mpd::PlayerState`, `mpd::QueueEntry`, `mpd::BrowseLevel`, `host::audio::AudioStatus`,
`host::library::LibraryStatus`, `host::bluetooth::BluetoothStatus`,
`host::wifi::WifiStatus`, `host::system::SystemStatus`. All `serde::Serialize`,
all constructible from captured text for tests, none panic on missing tools.

## RPI-DASH-CT-004 — page and fragment routes

| route | response |
|---|---|
| `GET /` | player page |
| `GET /library` | library page |
| `GET /browse?path=<dir>` | browse page |
| `GET /bluetooth` | bluetooth page |
| `GET /wifi` | wifi page |
| `GET /system` | system page |
| `GET /frag/player` `/frag/queue` `/frag/audio` `/frag/library` `/frag/bluetooth` `/frag/wifi` `/frag/system` | the panel markup only |
| `GET /frag/art?t=<unix>` | current cover art bytes, or the placeholder SVG |

Fragments render through the same view functions as the pages; a failure renders an
`unavailable` strip instead of an error page.

## RPI-DASH-CT-005 — action routes

`POST /act/<group>/<action>`, `application/x-www-form-urlencoded`, always `303 See Other`
to the originating page with `?ok=<msg>` or `?err=<msg>` (percent-encoded, single line).

| action | form fields |
|---|---|
| `player/command` | `command` ∈ {play,pause,toggle,stop,next,previous,clear,update} |
| `player/volume` | `level` 0–100 |
| `player/seek` | `seconds` |
| `player/play` | `pos` |
| `player/add` | `path`, `replace` (optional) |
| `player/load` | — |
| `audio/volume` | `level` 0–100 |
| `audio/mute` | `muted` |
| `library/rescan` | — |
| `bluetooth/scan` | `seconds` 1–30 |
| `bluetooth/power` | `on` |
| `bluetooth/action` | `action`, `mac` |
| `wifi/scan` | — |
| `wifi/connect` | `ssid`, `password` (optional) |
| `wifi/disconnect` | — |

## RPI-DASH-CT-006 — live refresh

Every panel element carries `data-live="<fragment path>"`. `assets/live.js` polls each
one every 2 s, skips polling while `document.hidden`, and replaces the element via
`outerHTML` (focus inside the element is preserved by not swapping while an input
inside it has focus).
