#!/usr/bin/env python3
"""Checks data/skill-screen-audit.json: every drawable of the approved Skill mockup is accounted for."""
import json, os, subprocess, sys, tempfile

HERE = os.path.dirname(os.path.abspath(__file__))
OUT = os.path.join(HERE, "..", "data", "skill-screen-audit.json")
NEED = ["list_rows", "category_panel", "cost_header", "crosshair", "party_panel", "help_line", "wedge"]

def check(doc):
    errs = []
    items = {d.get("name"): d for d in doc.get("drawables", [])}
    for n in NEED:
        d = items.get(n)
        if d is None:
            errs.append(f"missing drawable {n}")
            continue
        if "source" not in d:
            errs.append(f"{n}: no source key")
        elif d["source"] is None and not d.get("reason"):
            errs.append(f"{n}: null source without a reason")
        elif d["source"] is not None and not isinstance(d["source"], str):
            errs.append(f"{n}: source must be a string or null")
    return errs

def test_audit_file_accounts_for_every_drawable():
    errs = check(json.load(open(OUT)))
    assert not errs, errs

def test_checker_rejects_gaps():
    assert check({"drawables": []})
    assert check({"drawables": [{"name": n, "source": None} for n in NEED]})
    assert not check({"drawables": [{"name": n, "source": None, "reason": "x"} for n in NEED]})

if __name__ == "__main__":
    test_checker_rejects_gaps()
    test_audit_file_accounts_for_every_drawable()
    print("ok")
