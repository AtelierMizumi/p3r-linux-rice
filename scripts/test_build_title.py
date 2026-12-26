import json, tempfile, unittest
from pathlib import Path
import importlib.util

import numpy as np
from PIL import Image

spec = importlib.util.spec_from_file_location("build_title", Path(__file__).with_name("build-title.py"))
bt = importlib.util.module_from_spec(spec); spec.loader.exec_module(bt)
LAYOUT = bt.layout()


class Check(unittest.TestCase):
    def setUp(self):
        self.tmp = tempfile.TemporaryDirectory(); self.dir = Path(self.tmp.name)
        for name in bt.pictures(LAYOUT):
            wide = name.split("-")[2] in LAYOUT["drift"]["layer"]
            Image.new("RGBA", (2048 if wide else 1920, 1080)).save(self.dir / f"{name}.png")
        for n in ("prompt-fill", "prompt-line"): Image.new("RGBA", (1000, 1080)).save(self.dir / f"{n}.png")
        (self.dir / "title.json").write_text('{"version": 1}')
    def tearDown(self): self.tmp.cleanup()

    def test_a_good_folder(self): self.assertEqual(bt.check(self.dir), [])
    def test_a_missing_layer(self):
        (self.dir / "day-press-room.png").unlink(); self.assertEqual(len(bt.check(self.dir)), 1)
    def test_another_size(self):
        Image.new("RGBA", (800, 600)).save(self.dir / "day-press-room.png"); self.assertEqual(len(bt.check(self.dir)), 1)
    def test_a_broken_picture(self):
        p = self.dir / "day-press-room.png"; p.write_bytes(p.read_bytes()[:200]); self.assertEqual(len(bt.check(self.dir)), 1)
    def test_no_mark(self):
        (self.dir / "title.json").unlink(); self.assertEqual(len(bt.check(self.dir)), 1)
    def test_haze_keeps_layers_apart(self):
        # Screening every layer equals screening the finished picture, and transparency stays.
        px = np.random.default_rng(1).random((4, 1080, 1920))[:, ::90, ::160]
        haze = px[3:4]; screen = lambda c: c + haze * (1 - c)
        low, top, a = px[0], px[1], px[2]
        self.assertTrue(np.allclose(screen(low) * (1 - a) + screen(top) * a, screen(low * (1 - a) + top * a)))
        im = Image.new("RGBA", (1920, 1080), (10, 20, 30, 77)); out = bt.haze(im, "day")
        self.assertEqual(out.getpixel((0, 0))[3], 77); self.assertGreater(out.getpixel((0, 0))[2], 30)
        self.assertEqual(out.getpixel((1919, 1079))[:3], (10, 20, 30))
    def test_the_outline_has_no_lines_inside_a_letter(self):
        fill, line = bt.prompt(LAYOUT)
        inside = np.asarray(fill)[..., 3] > 250
        self.assertEqual(int((np.asarray(line)[..., 3][inside] > 8).sum()), 0)
        self.assertGreater(int((np.asarray(line)[..., 3] > 128).sum()), 5000)
    def test_makoto_may_be_missing(self):
        # His pose needs a file the owner grabs separately; the night works without him.
        self.assertNotIn("night-press-makoto", bt.pictures(LAYOUT))

    def test_the_night_filter_lights_the_corners_only(self):
        noise = Image.new("RGB", (64, 64), (128, 128, 128))
        out = bt.night_filter(Image.new("RGBA", (2048, 1080), (90, 60, 60, 77)), noise)
        self.assertEqual(out.getpixel((1024, 648)), (90, 60, 60, 77))  # its centre is (0.5, 0.6)
        r, g, b, a = out.getpixel((64, 0)); self.assertEqual(a, 77); self.assertLess(r, 90); self.assertGreater(b, g); self.assertGreater(b, 120)
    def test_the_night_filter_keeps_layers_apart(self):
        noise = Image.fromarray(np.random.default_rng(2).integers(0, 256, (64, 64, 3), np.uint8))
        flat = lambda *c: Image.new("RGBA", (1920, 1080), c)
        low, top = flat(20, 40, 50, 255), flat(10, 20, 30, 128)  # dark enough that no channel is cut at 255
        whole = low.copy(); whole.alpha_composite(top); whole = np.asarray(bt.night_filter(whole, noise)).astype(int)
        low, top = bt.night_filter(low, noise), bt.night_filter(top, noise); low.alpha_composite(top)
        self.assertLessEqual(np.abs(np.asarray(low).astype(int) - whole).max(), 3)
    def test_the_line_stays_inside_the_figure(self):
        im = Image.new("RGBA", (40, 40)); im.paste((0, 206, 254, 255), (10, 10, 30, 40))
        out = bt.with_lines(im); self.assertEqual(out.getpixel((5, 5))[3], 0)
        self.assertLess(out.getpixel((10, 20))[1], 206); self.assertEqual(out.getpixel((20, 20)), (0, 206, 254, 255))


if __name__ == "__main__": unittest.main()
