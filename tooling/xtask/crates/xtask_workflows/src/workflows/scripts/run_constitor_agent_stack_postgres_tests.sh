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

# Ignored tests left out of the agent-stack Postgres package filter must stay on this list.
allowed_skips=(
  capsolver_live_contract
  serve_local_replay_issuer
  entity_route_evaluation
)

skipped_names=()
while IFS= read -r line; do
  name="${line##*::}"
  if [ -n "$name" ]; then
    skipped_names+=("$name")
  fi
done < <(grep ' SKIP ' "$log" || true)

for name in "${skipped_names[@]}"; do
  allowed=0
  for allowed_name in "${allowed_skips[@]}"; do
    if [ "$name" = "$allowed_name" ]; then
      allowed=1
      break
    fi
  done
  if [ "$allowed" -eq 0 ]; then
    echo "unexpected skipped test: $name" >&2
    echo "Add it to allowed_skips in run_constitor_agent_stack_postgres_tests.sh if it is expected." >&2
    exit 1
  fi
done

last_summary="$(grep '^[[:space:]]*Summary' "$log" | tail -1 || true)"
passed="$(sed -n 's/.* \([0-9][0-9]*\) passed.*/\1/p' <<<"${last_summary:-}" | tail -1)"
passed="${passed:-0}"
if [ "$passed" -lt 1 ]; then
  echo "Postgres nextest pass reported no executed tests" >&2
  echo "$last_summary" >&2
  exit 1
fi