#!/usr/bin/env python3
"""Opens the P3R Camp menu when Super is tapped alone.

niri cannot bind a bare modifier, so this reads the keyboards directly (evdev, user in the input group).
A tap is Super pressed and released with no other key pressed while it is held.
Any other key cancels the tap. Repeats are ignored.
usage: p3r-super-tap.py            (optional: nothing installs or starts it; the menu is on Super+Space)
Privilege: reading /dev/input/event* needs the input group, and that group can read every keyboard.
This is the cost of a bare-Super tap on niri. A udev rule for one device or a system helper would narrow it.
"""
import os
import selectors
import subprocess
import sys

try:
    import evdev
    from evdev import ecodes
except ImportError:  # the file still imports so the tests can load it
    evdev = None
    ecodes = None

PRESS, RELEASE = 1, 0
META_KEYS = {125, 126}  # KEY_LEFTMETA, KEY_RIGHTMETA
CAMP_MENU = ["/usr/local/bin/p3r-niri-session", "--toggle", "root"]


class TapDetector:
    """feed(code, value) returns 1 when a bare Super tap ends, else 0."""

    def __init__(self):
        self.meta_down = False
        self.armed = False

    def feed(self, code, value):
        if value == 2:  # auto-repeat: not a new press
            return 0
        if code in META_KEYS:
            if value == PRESS and not self.meta_down:
                self.meta_down = True
                self.armed = True
                return 0
            if value == RELEASE and self.meta_down:
                self.meta_down = False
                fired = self.armed
                self.armed = False
                return 1 if fired else 0
            return 0
        if value == PRESS and self.meta_down:
            self.armed = False  # another key while Super is held: not a tap
        return 0


def _loginctl(args):
    return subprocess.check_output(["loginctl", *args], text=True, timeout=2)


def may_open_menu(session_id, run=_loginctl):
    """True only when logind says this session is active and not locked. Any unknown answer means no.

    Limitation: the shell's own lock (the IPC "lock" message) may not set LockedHint, so this covers
    logind locks only until the shell publishes its lock state.
    """
    if not session_id:
        return False
    try:
        locked = run(["show-session", session_id, "--value", "-p", "LockedHint"]).strip()
        active = run(["show-session", session_id, "--value", "-p", "Active"]).strip()
    except (OSError, subprocess.SubprocessError):
        return False
    return locked == "no" and active == "yes"


def keyboards():
    found = []
    for path in evdev.list_devices():
        dev = evdev.InputDevice(path)
        keys = dev.capabilities().get(ecodes.EV_KEY, [])
        if ecodes.KEY_A in keys and ecodes.KEY_LEFTMETA in keys:
            found.append(dev)
    return found


def main():
    if evdev is None:
        print("p3r-super-tap: python-evdev is missing", file=sys.stderr)
        return 1
    devices = keyboards()
    if not devices:
        print("p3r-super-tap: no keyboard readable; add the user to the input group", file=sys.stderr)
        return 1
    detector = TapDetector()
    sel = selectors.DefaultSelector()
    for dev in devices:
        sel.register(dev, selectors.EVENT_READ)
    while True:
        for key, _ in sel.select():
            dev = key.fileobj
            try:
                events = dev.read()
            except BlockingIOError:  # nothing to read yet
                continue
            except OSError:  # keyboard unplugged
                sel.unregister(dev)
                if not sel.get_map():
                    return 1
                continue
            for ev in events:
                if ev.type != ecodes.EV_KEY:
                    continue
                if detector.feed(ev.code, ev.value) and may_open_menu(os.environ.get("XDG_SESSION_ID", "")):
                    subprocess.Popen(CAMP_MENU)


if __name__ == "__main__":
    sys.exit(main())
