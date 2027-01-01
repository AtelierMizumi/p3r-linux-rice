"""Run: python3 -m unittest scripts/test_build_boot.py"""
import importlib.util, json, pathlib, tempfile, unittest

import numpy as np
from PIL import Image

spec = importlib.util.spec_from_file_location("bb", pathlib.Path(__file__).with_name("build-boot.py"))
bb = importlib.util.module_from_spec(spec)
spec.loader.exec_module(bb)

SKETCH = pathlib.Path.home() / ".local/state/agent-artifacts/p3r-desktop-fresh/2026-12/boot-sketch/wp-title.png"
HOME = pathlib.Path.home() / ".local"


def inputs(d):
    title, store = d / "title", d / "store"
    title.mkdir()
    # The drifting layers are wider than the screen; what stands beyond it is red here and must not show.
    for layer in ("sky", "clouds"):
        im = Image.new("RGBA", (2048, 1080), (255, 0, 0, 255)); im.paste((40, 80, 160, 255), (64, 0, 1984, 1080)); im.save(title / f"night-room-{layer}.png")
    Image.new("RGBA", (1920, 1080), (0, 0, 0, 0)).save(title / "night-room-room.png")
    (store / bb.LOGO).parent.mkdir(parents=True)
    im = Image.new("RGBA", (2048, 2048), (0, 0, 0, 0)); im.paste((255, 255, 255, 255), (382, 38, 1628, 932)); im.save(store / bb.LOGO)
    return title, store


class Build(unittest.TestCase):
    def test_picture(self):
        with tempfile.TemporaryDirectory() as t:
            d = pathlib.Path(t); title, store = inputs(d)
            bb.build(title, store, d / "boot")
            with Image.open(d / "boot/wallpaper.png") as im:
                self.assertEqual((im.size, im.mode), ((1920, 1080), "RGB"))
                a = np.asarray(im).astype(int)
            self.assertEqual(list((d / "boot").iterdir()), [d / "boot/wallpaper.png"])
        for x in (0, 1919):
            self.assertLess(a[5, x, 0], 60, "a strip from beyond the screen")
        self.assertGreater(a[200, 1350].min(), 240, "the logo stands where the game has it")
        self.assertLess(a[600, 920].sum(), a[40, 40].sum() / 2, "it is dark behind the list")

    def test_missing_art_keeps_the_old_picture(self):
        with tempfile.TemporaryDirectory() as t:
            d = pathlib.Path(t); title, store = inputs(d)
            (d / "boot").mkdir(); (d / "boot/wallpaper.png").write_text("old")
            (store / bb.LOGO).unlink()
            with self.assertRaises(FileNotFoundError): bb.build(title, store, d / "boot")
            self.assertEqual((d / "boot/wallpaper.png").read_text(), "old")

    @unittest.skipUnless(SKETCH.is_file() and (HOME / "share/p3r-desktop/title/title.json").is_file(), "the approved sketch is not on this machine")
    def test_equals_the_approved_sketch(self):
        with tempfile.TemporaryDirectory() as t:
            out = pathlib.Path(t) / "boot"
            bb.build(HOME / "share/p3r-desktop/title", HOME / "state/agent-artifacts/p3r-desktop-fresh/extract", out)
            got = np.asarray(Image.open(out / "wallpaper.png")).astype(int)
        diff = abs(got - np.asarray(Image.open(SKETCH).convert("RGB")).astype(int))
        self.assertLess(diff.mean(), 1)


if __name__ == "__main__": unittest.main()
