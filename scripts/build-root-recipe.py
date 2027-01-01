#!/usr/bin/env python3
"""Builds the pack-recipe entries for the Camp UI screens from the extracted assets.

Textures come from the sprite atlas's texture list. Localized textures and L10N-preferred JSON tables are taken
from L10N/en when that variant exists (the footage is English), else from the unlocalised path; missing files
make the script fail naming them.
With --copy-to the chosen files are copied into the dev extract. Entries are written to --out as JSON (or merged
into an existing {"schema": 1, "entries": [...]} recipe when --merge is passed)."""
import argparse, json, os, shutil, sys

CAMP = "Xrd777/UI/Camp"
JSON_ASSETS = [
    "Root/Plg/PLG_UI_Camp",
    "Root/Uim/UIM_UI_Camp_In", "Root/Uim/UIM_UI_Camp_Cursor_On", "Root/Uim/UIM_UI_Camp_Cursor_In_Bounce",
    "Root/Uim/UIM_UI_Camp_Loop_L", "Root/Uim/UIM_UI_Camp_Txt_Cursor_On",
    "Layout/DT_UILayout_CampRoot", "Layout/DT_UITriangularCursor_CampRoot", "Param/DT_CampParamTop",
    # Skill screen (M4). The S_In and L_In crosshair motions are empty in the extract (skill.gun_in_assets): not packed.
    "Skill/Uim/UIM_UI_Camp_Skill_Gun_Loop", "Param/DT_CampParamSkill", "Layout/DT_UILayout_CampSkill", "Layout/DT_UILayout_CampSkill2",
    # Sunlight on the water of the Root menu: 30 shapes in two layers.
    *(f"Root/Uim/UIM_UI_Camp_Top_WaterLight_{layer}_{i:02d}" for layer in "ab" for i in range(30)),
]

# Textures outside the sprite atlas: the glass shards.
TEXTURES = [f"Material/Textures/Hologram/T_UI_HologramMask_{m}_00_Alp" for m in "ABCD"]

# The icons of the things on Item and Equip: a sprite atlas of its own with one texture.
ICONS = "Xrd777/UI/Common/ItemIcon/Platforms/_XSX"

# Makoto's own pose on Equip, Stats, Quest and Social Link.
ANIM_DIR = "Xrd777/Characters/Player/PC0051/AnmUI"
ANIMS = [
    f"A_PC0051_UIA{n}"
    for n in (
        "0007_BASE_Campequip", "0008_BASE_CampequipLoop", "0009_BASE_CampSTATUSStart", "0010_BASE_CampSTATUSLoop",
        "0011_BASE_CampQUEST", "0012_BASE_CampQUESTLoop",
        "0013_BASE_CommuStart", "0014_BASE_CommuLoop", "0015_BASE_CommuListStart", "0016_BASE_CommuListLoop",
    )
]

# JSON assets that prefer L10N/en when present, falling back to the unlocalised path.
L10N_PREFER_JSON_ASSETS = [
    "Root/Texture/SPR_UI_Camp",
    "Layout/DT_UILayout_CampSystem",
    "Layout/DT_UITriangularCursor_CampSystem",
    "Layout/DT_UILayout_CampConfig",
    "Layout/DT_UILayout_CampConfigTextCollision",
    "Param/DT_CampParamSystem",
]

# Game fonts (the first is the primary family of the text pass).
FONTS = ["Amrys-Medium", "FOT-SkipPro-E", "Font_FOT-SkipStd-E"]

# Extracted UI audio cues (CRI ACB/AWB-decoded WAVs; see audio/manifest.json).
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


def resolve_l10n_json(raw_dir, rel):
    en_from = f"json/L10N/en/{CAMP}/{rel}.json"
    if os.path.exists(os.path.join(raw_dir, en_from)):
        return en_from, f"P3R/Content/L10N/en/{CAMP}/{rel}.uasset"
    return f"json/{CAMP}/{rel}.json", f"P3R/Content/{CAMP}/{rel}.uasset"


def merge_recipe(existing, new_entries):
    by_id = {e["id"]: e for e in new_entries}
    merged = []
    seen = set()
    for e in existing["entries"]:
        if e["id"] in by_id:
            merged.append(by_id[e["id"]])
        else:
            merged.append(e)
        seen.add(e["id"])
    for e in new_entries:
        if e["id"] not in seen:
            merged.append(e)
    return {"schema": existing["schema"], "entries": merged}


def resolve_audio_dir(raw_dir, explicit_audio_dir):
    if explicit_audio_dir:
        return explicit_audio_dir
    for candidate in (
        os.path.join(raw_dir, "audio/cues"),
        os.path.join(os.path.dirname(os.path.abspath(raw_dir)), "audio/cues"),
    ):
        if os.path.isdir(candidate):
            return candidate
    return None


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--raw", required=True, help="extract directory (holds json/ and textures/)")
    ap.add_argument("--audio-dir", help="directory holding extracted UI cue WAVs (audio/cues)")
    ap.add_argument("--out", required=True)
    ap.add_argument("--copy-to", help="dev extract directory to copy the chosen files into")
    ap.add_argument("--merge", action="store_true", help="merge into existing {\"schema\": 1, \"entries\": [...]} at --out")
    a = ap.parse_args()

    entries, copies, problems = [], [], []

    def add(id_, from_, source):
        src = os.path.join(a.raw, from_)
        if not os.path.exists(src):
            problems.append(f"missing file {from_} for {id_}")
            return
        entries.append({"id": id_, "from": from_, "class": "asset", "source": source})
        copies.append((src, from_))

    for rel in JSON_ASSETS:
        add(f"{CAMP}/{rel}.json", f"json/{CAMP}/{rel}.json", f"P3R/Content/{CAMP}/{rel}.uasset")

    for rel in TEXTURES:
        for ext in ("png", "tex.json"):
            add(f"{CAMP}/{rel}.{ext}", f"textures/{CAMP}/{rel}.{ext}", f"P3R/Content/{CAMP}/{rel}.uasset")

    add(f"{ICONS}/SPR_UI_ItemIcon_00.json", f"json/{ICONS}/SPR_UI_ItemIcon_00.json", f"P3R/Content/{ICONS}/SPR_UI_ItemIcon_00.uasset")
    for ext in ("png", "tex.json"):
        add(f"{ICONS}/T_UI_ItemIcon_00_texture.{ext}", f"textures/{ICONS}/T_UI_ItemIcon_00_texture.{ext}", f"P3R/Content/{ICONS}/T_UI_ItemIcon_00_texture.uasset")

    for name in ANIMS:
        add(f"{ANIM_DIR}/{name}.glb", f"raw/anims/{ANIM_DIR}/{name}.glb", f"P3R/Content/{ANIM_DIR}/{name}.uasset")

    spr_from = None
    for rel in L10N_PREFER_JSON_ASSETS:
        chosen_from, source = resolve_l10n_json(a.raw, rel)
        if rel == "Root/Texture/SPR_UI_Camp":
            spr_from = chosen_from
        add(f"{CAMP}/{rel}.json", chosen_from, source)

    for f in FONTS:
        add(f"Xrd777/Font/{f}.otf", f"fonts/Xrd777/Font/{f}.otf", f"P3R/Content/Xrd777/Font/{f}.ufont")

    add("P3R/Config/DefaultInput.ini", "raw/P3R/Config/DefaultInput.ini", "P3R/Config/DefaultInput.ini")

    spr_path = os.path.join(a.raw, spr_from)
    if os.path.exists(spr_path):
        with open(spr_path) as fp:
            spr = json.load(fp)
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

    audio_dir = resolve_audio_dir(a.raw, a.audio_dir)
    if audio_dir is not None:
        for cue in UI_CUES:
            src = os.path.join(audio_dir, cue)
            rel = f"audio/cues/{cue}"
            if not os.path.exists(src):
                problems.append(f"missing audio cue {src} for {rel}")
                continue
            entries.append({"id": rel, "from": rel, "class": "asset", "source": rel})
            copies.append((src, rel))

    if problems:
        sys.exit("\n".join(problems))
    if a.copy_to:
        for src, rel in copies:
            dst = os.path.join(a.copy_to, rel)
            if os.path.abspath(src) == os.path.abspath(dst):
                continue
            os.makedirs(os.path.dirname(dst), exist_ok=True)
            shutil.copyfile(src, dst)
    if a.merge:
        with open(a.out) as fp:
            existing = json.load(fp)
        payload = merge_recipe(existing, entries)
        with open(a.out, "w") as fp:
            json.dump(payload, fp, indent=2)
            fp.write("\n")
    else:
        with open(a.out, "w") as fp:
            json.dump(entries, fp, indent=1)
            fp.write("\n")


if __name__ == "__main__":
    main()
