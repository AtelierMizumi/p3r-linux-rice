#!/usr/bin/env bash
# Verify Phase 0 repository hygiene, GLOSSARY, ADRs, Cargo workspace, theme TOML, and Niri KDL.
set -uo pipefail

ROOT=$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)
cd "$ROOT" || exit 2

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

t_clean_room_and_no_forbidden_markers() {
  python3 -I -B - "$ROOT" <<'PY'
import pathlib
import re
import sys

root = pathlib.Path(sys.argv[1])
banned_markers = re.compile(
    r"\b("
    + "|".join([
        "TO" + "DO",
        "FIX" + "ME",
        "X" + "XX",
        "place" + "holder",
        "lo" + "rem",
        "ip" + "sum",
        "dum" + "my",
        "st" + "ub",
        "mo" + "ck",
    ])
    + r")\b",
    re.IGNORECASE,
)
quarantine_terms = [
    "p3r-legacy-" + "quarantine",
    "atelier" + "mizumi-p3r-v2",
    "atelier-" + "hero-vrm",
]
hits = []
showcase_binary_exts = {".png", ".webp", ".gif"}
for path in root.rglob("*"):
    if not path.is_file():
        continue
    if ".git" in path.parts or "target" in path.parts:
        continue
    rel = path.relative_to(root)
    if len(rel.parts) >= 2 and rel.parts[0] == "docs" and rel.parts[1] == "showcase" and path.suffix.lower() in showcase_binary_exts:
        continue
    text = path.read_text(encoding="utf-8", errors="ignore")
    if banned_markers.search(text):
        hits.append(f"marker in {path.relative_to(root)}")
    lowered = text.lower()
    for term in quarantine_terms:
        if term in lowered:
            hits.append(f"quarantine ref ({term}) in {path.relative_to(root)}")

if hits:
    print("\n".join(hits), file=sys.stderr)
    sys.exit(1)
PY
}

t_gitignore_blocks_binaries_and_targets() {
  for sample in "target/debug/p3r-shell" "PC0051.p3rbin" "tex.ktx2" "model.glb" "voice.ogg" "font.otf" "legacy.vrm" "untracked.png"; do
    git check-ignore -q "$sample" || fail ".gitignore does not ignore $sample"
  done
}

t_showcase_hygiene() {
  if [[ ! -d "$ROOT/docs/showcase" ]]; then
    return 0
  fi
  python3 -I -B - "$ROOT/docs/showcase" <<'PY'
import pathlib
import sys

showcase = pathlib.Path(sys.argv[1])
allowed = {".png", ".webp", ".gif"}
forbidden_prefixes = ("T_PC", "T_UI_", "SK_", "PC0051")
max_bytes = 8 * 1024 * 1024
errors = []
for p in showcase.rglob("*"):
    if not p.is_file():
        continue
    if p.suffix.lower() not in allowed:
        errors.append(f"disallowed extension in docs/showcase: {p.name}")
    if p.stat().st_size > max_bytes:
        errors.append(f"oversized showcase asset (>8MiB): {p.name}")
    if p.name.startswith(forbidden_prefixes):
        errors.append(f"forbidden game asset name in docs/showcase: {p.name}")
if errors:
    print("\n".join(errors), file=sys.stderr)
    sys.exit(1)
PY
}

t_scripts_start_with_portable_shebang() {
  local f first
  for f in scripts/*.sh tests/*.sh; do
    [[ -f "$f" ]] || continue
    [[ -x "$f" ]] || fail "$f is not executable"
    first=$(head -n 1 "$f")
    [[ "$first" == "#!/usr/bin/env bash" ]] || fail "$f bad shebang: $first"
  done
}

t_glossary_and_five_adrs_exist() {
  [[ -s GLOSSARY.md ]] || fail "missing GLOSSARY.md"
  for term in "P3R Session" "Primary Output" "Focused Output" "Escape Hatch" "One-Shot Freeze Capture" "Power Governor" "CaRtOp Cutout" "OlOpCamp Outline" "Live Hot-Switch"; do
    grep -qF "**$term**:" GLOSSARY.md || fail "GLOSSARY.md missing term: $term"
  done
  local i
  for i in 0001 0002 0003 0004 0005; do
    compgen -G "docs/adr/${i}-*.md" >/dev/null || fail "missing ADR $i"
  done
  grep -q "intel_icd.json" docs/adr/0002-*.md || fail "ADR-0002 missing intel_icd.json enforcement"
  grep -q "zwlr_screencopy_manager_v1" docs/adr/0003-*.md || fail "ADR-0003 missing zwlr_screencopy_manager_v1"
}

t_cargo_workspace_and_theme_toml_valid() {
  if command -v cargo >/dev/null 2>&1; then
    cargo metadata --no-deps --format-version 1 >/dev/null || fail "cargo metadata --no-deps failed"
  fi
  python3 -I -B - "$ROOT" <<'PY'
import pathlib
import sys
import tomllib

root = pathlib.Path(sys.argv[1])
ws = tomllib.loads((root / "Cargo.toml").read_text(encoding="utf-8"))
members = ws["workspace"]["members"]
assert members == ["crates/p3r-shell", "crates/p3r-baker", "crates/p3r-theme"], members
for m in members:
    crate = tomllib.loads((root / m / "Cargo.toml").read_text(encoding="utf-8"))
    assert "package" in crate, m

theme = tomllib.loads((root / "themes/p3r-theme.toml").read_text(encoding="utf-8"))
assert theme["meta"]["schema"] == "p3r.theme/1"
assert theme["meta"]["hot_switch_budget_ms"] == 300
assert theme["outputs"]["primary_preference"] == ["HDMI-A-1", "eDP-1"]
assert theme["power"]["ac_fps"] == 60
assert theme["power"]["fullscreen_fps"] == 0
assert set(["display", "ui", "code"]) <= set(theme["fonts"].keys())
assert theme["characters"]["makoto"]["id"] == "PC0051"
assert theme["characters"]["kirijo"]["id"] == "PC0005"
assert theme["characters"]["kirijo"]["f_camp_mode"] is True
assert len(theme["targets"]) == 12, len(theme["targets"])
PY
}

t_nested_niri_config_validates() {
  command -v niri >/dev/null 2>&1 || fail "niri not installed"
  niri validate -c "$ROOT/rice/niri/nested-dev.kdl" || fail "niri validate failed"
  grep -q 'block-out-from "screen-capture"' "$ROOT/rice/niri/nested-dev.kdl" || fail "missing block-out-from rule"
  grep -q 'Mod+Return' "$ROOT/rice/niri/nested-dev.kdl" || fail "missing Mod+Return escape hatch"
  grep -q 'Mod+Shift+E' "$ROOT/rice/niri/nested-dev.kdl" || fail "missing Mod+Shift+E escape hatch"
}

for t in t_clean_room_and_no_forbidden_markers t_gitignore_blocks_binaries_and_targets t_showcase_hygiene t_scripts_start_with_portable_shebang t_glossary_and_five_adrs_exist t_cargo_workspace_and_theme_toml_valid t_nested_niri_config_validates; do
  run_test "$t"
done

echo "RESULT passed=$passed failed=$failed skipped=0"
[[ $failed -eq 0 ]]
