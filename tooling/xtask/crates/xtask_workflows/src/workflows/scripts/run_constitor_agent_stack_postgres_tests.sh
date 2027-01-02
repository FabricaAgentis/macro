set -euo pipefail

script_dir="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
log="$(mktemp)"
trap 'rm -f "$log"' EXIT

set +e
bash "$script_dir/run_tests.sh" 2>&1 | tee "$log"
status=${PIPESTATUS[0]}
set -e

if [ "$status" -ne 0 ]; then
  exit "$status"
fi

last_summary="$(grep '^[[:space:]]*Summary' "$log" | tail -1 || true)"
skipped="$(sed -n 's/.*, \([0-9][0-9]*\) skipped.*/\1/p' <<<"${last_summary:-}" | tail -1)"
skipped="${skipped:-0}"

# Up to 15 ignored tests are covered elsewhere: two in `default-filter`, thirteen in
# `agent-stack-deno-tests` (upstream `NEXTEST_RUN_DENO_TESTS` pass).
max_delegated_skips=15
if [ "$skipped" -gt "$max_delegated_skips" ]; then
  echo "nextest reported unexpected skipped tests (Constitor allows none outside profile default-filter)" >&2
  echo "$last_summary" >&2
  exit 1
fi

if [ "$skipped" -gt 0 ]; then
  echo "Note: $skipped skipped tests are covered by default-filter or the Deno CI job."
fi