set -euo pipefail

# Prebuilt binary; `cargo install cargo-nextest` costs several minutes on ubuntu-latest.
curl -LsSf https://get.nexte.st/latest/linux | bash
cargo nextest --version