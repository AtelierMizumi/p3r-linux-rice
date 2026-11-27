#!/usr/bin/env bash
# Tests for data/p3r-ui-contract.json, scripts/sync-p3r-contract.py, and scripts/inspect-shot.py.
set -uo pipefail

ROOT=$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)
CONTRACT="$ROOT/data/p3r-ui-contract.json"
SYNC_SCRIPT="$ROOT/scripts/sync-p3r-contract.py"
INSPECT_SCRIPT="$ROOT/scripts/inspect-shot.py"

passed=0
failed=0

fail() {
  echo "    assertion failed: $*" >&2
  exit 1
}

run_test() {
  local name="$1"
  if ("$name"); then
    echo "PASS ${name#t_}"
    passed=$((passed + 1))
  else
    echo "FAIL ${name#t_}"
    failed=$((failed + 1))
  fi
}

t_contract_schema_and_values() {
  [[ -f "$CONTRACT" ]] || fail "missing $CONTRACT"
  python3 - "$CONTRACT" <<'PY' || fail "contract validation failed"
import json, sys
with open(sys.argv[1], encoding="utf-8") as fh:
    c = json.load(fh)

assert c["meta"]["schema"] == "p3r.ui-contract/1", c["meta"].get("schema")
assert c["meta"]["design_width"] == 1920
assert c["meta"]["design_height"] == 1080
assert c["meta"]["desktop_decisions"]["q1_entry_screen"] == "root_with_instant_type_to_skill"
assert c["meta"]["desktop_decisions"]["q2_skill_layout_base"] == "item_layout_wide_list"
assert c["meta"]["desktop_decisions"]["q3_five_screens"] == ["SKILL", "EQUIP", "ITEM", "STATUS", "SYSTEM"]
assert c["meta"]["desktop_decisions"]["q4_six_hero_poses"] is True
assert set(c["screens"].keys()) == {"root", "skill", "equip", "item", "status", "system"}
assert set(c["camera"]["poses"].keys()) == {"ROOT", "SKILL", "EQUIP", "ITEM", "STATUS", "SYSTEM"}
assert c["curves"]["CurveUp2"]["type"] == "hermite"
assert c["typography"]["overflow_policy"] == "single_line_hover_marquee"
assert "config" in c["screens"]["system"]
assert c["screens"]["system"]["config"]["search_enabled"] is True
assert "party_list" in c["screens"]["status"]
assert c["desktop_ecosystem"]["exclusive_zone_px"] == 0
assert c["desktop_ecosystem"]["edge_toolbar"]["dwell_ms"] == 180
xh = c["vfx_primitives"]["skill_evoker_crosshair"]
assert xh["anchor"] == "makoto_evoker_trigger"
assert xh["pivot_1080p"] == [948, 256]
assert xh["count"] == 4
assert xh["direction"] == "cw"
assert xh["rotation_delta_deg"] == 18.0
raw = json.dumps(c)
assert "/home/" not in raw and "/tmp/" not in raw, "contract leaked local path"
PY
}

t_sync_contract_idempotent() {
  local tmp
  tmp=$(mktemp -d)
  trap 'rm -rf "$tmp"' RETURN
  python3 "$SYNC_SCRIPT" --out "$tmp/contract.json" >/dev/null || fail "sync script failed"
  diff -u "$CONTRACT" "$tmp/contract.json" || fail "regenerated contract drifted from data/p3r-ui-contract.json"
}

t_inspect_shot_crop_sheet_diff() {
  local tmp out_json
  tmp=$(mktemp -d)
  trap 'rm -rf "$tmp"' RETURN

  python3 - "$tmp" <<'PY' || fail "failed to build synthetic PNGs"
import os, sys
from PIL import Image, ImageDraw
tmp = sys.argv[1]
a = Image.new("RGBA", (320, 180), (0, 20, 90, 255))
ImageDraw.Draw(a).rectangle((40, 30, 160, 110), fill=(255, 255, 255, 255))
a.save(os.path.join(tmp, "a.png"))

b = a.copy()
ImageDraw.Draw(b).rectangle((80, 50, 120, 90), fill=(252, 0, 0, 255))
b.save(os.path.join(tmp, "b.png"))
PY

  python3 "$INSPECT_SCRIPT" crop "$tmp/a.png" "$tmp/crop1x.png" --box 40,30,120,80 >/dev/null || fail "crop 1x failed"
  python3 "$INSPECT_SCRIPT" crop "$tmp/a.png" "$tmp/crop1x_labeled.png" --box 40,30,120,80 --label "test roi" >/dev/null || fail "crop labeled failed"
  python3 "$INSPECT_SCRIPT" crop "$tmp/a.png" "$tmp/crop2x.png" --box 40,30,120,80 --scale 2 >/dev/null || fail "crop 2x failed"
  python3 "$INSPECT_SCRIPT" sheet "$tmp/sheet.png" --cols 2 --tile-width 160 --inputs "A=$tmp/a.png" "B=$tmp/b.png" >/dev/null || fail "sheet failed"
  out_json=$(python3 "$INSPECT_SCRIPT" diff "$tmp/a.png" "$tmp/a.png" "$tmp/diff_same.png") || fail "diff same failed"

  python3 - "$tmp" "$out_json" <<'PY' || fail "PIL output checks failed"
import json, os, sys
from PIL import Image
tmp, same_json = sys.argv[1], sys.argv[2]
with Image.open(os.path.join(tmp, "crop1x.png")) as im:
    assert im.size == (120, 106), im.size
with Image.open(os.path.join(tmp, "crop1x_labeled.png")) as im:
    assert im.size == (120, 106), im.size
with Image.open(os.path.join(tmp, "crop2x.png")) as im:
    assert im.size == (240, 186), im.size
with Image.open(os.path.join(tmp, "sheet.png")) as im:
    assert im.size == (356, 138), im.size
same = json.loads(same_json)
assert same["mean_abs_diff"] == 0.0 and same["changed_pct"] == 0.0, same
PY

  out_json=$(python3 "$INSPECT_SCRIPT" diff "$tmp/a.png" "$tmp/b.png" "$tmp/diff_changed.png") || fail "diff changed failed"
  python3 - "$out_json" <<'PY' || fail "diff changed check failed"
import json, sys
d = json.loads(sys.argv[1])
assert d["mean_abs_diff"] > 0.0 and d["changed_pct"] > 0.0, d
PY
}

run_test t_contract_schema_and_values
run_test t_sync_contract_idempotent
run_test t_inspect_shot_crop_sheet_diff

echo "RESULT passed=$passed failed=$failed skipped=0"
[[ $failed -eq 0 ]]
