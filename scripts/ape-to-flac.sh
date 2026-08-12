#!/usr/bin/env bash
# Convert APE files to FLAC.
#
# Two modes per file:
#   - With .cue sidecar: parse cue, split into one FLAC per track, embed tags.
#   - Without .cue:      simple ffmpeg APE→FLAC, same directory, same stem.
#
# Originals are NOT deleted — move/delete manually after verifying.
# Safe to re-run: skips output files that already exist.
#
# Usage:
#   ./ape-to-flac.sh <music-root-dir>
#   ./ape-to-flac.sh     # defaults to current dir

set -euo pipefail

ROOT="${1:-.}"
ERRORS=0
CONVERTED=0
SKIPPED=0

log()  { printf '\033[0;36m%s\033[0m\n' "$*"; }
ok()   { printf '\033[0;32m✓ %s\033[0m\n' "$*"; }
warn() { printf '\033[0;33m⚠ %s\033[0m\n' "$*" >&2; }
err()  { printf '\033[0;31m✗ %s\033[0m\n' "$*" >&2; ERRORS=$((ERRORS+1)); }

# --- CUE parser ---
# Extracts: track number, title, performer, INDEX 01 time (MM:SS:FF)
# Outputs lines: TRACK<tab>TITLE<tab>PERFORMER<tab>START_FRAMES
parse_cue() {
  local cue="$1"
  local track="" title="" performer="" album="" album_perf="" index01=""
  local -a tracks=()

  while IFS= read -r line; do
    line="${line%$'\r'}"        # strip Windows CRLF
    line="${line#"${line%%[! ]*}"}"  # ltrim leading whitespace/tabs
    case "$line" in
      TRACK\ *)
        if [[ -n "$track" && -n "$index01" ]]; then
          tracks+=("$track"$'\t'"$title"$'\t'"${performer:-${album_perf:--}}"$'\t'"$index01")
        fi
        track="${line//[^0-9]/}"
        track="${track#0}"
        title=""; performer=""; index01=""
        ;;
      TITLE\ *)  val="${line#TITLE }"; val="${val//\"/}"; [[ -z "$track" ]] && album="$val" || title="$val" ;;
      PERFORMER\ *) val="${line#PERFORMER }"; val="${val//\"/}"; [[ -z "$track" ]] && album_perf="$val" || performer="$val" ;;
      INDEX\ 01\ *) index01="${line##* }" ;;
    esac
  done < "$cue"

  # flush last track
  [[ -n "$track" && -n "$index01" ]] && tracks+=("$track"$'\t'"$title"$'\t'"${performer:-${album_perf:--}}"$'\t'"$index01")

  printf '%s\n' "${tracks[@]}"
  printf '__ALBUM__\t%s\t%s\n' "$album" "$album_perf"
}

# MM:SS:FF  (CUE frames = 1/75 s)  →  seconds (float for ffmpeg -ss)
cue_to_seconds() {
  local t="$1"
  local mm ss ff
  IFS=: read -r mm ss ff <<< "$t"
  echo "scale=6; $mm*60 + $ss + $ff/75" | bc
}

convert_with_cue() {
  local ape="$1" cue="$2"
  local dir; dir=$(dirname "$ape")
  local album="" album_perf=""

  log "  CUE split: $(basename "$ape")"

  # Collect track list
  local -a tlines=()
  while IFS= read -r l; do
    tlines+=("$l")
  done < <(parse_cue "$cue")

  # Extract album-level tags
  for l in "${tlines[@]}"; do
    if [[ "$l" == __ALBUM__* ]]; then
      IFS=$'\t' read -r _ album album_perf <<< "$l"
    fi
  done

  # Build numeric track list (exclude __ALBUM__ sentinel)
  local -a tdata=()
  for l in "${tlines[@]}"; do
    [[ "$l" == __ALBUM__* ]] && continue
    tdata+=("$l")
  done

  local total="${#tdata[@]}"
  local duration_total
  duration_total=$(ffprobe -v quiet -show_entries format=duration \
    -of default=noprint_wrappers=1:nokey=1 "$ape" 2>/dev/null || echo "0")

  for (( i=0; i<total; i++ )); do
    IFS=$'\t' read -r tnum title performer start_frames <<< "${tdata[$i]}"
    [[ "$performer" == "-" ]] && performer=""

    local start_s; start_s=$(cue_to_seconds "$start_frames")

    # Duration: from this track's start to the next track's start, or end of file
    local duration_arg=()
    if (( i+1 < total )); then
      IFS=$'\t' read -r _ _ _ next_frames <<< "${tdata[$((i+1))]}"
      local next_s; next_s=$(cue_to_seconds "$next_frames")
      local dur; dur=$(echo "scale=6; $next_s - $start_s" | bc)
      duration_arg=(-t "$dur")
    fi

    local padded; padded=$(printf "%02d" "$tnum")
    # Sanitize title for filename (replace /\:*?"<>| with _)
    local safe_title="${title//[\/\\:*?\"<>|]/_}"
    local out="$dir/${padded}. ${safe_title}.flac"

    if [[ -f "$out" ]]; then
      SKIPPED=$((SKIPPED+1))
      continue
    fi

    ffmpeg -loglevel error \
      -ss "$start_s" -i "$ape" "${duration_arg[@]}" \
      -c:a flac -compression_level 8 \
      -metadata title="$title" \
      -metadata artist="${performer:-$album_perf}" \
      -metadata album="$album" \
      -metadata track="$tnum/$total" \
      -metadata album_artist="$album_perf" \
      "$out" && ok "    $padded. $title" || { err "    FAILED: $title"; continue; }

    CONVERTED=$((CONVERTED+1))
  done
}

convert_simple() {
  local ape="$1"
  local dir; dir=$(dirname "$ape")
  local stem; stem=$(basename "$ape" .ape)
  local out="$dir/${stem}.flac"

  if [[ -f "$out" ]]; then
    SKIPPED=$((SKIPPED+1))
    return
  fi

  log "  Simple: $(basename "$ape")"
  ffmpeg -loglevel error -i "$ape" -c:a flac -compression_level 8 "$out" \
    && ok "    → $(basename "$out")" \
    || { err "    FAILED: $(basename "$ape")"; return; }
  CONVERTED=$((CONVERTED+1))
}

# --- Main ---
log "Scanning $ROOT for APE files..."

while IFS= read -r -d '' ape; do
  dir=$(dirname "$ape")
  # Find companion CUE (case-insensitive, same directory)
  cue=$(find "$dir" -maxdepth 1 -iname "*.cue" 2>/dev/null | head -1 || true)

  if [[ -n "$cue" ]]; then
    convert_with_cue "$ape" "$cue"
  else
    convert_simple "$ape"
  fi
done < <(find "$ROOT" -iname "*.ape" -print0)

echo ""
echo "Done. Converted: $CONVERTED  Skipped (exist): $SKIPPED  Errors: $ERRORS"
[[ $ERRORS -eq 0 ]] || echo "^ failed files above — fix manually or ignore (often garbled filenames)"
exit 0
