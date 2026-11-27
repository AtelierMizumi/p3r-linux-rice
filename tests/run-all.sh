#!/usr/bin/env bash
# Run syntax checks and all tests/test_*.sh in p3r-linux-rice.
set -uo pipefail

ROOT=$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)
cd "$ROOT" || exit 2

passed=0
failed=0
skipped=0

add_result_line() {
  local line="$1" p f s
  p=$(sed -n 's/.*passed=\([0-9]*\).*/\1/p' <<<"$line")
  f=$(sed -n 's/.*failed=\([0-9]*\).*/\1/p' <<<"$line")
  s=$(sed -n 's/.*skipped=\([0-9]*\).*/\1/p' <<<"$line")
  passed=$((passed + ${p:-0}))
  failed=$((failed + ${f:-0}))
  skipped=$((skipped + ${s:-0}))
}

echo "== bash -n syntax check"
if bash -n scripts/*.sh tests/*.sh; then
  echo "PASS bash_syntax"
  passed=$((passed + 1))
else
  echo "FAIL bash_syntax"
  failed=$((failed + 1))
fi

for test_file in tests/test_*.sh; do
  [[ -e "$test_file" ]] || continue
  echo "== $test_file"
  output=$(bash "$test_file" 2>&1)
  code=$?
  echo "$output"
  result=$(grep '^RESULT ' <<<"$output" | tail -n 1)
  if [[ -n "$result" ]]; then
    add_result_line "$result"
  fi
  if [[ $code -ne 0 && "$result" != *"failed="[1-9]* ]]; then
    failed=$((failed + 1))
  fi
done

echo "passed=$passed failed=$failed skipped=$skipped"
[[ $failed -eq 0 ]]
