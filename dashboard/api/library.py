"""minidlna index statistics.

Numbers come from minidlna's own sqlite index rather than a directory walk:
it is what the DLNA clients actually see, and it costs one query instead of
stat()-ing every file on a class-10 SD card.
"""

import os
import sqlite3
import time

from . import shell

DB_PATH = os.environ.get("MINIDLNA_DB", "/var/cache/minidlna/files.db")
MUSIC_DIR = os.environ.get("PI_MUSIC_DIR", "/mnt/data/music")
AUDIO_EXT = frozenset({".flac", ".mp3", ".m4a", ".ogg", ".opus", ".wav", ".wma", ".ape"})
CACHE_TTL = 30.0

_cache = {"at": 0.0, "value": None}


def _query_db():
    if not os.path.exists(DB_PATH):
        return None
    uri = f"file:{DB_PATH}?mode=ro"
    try:
        conn = sqlite3.connect(uri, uri=True, timeout=2.0)
    except sqlite3.Error:
        return None
    try:
        row = conn.execute(
            "SELECT COUNT(*), COALESCE(SUM(SIZE), 0), COUNT(DISTINCT ARTIST),"
            " COUNT(DISTINCT ALBUM) FROM DETAILS WHERE MIME LIKE 'audio%'"
        ).fetchone()
    except sqlite3.Error:
        return None
    finally:
        conn.close()
    if not row:
        return None
    return {
        "tracks": row[0],
        "bytes": row[1],
        "artists": row[2],
        "albums": row[3],
        "source": "minidlna-index",
    }


def _walk_fallback():
    tracks = 0
    total = 0
    for root, _dirs, files in os.walk(MUSIC_DIR):
        for name in files:
            if os.path.splitext(name)[1].lower() not in AUDIO_EXT:
                continue
            tracks += 1
            try:
                total += os.path.getsize(os.path.join(root, name))
            except OSError:
                pass
    return {
        "tracks": tracks,
        "bytes": total,
        "artists": None,
        "albums": None,
        "source": "filesystem",
    }


def _scanned_at():
    try:
        return os.path.getmtime(DB_PATH)
    except OSError:
        return None


def status():
    now = time.time()
    if _cache["value"] is not None and now - _cache["at"] < CACHE_TTL:
        stats = _cache["value"]
    else:
        stats = _query_db() or _walk_fallback()
        _cache.update(at=now, value=stats)

    return {
        **stats,
        "music_dir": MUSIC_DIR,
        "scanned_at": _scanned_at(),
        "services": {
            "minidlna": shell.service_active("minidlna"),
            "mpd": shell.service_active("mpd"),
            "upmpdcli": shell.service_active("upmpdcli"),
            "smbd": shell.service_active("smbd"),
        },
    }


def rescan():
    """Force minidlna to rebuild its index on next start."""
    rc, out = shell.run(["systemctl", "restart", "minidlna"], timeout=15)
    if rc:
        raise RuntimeError(out.strip() or "failed to restart minidlna")
    _cache.update(at=0.0, value=None)
    return status()
