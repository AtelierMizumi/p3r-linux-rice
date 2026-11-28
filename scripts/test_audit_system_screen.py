#!/usr/bin/env python3
"""Tests for scripts/audit-system-screen.py and data/system-screen-audit.json."""
import json
import os
import subprocess
import sys
import tempfile
import unittest

HERE = os.path.dirname(os.path.abspath(__file__))
AUDIT_JSON = os.path.join(HERE, "..", "data", "system-screen-audit.json")
AUDIT_SCRIPT = os.path.join(HERE, "audit-system-screen.py")

SYSTEM_DRAWABLES = [
    "title_system",
    "circle_blue",
    "circle_white",
    "entry_column",
    "cursor_wedge",
    "help_line",
    "makoto_system",
    "confirm_dialog",
]

CONFIG_DRAWABLES = [
    "title_config",
    "blue_board",
    "white_board",
    "info_bar",
    "category_rows",
    "selected_row_bar",
    "help_line",
    "makoto_config",
    "subscreen_controls",
]

REQUIRED_PLG_SLOTS = [
    "SYSTEM",
    "white",
    "blue",
    "CONFIG",
    "WhiteBoard",
    "BlueBoard",
]


def check(doc):
    errs = []
    drawables = doc.get("drawables", [])
    by_screen_name = {(d.get("screen"), d.get("name")): d for d in drawables}

    for screen, names in (("system", SYSTEM_DRAWABLES), ("config", CONFIG_DRAWABLES)):
        for n in names:
            d = by_screen_name.get((screen, n))
            if d is None:
                errs.append(f"missing {screen} drawable {n}")
                continue
            if "source" not in d:
                errs.append(f"{screen}.{n}: missing 'source' key")
            elif d["source"] is None and not d.get("reason"):
                errs.append(f"{screen}.{n}: null source without a reason")
            elif d["source"] is not None and not isinstance(d["source"], str):
                errs.append(f"{screen}.{n}: source must be a string or null")
            if "position_source" not in d:
                errs.append(f"{screen}.{n}: missing 'position_source' key")

    plg_slots = doc.get("plgSlots", {})
    for slot in REQUIRED_PLG_SLOTS:
        if slot not in plg_slots:
            errs.append(f"missing PLG_UI_Camp slot {slot}")
        elif not isinstance(plg_slots[slot], dict) or "present" not in plg_slots[slot]:
            errs.append(f"PLG_UI_Camp slot {slot} must be a dict with 'present'")

    return errs


class TestAuditSystemScreen(unittest.TestCase):
    def test_audit_file_accounts_for_every_drawable(self):
        with open(AUDIT_JSON, "r", encoding="utf-8") as f:
            doc = json.load(f)
        errs = check(doc)
        self.assertEqual(errs, [], f"Audit errors: {errs}")

    def test_checker_rejects_gaps(self):
        self.assertTrue(check({"drawables": []}))
        valid_drawables = [
            {"screen": "system", "name": n, "source": None, "position_source": None, "reason": "x"}
            for n in SYSTEM_DRAWABLES
        ] + [
            {"screen": "config", "name": n, "source": None, "position_source": None, "reason": "x"}
            for n in CONFIG_DRAWABLES
        ]
        valid_slots = {s: {"present": True} for s in REQUIRED_PLG_SLOTS}
        self.assertEqual(check({"drawables": valid_drawables, "plgSlots": valid_slots}), [])

        # Missing reason when source is None
        bad = [dict(d) for d in valid_drawables]
        del bad[0]["reason"]
        self.assertTrue(check({"drawables": bad, "plgSlots": valid_slots}))

        # Missing PLG slot
        bad_slots = dict(valid_slots)
        del bad_slots["BlueBoard"]
        self.assertTrue(check({"drawables": valid_drawables, "plgSlots": bad_slots}))

    def test_missing_extract_json_exits_nonzero(self):
        with tempfile.TemporaryDirectory() as tmpdir:
            res = subprocess.run(
                [sys.executable, AUDIT_SCRIPT, tmpdir],
                capture_output=True,
                text=True,
            )
            self.assertNotEqual(res.returncode, 0, "Expected non-zero exit when extract JSONs are missing")


if __name__ == "__main__":
    unittest.main()
