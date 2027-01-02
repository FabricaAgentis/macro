set -euo pipefail

script_dir="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
log="$(mktemp)"
trap 'rm -f "$log"' EXIT

set +e
NEXTEST_RUN_DENO_TESTS=true bash "$script_dir/run_tests.sh" 2>&1 | tee "$log"
status=${PIPESTATUS[0]}
set -e

if [ "$status" -ne 0 ]; then
  exit "$status"
fi

last_summary="$(grep '^[[:space:]]*Summary' "$log" | tail -1 || true)"
if [ -n "$last_summary" ] && echo "$last_summary" | grep -qE '[1-9][0-9]* skipped'; then
  echo "nextest reported skipped tests after Deno suite (expected 0)" >&2
  echo "$last_summary" >&2
  exit 1
fi