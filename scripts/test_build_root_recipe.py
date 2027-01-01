#!/usr/bin/env python3
"""Tests for build-root-recipe.py on a tiny fake extract (no game data needed)."""
import json, os, subprocess, sys, tempfile, unittest

HERE = os.path.dirname(os.path.abspath(__file__))
SCRIPT = os.path.join(HERE, "build-root-recipe.py")
CAMP = "Xrd777/UI/Camp"
ICONS = "Xrd777/UI/Common/ItemIcon/Platforms/_XSX"

BASE_JSON = (
    "Root/Plg/PLG_UI_Camp",
    "Root/Uim/UIM_UI_Camp_In",
    "Root/Uim/UIM_UI_Camp_Cursor_On",
    "Root/Uim/UIM_UI_Camp_Cursor_In_Bounce",
    "Root/Uim/UIM_UI_Camp_Loop_L",
    "Root/Uim/UIM_UI_Camp_Txt_Cursor_On",
    "Layout/DT_UILayout_CampRoot",
    "Layout/DT_UITriangularCursor_CampRoot",
    "Param/DT_CampParamTop",
    "Skill/Uim/UIM_UI_Camp_Skill_Gun_Loop",
    "Param/DT_CampParamSkill",
    "Layout/DT_UILayout_CampSkill",
    "Layout/DT_UILayout_CampSkill2",
    "Param/DT_CampParamSystem",
    *(f"Root/Uim/UIM_UI_Camp_Top_WaterLight_{layer}_{i:02d}" for layer in "ab" for i in range(30)),
)

SHARD_MASKS = tuple(f"Material/Textures/Hologram/T_UI_HologramMask_{m}_00_Alp" for m in "ABCD")

ANIM_DIR = "Xrd777/Characters/Player/PC0051/AnmUI"
ANIMS = tuple(
    f"{ANIM_DIR}/A_PC0051_UIA{n}.glb"
    for n in (
        "0007_BASE_Campequip", "0008_BASE_CampequipLoop", "0009_BASE_CampSTATUSStart", "0010_BASE_CampSTATUSLoop",
        "0011_BASE_CampQUEST", "0012_BASE_CampQUESTLoop",
        "0013_BASE_CommuStart", "0014_BASE_CommuLoop", "0015_BASE_CommuListStart", "0016_BASE_CommuListLoop",
    )
)

L10N_JSON = (
    "Root/Texture/SPR_UI_Camp",
    "Layout/DT_UILayout_CampSystem",
    "Layout/DT_UITriangularCursor_CampSystem",
    "Layout/DT_UILayout_CampConfig",
    "Layout/DT_UILayout_CampConfigTextCollision",
)

UI_CUES = (
    "0000_Sys_Cursor.wav",
    "0001_ok_1.wav",
    "0002_cancel.wav",
    "0003_camp_open.wav",
    "0004_camp_close.wav",
    "0005_page.wav",
    "0008_error.wav",
    "0028_Sys_Configue_Switch.wav",
)


def write(path, data=b"x"):
    os.makedirs(os.path.dirname(path), exist_ok=True)
    with open(path, "wb") as f:
        f.write(data if isinstance(data, bytes) else data.encode())


def spr_json(names):
    return json.dumps({
        "exports": [{
            "Type": "SprAsset",
            "Properties": {
                "mTexArray": [{"ObjectName": "Texture2D'%s'" % n} for n in names],
                "SprDatas": [],
            },
        }]
    })


def fake_raw(root, textures, en=(), base=(), en_json=L10N_JSON, base_spr_only=False):
    if base_spr_only:
        write(os.path.join(root, f"json/{CAMP}/Root/Texture/SPR_UI_Camp.json"), spr_json(textures))
    else:
        for rel in L10N_JSON:
            payload = spr_json(textures) if rel.endswith("SPR_UI_Camp") else b"BASE_JSON"
            write(os.path.join(root, f"json/{CAMP}/{rel}.json"), payload)
        for rel in en_json:
            payload = spr_json(textures) if rel.endswith("SPR_UI_Camp") else b"EN_JSON"
            write(os.path.join(root, f"json/L10N/en/{CAMP}/{rel}.json"), payload)
    for rel in BASE_JSON:
        write(os.path.join(root, f"json/{CAMP}/{rel}.json"))
    for rel in SHARD_MASKS:
        for ext in ("png", "tex.json"):
            write(os.path.join(root, f"textures/{CAMP}/{rel}.{ext}"))
    write(os.path.join(root, f"json/{ICONS}/SPR_UI_ItemIcon_00.json"))
    for ext in ("png", "tex.json"):
        write(os.path.join(root, f"textures/{ICONS}/T_UI_ItemIcon_00_texture.{ext}"))
    for rel in ANIMS:
        write(os.path.join(root, f"raw/anims/{rel}"), b"GLB")
    for f in ("Amrys-Medium", "FOT-SkipPro-E", "Font_FOT-SkipStd-E"):
        write(os.path.join(root, f"fonts/Xrd777/Font/{f}.otf"), b"FONT")
    write(os.path.join(root, "raw/P3R/Config/DefaultInput.ini"), b"[/Script/Engine.InputSettings]\n")
    for n in en:
        for ext in ("png", "tex.json"):
            write(os.path.join(root, f"textures/L10N/en/{CAMP}/Root/Texture/{n}.{ext}"), b"EN")
    for n in base:
        for ext in ("png", "tex.json"):
            write(os.path.join(root, f"textures/{CAMP}/Root/Texture/{n}.{ext}"), b"BASE")


def run(raw, out, extra=()):
    return subprocess.run([sys.executable, "-I", SCRIPT, "--raw", raw, "--out", out, *extra], capture_output=True, text=True)


class BuildRootRecipeTests(unittest.TestCase):
    def test_prefers_l10n_en_json_and_textures_and_falls_back_to_base(self):
        with tempfile.TemporaryDirectory() as t:
            raw, out = os.path.join(t, "raw"), os.path.join(t, "entries.json")
            fake_raw(raw, ["T_A", "T_B"], en=["T_A"], base=["T_B"])
            r = run(raw, out)
            self.assertEqual(r.returncode, 0, r.stderr)
            with open(out) as fp:
                entries = json.load(fp)
            by_id = {e["id"]: e for e in entries}

            ta = by_id[f"{CAMP}/Root/Texture/T_A.png"]
            self.assertEqual(ta["from"], f"textures/L10N/en/{CAMP}/Root/Texture/T_A.png")
            self.assertEqual(ta["source"], f"P3R/Content/L10N/en/{CAMP}/Root/Texture/T_A.uasset")

            tb = by_id[f"{CAMP}/Root/Texture/T_B.png"]
            self.assertEqual(tb["from"], f"textures/{CAMP}/Root/Texture/T_B.png")
            self.assertTrue(tb["source"].endswith("Root/Texture/T_B.uasset"))

            self.assertEqual({i for i in by_id if "ItemIcon" in i}, {f"{ICONS}/{n}" for n in ("SPR_UI_ItemIcon_00.json", "T_UI_ItemIcon_00_texture.png", "T_UI_ItemIcon_00_texture.tex.json")})

            # L10N/en JSON preference
            for rel in L10N_JSON:
                e = by_id[f"{CAMP}/{rel}.json"]
                self.assertEqual(e["from"], f"json/L10N/en/{CAMP}/{rel}.json", e)
                self.assertEqual(e["source"], f"P3R/Content/L10N/en/{CAMP}/{rel}.uasset", e)

            # Fallback to base when no L10N/en JSON exists
            sys_param = by_id[f"{CAMP}/Param/DT_CampParamSystem.json"]
            self.assertEqual(sys_param["from"], f"json/{CAMP}/Param/DT_CampParamSystem.json")
            self.assertEqual(sys_param["source"], f"P3R/Content/{CAMP}/Param/DT_CampParamSystem.uasset")

            for want in (
                f"{CAMP}/Root/Plg/PLG_UI_Camp.json",
                f"{CAMP}/Root/Uim/UIM_UI_Camp_In.json",
                f"{CAMP}/Layout/DT_UILayout_CampRoot.json",
                f"{CAMP}/Param/DT_CampParamTop.json",
                f"{CAMP}/Root/Texture/SPR_UI_Camp.json",
                f"{CAMP}/Root/Texture/T_A.tex.json",
                f"{CAMP}/Skill/Uim/UIM_UI_Camp_Skill_Gun_Loop.json",
                f"{CAMP}/Param/DT_CampParamSkill.json",
                f"{CAMP}/Layout/DT_UILayout_CampSkill.json",
                f"{CAMP}/Layout/DT_UILayout_CampSkill2.json",
            ):
                self.assertIn(want, by_id)

            for f in ("Amrys-Medium", "FOT-SkipPro-E", "Font_FOT-SkipStd-E"):
                fe = by_id[f"Xrd777/Font/{f}.otf"]
                self.assertEqual(fe["from"], f"fonts/Xrd777/Font/{f}.otf")
                self.assertEqual(fe["source"], f"P3R/Content/Xrd777/Font/{f}.ufont")

            di = by_id["P3R/Config/DefaultInput.ini"]
            self.assertEqual(di["from"], "raw/P3R/Config/DefaultInput.ini")
            self.assertEqual(di["source"], "P3R/Config/DefaultInput.ini")
            self.assertEqual(di["class"], "asset")

            self.assertFalse(any("Gun_S_In" in i or "Gun_L_In" in i for i in by_id))
            self.assertTrue(all(e["class"] == "asset" for e in entries))

    def test_l10n_prefer_json_falls_back_when_en_absent(self):
        with tempfile.TemporaryDirectory() as t:
            raw, out = os.path.join(t, "raw"), os.path.join(t, "entries.json")
            # Only SPR_UI_Camp in base, no L10N/en JSON for SPR_UI_Camp or DT_UILayout_CampConfig
            fake_raw(
                raw,
                ["T_A"],
                en=["T_A"],
                en_json=(
                    "Layout/DT_UILayout_CampSystem",
                    "Layout/DT_UITriangularCursor_CampSystem",
                    "Layout/DT_UILayout_CampConfigTextCollision",
                ),
            )
            r = run(raw, out)
            self.assertEqual(r.returncode, 0, r.stderr)
            with open(out) as fp:
                by_id = {e["id"]: e for e in json.load(fp)}
            spr = by_id[f"{CAMP}/Root/Texture/SPR_UI_Camp.json"]
            self.assertEqual(spr["from"], f"json/{CAMP}/Root/Texture/SPR_UI_Camp.json")
            self.assertEqual(spr["source"], f"P3R/Content/{CAMP}/Root/Texture/SPR_UI_Camp.uasset")
            cfg = by_id[f"{CAMP}/Layout/DT_UILayout_CampConfig.json"]
            self.assertEqual(cfg["from"], f"json/{CAMP}/Layout/DT_UILayout_CampConfig.json")
            self.assertEqual(cfg["source"], f"P3R/Content/{CAMP}/Layout/DT_UILayout_CampConfig.uasset")

    def test_fails_when_texture_missing(self):
        with tempfile.TemporaryDirectory() as t:
            raw, out = os.path.join(t, "raw"), os.path.join(t, "entries.json")
            fake_raw(raw, ["T_A", "T_GONE"], en=["T_A"])
            r = run(raw, out)
            self.assertNotEqual(r.returncode, 0)
            self.assertIn("T_GONE", r.stderr)
            self.assertFalse(os.path.exists(out))

    def test_copy_to_copies_en_json_and_textures(self):
        with tempfile.TemporaryDirectory() as t:
            raw, out, dest = os.path.join(t, "raw"), os.path.join(t, "entries.json"), os.path.join(t, "dev")
            fake_raw(raw, ["T_A"], en=["T_A"])
            r = run(raw, out, ["--copy-to", dest])
            self.assertEqual(r.returncode, 0, r.stderr)
            with open(os.path.join(dest, f"textures/L10N/en/{CAMP}/Root/Texture/T_A.png"), "rb") as fp:
                self.assertEqual(fp.read(), b"EN")
            with open(os.path.join(dest, f"json/L10N/en/{CAMP}/Layout/DT_UILayout_CampSystem.json"), "rb") as fp:
                self.assertEqual(fp.read(), b"EN_JSON")
            self.assertTrue(os.path.exists(os.path.join(dest, f"json/{CAMP}/Root/Plg/PLG_UI_Camp.json")))
            self.assertTrue(os.path.exists(os.path.join(dest, "raw/P3R/Config/DefaultInput.ini")))

    def test_merge_preserves_existing_entries_and_updates_matching_ids(self):
        with tempfile.TemporaryDirectory() as t:
            raw, recipe = os.path.join(t, "raw"), os.path.join(t, "pack-recipe.json")
            fake_raw(raw, ["T_A"], en=["T_A"])
            existing = {
                "schema": 1,
                "entries": [
                    {"id": "M1/Mesh.glb", "from": "raw/meshes/Mesh.glb", "class": "asset", "source": "P3R/Content/Mesh.uasset"},
                    {"id": f"{CAMP}/Root/Texture/SPR_UI_Camp.json", "from": f"json/{CAMP}/Root/Texture/SPR_UI_Camp.json", "class": "asset", "source": f"P3R/Content/{CAMP}/Root/Texture/SPR_UI_Camp.uasset"},
                ],
            }
            with open(recipe, "w") as fp:
                json.dump(existing, fp)
            r = run(raw, recipe, ["--merge"])
            self.assertEqual(r.returncode, 0, r.stderr)
            with open(recipe) as fp:
                merged = json.load(fp)
            self.assertEqual(merged["schema"], 1)
            by_id = {e["id"]: e for e in merged["entries"]}
            self.assertIn("M1/Mesh.glb", by_id)
            self.assertEqual(by_id[f"{CAMP}/Root/Texture/SPR_UI_Camp.json"]["from"], f"json/L10N/en/{CAMP}/Root/Texture/SPR_UI_Camp.json")
            self.assertIn(f"{CAMP}/Layout/DT_UILayout_CampSystem.json", by_id)
            self.assertIn(f"{CAMP}/Root/Uim/UIM_UI_Camp_Top_WaterLight_b_29.json", by_id)
            self.assertIn(f"{CAMP}/{SHARD_MASKS[3]}.png", by_id)
            self.assertIn(ANIMS[5], by_id)

    def test_audio_dir_adds_8_cues_with_copy_to_and_merge(self):
        with tempfile.TemporaryDirectory() as t:
            raw = os.path.join(t, "raw")
            audio_dir = os.path.join(t, "extracted-audio/cues")
            dest = os.path.join(t, "dev")
            recipe = os.path.join(t, "pack-recipe.json")
            fake_raw(raw, ["T_A"], en=["T_A"])
            for cue in UI_CUES:
                write(os.path.join(audio_dir, cue), b"RIFF\x24\x00\x00\x00WAVEfmt ")
            with open(recipe, "w") as fp:
                json.dump({"schema": 1, "entries": []}, fp)

            r = run(raw, recipe, ["--audio-dir", audio_dir, "--copy-to", dest, "--merge"])
            self.assertEqual(r.returncode, 0, r.stderr)
            with open(recipe) as fp:
                merged = json.load(fp)
            by_id = {e["id"]: e for e in merged["entries"]}
            for cue in UI_CUES:
                eid = f"audio/cues/{cue}"
                self.assertIn(eid, by_id)
                self.assertEqual(by_id[eid]["from"], eid)
                self.assertEqual(by_id[eid]["class"], "asset")
                self.assertEqual(by_id[eid]["source"], eid)
                self.assertTrue(os.path.exists(os.path.join(dest, eid)))

    def test_fails_when_audio_cue_missing_in_audio_dir(self):
        with tempfile.TemporaryDirectory() as t:
            raw = os.path.join(t, "raw")
            audio_dir = os.path.join(t, "audio/cues")
            out = os.path.join(t, "entries.json")
            fake_raw(raw, ["T_A"], en=["T_A"])
            for cue in UI_CUES[:-1]:
                write(os.path.join(audio_dir, cue), b"RIFF")
            r = run(raw, out, ["--audio-dir", audio_dir])
            self.assertNotEqual(r.returncode, 0)
            self.assertIn(UI_CUES[-1], r.stderr)
            self.assertFalse(os.path.exists(out))


if __name__ == "__main__":
    unittest.main()
