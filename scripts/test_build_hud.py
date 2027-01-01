"""Run: python3 -m unittest scripts/test_build_hud.py"""
import importlib.util, pathlib, tempfile, unittest
from PIL import Image

spec = importlib.util.spec_from_file_location("bh", pathlib.Path(__file__).with_name("build-hud.py"))
bh = importlib.util.module_from_spec(spec)
spec.loader.exec_module(bh)


class Build(unittest.TestCase):
    def store(self, d):
        for path, size in bh.SOURCES.values():
            f = d / "textures" / path
            f.parent.mkdir(parents=True, exist_ok=True)
            grey = "DAY_WAVE" in path
            Image.new("L" if grey else "RGBA", size, 90 if grey else (255, 255, 255, 200)).save(f)
        return d

    def test_every_picture_the_shell_asks_for(self):
        with tempfile.TemporaryDirectory() as t:
            d = pathlib.Path(t)
            bh.build(self.store(d / "s"), d / "o")
            names = {p.name for p in (d / "o").iterdir()}
            want = {f"moon-{i}.png" for i in range(30)} | {f"month-{i}.png" for i in range(1, 13)} | {f"{k}-{i}.png" for k in ("day", "small", "floor") for i in range(10)}
            want |= {f"week-{i}.png" for i in range(7)} | {f"plate-{k}.png" for k in ("day", "sat", "sun")} | {"floor-F.png", "forms.png", "masks.png", "edges.png", "warp.png", "shade.png", "hud.json"}
            want |= {f"word-{w}.png" for w in ("WEEKDAY", "WEEKEND", "HOLIDAY", "DARKHOUR")} | {f"brush-{k}.png" for k in ("blue", "green")}
            want |= {f"time-{p}.png" for p in ("EarlyMorning", "Morning", "LunchTime", "Afternoon", "AfterSchool", "Evening", "LateNight", "Daytime", "DarkHour")}
            want |= {f"mail-{p}.png" for p in ("word", "today", "new", "bang", "envelope", "chip", "stranger")} | {f"{k}-{i}.png" for k in ("thin", "bold") for i in range(10)} | {"max.png", "classroom.png"}
            self.assertEqual(want - names, set())
            self.assertFalse([n for n in names if n.endswith(".part")])

    def test_water_sheets_carry_no_alpha(self):
        # Qt multiplies colour by alpha on loading, which would spoil numbers kept in the other channels.
        with tempfile.TemporaryDirectory() as t:
            d = pathlib.Path(t)
            bh.build(self.store(d / "s"), d / "o")
            for n in ("forms", "masks", "edges", "warp"):
                self.assertEqual(Image.open(d / "o" / f"{n}.png").mode, "RGB")

    def test_tint_keeps_the_shape_and_the_dark_rim(self):
        im = Image.new("RGBA", (2, 1))
        im.putpixel((0, 0), (255, 255, 255, 255))
        im.putpixel((1, 0), (0, 0, 0, 128))
        out = bh.tint(im, (22, 226, 234))
        self.assertEqual((out.getpixel((0, 0)), out.getpixel((1, 0))), ((22, 226, 234, 255), (0, 0, 0, 128)))

    def test_missing_art_says_where_to_look(self):
        with tempfile.TemporaryDirectory() as t, self.assertRaises(SystemExit) as e:
            bh.build(pathlib.Path(t), pathlib.Path(t) / "o")
        self.assertIn("extracting-assets.md", str(e.exception))


if __name__ == "__main__":
    unittest.main()
