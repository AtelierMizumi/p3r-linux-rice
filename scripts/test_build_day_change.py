"""Run: python3 -m unittest scripts/test_build_day_change.py"""
import importlib.util, json, pathlib, tempfile, unittest
import numpy as np
from PIL import Image

spec = importlib.util.spec_from_file_location("bd", pathlib.Path(__file__).with_name("build-day-change.py"))
bd = importlib.util.module_from_spec(spec); spec.loader.exec_module(bd)
STATE = pathlib.Path.home() / ".local/state/agent-artifacts/p3r-desktop-fresh"
SKETCH = STATE / "2026-12/day-sketch/data.json"


class Shapes(unittest.TestCase):
    square = {"v": [0, 0, 10, 0, 10, 20, 0, 20], "i": [0, 1, 2, 0, 2, 3]}

    def test_a_square_fills_its_picture_and_shows_no_join(self):
        im, box = bd.raster(self.square, 2)
        x, y, w, h = box
        self.assertLessEqual(x, 0); self.assertGreaterEqual(x + w, 10); self.assertGreaterEqual(y + h, 20)
        self.assertAlmostEqual(im.width / w, 2, places=6)
        a = np.asarray(im)[..., 3]
        left, top = round(-x * 2), round(-y * 2)
        self.assertTrue((a[top + 1:top + 39, left + 1:left + 19] == 255).all())
        self.assertEqual(int(a[0].max()), 0, "a clear rim, so scaling never cuts an edge")

    def test_every_picture_the_scene_asks_for(self):
        want = {f"{k}-{i}" for k in ("digit", "year", "limit") for i in range(10)} | {f"month-{i}" for i in range(12)} | {f"week-{i}" for i in range(7)}
        want |= {f"{k}-{i}" for k in ("mini", "big") for i in range(29)} | {"mini-body", "big-body", "disc", "rim", "limit-full", "limit-new", "limit-half"}
        self.assertEqual(want - set(bd.SPRITES), set())


@unittest.skipUnless(SKETCH.exists() and (STATE / "extract/json" / bd.UI).exists(), "the owner's extract is not here")
class Approved(unittest.TestCase):
    def test_the_numbers_are_the_approved_sketch(self):
        d = json.loads(SKETCH.read_text()); curves = bd.curves(STATE / "extract")
        self.assertEqual(set(curves) - set(d["C"]), set())
        for name, channels in curves.items():
            for a, b in zip(channels, d["C"][name], strict=True):
                np.testing.assert_allclose(np.array(a, float), np.array(b, float), atol=1e-4, err_msg=name)
        shapes = bd.shapes(STATE / "extract")
        self.assertEqual(len(shapes), len(d["S"]))
        for a, b in zip(shapes, d["S"]):  # the sketch kept two decimals
            self.assertEqual(list(a["i"]), b["i"]); np.testing.assert_allclose(a["v"], b["v"], atol=.0051)

    def test_a_build_replaces_the_folder_whole(self):
        with tempfile.TemporaryDirectory() as t:
            out = pathlib.Path(t) / "day"; out.mkdir(); (out / "old").touch()
            bd.build(STATE / "extract", out)
            self.assertFalse((out / "old").exists())
            d = json.loads((out / "day.json").read_text())
            for n in d["sprites"]: self.assertTrue((out / f"{n}.png").is_file(), n)
            self.assertEqual(Image.open(out / "name-11.png").size, (196, 43))


if __name__ == "__main__": unittest.main()
