#!/usr/bin/env python3
"""Builds the pack-recipe entries for the Camp Root screen from the extracted assets.

Textures come from the sprite atlas's texture list. A texture is taken from L10N/en when that variant exists
(the footage is English), else from the unlocalised path; one that exists in neither makes the script fail naming it.
With --copy-to the chosen files are copied into the dev extract. Entries are written to --out as JSON."""
import argparse, json, os, shutil, sys

CAMP = "Xrd777/UI/Camp"
JSON_ASSETS = [
    "Root/Plg/PLG_UI_Camp", "Root/Texture/SPR_UI_Camp",
    "Root/Uim/UIM_UI_Camp_In", "Root/Uim/UIM_UI_Camp_Cursor_On", "Root/Uim/UIM_UI_Camp_Cursor_In_Bounce",
    "Root/Uim/UIM_UI_Camp_Loop_L", "Root/Uim/UIM_UI_Camp_Txt_Cursor_On",
    "Layout/DT_UILayout_CampRoot", "Layout/DT_UITriangularCursor_CampRoot", "Param/DT_CampParamTop",
    # Skill screen (M4). The S_In and L_In crosshair motions are empty in the extract (skill.gun_in_assets): not packed.
    "Skill/Uim/UIM_UI_Camp_Skill_Gun_Loop", "Param/DT_CampParamSkill", "Layout/DT_UILayout_CampSkill", "Layout/DT_UILayout_CampSkill2",
]

# Game fonts (the first is the primary family of the text pass).
FONTS = ["Amrys-Medium", "FOT-SkipPro-E", "Font_FOT-SkipStd-E"]


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--raw", required=True, help="extract directory (holds json/ and textures/)")
    ap.add_argument("--out", required=True)
    ap.add_argument("--copy-to", help="dev extract directory to copy the chosen files into")
    a = ap.parse_args()

    entries, copies, problems = [], [], []

    def add(id_, from_, source):
        if not os.path.exists(os.path.join(a.raw, from_)):
            problems.append(f"missing file {from_} for {id_}")
            return
        entries.append({"id": id_, "from": from_, "class": "asset", "source": source})
        copies.append(from_)

    for rel in JSON_ASSETS:
        add(f"{CAMP}/{rel}.json", f"json/{CAMP}/{rel}.json", f"P3R/Content/{CAMP}/{rel}.uasset")

    for f in FONTS:
        add(f"Xrd777/Font/{f}.otf", f"fonts/Xrd777/Font/{f}.otf", f"P3R/Content/Xrd777/Font/{f}.ufont")

    spr = json.load(open(os.path.join(a.raw, f"json/{CAMP}/Root/Texture/SPR_UI_Camp.json")))
    names = [t["ObjectName"].split("'")[1] for t in next(e for e in spr["exports"] if e["Type"] == "SprAsset")["Properties"]["mTexArray"]]
    for n in names:
        en = f"textures/L10N/en/{CAMP}/Root/Texture/{n}"
        base = f"textures/{CAMP}/Root/Texture/{n}"
        if os.path.exists(os.path.join(a.raw, en + ".png")):
            chosen, source = en, f"P3R/Content/L10N/en/{CAMP}/Root/Texture/{n}.uasset"
        elif os.path.exists(os.path.join(a.raw, base + ".png")):
            chosen, source = base, f"P3R/Content/{CAMP}/Root/Texture/{n}.uasset"
        else:
            problems.append(f"texture {n} exists in neither L10N/en nor the unlocalised path")
            continue
        for ext in ("png", "tex.json"):
            add(f"{CAMP}/Root/Texture/{n}.{ext}", f"{chosen}.{ext}", source)

    if problems:
        sys.exit("\n".join(problems))
    if a.copy_to:
        for rel in copies:
            dst = os.path.join(a.copy_to, rel)
            os.makedirs(os.path.dirname(dst), exist_ok=True)
            shutil.copyfile(os.path.join(a.raw, rel), dst)
    json.dump(entries, open(a.out, "w"), indent=1)


main()
