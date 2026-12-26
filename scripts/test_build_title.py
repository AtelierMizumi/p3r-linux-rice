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
        im = Image.new("RGBA", (1920, 1080), (10, 20, 30, 77)); out = bt.haze(im, "night")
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


if __name__ == "__main__": unittest.main()
