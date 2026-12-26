"""Run: python3 -m unittest scripts/test_build_login.py"""
import importlib.util, json, os, pathlib, tempfile, unittest
from unittest import mock

import numpy as np
from PIL import Image

spec = importlib.util.spec_from_file_location("bl", pathlib.Path(__file__).with_name("build-login.py"))
bl = importlib.util.module_from_spec(spec)
spec.loader.exec_module(bl)

ART = pathlib.Path.home() / ".local/state/agent-artifacts/p3r-desktop-fresh/2026-12"
WALL, SKETCH = ART / "hud-sketch/wall.jpg", ART / "login-sketch/bg.png"
FILES = {"background.png", "atlas0.png", "atlas2.png", "word.png", "Amrys-Medium.otf"}


def store(d, names=("SAVE", "LOAD", "LOAD_Line")):
    for path in (bl.ATLAS0, bl.ATLAS2):
        (d / path).parent.mkdir(parents=True, exist_ok=True)
        Image.new("RGBA", (1024, 1024), (255, 255, 255, 90)).save(d / path)
    (d / bl.FONT).parent.mkdir(parents=True, exist_ok=True)
    (d / bl.FONT).write_bytes(b"OTTO font")
    (d / bl.WORD).parent.mkdir(parents=True, exist_ok=True)
    shapes = [{"Name": n, "Vertices": [{"X": k, "Y": 0}, {"X": 1, "Y": 0}, {"X": 1, "Y": 2.123456}], "Indices": [0, 1, 2]} for k, n in enumerate(names)]
    (d / bl.WORD).write_text(json.dumps([{"Properties": {"PlgData": {"PlgDatas": shapes}}}]))
    return d


class Grade(unittest.TestCase):
    @unittest.skipUnless(WALL.is_file() and SKETCH.is_file(), "the approved sketch is not on this machine")
    def test_equals_the_approved_sketch(self):
        got = np.asarray(bl.grade(bl.fit(Image.open(WALL)))).astype(int)
        want = np.asarray(Image.open(SKETCH).convert("RGB")).astype(int)
        self.assertEqual(got.shape, want.shape)
        # The sketch drew a false line in its outer 2 pixels; see the next test.
        self.assertLessEqual(abs(got - want)[2:-2, 2:-2].max(), 2)

    def test_no_line_where_opposite_borders_differ(self):
        im = Image.new("RGB", (320, 180), (40, 40, 60)); im.paste((230, 230, 240), (0, 90, 320, 180))
        out = np.asarray(bl.grade(im)).astype(int)
        self.assertLessEqual(abs(out[0] - out[4]).max(), 8)
        self.assertLessEqual(abs(out[-1] - out[-5]).max(), 8)

    def test_flat_grey_keeps_its_size_and_darkens_downwards(self):
        out = bl.grade(Image.new("RGB", (320, 180), (128, 128, 128)))
        self.assertEqual(out.size, (320, 180))
        light = np.asarray(out).sum(axis=(1, 2)).astype(int)
        self.assertTrue((np.diff(light) <= 0).all())
        self.assertLess(light[-1], light[0])

    def test_fit_covers_the_screen_from_the_middle(self):
        for size in ((4000, 1000), (1000, 4000), (640, 360)):
            self.assertEqual(bl.fit(Image.new("L", size)).size, (1920, 1080))
        wide = Image.new("RGB", (3840, 1080)); wide.paste((255, 0, 0), (960, 0, 2880, 1080))
        self.assertEqual(bl.fit(wide).getpixel((960, 540)), (255, 0, 0))


class Build(unittest.TestCase):
    def setUp(self):
        t = tempfile.TemporaryDirectory(); self.addCleanup(t.cleanup)
        self.d = pathlib.Path(t.name); self.out = self.d / "login"
        self.wall = self.d / "w.png"; Image.new("RGB", (192, 108), (90, 120, 200)).save(self.wall)

    def test_writes_exactly_the_five_files(self):
        bl.build(store(self.d / "s"), self.wall, self.out)
        self.assertEqual({p.name for p in self.out.iterdir()}, FILES)
        self.assertEqual({p.name for p in self.d.iterdir()}, {"s", "w.png", "login"}, "nothing temporary stays")
        with Image.open(self.out / "background.png") as im:
            self.assertEqual(im.size, (1920, 1080))
        with Image.open(self.out / "word.png") as im:
            self.assertEqual((im.size, im.mode), ((bl.WORD_BOX[2] * 2, bl.WORD_BOX[3] * 2), "RGBA"))

    def test_the_word_stays_on_the_white_sheet(self):
        square = {"v": [-900, -900, 900, -900, 900, 900, -900, 900], "i": [0, 1, 2, 0, 2, 3]}
        alpha = np.asarray(bl.draw_word({"LOAD": square, "LOAD_Line": square}).getchannel("A"))
        x0, y0, w, h = bl.WORD_BOX
        at = lambda x, y: alpha[(y - y0) * 2, (x - x0) * 2]
        self.assertEqual(at(1200, 300), 255)
        self.assertEqual(at(1200, 390), 0, "below the sheet")   # its edge is at 20 + .2955 x = 374.6
        self.assertEqual(at(1900, 100), 0, "over the navy corner")  # which begins at .2955 (x - 1522) = 111.7
        self.assertEqual(at(1900, 125), 255)

    def test_a_failed_build_keeps_the_old_folder(self):
        self.out.mkdir(); (self.out / "old").write_text("x")
        with self.assertRaises(ValueError):
            bl.build(store(self.d / "s", names=("SAVE",)), self.wall, self.out)
        self.assertEqual([p.name for p in self.out.iterdir()], ["old"])

    def test_the_wallpaper_is_the_one_mizu_remembers(self):
        state = self.d / "mizu/state/wallpaper"; state.parent.mkdir(parents=True)
        with mock.patch.dict(os.environ, XDG_CACHE_HOME=str(self.d)):
            self.assertIsNone(bl.current_wallpaper())
            state.write_text(f"{self.wall}\n")
            self.assertEqual(bl.current_wallpaper(), self.wall)
            state.write_text("/nowhere.png\n")
            self.assertIsNone(bl.current_wallpaper())


if __name__ == "__main__":
    unittest.main()
