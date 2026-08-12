#!/usr/bin/env bash
# Build an M3U8 playlist of the Raspberry Pi's minidlna library.
#
# minidlna serves plain HTTP with range support, so any player with an HTTP vfs
# (deadbeef's vfs_curl, mpv, vlc, mpd) can stream it — no SSH or network mount.
#
# Note: minidlna validates the Host header against its own address, so a
# hostname URL (raspberrypi.local) returns 400. The playlist must use the IP,
# which is why this script rediscovers the Pi on each run.
#
# Usage: ./pi-dlna-playlist.sh [output.m3u8]

set -euo pipefail

OUT="${1:-$HOME/Music/pi-dlna.m3u8}"
PORT=8200
PI_OUI='b8:27:eb|dc:a6:32|e4:5f:01|28:cd:c1|2c:cf:67|d8:3a:dd'

find_pi() {
    # Already known and serving? Keep it.
    if [[ -n "${PI_IP:-}" ]] && timeout 2 bash -c "exec 3<>/dev/tcp/$PI_IP/$PORT" 2>/dev/null; then
        echo "$PI_IP"; return 0
    fi
    local iface prefix
    iface=$(ip route show default | awk '{print $5; exit}')
    prefix=$(ip -4 -brief addr show "$iface" | awk '{print $3}' | cut -d/ -f1)
    prefix=${prefix%.*}
    seq 1 254 | xargs -P 254 -I{} ping -c1 -W1 "${prefix}.{}" >/dev/null 2>&1 || true
    # Prefer a Raspberry Pi MAC, then confirm minidlna answers.
    local ip mac
    while read -r ip mac; do
        [[ "$mac" =~ $PI_OUI ]] || continue
        timeout 2 bash -c "exec 3<>/dev/tcp/$ip/$PORT" 2>/dev/null && { echo "$ip"; return 0; }
    done < <(ip neigh show dev "$iface" |
        awk '{for (i=1; i<=NF; i++) if ($i=="lladdr") print $1"\t"$(i+1)}')
    return 1
}

PI_IP=$(find_pi) || { echo "No minidlna server found on this network" >&2; exit 1; }
echo "minidlna: http://${PI_IP}:${PORT}"

mkdir -p "$(dirname "$OUT")"
PI_IP="$PI_IP" PORT="$PORT" OUT="$OUT" python3 - <<'PY'
import os, urllib.request, xml.etree.ElementTree as ET

BASE = f"http://{os.environ['PI_IP']}:{os.environ['PORT']}"
CTL, SVC = BASE + "/ctl/ContentDir", "urn:schemas-upnp-org:service:ContentDirectory:1"
NS = {"didl": "urn:schemas-upnp-org:metadata-1-0/DIDL-Lite/",
      "dc": "http://purl.org/dc/elements/1.1/",
      "upnp": "urn:schemas-upnp-org:metadata-1-0/upnp/"}


def browse(object_id, start=0, count=200):
    body = f"""<?xml version="1.0"?>
<s:Envelope xmlns:s="http://schemas.xmlsoap.org/soap/envelope/" s:encodingStyle="http://schemas.xmlsoap.org/soap/encoding/">
<s:Body><u:Browse xmlns:u="{SVC}">
<ObjectID>{object_id}</ObjectID><BrowseFlag>BrowseDirectChildren</BrowseFlag>
<Filter>*</Filter><StartingIndex>{start}</StartingIndex>
<RequestedCount>{count}</RequestedCount><SortCriteria></SortCriteria>
</u:Browse></s:Body></s:Envelope>"""
    req = urllib.request.Request(CTL, data=body.encode(), headers={
        "Content-Type": 'text/xml; charset="utf-8"',
        "SOAPAction": f'"{SVC}#Browse"'})
    env = ET.fromstring(urllib.request.urlopen(req, timeout=15).read().decode("utf-8", "replace"))
    return ET.fromstring(env.findtext(".//Result") or "<empty/>"), int(env.findtext(".//TotalMatches") or 0)


def find_container(parent, title):
    didl, _ = browse(parent)
    for c in didl:
        if c.tag.endswith("container") and c.findtext("dc:title", "", NS) == title:
            return c.get("id")
    return None


def secs(duration):
    try:
        h, m, s = duration.split(":")
        return int(float(h) * 3600 + float(m) * 60 + float(s))
    except Exception:
        return -1


def unmangle(text):
    """minidlna passes non-UTF-8 tags through as Latin-1, so GBK/Big5/SJIS tags
    arrive as mojibake (未知 -> Î´Öª). Reverse it only when the round-trip
    actually yields CJK, so correct Latin text is never touched."""
    if not text or text.isascii():
        return text
    try:
        raw = text.encode("latin-1")
    except UnicodeEncodeError:
        return text
    for enc in ("gbk", "big5", "shift_jis"):
        try:
            decoded = raw.decode(enc)
        except UnicodeDecodeError:
            continue
        if any("\u4e00" <= c <= "\u9fff" or "\u3040" <= c <= "\u30ff" for c in decoded):
            return decoded
    return text


music = find_container("0", "Music")
flat = find_container(music, "All Music") if music else None
if not flat:
    raise SystemExit("minidlna has no Music/All Music container — is it still scanning?")

rows, skipped, start = [], [], 0
while True:
    didl, total = browse(flat, start)
    kids = list(didl)
    if not kids:
        break
    for it in kids:
        res = it.find("didl:res", NS)
        if not it.tag.endswith("item") or res is None:
            continue
        title = unmangle(it.findtext("dc:title", "", NS))
        # minidlna indexes 0-byte files (an interrupted copy); they return 416 and
        # would stall a player mid-playlist.
        if res.get("size", "0") == "0":
            skipped.append(title)
            continue
        rows.append((unmangle(it.findtext("upnp:album", "", NS)),
                     int(it.findtext("upnp:originalTrackNumber", "0", NS) or 0),
                     unmangle(it.findtext("upnp:artist", "", NS)),
                     title,
                     secs(res.get("duration", "")),
                     res.text))
    start += len(kids)
    if start >= total:
        break

rows.sort(key=lambda r: (r[0], r[1], r[3]))
out = os.environ["OUT"]
with open(out, "w", encoding="utf-8") as fh:
    fh.write("#EXTM3U\n")
    for album, track, artist, title, dur, url in rows:
        label = f"{artist} - {title}" if artist else title
        fh.write(f"#EXTINF:{dur},{label}\n")
        if album:
            fh.write(f"#EXTALB:{album}\n")
        fh.write(f"{url}\n")
print(f"wrote {len(rows)} tracks -> {out}")
if skipped:
    print(f"skipped {len(skipped)} unplayable (0-byte) tracks on the Pi:")
    for title in skipped:
        print(f"  - {title}")
PY
