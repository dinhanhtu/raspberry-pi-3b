"""A throwaway server that speaks just enough of the MPD protocol to test against."""

import socket
import threading


def _enc(value):
    """Reply entries may be str (encoded UTF-8) or bytes (sent verbatim)."""
    return value if isinstance(value, bytes) else value.encode("utf-8")


class StubMPD:
    """Scripted MPD. `replies` maps a full command line, or just its verb, to a
    list of reply lines (an OK response) or a raw "ACK ..." string. A reply
    entry given as bytes is written verbatim, which is how invalid UTF-8 is
    reproduced.
    """

    def __init__(self, replies=None, greeting="OK MPD 0.23.15"):
        self.replies = replies or {}
        self.greeting = greeting
        self.received = []
        self._lock = threading.Lock()
        self._sock = socket.socket()
        self._sock.setsockopt(socket.SOL_SOCKET, socket.SO_REUSEADDR, 1)
        self._sock.bind(("127.0.0.1", 0))
        self._sock.listen(8)
        self.port = self._sock.getsockname()[1]
        self._running = True
        self._thread = threading.Thread(target=self._accept, daemon=True)
        self._thread.start()

    def _accept(self):
        while self._running:
            try:
                conn, _addr = self._sock.accept()
            except OSError:
                return
            threading.Thread(target=self._session, args=(conn,), daemon=True).start()

    def _session(self, conn):
        # Binary I/O so a reply line may be raw bytes: real libraries contain
        # Latin-1 tags, and the client has to survive them.
        rfile = conn.makefile("rb")
        try:
            conn.sendall(_enc(self.greeting) + b"\n")
            if not self.greeting.startswith("OK"):
                return
            for raw in rfile:
                line = raw.decode("utf-8", "replace").strip()
                if not line:
                    continue
                with self._lock:
                    self.received.append(line)
                if line == "close":
                    break
                conn.sendall(self._reply(line))
        except OSError:
            pass
        finally:
            rfile.close()
            conn.close()

    def _reply(self, line):
        verb = line.split(" ", 1)[0]
        body = self.replies.get(line)
        if body is None:
            body = self.replies.get(verb, [])
        if isinstance(body, (str, bytes)):
            return _enc(body) + b"\n"
        return b"".join(_enc(entry) + b"\n" for entry in body) + b"OK\n"

    def commands(self):
        with self._lock:
            return [c for c in self.received if c != "close"]

    def close(self):
        self._running = False
        # close() alone does not wake a thread already blocked in accept(), and
        # the listener keeps answering until it returns — shutdown() ends it.
        try:
            self._sock.shutdown(socket.SHUT_RDWR)
        except OSError:
            pass
        self._sock.close()
        self._thread.join(timeout=2)
