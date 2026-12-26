#!/usr/bin/env bash
# grab-assets.sh with a fake extractor: key handling, set choice and exit codes. Needs neither the game nor .NET.
set -euo pipefail
ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)"
W="$(mktemp -d)"; trap 'rm -rf -- "$W"' EXIT
KEY="0x$(printf 'AB%.0s' {1..32})"
fail() { echo "FAIL: $1" >&2; exit 1; }
mkdir "$W/paks"
cat > "$W/tool" <<'T'
#!/usr/bin/env bash
echo "$1 key=${P3R_AES_KEY:+set} $*" >> "$LOG"
[[ "$1" != grab ]] || exit "${GRAB_RC:-0}"
T
chmod +x "$W/tool"
export LOG="$W/log" P3R_EXTRACT_BIN="$W/tool"
run() { : > "$LOG"; rc=0; out="$("$ROOT/scripts/grab-assets.sh" --paks "$W/paks" --store "$W/store" "$@" </dev/null 2>&1)" || rc=$?; }

printf -- '- cmd: set -x P3R_AES_KEY %s\n  when: 1\n' "$KEY" > "$W/history"
export P3R_KEY_HISTORY="$W/history"; unset P3R_AES_KEY
run time
[[ $rc -eq 0 ]] || fail "plain run: rc=$rc $out"
[[ "$out" != *"$KEY"* ]] || fail "the key was printed"
grep -q '^grab key=set .*common.txt.*time.txt' "$LOG" || fail "grab lacks the key or its lists"
grep -q '^convert key= ' "$LOG" || fail "convert must run without the key"
if grep -q 'personas.txt' "$LOG"; then fail "a set that was not asked for was used"; fi

run
for f in "$ROOT"/data/asset-sets/*.txt; do grep -q "$(basename "$f")" "$LOG" || fail "default run misses $f"; done
run --dry-run
if grep -q '^convert' "$LOG"; then fail "a dry run must not convert"; fi
GRAB_RC=1 run time
[[ $rc -eq 1 ]] && grep -q '^convert' "$LOG" || fail "some failed files must not stop the conversion"
GRAB_RC=2 run time
[[ $rc -eq 2 ]] && ! grep -q '^convert' "$LOG" || fail "a refused grab must stop"
run nonsense
[[ $rc -eq 2 ]] || fail "an unknown set must be refused"
echo "grab-assets: ok"
