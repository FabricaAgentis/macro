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

if grep -E '^[[:space:]]*Summary.*[1-9][0-9]* skipped' "$log"; then
  echo "nextest reported skipped tests (Constitor allows none outside profile default-filter)" >&2
  exit 1
fi