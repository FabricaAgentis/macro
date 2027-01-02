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
passed="$(sed -n 's/.* \([0-9][0-9]*\) passed.*/\1/p' <<<"${last_summary:-}" | tail -1)"
passed="${passed:-0}"
if [ "$passed" -lt 1 ]; then
  echo "Deno nextest pass reported no executed tests" >&2
  echo "$last_summary" >&2
  exit 1
fi