#!/usr/bin/env python3
"""Tests for scripts/p3r-super-tap.py: a bare Super tap fires once, any other key cancels it."""
import importlib.util
import pathlib
import unittest

HERE = pathlib.Path(__file__).resolve().parent
spec = importlib.util.spec_from_file_location("p3r_super_tap", HERE / "p3r-super-tap.py")
tap = importlib.util.module_from_spec(spec)
spec.loader.exec_module(tap)

PRESS, RELEASE = 1, 0
META = 125      # KEY_LEFTMETA
SPACE = 57      # KEY_SPACE
A = 30          # KEY_A


class SuperTapTest(unittest.TestCase):
    def feed(self, detector, events):
        fired = 0
        for code, value in events:
            fired += detector.feed(code, value)
        return fired

    def test_bare_tap_fires_once(self):
        d = tap.TapDetector()
        self.assertEqual(self.feed(d, [(META, PRESS), (META, RELEASE)]), 1)

    def test_super_then_key_cancels(self):
        d = tap.TapDetector()
        self.assertEqual(self.feed(d, [(META, PRESS), (SPACE, PRESS), (SPACE, RELEASE), (META, RELEASE)]), 0)

    def test_key_held_while_super_is_pressed_cancels(self):
        d = tap.TapDetector()
        self.assertEqual(self.feed(d, [(META, PRESS), (A, PRESS), (META, RELEASE), (A, RELEASE)]), 0)

    def test_key_pressed_and_released_before_super_still_allows_next_tap(self):
        d = tap.TapDetector()
        self.feed(d, [(A, PRESS), (A, RELEASE)])
        self.assertEqual(self.feed(d, [(META, PRESS), (META, RELEASE)]), 1)

    def test_two_taps_fire_twice(self):
        d = tap.TapDetector()
        self.assertEqual(self.feed(d, [(META, PRESS), (META, RELEASE), (META, PRESS), (META, RELEASE)]), 2)

    def test_super_combo_does_not_leak_into_next_tap(self):
        d = tap.TapDetector()
        self.feed(d, [(META, PRESS), (SPACE, PRESS), (SPACE, RELEASE), (META, RELEASE)])
        self.assertEqual(self.feed(d, [(META, PRESS), (META, RELEASE)]), 1)

    def test_repeat_events_are_ignored(self):
        d = tap.TapDetector()
        self.assertEqual(self.feed(d, [(META, PRESS), (META, 2), (META, RELEASE)]), 1)


class MayOpenMenuTest(unittest.TestCase):
    """The menu may open only when logind says the session is active and not locked. Anything unknown means no."""

    def gate(self, outputs):
        def run(args):
            key = args[-1]
            if isinstance(outputs, Exception):
                raise outputs
            return outputs[key]
        return tap.may_open_menu("7", run)

    def test_active_and_unlocked_opens(self):
        self.assertTrue(self.gate({"LockedHint": "no\n", "Active": "yes\n"}))

    def test_locked_refuses(self):
        self.assertFalse(self.gate({"LockedHint": "yes\n", "Active": "yes\n"}))

    def test_inactive_session_refuses(self):
        self.assertFalse(self.gate({"LockedHint": "no\n", "Active": "no\n"}))

    def test_unknown_answer_refuses(self):
        self.assertFalse(self.gate({"LockedHint": "\n", "Active": "yes\n"}))

    def test_loginctl_failure_refuses(self):
        self.assertFalse(self.gate(OSError("no loginctl")))

    def test_missing_session_id_refuses(self):
        self.assertFalse(tap.may_open_menu("", lambda args: "yes\n"))


if __name__ == "__main__":
    unittest.main()
