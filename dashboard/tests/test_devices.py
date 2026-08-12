"""Bluetooth and ALSA tests — command construction and output parsing."""

import os
import sys
import unittest
from unittest import mock

sys.path.insert(0, os.path.dirname(os.path.dirname(os.path.abspath(__file__))))

from api import audio, bluetooth  # noqa: E402

DEVICES_ALL = """Device 40:ED:98:1A:9F:88 FiiO BTR5
Device C8:1A:F5:65:CD:FC MINI60HE MAX-1
Device 80:C3:BA:62:DB:39 MOMENTUM TW 4
"""
DEVICES_PAIRED = "Device 40:ED:98:1A:9F:88 FiiO BTR5\nDevice 80:C3:BA:62:DB:39 MOMENTUM TW 4\n"
DEVICES_CONNECTED = "Device 80:C3:BA:62:DB:39 MOMENTUM TW 4\n"
DEVICES_TRUSTED = "Device 40:ED:98:1A:9F:88 FiiO BTR5\n"

SHOW = """Controller B8:27:EB:11:22:33 (public)
\tName: raspberrypi
\tAlias: Pi Audio
\tPowered: yes
\tDiscoverable: no
\tDiscovering: no
"""


def fake_shell(table, recorder=None):
    """Route argv tuples to canned (rc, output) pairs; default is (0, "")."""
    def run(args, timeout=5):
        if recorder is not None:
            recorder.append(list(args))
        return table.get(tuple(args), (0, ""))
    return run


class TestBluetoothParsing(unittest.TestCase):
    def setUp(self):
        self.calls = []
        table = {
            ("bluetoothctl", "devices"): (0, DEVICES_ALL),
            ("bluetoothctl", "devices", "Paired"): (0, DEVICES_PAIRED),
            ("bluetoothctl", "devices", "Connected"): (0, DEVICES_CONNECTED),
            ("bluetoothctl", "devices", "Trusted"): (0, DEVICES_TRUSTED),
            ("bluetoothctl", "show"): (0, SHOW),
        }
        patcher = mock.patch.object(bluetooth.shell, "run", fake_shell(table, self.calls))
        patcher.start()
        self.addCleanup(patcher.stop)

    def test_merges_paired_connected_trusted_flags(self):
        by_mac = {d["mac"]: d for d in bluetooth.devices()}

        self.assertEqual(len(by_mac), 3)
        self.assertEqual(
            by_mac["80:C3:BA:62:DB:39"],
            {"mac": "80:C3:BA:62:DB:39", "name": "MOMENTUM TW 4",
             "paired": True, "connected": True, "trusted": False},
        )
        self.assertTrue(by_mac["40:ED:98:1A:9F:88"]["trusted"])
        self.assertFalse(by_mac["C8:1A:F5:65:CD:FC"]["paired"])

    def test_connected_device_sorts_first(self):
        self.assertEqual(bluetooth.devices()[0]["mac"], "80:C3:BA:62:DB:39")

    def test_controller_fields(self):
        c = bluetooth.controller()
        self.assertEqual(c["name"], "Pi Audio")
        self.assertTrue(c["powered"])
        self.assertFalse(c["discovering"])


class TestBluetoothGuards(unittest.TestCase):
    def setUp(self):
        self.calls = []
        patcher = mock.patch.object(bluetooth.shell, "run", fake_shell({}, self.calls))
        patcher.start()
        self.addCleanup(patcher.stop)

    def test_rejects_non_mac_addresses(self):
        for bad in ("", "x;id", "AA:BB:CC:DD:EE", "AA:BB:CC:DD:EE:FF extra",
                    "$(id)", "AA:BB:CC:DD:EE:GG"):
            with self.assertRaises(bluetooth.BluetoothError):
                bluetooth.action("connect", bad)
        self.assertEqual(self.calls, [])

    def test_rejects_actions_outside_allowlist(self):
        for bad in ("scan", "remove;id", "", "power"):
            with self.assertRaises(bluetooth.BluetoothError):
                bluetooth.action(bad, "AA:BB:CC:DD:EE:FF")
        self.assertEqual(self.calls, [])

    def test_accepts_lowercase_mac_and_uppercases_it(self):
        bluetooth.action("connect", "aa:bb:cc:dd:ee:ff")
        self.assertIn(["bluetoothctl", "connect", "AA:BB:CC:DD:EE:FF"], self.calls)

    def test_scan_window_is_clamped(self):
        bluetooth.scan(9999)
        self.assertIn(["bluetoothctl", "--timeout", "30", "scan", "on"], self.calls)

    def test_failure_text_becomes_error_despite_zero_exit(self):
        table = {("bluetoothctl", "connect", "AA:BB:CC:DD:EE:FF"):
                 (0, "Attempting to connect\nFailed to connect: br-connection-timeout")}
        with mock.patch.object(bluetooth.shell, "run", fake_shell(table)):
            with self.assertRaises(bluetooth.BluetoothError) as ctx:
                bluetooth.action("connect", "AA:BB:CC:DD:EE:FF")
        self.assertIn("br-connection-timeout", str(ctx.exception))


SCONTROLS = """Simple mixer control 'PCM',0
Simple mixer control 'Master',0
Simple mixer control 'Mic',0
"""
SGET_MASTER = """Simple mixer control 'Master',0
  Playback channels: Front Left - Front Right
  Limits: Playback 0 - 65536
  Mono:
  Front Left: Playback 41287 [63%] [on]
  Front Right: Playback 41287 [63%] [on]
"""


class TestAudio(unittest.TestCase):
    def _patch(self, table, cards, asound=""):
        """Start each patcher exactly once and register that same one for teardown."""
        recorder = []
        for target, attr, replacement in (
            (audio.shell, "run", fake_shell(table, recorder)),
            (audio, "_cards", lambda: cards),
            (audio, "_read", lambda p: asound if "asound" in p else ""),
        ):
            patcher = mock.patch.object(target, attr, replacement)
            patcher.start()
            self.addCleanup(patcher.stop)
        return recorder

    def test_prefers_master_over_pcm(self):
        table = {
            ("amixer", "-c", "1", "scontrols"): (0, SCONTROLS),
            ("amixer", "-c", "1", "sget", "Master"): (0, SGET_MASTER),
        }
        self._patch(table, [{"index": 1, "id": "card1", "name": "DAC", "usb": True}])
        st = audio.status()
        self.assertEqual(st["control"], "Master")
        self.assertEqual(st["level"], 63)
        self.assertFalse(st["muted"])

    def test_asound_conf_pins_the_default_card(self):
        conf = 'pcm.!default { type plug\n  slave.pcm "hw:2,0" }\n'
        cards = [{"index": 0, "id": "card0", "name": "SoC", "usb": False},
                 {"index": 2, "id": "card2", "name": "DAC", "usb": True}]
        self._patch({("amixer", "-c", "2", "scontrols"): (0, "")}, cards, asound=conf)
        self.assertEqual(audio.status()["default_card"], 2)

    def test_card_without_mixer_reports_none_and_refuses_writes(self):
        cards = [{"index": 0, "id": "card0", "name": "DAC", "usb": True}]
        self._patch({("amixer", "-c", "0", "scontrols"): (1, "no controls")}, cards)
        self.assertIsNone(audio.status()["control"])
        with self.assertRaises(RuntimeError):
            audio.set_level(50)

    def test_set_level_clamps_and_rereads(self):
        table = {
            ("amixer", "-c", "0", "scontrols"): (0, "Simple mixer control 'PCM',0\n"),
            ("amixer", "-c", "0", "sget", "PCM"): (0, "  Front Left: Playback 100 [7%] [on]\n"),
        }
        calls = self._patch(table, [{"index": 0, "id": "card0", "name": "DAC", "usb": True}])
        audio.set_level(400)
        self.assertIn(["amixer", "-c", "0", "sset", "PCM", "100%"], calls)

    def test_muted_flag_is_read(self):
        table = {
            ("amixer", "-c", "0", "scontrols"): (0, "Simple mixer control 'PCM',0\n"),
            ("amixer", "-c", "0", "sget", "PCM"): (0, "  Front Left: Playback 0 [12%] [off]\n"),
        }
        self._patch(table, [{"index": 0, "id": "card0", "name": "DAC", "usb": True}])
        self.assertTrue(audio.status()["muted"])


if __name__ == "__main__":
    unittest.main()
