"""Minimal MPD protocol client.

Talking the line protocol directly beats shelling out to `mpc`: no subprocess
per poll on a 1 GHz Pi 3B, and the key/value replies parse unambiguously where
`mpc`'s human-formatted output does not.
"""

import socket

HOST = "127.0.0.1"
PORT = 6600
TIMEOUT = 3.0

# Commands the HTTP layer is allowed to forward verbatim (no arguments).
SIMPLE_COMMANDS = frozenset(
    {"play", "pause", "stop", "next", "previous", "toggle", "clear", "update"}
)


class MPDError(RuntimeError):
    pass


class _Conn:
    def __init__(self):
        self.sock = socket.create_connection((HOST, PORT), TIMEOUT)
        self.sock.settimeout(TIMEOUT)
        # errors="replace": MPD is specified as UTF-8, but real libraries carry
        # Latin-1/CP1252 tags from the 90s. A raw 0xC1 byte must not take down
        # the whole reply — one mangled character beats a dead connection.
        self.fp = self.sock.makefile(
            "rw", encoding="utf-8", errors="replace", newline="\n"
        )
        try:
            greeting = self.fp.readline()
            if not greeting.startswith("OK MPD"):
                raise MPDError(f"unexpected greeting: {greeting.strip()!r}")
        except BaseException:
            # __exit__ never runs for a constructor that raises, so the fd has
            # to be released here or every failed handshake leaks one.
            self.fp.close()
            self.sock.close()
            raise

    def __enter__(self):
        return self

    def __exit__(self, *_exc):
        try:
            self.fp.write("close\n")
            self.fp.flush()
        except OSError:
            pass
        self.fp.close()
        self.sock.close()

    def command(self, *args):
        """Send one command, return its reply as a list of (key, value)."""
        self.fp.write(" ".join(_quote(a) for a in args) + "\n")
        self.fp.flush()
        pairs = []
        while True:
            line = self.fp.readline()
            if not line:
                raise MPDError("connection closed mid-reply")
            line = line.rstrip("\n")
            if line == "OK":
                return pairs
            if line.startswith("ACK "):
                raise MPDError(line[4:])
            key, sep, value = line.partition(": ")
            if sep:
                pairs.append((key, value))


def _quote(arg):
    arg = str(arg)
    if arg and not any(c in arg for c in ' "\\\''):
        return arg
    return '"' + arg.replace("\\", "\\\\").replace('"', '\\"') + '"'


def _as_dict(pairs):
    return dict(pairs)


def _num(value, cast=int, default=None):
    try:
        return cast(value)
    except (TypeError, ValueError):
        return default


def player():
    """Current transport state, track metadata and queue length."""
    with _Conn() as c:
        status = _as_dict(c.command("status"))
        song = _as_dict(c.command("currentsong"))

    elapsed = _num(status.get("elapsed"), float, 0.0)
    duration = _num(status.get("duration"), float, 0.0)
    return {
        "state": status.get("state", "stop"),
        "volume": _num(status.get("volume"), int, -1),
        "repeat": status.get("repeat") == "1",
        "random": status.get("random") == "1",
        "single": status.get("single") == "1",
        "consume": status.get("consume") == "1",
        "elapsed": elapsed,
        "duration": duration,
        "bitrate": _num(status.get("bitrate"), int, 0),
        "audio": status.get("audio", ""),
        "playlist_length": _num(status.get("playlistlength"), int, 0),
        "song_pos": _num(status.get("song"), int, -1),
        "error": status.get("error", ""),
        "track": {
            "file": song.get("file", ""),
            "title": song.get("Title") or _basename(song.get("file", "")),
            "artist": song.get("Artist", ""),
            "album": song.get("Album", ""),
            "track": song.get("Track", ""),
            "date": song.get("Date", ""),
        },
    }


def _basename(path):
    return path.rsplit("/", 1)[-1] if path else ""


def queue(limit=200, context=20):
    """A window of the play queue, anchored near the current song.

    "Queue whole library" makes this thousands of entries; the UI only ever
    renders a screenful, so the window is asked of MPD rather than fetched
    whole and sliced. Entries keep their real MPD `pos`, so the caller can
    still number and highlight them correctly.
    """
    with _Conn() as c:
        status = _as_dict(c.command("status"))
        length = _num(status.get("playlistlength"), int, 0)
        if length <= 0:
            return []
        pos = _num(status.get("song"), int, 0) or 0
        start = max(0, min(pos - context, length - limit))
        end = min(length, start + limit)
        pairs = c.command("playlistinfo", f"{start}:{end}")

    songs, current = [], None
    for key, value in pairs:
        if key == "file":
            current = {"file": value, "title": _basename(value), "artist": "", "pos": -1}
            songs.append(current)
        elif current is None:
            continue
        elif key == "Title":
            current["title"] = value
        elif key == "Artist":
            current["artist"] = value
        elif key == "Time":
            current["time"] = _num(value, int, 0)
        elif key == "Pos":
            current["pos"] = _num(value, int, -1)
    return songs


def simple(command):
    if command not in SIMPLE_COMMANDS:
        raise MPDError(f"command not allowed: {command}")
    with _Conn() as c:
        # `toggle` is not MPD vocabulary — it maps to pause with an explicit arg
        # so the button is idempotent regardless of the current state.
        if command == "toggle":
            state = _as_dict(c.command("status")).get("state", "stop")
            if state == "stop":
                c.command("play")
            else:
                c.command("pause", "1" if state == "play" else "0")
        else:
            c.command(command)
    return player()


def set_volume(level):
    level = max(0, min(100, int(level)))
    with _Conn() as c:
        c.command("setvol", level)
    return level


def seek(seconds):
    with _Conn() as c:
        c.command("seekcur", f"{float(seconds):.3f}")


def play_pos(pos):
    with _Conn() as c:
        c.command("play", int(pos))


def load_library():
    """Queue the whole library and start playing — the empty-queue escape hatch."""
    return add("/", replace=True)


def _clean_path(path):
    """Normalise a database path. MPD would reject an escape itself, but a
    rejection here keeps `..` out of the log and the error legible."""
    path = (path or "").strip().strip("/")
    if any(part == ".." for part in path.split("/")):
        raise MPDError(f"invalid path: {path!r}")
    return path


def browse(path=""):
    """One directory level of the MPD database.

    `lsinfo` returns directories, files and playlists interleaved, each
    followed by its own metadata lines — so the accumulator has to be reset on
    every entry, not just on `file`, or a directory's Last-Modified lands on
    the previous track.
    """
    path = _clean_path(path)
    with _Conn() as c:
        pairs = c.command("lsinfo", path) if path else c.command("lsinfo")

    directories, files, current = [], [], None
    for key, value in pairs:
        if key == "directory":
            current = None
            directories.append({"path": value, "name": _basename(value)})
        elif key == "playlist":
            current = None
        elif key == "file":
            current = {"path": value, "name": _basename(value),
                       "title": "", "artist": "", "time": 0}
            files.append(current)
        elif current is None:
            continue
        elif key == "Title":
            current["title"] = value
        elif key == "Artist":
            current["artist"] = value
        elif key == "Time":
            current["time"] = _num(value, int, 0)

    directories.sort(key=lambda d: d["name"].lower())
    return {
        "path": path,
        # None means "already at the root", which the UI shows as no Up button.
        "parent": None if not path else path.rsplit("/", 1)[0] if "/" in path else "",
        "directories": directories,
        "files": files,
    }


def add(path, replace=False):
    """Queue a directory or a single file; `replace` swaps the queue and plays."""
    path = _clean_path(path) or "/"
    with _Conn() as c:
        if replace:
            c.command("clear")
        c.command("add", path)
        if replace:
            c.command("play")
    return player()
