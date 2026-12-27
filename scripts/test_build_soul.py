"""Run: python3 -m unittest scripts/test_build_soul.py"""
import importlib.util, json, pathlib, tempfile, unittest
from PIL import Image

spec = importlib.util.spec_from_file_location("soul", pathlib.Path(__file__).with_name("build-soul.py"))
soul = importlib.util.module_from_spec(spec); spec.loader.exec_module(soul)
ART = pathlib.Path.home() / ".local/state/agent-artifacts"
STORE, CARD = ART / "p3r-desktop-fresh/extract", ART / "p3r-re/2026-11/r2/raw"
PEOPLE = CARD / "json/Xrd777/Battle/Tables/DatPersonaDataAsset.json"
HERE = (STORE / "meshes" / soul.PERSONA).exists() and (CARD / "meshes" / soul.CARD).exists()


class Table(unittest.TestCase):
    def test_no_persona_comes_twice(self):
        ids = [p[0] for p in soul.PERSONAS]
        self.assertEqual(len(ids), len(set(ids))); self.assertEqual(len(ids), len({p[1] for p in soul.PERSONAS}))

    @unittest.skipUnless(PEOPLE.exists(), "the owner's extract is not here")
    def test_each_has_the_arcana_of_the_game(self):
        def rows(o):
            if isinstance(o, list) and len(o) > 100: return o
            for x in o.values() if isinstance(o, dict) else o if isinstance(o, list) else ():
                if isinstance(x, (dict, list)) and (r := rows(x)): return r
        table = rows(json.loads(PEOPLE.read_text()))
        for number, _, name, arcana in soul.PERSONAS: self.assertEqual(table[number]["race"], arcana, name)


@unittest.skipUnless(HERE, "the owner's extract is not here")
class Built(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        cls.tmp = tempfile.TemporaryDirectory(); cls.out = pathlib.Path(cls.tmp.name) / "soul"
        cls.out.mkdir(); (cls.out / "old").touch(); soul.build(STORE, CARD, cls.out)
        cls.index = json.loads((cls.out / "soul.json").read_text())

    @classmethod
    def tearDownClass(cls): cls.tmp.cleanup()

    def test_a_build_replaces_the_folder_whole(self):
        self.assertFalse((self.out / "old").exists()); self.assertEqual(self.index["version"], 1)

    def test_the_card_has_its_shape_its_two_clips_and_its_back(self):
        for n in ("card.glb", "card-start.glb", "card-loop.glb"): self.assertEqual((self.out / n).read_bytes()[:4], b"glTF", n)
        with Image.open(self.out / "card.png") as im: self.assertEqual(im.mode, "RGBA")

    def test_every_persona_has_shape_clip_skin_words_and_place(self):
        self.assertEqual(len(self.index["personas"]), len(soul.PERSONAS))
        for p in self.index["personas"]:
            n = f"{p['id']:04d}"
            for f in (f"{n}.glb", f"{n}-idle.glb"): self.assertEqual((self.out / f).read_bytes()[:4], b"glTF", f)
            with Image.open(self.out / f"{n}.png") as im: self.assertEqual(im.mode, "RGB", n)
            with Image.open(self.out / f"word-{p['arcana']:03d}.png") as im: self.assertEqual(im.size, (1024, 512))

    def test_places_come_from_the_table_of_the_game(self):
        frost = next(p for p in self.index["personas"] if p["name"] == "Black Frost")
        self.assertEqual((frost["place"], frost["turn"], frost["fov"]), ([190.0, 0.0, -55.0], [-11.0, 12.0, 0.0], 45.0))


if __name__ == "__main__": unittest.main()
