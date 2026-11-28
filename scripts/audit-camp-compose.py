#!/usr/bin/env python3
"""Audit, from extracted asset JSON only, which assets take part in the Camp composition
and where the Camp camera comes from. Writes derived ids and numbers, no asset payloads."""
import argparse, json, os

MATERIALS = [
    "MM_UI_CampCustomStencil", "MM_UI_P_Monochrome", "MI_UI_P_Monochrome",
    "MI_UI_P_CampHologram", "MM_UI_P_Simple_Copy", "MM_UI_Camp_Wave",
    "MM_UI_AllMask", "MM_UI_OneMask",
    "MI_UI_Camp_Calendar_BG", "MI_UI_Camp_Commu_BG", "MI_UI_Camp_Config_BG",
    "MI_UI_Camp_Missing_BG", "MI_UI_Camp_PersonaStatus_BG", "MI_UI_Camp_Quest_BG",
    "MI_UI_Camp_Theurgia_BG", "CRV_UI_Monochrome_00", "CA_UI_CampColorCurve",
]
TARGETS = ["RT_UI_CampSceneCapture2D", "RT_UI_Camp_Temp0", "RT_UI_Camp_Temp1", "RT_UI_Camp_Temp2"]


def index(raw_json):
    found = {}
    for root, _, files in os.walk(raw_json):
        for f in files:
            if f.endswith(".json"):
                found.setdefault(f[:-5], []).append(os.path.join(root, f))
    return found


def summarise(path):
    d = json.load(open(path))
    out = {"path": path, "exports": []}
    for e in d.get("exports", []):
        p = e.get("Properties", {})
        entry = {"type": e.get("Type"), "name": e.get("Name")}
        for k in ("MaterialDomain", "BlendMode", "ShadingModel"):
            if k in p:
                entry[{"MaterialDomain": "domain", "BlendMode": "blend_mode", "ShadingModel": "shading_model"}[k]] = p[k]
        if "Parent" in p:
            entry["parent"] = p["Parent"].get("ObjectName")
        for k in ("ScalarParameterValues", "VectorParameterValues", "TextureParameterValues"):
            if k in p:
                entry[k] = p[k]
        out["exports"].append(entry)
    return out


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--raw", required=True)
    ap.add_argument("--out", required=True)
    a = ap.parse_args()
    raw_json = os.path.join(a.raw, "json")
    idx = index(raw_json)
    materials = {}
    for name in MATERIALS:
        paths = idx.get(name, [])
        if not paths:
            materials[name] = {"missing": True}
            continue
        s = summarise(paths[0])
        top = next((e for e in s["exports"] if e["name"] == name), {})
        m = {k: v for k, v in top.items() if k not in ("type", "name")}
        m["type"] = top.get("type")
        m["file"] = os.path.relpath(paths[0], raw_json)
        materials[name] = m
    # Assets whose JSON mentions a name: the capture targets and every audited material.
    users = {t: [] for t in TARGETS}
    asset_users = {m: [] for m in MATERIALS}
    for root, _, files in os.walk(raw_json):
        for f in files:
            if not f.endswith(".json"):
                continue
            p = os.path.join(root, f)
            text = open(p, errors="ignore").read()
            rel = os.path.relpath(p, raw_json)
            for t in TARGETS:
                if t in text and f[:-5] != t:
                    users[t].append(rel)
            for m in MATERIALS:
                if m in text and f[:-5] != m:
                    asset_users[m].append(rel)
    capture_users = {t: sorted(v) for t, v in users.items() if v}
    cap_path = idx["BP_Camp_Scene_Capture"][0]
    comp = next(e for e in json.load(open(cap_path))["exports"]
                if e.get("Type") == "SceneCaptureComponent2D")
    cp = comp["Properties"]
    pp = cp.get("PostProcessSettings", {})
    capture_component = {
        "fov": cp.get("FOVAngle"), "capture_source": cp.get("CaptureSource"),
        "scene_capture_mode": cp.get("AtlSceneCaptureMode"),
        "primitive_render_mode": cp.get("PrimitiveRenderMode"),
        "disabled_show_flags": sorted(s["ShowFlagName"] for s in cp.get("ShowFlagSettings", []) if not s["Enabled"]),
        "post_process_overridden": sorted(k[len("bOverride_"):] for k, v in pp.items() if k.startswith("bOverride_") and v),
        "post_process_values": {k: v for k, v in pp.items() if not k.startswith("bOverride_")},
        "relative_location": cp.get("RelativeLocation"), "relative_rotation": cp.get("RelativeRotation"),
    }
    tables = {}
    for p in idx.get("DT_CampCameraTable", []):
        for e in json.load(open(p))["exports"]:
            if "Rows" in e:
                tables[os.path.relpath(p, raw_json)] = e["Rows"]
    table = next(iter(tables.values()), {})
    out = {"materials": materials, "capture_users": capture_users,
           "asset_users": {m: sorted(v) for m, v in asset_users.items()},
           "camera_sources": {"capture_component": capture_component,
                              "camp_camera_table": table, "camp_camera_table_files": sorted(tables)}}
    json.dump(out, open(a.out, "w"), indent=1, sort_keys=True)


main()
