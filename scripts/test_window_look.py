#!/usr/bin/env python3
"""The windows and the terminal follow the message box of the game, and their text can be read."""
import pathlib
import re
import struct
import unittest
import zlib

SESSION = pathlib.Path(__file__).resolve().parent.parent / "session"


def png_rows(path):
    data = path.read_bytes()
    w, h, depth, kind = struct.unpack(">IIBB", data[16:26])
    assert (depth, kind) == (8, 2), "plain RGB"
    raw, i = b"", 8
    while i < len(data):
        size, name = struct.unpack(">I4s", data[i : i + 8])
        raw += data[i + 8 : i + 8 + size] if name == b"IDAT" else b""
        i += size + 12
    raw = zlib.decompress(raw)
    return [[tuple(raw[y * (w * 3 + 1) + 1 + x * 3 :][:3]) for x in range(w)] for y in range(h) if raw[y * (w * 3 + 1)] == 0]


def light(c):
    return sum(k * (v / 12.92 if v <= 0.04045 else ((v + 0.055) / 1.055) ** 2.4) for k, v in zip((0.2126, 0.7152, 0.0722), (x / 255 for x in c)))


def contrast(a, b):
    a, b = sorted((light(a), light(b)))
    return (b + 0.05) / (a + 0.05)


class Terminal(unittest.TestCase):
    def setUp(self):
        lines = (SESSION / "p3r-kitty.conf").read_text().splitlines()
        self.conf = dict(l.split(None, 1) for l in lines if l.strip() and not l.startswith("#"))
        self.row = png_rows(SESSION / "kitty/panel.png")[0]

    def colour(self, name):
        return tuple(bytes.fromhex(self.conf[name].strip().lstrip("#")))

    def test_the_panel_goes_from_violet_blue_to_navy_as_the_message_box(self):
        for got, want in ((self.row[0], (31, 26, 106)), (self.row[-1], (18, 21, 52))):
            self.assertLessEqual(max(abs(a - b) for a, b in zip(got, want)), 3, (got, want))

    def test_every_text_colour_can_be_read_on_the_whole_panel(self):
        for name in ["foreground"] + [f"color{i}" for i in range(1, 16)]:
            for back in (self.row[0], self.row[len(self.row) // 2], self.row[-1]):
                self.assertGreaterEqual(contrast(self.colour(name), back), 4.5, name)

    def test_selected_is_black_on_white_as_in_every_list_of_the_game(self):
        for back, text in (("selection_background", "selection_foreground"), ("active_tab_background", "active_tab_foreground")):
            self.assertEqual((self.colour(back), self.colour(text)), ((255,) * 3, (0,) * 3))

    def test_the_folder_kitty_reads_by_itself_leads_to_the_same_settings(self):
        self.assertRegex((SESSION / "kitty/kitty.conf").read_text(), r"(?m)^include \.\./p3r-kitty\.conf$")
        self.assertEqual(self.conf["background_image"], "panel.png")


class Windows(unittest.TestCase):
    def test_a_blue_plane_stands_behind_a_window_up_and_to_the_right(self):
        kdl = (SESSION / "p3r-niri.kdl").read_text()
        shadow = re.search(r"\n    shadow \{(.*?)\n    \}", kdl, re.S)[1]
        x, y = map(int, re.search(r"offset x=(-?\d+) y=(-?\d+)", shadow).groups())
        self.assertTrue(x > 0 > y)
        self.assertRegex(shadow, r"softness 0\b")
        gap = int(re.search(r"\n    gaps (\d+)", kdl)[1])
        self.assertLess(max(x, -y), gap, "it must not reach the next window or the bar")


if __name__ == "__main__":
    unittest.main()
