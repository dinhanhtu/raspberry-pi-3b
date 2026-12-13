# Port the Pi dashboard from stdlib Python to a topcoat Rust server (SSR UI)

**Slug**: `001-topcoat-ssr-port`
**Requested**: 2026-12-13
**Size**: large (rewrite of `dashboard/`, ~1.85k lines Python + 1.1k lines static frontend)

## Problem

`dashboard/` is a dependency-free stdlib Python HTTP server: JSON API + a
688-line vanilla-JS single page app. It works, but:

- two runtimes on the card (Python 3 for the dashboard, ELF for everything else),
- the UI is a 2023-era single-page app with a manual poll loop,
- there is no type safety across the MPD/minidlna/bluez/nmcli parsers,
- the port is the requested direction for this box: one static Rust binary.

## Goal

Replace `dashboard/` with a single static **topcoat 0.12 SSR** Rust binary that
keeps every capability and is nicer to use on a phone:

1. Server-rendered pages (`/`, `/library`, `/browse`, `/bluetooth`, `/wifi`,
   `/system`) — no JS app, no client framework, forms work without JS.
2. A modern dark UI (card grid, sticky header, now-playing hero with cover art,
   bottom tab bar on phones, sidebar on desktop).
3. Live refresh of the volatile panels without a full reload.
4. Same host integrations: MPD line protocol, `/proc`+`/sys`+`vcgencmd`,
   ALSA/`amixer`, minidlna sqlite index, `bluetoothctl`, `nmcli`.
5. Deploy as a **static armv7 musl binary** (`armv7-unknown-linux-musleabihf`)
   next to the existing systemd unit; drop Python from the card.

## Success criteria

- Every panel in `dashboard/README.md` exists in the new UI and is operable.
- `cargo test` covers each external-output parser (mpd protocol, amixer,
  bluetoothctl, nmcli, /proc, sqlite) — parity with the 52 Python tests.
- Cross-compiled binary runs on the Pi 3B (`sudo ./pi-dash`), page over LAN in
  under ~300 ms, resident memory well under the Python server's.
- `scripts/pi-sd-setup.sh` + `dashboard/deploy.sh` ship the binary, not the
  Python tree.

## Known constraints

- Pi 3B: armv7 (armhf), 1 GB RAM, trixie (glibc 2.41 — avoided by static musl).
- topcoat 0.12.1 MSRV is rustc 1.99; Debian trixie ships 1.85, so the binary is
  cross-built on the workstation, never on the Pi.
- Output formats of `bluetoothctl`, `nmcli`, `amixer` and MPD must be parsed from
  captured text exactly like the Python version does.
- No new runtime services, no database, no auth (LAN/Tailscale trust model stays).

## Non-goals

- Authentication, TLS, multi-user.
- Changing minidlna / MPD / Samba / upmpdcli configuration.
- The AirPlay/UxPlay + Bluetooth-offload audio routing change (separate feature).
