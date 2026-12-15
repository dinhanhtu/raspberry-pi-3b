#!/usr/bin/env bash
# Build the Dioxus client half and leave it where `build.rs` looks for it.
#
#   cargo build --target wasm32-unknown-unknown --features web
#   wasm-bindgen --target web --out-dir target/wasm-bindgen
#
# The wasm-bindgen CLI must be the same version as the `wasm-bindgen` crate in
# Cargo.lock, or the module it writes does not match the one the crate imports.
# The crate version is read from the lock; a CLI of another version is refused
# rather than silently producing a bundle that fails at first import.
#
# Usage: ./scripts/build-wasm.sh [--release|--debug]   (default --release)

set -euo pipefail

REPO="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
OUT="$REPO/target/wasm-bindgen"
WASM="$REPO/target/wasm32-unknown-unknown/release/pi-dash.wasm"
PROFILE="--release"
if [[ "${1:-}" == "--debug" ]]; then
    PROFILE=""
    WASM="$REPO/target/wasm32-unknown-unknown/debug/pi-dash.wasm"
fi

cd "$REPO"

need() {
    command -v "$1" >/dev/null 2>&1 || {
        echo "missing $1${2:+ - $2}" >&2
        exit 1
    }
}
need cargo "install Rust"
# On a rustup toolchain the wasm std is a component that has to be added; a nix
# (or other sysroot) toolchain carries it already and has no rustup to ask, so
# the check only runs when rustup is the one managing targets.
if command -v rustup >/dev/null 2>&1; then
    rustup target list --installed 2>/dev/null | grep -qx wasm32-unknown-unknown || {
        echo "missing the wasm target: rustup target add wasm32-unknown-unknown" >&2
        exit 1
    }
fi

WANT="$(awk '/^name = "wasm-bindgen"$/{found=1} found && /^version = /{gsub(/[version = "]/, ""); print; exit}' Cargo.lock)"
[[ -n "$WANT" ]] || { echo "no wasm-bindgen in Cargo.lock" >&2; exit 1; }

bindgen_version() {
    "$1" --version 2>/dev/null | awk '{print $2}'
}

BINDGEN="$(command -v wasm-bindgen || true)"
if [[ -z "$BINDGEN" ]]; then
    # nixpkgs carries the CLI; the crate resolves to the same version, so this
    # is the shortest path to a matching binary without a cargo install.
    need nix "nix run nixpkgs#wasm-bindgen-cli"
    store="$(nix build --no-link --print-out-paths nixpkgs#wasm-bindgen-cli)"
    BINDGEN="$store/bin/wasm-bindgen"
fi

GOT="$(bindgen_version "$BINDGEN")"
if [[ "$GOT" != "$WANT" ]]; then
    echo "wasm-bindgen CLI is $GOT but Cargo.lock wants $WANT ($BINDGEN)" >&2
    echo "install the matching one: cargo install wasm-bindgen-cli --version $WANT" >&2
    exit 1
fi

echo "==> client: cargo build $PROFILE --target wasm32-unknown-unknown"
# `strip` would take the `target_features` section with it, and wasm-bindgen
# then cannot tell which wasm features the module uses; the release profile
# strips for the Pi binary, so this one build turns it back off.
cargo build $PROFILE --target wasm32-unknown-unknown \
    --no-default-features --features web \
    --config 'profile.release.strip=false'

echo "==> client: wasm-bindgen $GOT"
rm -rf "$OUT"
"$BINDGEN" "$WASM" --target web --no-typescript --out-dir "$OUT"

# The Pi's uplink can be a few KB/s, so the server answers these two from a
# precompressed sibling (`-n`: no timestamp, so the same bytes give the same
# bundle stamp) instead of sending the raw 3 MB.
for file in pi-dash_bg.wasm pi-dash.js; do
    gzip -9 -n -c "$OUT/$file" > "$OUT/$file.gz"
done
wasm_bytes=$(stat -c %s "$OUT/pi-dash_bg.wasm")
gz_bytes=$(stat -c %s "$OUT/pi-dash_bg.wasm.gz")
echo "==> client bundle: $(du -sh "$OUT" | cut -f1) on disk, wasm $wasm_bytes bytes, $gz_bytes gzipped"
# The Pi serves this over the reader's phone on the same wifi; past this the
# first load is slower than the page it replaces.
if (( gz_bytes > 3 * 1024 * 1024 )); then
    echo "the wasm module is ${gz_bytes} bytes gzipped: over the 3 MB budget" >&2
    exit 1
fi