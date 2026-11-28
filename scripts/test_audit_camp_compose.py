#!/usr/bin/env python3
"""Runs audit-camp-compose.py on the full extract and checks the audit's shape. Skips without the extract unless P3R_REQUIRE_ASSETS=1."""
import json, os, subprocess, sys, tempfile

RAW = os.path.expanduser(os.environ.get(
    "P3R_RAW", "~/.local/state/agent-artifacts/p3r-re/2026-11/r2/raw"))
here = os.path.dirname(os.path.abspath(__file__))

if not os.path.isdir(RAW):
    if os.environ.get("P3R_REQUIRE_ASSETS") == "1":
        sys.exit("extract missing and P3R_REQUIRE_ASSETS=1")
    print("skip: extract missing")
    sys.exit(0)

with tempfile.TemporaryDirectory() as t:
    out = os.path.join(t, "audit.json")
    subprocess.run([sys.executable, "-I", os.path.join(here, "audit-camp-compose.py"),
                    "--raw", RAW, "--out", out], check=True)
    a = json.load(open(out))

m = a["materials"]
assert m["MM_UI_CampCustomStencil"]["domain"] == "MD_UI", m["MM_UI_CampCustomStencil"]
assert m["MM_UI_P_Monochrome"]["domain"] == "MD_PostProcess", m["MM_UI_P_Monochrome"]
assert a["capture_users"], "no asset references the capture render target"
assert a["camera_sources"]["capture_component"]["fov"] == 37.35
table = a["camera_sources"]["camp_camera_table"]
assert table["Item"]["CameraPos"] == {"X": 0.0, "Y": 0.0, "Z": 0.0} and table["Item"]["CharaPos"] == {"X": 0.0, "Y": 0.0, "Z": 0.0}
users = a["asset_users"]
assert users["MM_UI_CampCustomStencil"] == ["Xrd777/UI/Camp/WBP_CampCustomStensilRendring.json"], users["MM_UI_CampCustomStencil"]
assert users["MM_UI_P_Monochrome"] == ["Xrd777/Blueprints/UI/Configuration/BP_UIConfiguration.json", "Xrd777/UI/Camp/Material/MI_UI_P_Monochrome.json"], users["MM_UI_P_Monochrome"]
for unused in ("MI_UI_P_Monochrome", "MI_UI_P_CampHologram", "MM_UI_Camp_Wave"):
    assert users[unused] == [], (unused, users[unused])
print("ok")
