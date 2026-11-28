#!/usr/bin/env bash
# Tests scripts/install-assets.sh with fake extract/pack binaries. No game files needed.
set -uo pipefail
ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)"
SCRIPT="$ROOT/scripts/install-assets.sh"
W="$(mktemp -d)"; trap 'rm -rf "$W"' EXIT
fail=0
check() { if [[ "$2" == ok ]]; then echo "PASS $1"; else echo "FAIL $1"; fail=1; fi; }

cat > "$W/ok-extract" <<'X'
#!/usr/bin/env bash
mkdir -p "$4"; exit 0
X
cat > "$W/bad-extract" <<'X'
#!/usr/bin/env bash
exit 1
X
cat > "$W/ok-pack" <<'X'
#!/usr/bin/env bash
while [[ $# -gt 0 ]]; do [[ "$1" == --out ]] && out="$2"; shift; done
mkdir -p "$out"; exit 0
X
chmod +x "$W"/*
export XDG_STATE_HOME="$W/state" P3R_AES_KEY="SECRETKEY123"

# 1: missing --paks exits non-zero and shows usage
out=$("$SCRIPT" --pack "$W/p1" 2>&1); rc=$?
[[ $rc -ne 0 && "$out" == *usage* ]] && check "missing --paks" ok || check "missing --paks" bad

# 2: missing key exits non-zero and prints no key
out=$(env -u P3R_AES_KEY "$SCRIPT" --paks "$W" --pack "$W/p2" 2>&1); rc=$?
[[ $rc -ne 0 && "$out" == *P3R_AES_KEY* && "$out" != *SECRETKEY123* ]] && check "missing key" ok || check "missing key" bad

# 3: existing pack dir is refused
mkdir -p "$W/p3"
out=$(P3R_EXTRACT_BIN="$W/ok-extract" P3R_PACK_BIN="$W/ok-pack" "$SCRIPT" --paks "$W" --pack "$W/p3" 2>&1); rc=$?
[[ $rc -ne 0 && "$out" == *"already exists"* && "$out" != *SECRETKEY123* ]] && check "existing pack refused" ok || check "existing pack refused" bad

# 4: failing extract leaves no pack dir
out=$(P3R_EXTRACT_BIN="$W/bad-extract" P3R_PACK_BIN="$W/ok-pack" "$SCRIPT" --paks "$W" --pack "$W/p4" 2>&1); rc=$?
[[ $rc -ne 0 && "$out" == *"extract failed"* && ! -e "$W/p4" ]] && check "failed extract leaves no pack" ok || check "failed extract leaves no pack" bad

# 5: happy path with fakes creates the pack
out=$(P3R_EXTRACT_BIN="$W/ok-extract" P3R_PACK_BIN="$W/ok-pack" "$SCRIPT" --paks "$W" --pack "$W/p5" 2>&1); rc=$?
[[ $rc -eq 0 && -d "$W/p5" && "$out" == *"unknown values"* && "$out" != *SECRETKEY123* ]] && check "happy path" ok || { echo "$out"; check "happy path" bad; }

# 6: no work dir with extracted assets is left behind, on success or failure
left=$(compgen -G "$W/state/p3r-desktop/extract.*" || true)
[[ -z "$left" ]] && check "work dirs cleaned up" ok || check "work dirs cleaned up ($left)" bad

# 7: the real extractor handles a bad --list without aborting, and never prints the key
(cd "$ROOT" && dotnet build -c Release tools/p3r-extract/P3rExtract.csproj >/dev/null 2>&1)
mkdir -p "$W/paks7"
KEY="0x$(printf 'AB%.0s' {1..32})"
out=$(P3R_AES_KEY="$KEY" dotnet "$ROOT/tools/p3r-extract/bin/Release/net10.0/p3r-extract.dll" --paks "$W/paks7" --out "$W/o7" --list "$W/no-such-list" 2>&1); rc=$?
[[ $rc -eq 1 && "$out" != *"$KEY"* ]] && check "extractor aborts cleanly" ok || { echo "rc=$rc"; check "extractor aborts cleanly" bad; }

exit $fail
