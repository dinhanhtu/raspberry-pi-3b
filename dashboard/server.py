#!/usr/bin/env python3
"""Raspberry Pi 3B dashboard — stdlib HTTP server, no framework.

Flask would mean an extra apt package and ~20 MB of RSS on a 1 GB Pi for a
handful of JSON routes; http.server covers it with zero dependencies.

Usage: server.py [--host 0.0.0.0] [--port 8080]
"""

import argparse
import json
import mimetypes
import os
import sys
import traceback
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer
from urllib.parse import parse_qs, urlparse

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))

from api import audio, bluetooth, library, mpd, system  # noqa: E402

STATIC_DIR = os.path.join(os.path.dirname(os.path.abspath(__file__)), "static")
MAX_BODY = 64 * 1024


class ApiError(Exception):
    def __init__(self, message, code=400):
        super().__init__(message)
        self.code = code


def _int(body, key, default=None):
    value = body.get(key, default)
    if value is None:
        raise ApiError(f"missing field: {key}")
    try:
        return int(value)
    except (TypeError, ValueError):
        raise ApiError(f"field {key} must be an integer") from None


def _overview(_body):
    """Everything the main poll loop needs, in one round trip."""
    out = {"system": system.status(), "library": library.status(), "audio": audio.status()}
    try:
        out["player"] = mpd.player()
    except Exception as exc:  # noqa: BLE001
        # One unreadable tag must not blank the whole poll — the other three
        # panels are still good data.
        out["player"] = None
        out["player_error"] = str(exc)
    return out


GET_ROUTES = {
    "/api/all": _overview,
    "/api/system": lambda _b: system.status(),
    "/api/library": lambda _b: library.status(),
    "/api/audio": lambda _b: audio.status(),
    "/api/player": lambda _b: mpd.player(),
    "/api/player/queue": lambda q: {"queue": mpd.queue()},
    "/api/library/browse": lambda q: mpd.browse(q.get("path", "")),
    "/api/bluetooth": lambda _b: bluetooth.status(),
}

POST_ROUTES = {
    "/api/player/command": lambda b: mpd.simple(str(b.get("command", ""))),
    "/api/player/volume": lambda b: {"volume": mpd.set_volume(_int(b, "level"))},
    "/api/player/seek": lambda b: (mpd.seek(_int(b, "seconds")), mpd.player())[1],
    "/api/player/play": lambda b: (mpd.play_pos(_int(b, "pos")), mpd.player())[1],
    "/api/player/load": lambda _b: mpd.load_library(),
    "/api/player/add": lambda b: mpd.add(
        str(b.get("path", "")), replace=bool(b.get("replace"))
    ),
    "/api/audio/volume": lambda b: audio.set_level(_int(b, "level")),
    "/api/audio/mute": lambda b: audio.set_muted(bool(b.get("muted"))),
    "/api/library/rescan": lambda _b: library.rescan(),
    "/api/bluetooth/scan": lambda b: bluetooth.scan(_int(b, "seconds", 8)),
    "/api/bluetooth/power": lambda b: bluetooth.power(bool(b.get("on"))),
    "/api/bluetooth/action": lambda b: bluetooth.action(
        str(b.get("action", "")), str(b.get("mac", ""))
    ),
}


class Handler(BaseHTTPRequestHandler):
    server_version = "PiDashboard/1.0"
    protocol_version = "HTTP/1.1"

    def do_GET(self):  # noqa: N802 - BaseHTTPRequestHandler API
        parsed = urlparse(self.path)
        if parsed.path in GET_ROUTES:
            # urlparse+parse_qs also handles the percent-decoding that browse
            # paths need — folder names contain spaces, '&' and '#'.
            query = {k: v[0] for k, v in parse_qs(parsed.query).items() if v}
            self._dispatch(GET_ROUTES[parsed.path], query)
        else:
            self._serve_static(parsed.path)

    def do_POST(self):  # noqa: N802 - BaseHTTPRequestHandler API
        path = self.path.split("?", 1)[0]
        handler = POST_ROUTES.get(path)
        if handler is None:
            self._send_json({"error": "not found"}, 404)
            return
        try:
            body = self._read_body()
        except ApiError as exc:
            self._send_json({"error": str(exc)}, exc.code)
            return
        self._dispatch(handler, body)

    def _dispatch(self, handler, body):
        try:
            self._send_json(handler(body))
        except ApiError as exc:
            self._send_json({"error": str(exc)}, exc.code)
        except (mpd.MPDError, bluetooth.BluetoothError, RuntimeError) as exc:
            self._send_json({"error": str(exc)}, 502)
        except OSError as exc:
            self._send_json({"error": f"unavailable: {exc}"}, 503)
        except Exception as exc:  # noqa: BLE001
            # Anything unforeseen still owes the client a reply: letting it
            # escape kills the worker thread and resets the connection, which
            # the browser reports as a bare network error with no diagnosis.
            traceback.print_exc()
            self._send_json(
                {"error": f"internal error: {type(exc).__name__}: {exc}"}, 500
            )

    def _read_body(self):
        length = self.headers.get("Content-Length")
        if not length:
            return {}
        try:
            size = int(length)
        except ValueError:
            raise ApiError("bad Content-Length") from None
        if size > MAX_BODY:
            raise ApiError("body too large", 413)
        raw = self.rfile.read(size)
        if not raw.strip():
            return {}
        try:
            body = json.loads(raw)
        except ValueError:
            raise ApiError("body must be JSON") from None
        if not isinstance(body, dict):
            raise ApiError("body must be a JSON object")
        return body

    def _serve_static(self, path):
        rel = path.lstrip("/") or "index.html"
        target = os.path.realpath(os.path.join(STATIC_DIR, rel))
        # realpath collapses ../ and resolves symlinks, so this prefix check is
        # what keeps the handler inside static/.
        if not target.startswith(STATIC_DIR + os.sep) or not os.path.isfile(target):
            self._send_json({"error": "not found"}, 404)
            return
        ctype = mimetypes.guess_type(target)[0] or "application/octet-stream"
        with open(target, "rb") as fh:
            payload = fh.read()
        self._send(payload, ctype, 200)

    def _send_json(self, payload, code=200):
        self._send(json.dumps(payload).encode("utf-8"), "application/json", code)

    def _send(self, payload, ctype, code):
        self.send_response(code)
        self.send_header("Content-Type", ctype)
        self.send_header("Content-Length", str(len(payload)))
        self.send_header("Cache-Control", "no-store")
        self.end_headers()
        self.wfile.write(payload)

    def log_message(self, fmt, *args):
        # journald already timestamps; keep one terse line per request.
        sys.stderr.write("%s %s\n" % (self.address_string(), fmt % args))


def main():
    parser = argparse.ArgumentParser(description="Raspberry Pi dashboard")
    parser.add_argument("--host", default=os.environ.get("PI_DASH_HOST", "0.0.0.0"))
    parser.add_argument("--port", type=int, default=int(os.environ.get("PI_DASH_PORT", 8080)))
    args = parser.parse_args()

    httpd = ThreadingHTTPServer((args.host, args.port), Handler)
    httpd.daemon_threads = True
    print(f"pi-dashboard listening on http://{args.host}:{args.port}", flush=True)
    try:
        httpd.serve_forever()
    except KeyboardInterrupt:
        pass
    finally:
        httpd.server_close()


if __name__ == "__main__":
    main()
