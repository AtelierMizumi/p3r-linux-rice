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

    def test_the_faces_of_the_game_are_there(self):
        names = {p[2] for p in soul.PERSONAS}
        own = {"Orpheus", "Thanatos", "Messiah"}
        friends = {"Trismegistus", "Isis", "Caesar", "Artemisia", "Juno", "Athena", "Kala-Nemi", "Castor", "Cerberus"}
        self.assertLessEqual(own | friends, names)

    @unittest.skipUnless(PEOPLE.exists(), "the owner's extract is not here")
    def test_each_has_the_arcana_of_the_game(self):
        def rows(o):
            if isinstance(o, list) and len(o) > 100: return o
            for x in o.values() if isinstance(o, dict) else o if isinstance(o, list) else ():
                if isinstance(x, (dict, list)) and (r := rows(x)): return r
        table = rows(json.loads(PEOPLE.read_text()))
        for number, _, name, arcana in soul.PERSONAS: self.assertEqual(table[number]["race"], arcana, name)


class Card(unittest.TestCase):
    def test_the_card_comes_from_the_same_store_as_the_rest_when_it_was_grabbed(self):
        with tempfile.TemporaryDirectory() as tmp:
            store, other = pathlib.Path(tmp) / "store", pathlib.Path(tmp) / "other"
            self.assertEqual(soul.card_folder(store, other)("meshes"), other / "meshes" / soul.CARD)
            shape = store / "meshes/P3R/Content" / soul.CARD / "Models/SK_Pp2001_000.glb"
            shape.parent.mkdir(parents=True); shape.touch()
            self.assertEqual(soul.card_folder(store, other)("anims"), store / "anims/P3R/Content" / soul.CARD)

    def test_a_set_grabs_the_card(self):
        lines = (pathlib.Path(__file__).parents[1] / "data/asset-sets/card.txt").read_text().splitlines()
        self.assertIn(f"P3R/Content/{soul.CARD}/**", lines)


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
        self.assertFalse((self.out / "old").exists()); self.assertEqual(self.index["version"], 2)

    def test_the_card_has_its_shape_its_two_clips_and_its_back(self):
        for n in ("card.glb", "card-start.glb", "card-loop.glb"): self.assertEqual((self.out / n).read_bytes()[:4], b"glTF", n)
        with Image.open(self.out / "card.png") as im: self.assertEqual(im.mode, "RGBA")

    def test_the_card_has_a_front_for_every_arcana_and_the_clips_of_the_second_layer(self):
        for n in ("list-start", "list-loop", "list-cancel"): self.assertEqual((self.out / f"card-{n}.glb").read_bytes()[:4], b"glTF", n)
        with Image.open(self.out / "card-fronts.png") as im:
            w, h = soul.FRONT
            self.assertEqual((im.size, im.mode), ((w * 7, h * 3), "RGB"))
            cells = {im.crop((n % 7 * w, n // 7 * h, n % 7 * w + w, n // 7 * h + h)).tobytes() for n in range(21)}
        self.assertEqual(len(cells), 21)

    def test_every_persona_has_shape_clip_skin_words_and_place(self):
        self.assertEqual(len(self.index["personas"]), len(soul.PERSONAS))
        for p in self.index["personas"]:
            n = f"{p['id']:04d}"
            for f in (f"{n}.glb", f"{n}-idle.glb"): self.assertEqual((self.out / f).read_bytes()[:4], b"glTF", f)
            with Image.open(self.out / f"{n}.png") as im:
                self.assertEqual(im.mode, "RGBA", n); self.assertGreater(len(im.getchannel("A").getcolors()), 1, "no painted shade")
            for f in (f"{n}-shade.png", f"{n}-mask.png"):
                with Image.open(self.out / f) as im: self.assertEqual(im.mode, "RGB", f)
            with Image.open(self.out / f"word-{p['arcana']:03d}.png") as im: self.assertEqual(im.size, (1024, 512))

    def test_places_come_from_the_table_of_the_game(self):
        orpheus = next(p for p in self.index["personas"] if p["name"] == "Orpheus")
        self.assertEqual((orpheus["place"], orpheus["turn"], orpheus["fov"]), ([190.0, 0.0, -195.0], [0.0, 22.0, 0.0], 45.0))

    def test_the_light_is_that_of_the_page_or_of_the_own_row(self):
        light = {p["name"]: p["light"] for p in self.index["personas"]}
        self.assertEqual(light["Orpheus"]["light"], [1.0, 1.1, 1.2]); self.assertEqual(light["Orpheus"]["high_bias"], -0.2)
        self.assertEqual([round(v, 3) for v in light["Orpheus"]["direction"]], [-0.602, 0.576, 0.553])
        self.assertEqual([round(v, 3) for v in light["Castor"]["shadow"]], [0.216, 0.229, 0.943])
        self.assertEqual(light["Castor"]["direction"], light["Orpheus"]["direction"])


if __name__ == "__main__": unittest.main()
