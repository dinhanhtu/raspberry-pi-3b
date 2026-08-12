"""Throttle-word tests.

The undervoltage panel silently reported nothing on a real Pi 3B because the
sysfs export does not exist on current Pi OS kernels. These pin the fallback.
"""

import os
import sys
import unittest
from unittest import mock

sys.path.insert(0, os.path.dirname(os.path.dirname(os.path.abspath(__file__))))

from api import system  # noqa: E402

NO_SYSFS = ""
VCGEN_OK = "throttled=0x50005\n"


class TestThrottle(unittest.TestCase):
    def _patch(self, sysfs, vcgencmd):
        calls = []

        def run(args, timeout=5):
            calls.append(list(args))
            return vcgencmd

        for target, attr, repl in (
            (system, "_read", lambda _p: sysfs),
            (system.shell, "run", run),
        ):
            patcher = mock.patch.object(target, attr, repl)
            patcher.start()
            self.addCleanup(patcher.stop)
        return calls

    def test_falls_back_to_vcgencmd_when_sysfs_absent(self):
        """0x50005 is what a browning-out Pi 3B actually reports."""
        calls = self._patch(NO_SYSFS, (0, VCGEN_OK))
        t = system._throttled()

        self.assertEqual(calls, [["vcgencmd", "get_throttled"]])
        self.assertEqual(t["bits"], "0x50005")
        self.assertTrue(t["undervoltage_now"])
        self.assertTrue(t["throttled_now"])
        self.assertTrue(t["undervoltage_ever"])
        self.assertTrue(t["throttled_ever"])
        self.assertFalse(t["freq_capped_now"])

    def test_sysfs_wins_when_present_and_skips_the_subprocess(self):
        calls = self._patch("0x0", (0, VCGEN_OK))
        t = system._throttled()

        self.assertEqual(calls, [])  # no vcgencmd spawned on the fast path
        self.assertFalse(t["undervoltage_now"])
        self.assertFalse(t["throttled_ever"])

    def test_distinguishes_past_from_present(self):
        """0x50000: it happened since boot, but the rail is fine right now."""
        self._patch(NO_SYSFS, (0, "throttled=0x50000\n"))
        t = system._throttled()

        self.assertFalse(t["undervoltage_now"])
        self.assertFalse(t["throttled_now"])
        self.assertTrue(t["undervoltage_ever"])
        self.assertTrue(t["throttled_ever"])

    def test_frequency_capping_bit(self):
        self._patch(NO_SYSFS, (0, "throttled=0x2\n"))
        self.assertTrue(system._throttled()["freq_capped_now"])

    def test_missing_vcgencmd_reports_unknown_rather_than_healthy(self):
        """A non-Pi host must return None, not a all-clear reading."""
        self._patch(NO_SYSFS, (127, "vcgencmd: not found"))
        self.assertIsNone(system._throttled())

    def test_garbage_output_reports_unknown(self):
        self._patch(NO_SYSFS, (0, "throttled=banana\n"))
        self.assertIsNone(system._throttled())


if __name__ == "__main__":
    unittest.main()
