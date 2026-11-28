#!/usr/bin/env python3
"""Accounts for every drawable of the approved Skill mockup: which game asset supplies its shape, which supplies its
position, or why none does. Writes data/skill-screen-audit.json. Exits 1 when a claimed asset is not in the extract.
Usage: audit-skill-screen.py [EXTRACT_JSON_ROOT]   (default: the r2 raw json tree)"""
import json, os, re, sys

HERE = os.path.dirname(os.path.abspath(__file__))
OUT = os.path.join(HERE, "..", "data", "skill-screen-audit.json")
ROOT = os.path.expanduser(sys.argv[1] if len(sys.argv) > 1 else "~/.local/state/agent-artifacts/p3r-re/2026-11/r2/raw/json")
UI = "Xrd777/UI"

def load(rel):
    p = os.path.join(ROOT, rel)
    return json.load(open(p)) if os.path.exists(p) else None

def exists(rel):
    return os.path.exists(os.path.join(ROOT, rel))

plg = load(f"{UI}/Camp/Root/Plg/PLG_UI_Camp.json")
plg_names = []
if plg:
    ex = [e for e in plg["exports"] if e["Type"] == "PlgAsset"][0]
    plg_names = [p["Name"] for p in ex["Properties"]["PlgData"]["PlgDatas"] if p["Name"] != "None"]

def rows(rel):
    d = load(rel)
    return list(d["exports"][0]["Rows"]) if d else []

skill_rows = rows(f"{UI}/Camp/Layout/DT_UILayout_CampSkill.json")
skill2_rows = rows(f"{UI}/Camp/Layout/DT_UILayout_CampSkill2.json")
cursor_tables = [f for f in os.listdir(os.path.join(ROOT, UI, "Camp/Layout")) if f.startswith("DT_UITriangularCursor")] if exists(f"{UI}/Camp/Layout") else []
list_candidates = [n for n in plg_names if re.search(r"list|detail|scroll|BG$", n, re.I)]

D = []
def add(name, source, reason=None, position_source=None, candidates=None):
    d = {"name": name, "source": source, "position_source": position_source}
    if reason:
        d["reason"] = reason
    if candidates:
        d["candidates"] = candidates
    D.append(d)

add("crosshair", f"{UI}/Camp/Skill/Uim/UIM_UI_Camp_Skill_Gun_Loop" if exists(f"{UI}/Camp/Skill/Uim/UIM_UI_Camp_Skill_Gun_Loop.json") else None,
    reason=None, position_source=f"{UI}/Camp/Param/DT_CampParamSkill (GunRefPos, GunRefOffset: relative to an anchor the assets do not give)",
    candidates=["UIM_UI_Camp_Skill_Gun_S_In", "UIM_UI_Camp_Skill_Gun_L_In", "UIM_UI_Camp_Skill_Gun_Loop"])
add("party_panel", f"{UI}/PartyPanel/SPR_UI_Camp_PartyPanel" if exists(f"{UI}/PartyPanel/SPR_UI_Camp_PartyPanel.json") else None,
    position_source=f"{UI}/Camp/Layout/DT_UILayout_PartyPanel")
add("help_line", f"{UI}/KeyHelp/SPR_UI_Keyhelp_Camp" if exists(f"{UI}/KeyHelp/SPR_UI_Keyhelp_Camp.json") else None,
    position_source=f"{UI}/Camp/Layout/DT_UILayout_CampSkill (SKILL_HELP1..3, present: {[r for r in skill_rows if r.startswith('SKILL_HELP')]})")
add("cost_header", None, reason="DT_UILayout_CampSkill2 gives SKILL_COST position %s but no polygon or sprite is named for the header in any table" % ("(present)" if "SKILL_COST" in skill2_rows else "(absent)"),
    position_source=f"{UI}/Camp/Layout/DT_UILayout_CampSkill2 (SKILL_COST)")
add("list_rows", None, reason="no table or polygon names the Skill list rows; the layout tables give text columns only (SKILL_NAME_TEXTCOL, SKILL_DETAIL_TEXTCOL)",
    position_source=f"{UI}/Camp/Layout/DT_UILayout_CampSkill", candidates=list_candidates)
add("category_panel", None, reason="the Skill screen has no category panel in the assets: the left column is the party panel; categories are the desktop's own design (mockup note)")
add("wedge", None, reason="DT_UITriangularCursor tables exist only for Root and System (%s); the Skill screen has none, so its selected-row red shape has no recovered source" % ", ".join(cursor_tables))

claimed = [d["source"] for d in D if d["source"]]
missing = [c for c in claimed if not exists(c + ".json")]
doc = {"generatedBy": "scripts/audit-skill-screen.py", "extractRoot": "r2 raw json", "drawables": D,
       "polygonSlotsNamed": len(plg_names)}
if missing:
    sys.exit("claimed assets missing from the extract: %s" % missing)
os.makedirs(os.path.dirname(OUT), exist_ok=True)
json.dump(doc, open(OUT, "w"), indent=2, ensure_ascii=False)
open(OUT, "a").write("\n")
print("wrote", os.path.relpath(OUT), "-", sum(1 for d in D if d["source"]), "of", len(D), "drawables have a shape source")
