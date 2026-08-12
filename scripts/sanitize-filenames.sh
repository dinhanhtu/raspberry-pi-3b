#!/usr/bin/env bash
# Sanitize music filenames for Linux/MPD/minidlna compatibility.
#
# Fixes (in order):
#   1. Strip Zing MP3 download junk: " - Đang ... Zing Mp3" suffix
#   2. Remove garbled parenthesised blocks containing high-byte garbage,
#      e.g. "(ªL¤Z)", "(¸UªÚ)". Keeps clean ASCII parens like "(Radio)".
#   3. Curly/smart apostrophes → straight apostrophe
#   4. French guillemets «» → straight double-quote
#   5. Collapse multiple spaces → single space
#   6. Trim leading/trailing whitespace from stem
#
# Run without --apply to preview. Nothing is renamed until you pass --apply.
#
# Usage:
#   ./sanitize-filenames.sh <music-dir>          # dry-run
#   ./sanitize-filenames.sh <music-dir> --apply  # rename for real

set -euo pipefail

ROOT="${1:-.}"
APPLY=0
[[ "${2:-}" == "--apply" ]] && APPLY=1

CHANGED=0
CONFLICTS=0

while IFS= read -r -d '' f; do
  dir=$(dirname "$f")
  base=$(basename "$f")
  stem="${base%.*}"
  ext="${base##*.}"

  # Skip filenames whose stem is *entirely* encoding-garbled (Latin-1 bytes
  # 0x80-0xBF misread as UTF-8, producing dense "Â…Ã…" runs with no readable
  # ASCII words). Files like "07 Lin Fan (ªL¤Z) - Bizarre" are NOT skipped —
  # they have a readable ASCII frame and the garbage paren gets stripped below.
  # Heuristic: if >40% of chars are in the garble range → skip the whole file.
  printf '%s' "$stem" | perl -ne '
    my $total = length($_);
    my $bad = () = /[\xC2\xC3][\x80-\xBF]/g;
    exit 1 if $total > 4 && $bad / $total > 0.4;
  ' || continue

  new="$stem"

  # 1. Zing MP3 download junk
  new=$(printf '%s' "$new" | sed 's/ - Đang cập nhật.*//; s/ - Zing Mp3//i')

  # 2. Garbled parenthesised blocks: only strip when ALL content chars are
  #    either non-ASCII (>=0x80) or known garble chars — not plain ASCII words.
  #    Strategy: require at least one byte >=0x80 AND no space inside (garble
  #    strings like "ªL¤Z" have no spaces; real text like "Feat. Robin Thicke"
  #    has spaces).
  new=$(printf '%s' "$new" | perl -pe 's/ \(([^ )]*[^\x00-\x7E][^ )]*)\)//g')

  # 3. Curly/smart apostrophes → straight
  new=$(printf '%s' "$new" | sed "s/\xe2\x80\x98/'/g; s/\xe2\x80\x99/'/g")

  # 4. French guillemets → straight double-quote
  new=$(printf '%s' "$new" | sed 's/«/"/g; s/»/"/g')

  # 5. Collapse multiple spaces
  new=$(printf '%s' "$new" | sed 's/  \+/ /g')

  # 6. Trim
  new="${new#"${new%%[! ]*}"}"
  new="${new%"${new##*[! ]}"}"

  [[ "$new" == "$stem" ]] && continue
  [[ -z "$new" ]] && { printf '\033[0;33mSKIP (empty stem)\033[0m  %s\n' "$base"; continue; }

  dest="$dir/$new.$ext"
  CHANGED=$((CHANGED+1))

  if [[ "$APPLY" -eq 1 ]]; then
    if [[ -e "$dest" && "$dest" != "$f" ]]; then
      printf '\033[0;31mCONFLICT\033[0m  %s\n  → %s  (exists, skipped)\n' "$base" "$new.$ext"
      CONFLICTS=$((CONFLICTS+1))
      continue
    fi
    mv -- "$f" "$dest"
    printf '\033[0;32mrenamed\033[0m  %s\n    → %s\n' "$base" "$new.$ext"
  else
    printf '\033[0;36mwould rename\033[0m  %s\n           → %s\n' "$base" "$new.$ext"
  fi

done < <(find "$ROOT" -type f \( \
    -iname "*.flac" -o -iname "*.mp3" \
    -o -iname "*.dts" -o -iname "*.ape" \
  \) -print0 | sort -z)

echo ""
if [[ "$APPLY" -eq 1 ]]; then
  echo "Renamed: $CHANGED  Conflicts: $CONFLICTS"
else
  echo "Would rename: $CHANGED files.  Run with --apply to execute."
fi
