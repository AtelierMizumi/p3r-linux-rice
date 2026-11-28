#!/usr/bin/env python3
"""Checks data/measured/reference-frames.json: required entries exist, bounds are ordered, the named frames exist.
Skips the frame-existence check without the footage frames unless P3R_REQUIRE_ASSETS=1."""
import json, os, sys

HERE = os.path.dirname(os.path.abspath(__file__))
PATH = os.path.join(HERE, "..", "data", "measured", "reference-frames.json")
FRAMES = os.path.expanduser(os.environ.get(
    "P3R_FRAMES", "~/.local/state/agent-artifacts/p3r-re/2026-11/r2/ground-truth/4d6x1CIgLSc/frames"))
REQUIRED = [
    "reference.item_screen.frames",
    "reference.skill_screen.frames",
    "reference.root_screen.frames",
    "reference.system_screen.frames",
    "reference.config_screen.frames",
]

entries = {e["id"]: e for e in json.load(open(PATH))}
errors = []
for rid in REQUIRED:
    if rid not in entries:
        errors.append(f"missing entry {rid}")
for rid, e in entries.items():
    if not rid.endswith(".frames"):
        continue
    v = e.get("value", {})
    for k in ("footage", "first", "last", "toleranceFrames"):
        if k not in v:
            errors.append(f"{rid}: value lacks {k}")
    if "first" in v and "last" in v and v["first"] > v["last"]:
        errors.append(f"{rid}: first > last")
    ref = v.get("referenceFrame")
    if ref is not None and not (v.get("first", ref) <= ref <= v.get("last", ref)):
        errors.append(f"{rid}: referenceFrame outside first..last")
    for k in ("method", "sourceFrames"):
        if k not in e:
            errors.append(f"{rid}: lacks {k}")
    if rid == "reference.root_screen.frames" and "selectedAtReference" not in v:
        errors.append(f"{rid}: lacks selectedAtReference")
    if os.path.isdir(FRAMES):
        for k in ("first", "last", "referenceFrame"):
            if k in v and not os.path.exists(os.path.join(FRAMES, "%06d.png" % v[k])):
                errors.append(f"{rid}: frame {v[k]} ({k}) not in {FRAMES}")
    elif os.environ.get("P3R_REQUIRE_ASSETS") == "1":
        errors.append("frames directory missing and P3R_REQUIRE_ASSETS=1")
if errors:
    sys.exit("\n".join(errors))
print("ok" if os.path.isdir(FRAMES) else "ok (frames directory missing: existence not checked)")
