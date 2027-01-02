set -euo pipefail

script_dir="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
log="$(mktemp)"
trap 'rm -f "$log"' EXIT

run_suite() {
  bash "$script_dir/run_tests.sh" 2>&1 | tee -a "$log"
  return "${PIPESTATUS[0]}"
}

set +e
run_suite
status=$?
set -e

if [ "$status" -ne 0 ]; then
  exit "$status"
fi

if [[ "${RUST_PACKAGES:-}" == *agent_harness_service* ]] && [[ "${NEXTEST_RUN_DENO_TESTS:-}" != "true" ]]; then
  set +e
  NEXTEST_RUN_DENO_TESTS=true run_suite
  status=$?
  set -e
  if [ "$status" -ne 0 ]; then
    exit "$status"
  fi
fi

last_summary="$(grep '^[[:space:]]*Summary' "$log" | tail -1 || true)"
if [ -n "$last_summary" ] && echo "$last_summary" | grep -qE '[1-9][0-9]* skipped'; then
  echo "nextest reported skipped tests (Constitor allows none outside profile default-filter)" >&2
  echo "$last_summary" >&2
  exit 1
fi