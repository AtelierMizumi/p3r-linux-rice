#!/usr/bin/env python3
"""Tests for build-root-recipe.py on a tiny fake extract (no game data needed)."""
import json, os, subprocess, sys, tempfile

HERE = os.path.dirname(os.path.abspath(__file__))
SCRIPT = os.path.join(HERE, "build-root-recipe.py")


def write(path, data=b"x"):
    os.makedirs(os.path.dirname(path), exist_ok=True)
    open(path, "wb").write(data if isinstance(data, bytes) else data.encode())


def spr_json(names):
    return json.dumps({"exports": [{"Type": "SprAsset", "Properties": {
        "mTexArray": [{"ObjectName": "Texture2D'%s'" % n} for n in names], "SprDatas": []}}]})


def fake_raw(root, textures, en=(), base=()):
    write(os.path.join(root, "json/Xrd777/UI/Camp/Root/Texture/SPR_UI_Camp.json"), spr_json(textures))
    for rel in ("Root/Plg/PLG_UI_Camp", "Root/Uim/UIM_UI_Camp_In", "Root/Uim/UIM_UI_Camp_Cursor_On", "Root/Uim/UIM_UI_Camp_Cursor_In_Bounce", "Root/Uim/UIM_UI_Camp_Loop_L", "Root/Uim/UIM_UI_Camp_Txt_Cursor_On", "Layout/DT_UILayout_CampRoot", "Layout/DT_UITriangularCursor_CampRoot", "Param/DT_CampParamTop", "Skill/Uim/UIM_UI_Camp_Skill_Gun_Loop", "Param/DT_CampParamSkill", "Layout/DT_UILayout_CampSkill", "Layout/DT_UILayout_CampSkill2"):
        write(os.path.join(root, "json/Xrd777/UI/Camp", rel + ".json"))
    for f in ("Amrys-Medium", "FOT-SkipPro-E", "Font_FOT-SkipStd-E"):
        write(os.path.join(root, "fonts/Xrd777/Font", f + ".otf"), b"FONT")
    for n in en:
        for ext in ("png", "tex.json"):
            write(os.path.join(root, "textures/L10N/en/Xrd777/UI/Camp/Root/Texture", f"{n}.{ext}"), b"EN")
    for n in base:
        for ext in ("png", "tex.json"):
            write(os.path.join(root, "textures/Xrd777/UI/Camp/Root/Texture", f"{n}.{ext}"), b"BASE")


def run(raw, out, extra=()):
    return subprocess.run([sys.executable, "-I", SCRIPT, "--raw", raw, "--out", out, *extra], capture_output=True, text=True)


with tempfile.TemporaryDirectory() as t:
    raw, out = os.path.join(t, "raw"), os.path.join(t, "entries.json")
    fake_raw(raw, ["T_A", "T_B"], en=["T_A"], base=["T_B"])
    r = run(raw, out)
    assert r.returncode == 0, r.stderr
    entries = json.load(open(out))
    by_id = {e["id"]: e for e in entries}
    ta = by_id["Xrd777/UI/Camp/Root/Texture/T_A.png"]
    assert ta["from"] == "textures/L10N/en/Xrd777/UI/Camp/Root/Texture/T_A.png", ta
    assert ta["source"] == "P3R/Content/L10N/en/Xrd777/UI/Camp/Root/Texture/T_A.uasset", ta
    tb = by_id["Xrd777/UI/Camp/Root/Texture/T_B.png"]
    assert tb["from"] == "textures/Xrd777/UI/Camp/Root/Texture/T_B.png" and tb["source"].endswith("Root/Texture/T_B.uasset"), tb
    for want in ("Xrd777/UI/Camp/Root/Plg/PLG_UI_Camp.json", "Xrd777/UI/Camp/Root/Uim/UIM_UI_Camp_In.json", "Xrd777/UI/Camp/Layout/DT_UILayout_CampRoot.json", "Xrd777/UI/Camp/Param/DT_CampParamTop.json", "Xrd777/UI/Camp/Root/Texture/SPR_UI_Camp.json", "Xrd777/UI/Camp/Root/Texture/T_A.tex.json", "Xrd777/UI/Camp/Skill/Uim/UIM_UI_Camp_Skill_Gun_Loop.json", "Xrd777/UI/Camp/Param/DT_CampParamSkill.json", "Xrd777/UI/Camp/Layout/DT_UILayout_CampSkill.json", "Xrd777/UI/Camp/Layout/DT_UILayout_CampSkill2.json"):
        assert want in by_id, want
    for f in ("Amrys-Medium", "FOT-SkipPro-E", "Font_FOT-SkipStd-E"):
        fe = by_id["Xrd777/Font/%s.otf" % f]
        assert fe["from"] == "fonts/Xrd777/Font/%s.otf" % f and fe["source"] == "P3R/Content/Xrd777/Font/%s.ufont" % f, fe
    assert not any("Gun_S_In" in i or "Gun_L_In" in i for i in by_id), "the empty In motions are not packed"
    assert all(e["class"] == "asset" for e in entries)

with tempfile.TemporaryDirectory() as t:
    raw, out = os.path.join(t, "raw"), os.path.join(t, "entries.json")
    fake_raw(raw, ["T_A", "T_GONE"], en=["T_A"])
    r = run(raw, out)
    assert r.returncode != 0 and "T_GONE" in r.stderr, (r.returncode, r.stderr)
    assert not os.path.exists(out), "no entries file is written when a texture is missing"

with tempfile.TemporaryDirectory() as t:
    raw, out, dest = os.path.join(t, "raw"), os.path.join(t, "entries.json"), os.path.join(t, "dev")
    fake_raw(raw, ["T_A"], en=["T_A"])
    r = run(raw, out, ["--copy-to", dest])
    assert r.returncode == 0, r.stderr
    assert open(os.path.join(dest, "textures/L10N/en/Xrd777/UI/Camp/Root/Texture/T_A.png"), "rb").read() == b"EN"
    assert os.path.exists(os.path.join(dest, "json/Xrd777/UI/Camp/Root/Plg/PLG_UI_Camp.json"))
print("ok")
