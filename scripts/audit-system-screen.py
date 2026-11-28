#!/usr/bin/env python3
"""Accounts for every drawable of the SYSTEM and Config screens: which game asset supplies its shape,
which supplies its position, or why none does. Writes data/system-screen-audit.json.
Exits 1 when a required extract JSON or claimed asset is missing from the extract.
Usage: audit-system-screen.py [EXTRACT_JSON_ROOT]   (default: the r2 raw json tree)"""
import json
import os
import re
import sys

HERE = os.path.dirname(os.path.abspath(__file__))
OUT = os.path.join(HERE, "..", "data", "system-screen-audit.json")
ROOT = os.path.expanduser(
    sys.argv[1]
    if len(sys.argv) > 1
    else "~/.local/state/agent-artifacts/p3r-re/2026-11/r2/raw/json"
)
UI = "Xrd777/UI"
EN_UI = f"L10N/en/{UI}"

REQUIRED_JSONS = [
    f"{EN_UI}/Camp/Layout/DT_UILayout_CampSystem.json",
    f"{UI}/Camp/Layout/DT_UILayout_CampSystem.json",
    f"{EN_UI}/Camp/Layout/DT_UITriangularCursor_CampSystem.json",
    f"{UI}/Camp/Layout/DT_UITriangularCursor_CampSystem.json",
    f"{UI}/Camp/Layout/DT_UILayout_CampConfig.json",
    f"{EN_UI}/Camp/Layout/DT_UILayout_CampConfigTextCollision.json",
    f"{UI}/Camp/Param/DT_CampParamSystem.json",
    f"{UI}/Camp/Root/Plg/PLG_UI_Camp.json",
    f"{EN_UI}/Camp/BMD_CampSystem.json",
    f"{UI}/Camp/Layout/DT_UILayout_CampHelpOthers.json",
    f"{UI}/KeyHelp/SPR_UI_Keyhelp_Camp.json",
    f"{UI}/Dialog/Layout/DT_UILayout_DialogTextCol.json",
]

REQUIRED_PLG_SLOTS = ["SYSTEM", "white", "blue", "CONFIG", "WhiteBoard", "BlueBoard"]


def exists(rel):
    return os.path.exists(os.path.join(ROOT, rel))


def load(rel):
    p = os.path.join(ROOT, rel)
    with open(p, "r", encoding="utf-8") as f:
        return json.load(f)


def rows(rel):
    return dict(load(rel)["exports"][0]["Rows"])


def main():
    missing_inputs = [rel for rel in REQUIRED_JSONS if not exists(rel)]
    if missing_inputs:
        sys.exit(f"missing required extract JSON(s) under {ROOT}: {missing_inputs}")

    plg = load(f"{UI}/Camp/Root/Plg/PLG_UI_Camp.json")
    plg_datas = [e for e in plg["exports"] if e["Type"] == "PlgAsset"][0]["Properties"]["PlgData"]["PlgDatas"]
    plg_names = [p["Name"] for p in plg_datas if p["Name"] != "None"]

    plg_en_slots = {}
    if exists(f"{EN_UI}/Camp/Root/Plg/PLG_UI_Camp.json"):
        plg_en = load(f"{EN_UI}/Camp/Root/Plg/PLG_UI_Camp.json")
        datas_en = [e for e in plg_en["exports"] if e["Type"] == "PlgAsset"][0]["Properties"]["PlgData"]["PlgDatas"]
        plg_en_slots = {p["Name"]: p for p in datas_en if p["Name"] in REQUIRED_PLG_SLOTS}

    plg_slots = {}
    for slot in REQUIRED_PLG_SLOTS:
        matches = [(i, p) for i, p in enumerate(plg_datas) if p["Name"] == slot]
        if not matches:
            sys.exit(f"missing required PLG_UI_Camp slot {slot!r}")
        idx, p = matches[0]
        verts = p.get("Vertices", [])
        xs = [v["X"] for v in verts]
        ys = [v["Y"] for v in verts]
        plg_slots[slot] = {
            "present": True,
            "index": idx,
            "vertexCount": len(verts),
            "triangleIndexCount": len(p.get("Indices", [])),
            "bounds": {
                "minX": round(min(xs), 4),
                "maxX": round(max(xs), 4),
                "minY": round(min(ys), 4),
                "maxY": round(max(ys), 4),
            } if verts else None,
            "matchesEnL10n": (p == plg_en_slots[slot]) if slot in plg_en_slots else None,
        }

    # Inspect layout & param differences
    sys_layout_en = rows(f"{EN_UI}/Camp/Layout/DT_UILayout_CampSystem.json")
    sys_layout_base = rows(f"{UI}/Camp/Layout/DT_UILayout_CampSystem.json")
    sys_layout_diffs = {
        k: {"baseX": sys_layout_base[k]["X"], "enX": sys_layout_en[k]["X"], "Y": sys_layout_en[k]["Y"]}
        for k in sorted(set(sys_layout_en) | set(sys_layout_base))
        if sys_layout_en.get(k) != sys_layout_base.get(k)
    }

    cursor_en = rows(f"{EN_UI}/Camp/Layout/DT_UITriangularCursor_CampSystem.json")
    cursor_base = rows(f"{UI}/Camp/Layout/DT_UITriangularCursor_CampSystem.json")
    cursor_diffs = {
        "baseTypoRows": [k for k in sorted(cursor_base) if "CONIG" in k],
        "enFixedRows": [k for k in sorted(cursor_en) if "CONFIG" in k],
        "differingCommonRows": [
            k for k in sorted(set(cursor_en) & set(cursor_base)) if cursor_en[k] != cursor_base[k]
        ],
    }

    cfg_layout = rows(f"{UI}/Camp/Layout/DT_UILayout_CampConfig.json")
    cfg_col_en = rows(f"{EN_UI}/Camp/Layout/DT_UILayout_CampConfigTextCollision.json")
    cfg_col_base = rows(f"{UI}/Camp/Layout/DT_UILayout_CampConfigTextCollision.json") if exists(
        f"{UI}/Camp/Layout/DT_UILayout_CampConfigTextCollision.json"
    ) else {}
    cfg_col_diffs = [
        k for k in sorted(set(cfg_col_en) | set(cfg_col_base)) if cfg_col_en.get(k) != cfg_col_base.get(k)
    ]

    param_sys = rows(f"{UI}/Camp/Param/DT_CampParamSystem.json").get("NewRow", {})
    help_others = rows(f"{UI}/Camp/Layout/DT_UILayout_CampHelpOthers.json")
    dialog_col = rows(f"{UI}/Dialog/Layout/DT_UILayout_DialogTextCol.json")

    bmd = load(f"{EN_UI}/Camp/BMD_CampSystem.json")
    buf = bytes((b & 0xFF) for b in bmd["exports"][0]["Properties"]["mBuf"])
    bmd_msg_ids = sorted(
        {m.group().decode("ascii") for m in re.finditer(rb"(?:SYS|MSG|SEL|MND)_[A-Z0-9_]+", buf)}
    )

    drawables = []

    def add(screen, name, source, position_source, reason=None, candidates=None):
        entry = {
            "screen": screen,
            "name": name,
            "source": source,
            "position_source": position_source,
        }
        if reason is not None:
            entry["reason"] = reason
        if candidates is not None:
            entry["candidates"] = candidates
        drawables.append(entry)

    # SYSTEM screen drawables (8)
    add(
        "system",
        "title_system",
        f"{UI}/Camp/Root/Plg/PLG_UI_Camp (slot 'SYSTEM')",
        None,
        candidates=["SYSTEM"],
    )
    add(
        "system",
        "circle_blue",
        f"{UI}/Camp/Root/Plg/PLG_UI_Camp (slot 'blue')",
        None,
        candidates=["blue"],
    )
    add(
        "system",
        "circle_white",
        f"{UI}/Camp/Root/Plg/PLG_UI_Camp (slot 'white')",
        None,
        candidates=["white"],
    )
    add(
        "system",
        "entry_column",
        None,
        f"{EN_UI}/Camp/Layout/DT_UILayout_CampSystem (SYSTEM_ITEM_ON_*, SYSTEM_ITEM_OFF_*) & "
        f"{UI}/Camp/Param/DT_CampParamSystem (SystemTop*On/OffPos/Rot, Edit_CursorOn_*_Text_Scale)",
        reason="No polygon or sprite set names all 7 SYSTEM entry labels (TUTORIAL, CONFIG, DICTIONARY, LOAD DATA, SAVE DATA, REWIND, RETURN to TITLE); PLG_UI_Camp has only TUTRIAL [100] and DICTIONARY [99] while remaining entries lack named polygons and are rendered via sprites/text in native code",
        candidates=["TUTRIAL", "DICTIONARY"],
    )
    add(
        "system",
        "cursor_wedge",
        None,
        f"{EN_UI}/Camp/Layout/DT_UITriangularCursor_CampSystem (SYSTEM_*_W/_R; base Xrd777 has typo SYSTEM_CONIG_W/_R) & "
        f"{UI}/Camp/Param/DT_CampParamSystem (Edit_CursorOn_*_Cursor_Scale/Angle)",
        reason="Procedural 2-triangle wedge (white foreground + pink/red shadow) defined by vertex offsets X0..Y2 per entry in DT_UITriangularCursor_CampSystem rather than a named polygon or sprite asset",
    )
    add(
        "system",
        "help_line",
        f"{UI}/KeyHelp/SPR_UI_Keyhelp_Camp",
        f"{EN_UI}/Camp/Layout/DT_UILayout_CampSystem (SYSTEM_HELP_TUTORIAL..BACKTOTITLE; Y=933.0, X differs from base Xrd777)",
    )
    add(
        "system",
        "makoto_system",
        None,
        None,
        reason="3D character render (SK_PC0051_* with A_PC0051_UIA0019_BASE_SYSTEMTOP 14.000s / A_PC0051_UIA0024_BASE_SYSTEMTOPLOOP 1.000s); Camp scene capture camera and compose pass live in native xrd777 code / unextracted assets (camp.compose_pass). Makoto is off-frame at 7200 and appears hanging on the '9' in 7310-7464 and 8636-8696",
        candidates=["A_PC0051_UIA0019_BASE_SYSTEMTOP", "A_PC0051_UIA0024_BASE_SYSTEMTOPLOOP"],
    )
    add(
        "system",
        "confirm_dialog",
        None,
        f"{UI}/Dialog/Layout/DT_UILayout_DialogTextCol (rows: {sorted(dialog_col.keys())})",
        reason=f"Confirmation dialog box shape has no named polygon or sprite in PLG_UI_Camp/SPR_UI_Camp; message strings live in {EN_UI}/Camp/BMD_CampSystem ({len(bmd_msg_ids)} message IDs including SYS_RECHECK_BACK_TO_TITL, SYS_CONF_CLOSE_CHECK, SYS_SAVE_OVERWRITE_CHECK)",
    )

    # Config screen drawables (9)
    add(
        "config",
        "title_config",
        f"{UI}/Camp/Root/Plg/PLG_UI_Camp (slot 'CONFIG')",
        None,
        candidates=["CONFIG"],
    )
    add(
        "config",
        "blue_board",
        f"{UI}/Camp/Root/Plg/PLG_UI_Camp (slot 'BlueBoard')",
        None,
        candidates=["BlueBoard"],
    )
    add(
        "config",
        "white_board",
        f"{UI}/Camp/Root/Plg/PLG_UI_Camp (slot 'WhiteBoard')",
        None,
        candidates=["WhiteBoard"],
    )
    add(
        "config",
        "info_bar",
        None,
        f"{UI}/Camp/Layout/DT_UILayout_CampConfig (INFO_POS={cfg_layout['INFO_POS']}, INFO_TEXT_POS={cfg_layout['INFO_TEXT_POS']}) & "
        f"{EN_UI}/Camp/Layout/DT_UILayout_CampConfigTextCollision (DETAIL_TEXT_COLLISION={cfg_col_en['DETAIL_TEXT_COLLISION']})",
        reason="No polygon or sprite is named for the Info badge pill or bar background; only relative layout/collision offsets exist",
    )
    add(
        "config",
        "category_rows",
        None,
        f"data/measured/reference-frames.json (measured.config.row_bounds); collision box in {EN_UI}/Camp/Layout/DT_UILayout_CampConfigTextCollision (ITEM_TEXT_COLLISION={cfg_col_en['ITEM_TEXT_COLLISION']})",
        reason="No polygon, sprite, or absolute-Y layout table defines the 5 Config category rows (Game System Settings, Sound Settings, Graphics Settings, Display Settings, Key Configuration Settings); positions come from frame 7950 measurement",
    )
    add(
        "config",
        "selected_row_bar",
        None,
        "data/measured/reference-frames.json (measured.config.row_bounds.selectedRowBar)",
        reason="No polygon or sprite in PLG_UI_Camp or SPR_UI_Camp is named for the white rounded selected-row bar and its red top accent stripe; bounds measured from frame 7950",
    )
    add(
        "config",
        "help_line",
        f"{UI}/KeyHelp/SPR_UI_Keyhelp_Camp",
        f"{UI}/Camp/Layout/DT_UILayout_CampHelpOthers (CONFIG_HELP={help_others.get('CONFIG_HELP')}, CONFIG_BGM_HELP={help_others.get('CONFIG_BGM_HELP')})",
    )
    add(
        "config",
        "makoto_config",
        None,
        None,
        reason="3D character render (SK_PC0051_* with Prop_Headphones, Prop_MP3Player, A_PC0051_UIA0020_BASE_SYSTEMCONFIG 0.500s / A_PC0051_UIA0021_BASE_SYSTEMCONFIGLOOP 6.667s); Camp 3D scene capture camera and compose pass live in native xrd777 code (camp.compose_pass). T_UI_HeroGaussMaskConfig exists (1280x720) with no referencing JSON asset",
        candidates=["A_PC0051_UIA0020_BASE_SYSTEMCONFIG", "A_PC0051_UIA0021_BASE_SYSTEMCONFIGLOOP"],
    )
    add(
        "config",
        "subscreen_controls",
        None,
        f"{UI}/Camp/Layout/DT_UILayout_CampConfig (PLAYLIST_POS, SET_POS, BUTTON_TEXT_POS, AUDIO_DEVICE_BASELINE) & "
        f"{EN_UI}/Camp/Layout/DT_UILayout_CampConfigTextCollision (BUTTON_TEXT_COLLISION, CHOICE_TEXT_COLLISION, BGM_TEXT_COLLISION, SET_BGM_TEXT_COLLISION)",
        reason="Subscreen widgets (toggles, sliders, choice arrows, keybind table, BGM playlist) lack named row/slider polygons; partial assets exist in DT_ConfigContents (47 entries), PLG_UI_Camp slot 'BGM' [145], and Xrd777/UI/Configuration/ (brightness preview & equalizer textures/materials)",
        candidates=["BGM"],
    )

    # Verify any non-null asset path prefix points to a real JSON
    claimed_paths = set()
    for d in drawables:
        src = d["source"]
        if src:
            base = src.split(" (")[0]
            claimed_paths.add(base)
    missing_claimed = [p for p in sorted(claimed_paths) if not exists(p + ".json")]
    if missing_claimed:
        sys.exit(f"claimed assets missing from extract: {missing_claimed}")

    doc = {
        "generatedBy": "scripts/audit-system-screen.py",
        "extractRoot": "r2 raw json",
        "polygonSlotsNamed": len(plg_names),
        "plgSlots": plg_slots,
        "comparisons": {
            "campSystemLayoutL10nDiffs": sys_layout_diffs,
            "campSystemCursorDiffs": cursor_diffs,
            "campConfigTextCollisionDiffRows": cfg_col_diffs,
            "campParamSystemTiming": {
                "SystemTopInAoItaAnimType": param_sys.get("SystemTopInAoItaAnimType"),
                "SystemTopInAoItaFrame": param_sys.get("SystemTopInAoItaFrame"),
                "SystemTopInAoItaWait": param_sys.get("SystemTopInAoItaWait"),
                "SystemTopInTitleAnimType": param_sys.get("SystemTopInTitleAnimType"),
                "SystemTopInTitleFrame": param_sys.get("SystemTopInTitleFrame"),
                "SystemTopInTitleWait": param_sys.get("SystemTopInTitleWait"),
                "SystemTopInMenuDist": param_sys.get("SystemTopInMenuDist"),
            },
            "bmdCampSystemMessageIds": bmd_msg_ids,
        },
        "drawables": drawables,
    }

    os.makedirs(os.path.dirname(OUT), exist_ok=True)
    with open(OUT, "w", encoding="utf-8") as f:
        json.dump(doc, f, indent=2, ensure_ascii=False)
        f.write("\n")

    sys_cnt = sum(1 for d in drawables if d["screen"] == "system" and d["source"])
    cfg_cnt = sum(1 for d in drawables if d["screen"] == "config" and d["source"])
    print(
        f"wrote {os.path.relpath(OUT)} - system {sys_cnt}/8, config {cfg_cnt}/9 drawables have a shape source"
    )


if __name__ == "__main__":
    main()
