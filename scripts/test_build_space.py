"""Run: python3 -m unittest scripts/test_build_space.py"""
import importlib.util, json, pathlib, tempfile, unittest
import numpy as np
from PIL import Image

spec = importlib.util.spec_from_file_location("bs", pathlib.Path(__file__).with_name("build-space.py"))
bs = importlib.util.module_from_spec(spec); spec.loader.exec_module(bs)
STORE = pathlib.Path.home() / ".local/state/agent-artifacts/p3r-desktop-fresh/extract"


class Pictures(unittest.TestCase):
    def test_light_is_added_and_never_wraps_round(self):
        base = Image.new("RGBA", (4, 4), (10, 200, 200, 255)); glow = Image.new("RGBA", (2, 2), (0, 100, 170, 255))
        a = np.asarray(bs.add_light(base, glow, (1, 1)))
        self.assertEqual(tuple(a[1, 1]), (10, 255, 255, 255)); self.assertEqual(tuple(a[0, 0]), (10, 200, 200, 255))

    def test_light_over_the_edge_is_cut(self):
        base = Image.new("RGBA", (4, 4), (0, 0, 0, 255)); glow = Image.new("RGBA", (4, 4), (0, 50, 0, 255))
        a = np.asarray(bs.add_light(base, glow, (-2, 2)))
        self.assertEqual(a.shape, (4, 4, 4)); self.assertEqual(int((a[..., 1] == 50).sum()), 4)

    def test_a_shape_fills_its_picture(self):
        im = bs.raster({"Vertices": [{"X": x, "Y": y} for x, y in ((5, 5), (25, 5), (25, 15), (5, 15))], "Indices": [0, 1, 2, 0, 2, 3]})
        self.assertEqual(im.size, (20, 10)); self.assertTrue((np.asarray(im)[1:-1, 1:-1, 3] == 255).all())


@unittest.skipUnless((STORE / "textures" / bs.UI).exists(), "the owner's extract is not here")
class Built(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        cls.tmp = tempfile.TemporaryDirectory(); cls.out = pathlib.Path(cls.tmp.name) / "space"
        cls.out.mkdir(); (cls.out / "old").touch(); bs.build(STORE, cls.out)

    @classmethod
    def tearDownClass(cls): cls.tmp.cleanup()

    def test_a_build_replaces_the_folder_whole(self):
        self.assertFalse((self.out / "old").exists())
        self.assertEqual(json.loads((self.out / "space.json").read_text())["version"], 1)
        for n in bs.PIECES: self.assertTrue((self.out / f"{n}.png").is_file(), n)
        for n in range(1, 8): self.assertTrue((self.out / f"shade-{n}.png").is_file())
        for n in range(1, 7): self.assertTrue((self.out / f"nth-{n}.png").is_file())
        self.assertTrue((self.out / "Amrys-Medium.otf").is_file())

    def test_the_tower_has_no_gap(self):
        im = Image.open(self.out / "tower.png")
        self.assertEqual(im.size, bs.TOWER)
        a = np.asarray(im)[..., 3] > 200
        rows = a.sum(1)
        self.assertGreater(int(rows[400:-10].min()), 250, "every row between the spire and the foot is stone")

    def test_nothing_of_the_tower_is_cut_off_at_the_left(self):
        for im, (x, _) in bs.tower_parts(STORE):
            self.assertEqual(int((np.asarray(im)[:, :max(0, bs.TOWER_LEFT - x), 3] > 8).sum()), 0)

    def test_the_joins_agree(self):
        """Where two pictures of the tower overlap they show the same stones."""
        parts = bs.tower_parts(STORE)
        for low, high in ((1, 2), (0, 1)):
            (a, (ax, ay)), (b, (bx, by)) = parts[low], parts[high]
            x0, y0 = max(ax, bx), max(ay, by); x1, y1 = min(ax + a.width, bx + b.width), min(ay + a.height, by + b.height)
            p, q = (np.asarray(i.crop((x0 - x, y0 - y, x1 - x, y1 - y))).astype(float) for i, x, y in ((a, ax, ay), (b, bx, by)))
            both = (p[..., 3] > 220) & (q[..., 3] > 220)
            self.assertGreater(float(np.corrcoef(p[..., 1][both], q[..., 1][both])[0, 1]), .6, (low, high))


if __name__ == "__main__": unittest.main()
