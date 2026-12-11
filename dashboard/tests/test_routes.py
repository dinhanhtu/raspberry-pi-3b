"""Every endpoint the UI fetches must be routed; a missing one only shows up as a dead panel."""

import os
import re
import sys
import unittest

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
sys.path.insert(0, ROOT)

import server  # noqa: E402


def _ui_calls():
    """(path, is_post) for each literal api("/api/...") call in app.js."""
    with open(os.path.join(ROOT, "static", "app.js"), encoding="utf-8") as f:
        src = f.read()
    calls = []
    for m in re.finditer(r'api\("(/api/[^"?]+)"(,)?', src):
        calls.append((m.group(1), bool(m.group(2))))
    return calls


class UiRoutes(unittest.TestCase):
    def test_every_ui_call_has_a_route_for_its_method(self):
        missing = [
            f'{"POST" if post else "GET"} {path}'
            for path, post in _ui_calls()
            if path not in (server.POST_ROUTES if post else server.GET_ROUTES)
        ]
        self.assertEqual(missing, [])


if __name__ == "__main__":
    unittest.main()
