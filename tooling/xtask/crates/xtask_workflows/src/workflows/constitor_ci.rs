//! Constitor CI on standard GitHub-hosted Linux runners: the storage crate tests,
//! `bots` and `agent_harness_service` Postgres unit tests, the compile check for
//! storage services, and `ci-ok`, the one check that fails unless every job
//! succeeded. The repository is public, so these standard runners are free.

use gh_workflow::expr::typed::{
    always, to_json, whole_needs, Flag, JobHandle, JobOutput, StepHandle, StepOutput,
};
use gh_workflow::{
    Concurrency, Event, Job, Level, MergeGroup, Permissions, PullRequest, Step, Use, Workflow,
    WorkflowDispatch,
};

use crate::workflows::actions::{DenolandSetupDeno, DornyPathsFilter, SwatinemRustCache};
use crate::workflows::code_check_cloud_storage;
use crate::workflows::vars;
use crate::workflows::{runners, steps};

struct ChangesOutputs {
    bots: JobOutput<Flag>,
    agent_stack: JobOutput<Flag>,
}

const CHANGES: JobHandle<ChangesOutputs> = JobHandle::new(
    "changes",
    ChangesOutputs {
        bots: JobOutput::new("changes", "bots"),
        agent_stack: JobOutput::new("changes", "agent_stack"),
    },
);

struct PathsFilterOutputs {
    bots: StepOutput<Flag>,
    agent_stack: StepOutput<Flag>,
}

const PATHS_FILTER: StepHandle<PathsFilterOutputs> = StepHandle::new(
    "filter",
    PathsFilterOutputs {
        bots: StepOutput::new("filter", "bots"),
        agent_stack: StepOutput::new("filter", "agent_stack"),
    },
);

const FAIL_ON_IGNORED_TESTS: &str = indoc::indoc! {r#"
    run_pkg_tests() {
      local log
      log="$(mktemp)"
      set +e
      cargo test "$@" 2>&1 | tee "$log"
      local status=${PIPESTATUS[0]}
      set -e
      if [ "$status" -ne 0 ]; then
        return "$status"
      fi
      if grep -E 'test result:.*[1-9][0-9]* ignored' "$log"; then
        echo "ignored tests reported in: cargo test $*"
        return 1
      fi
    }
"#};

/// Digest-pinned PostgreSQL 14 image (pgvector), matching production major version.
const POSTGRES_IMAGE: &str = "pgvector/pgvector:pg14@sha256:191aad5c6a538ab0d596b8bc43e15a10f447a4788b274b7f680399ad9c4028d9";

/// Packages exercised by the agent-stack Postgres job; same selection as upstream
/// `run_tests.sh` with a fixed `RUST_PACKAGES` string.
const AGENT_STACK_RUST_PACKAGES: &str = "macro_authorization agent_session agent_harness agent_harness_service document_storage_service";

/// Build the workflow.
pub fn constitor_ci() -> Workflow {
    Workflow::new("Constitor CI")
        .permissions(Permissions {
            contents: Some(Level::Read),
            ..Default::default()
        })
        .on(Event::default()
            .merge_group(MergeGroup::default())
            .pull_request(PullRequest::default().add_branch("constitor"))
            .workflow_dispatch(WorkflowDispatch::default()))
        .concurrency(Concurrency::new("constitor-ci-${{ github.ref }}").cancel_in_progress(true))
        .add_job(CHANGES, paths_filter())
        .add_job("storage-tests", storage_tests())
        .add_job("storage-services", storage_services())
        .add_job("agent-stack-lib-tests", agent_stack_lib_tests())
        .add_job("agent-stack-postgres-tests", agent_stack_postgres_tests())
        .add_job("agent-stack-deno-tests", agent_stack_deno_tests())
        .add_job("bots-postgres-tests", bots_postgres_tests())
        .add_job("ci-ok", ci_ok())
}

/// Decide which optional jobs run for this PR.
fn paths_filter() -> Job {
    Job::default()
        .name("paths filter")
        .runs_on(runners::GITHUB_LINUX)
        .timeout_minutes(5u32)
        .add_output(
            CHANGES.outputs.bots.name(),
            PATHS_FILTER.outputs.bots.read(),
        )
        .add_output(
            CHANGES.outputs.agent_stack.name(),
            PATHS_FILTER.outputs.agent_stack.read(),
        )
        .add_step(steps::checkout(false, false))
        .add_step(paths_filter_step())
}

fn paths_filter_step() -> Step<Use> {
    DornyPathsFilter::new(
        "Filter Constitor CI paths",
        indoc::indoc! {r#"
            bots:
              - 'crates/**'
              - 'Cargo.toml'
              - 'Cargo.lock'
              - 'rust-toolchain.toml'
              - '.cargo/**'
              - 'vendor/**'
              - '.github/workflows/constitor-ci.yml'
              - 'tooling/xtask/**'
            agent_stack:
              - 'crates/macro_authorization/**'
              - 'crates/agent_session/**'
              - 'crates/agent_harness/**'
              - 'services/agent_harness_service/**'
              - 'services/document_storage_service/**'
              - 'Cargo.toml'
              - 'Cargo.lock'
              - 'rust-toolchain.toml'
              - '.cargo/**'
              - 'vendor/**'
              - '.github/workflows/constitor-ci.yml'
              - 'tooling/xtask/**'
        "#},
    )
    .step()
    .id(PATHS_FILTER.id())
}

/// Unit tests for the storage crates.
fn storage_tests() -> Job {
    Job::default()
        .name("Storage crate tests")
        .runs_on(runners::GITHUB_LINUX)
        .timeout_minutes(60u32)
        .add_env(("SQLX_OFFLINE", "true"))
        .add_env(("CARGO_INCREMENTAL", "0"))
        .add_env(("CARGO_PROFILE_DEV_DEBUG", "0"))
        .add_env(("CARGO_PROFILE_TEST_DEBUG", "0"))
        .add_step(steps::checkout(false, false))
        .add_step(
            Step::new("Prepare system dependencies and disk space")
                .run(indoc::indoc! {r#"
                    set -euo pipefail
                    sudo rm -rf /usr/share/dotnet /usr/local/lib/android /opt/ghc /opt/hostedtoolcache/CodeQL
                    sudo apt-get update
                    sudo apt-get install -y --no-install-recommends \
                      build-essential pkg-config libssl-dev libcurl4-openssl-dev cmake clang protobuf-compiler
                    df -h .
                "#})
                .shell("bash"),
        )
        .add_step(steps::setup_rust_light())
        .add_step(
            SwatinemRustCache::new("Cache Rust dependencies")
                .shared_key("constitor-storage-tests")
                .workspaces(".")
                .step(),
        )
        .add_step(
            Step::new("Test macro_aws_config")
                .run("cargo test -p macro_aws_config --features s3,sqs --locked")
                .shell("bash"),
        )
        .add_step(
            Step::new("Test documents")
                .run("cargo test -p documents --no-default-features --features ports,service,document_create --locked --lib")
                .shell("bash"),
        )
        .add_step(steps::setup_bun_pinned())
        .add_step(
            Step::new("Install JavaScript dependencies for agent_harness_service tests")
                .run(indoc::indoc! {r#"
                    set -euo pipefail
                    bun install --frozen-lockfile
                    (cd packages/sdk && bun install --frozen-lockfile)
                "#})
                .shell("bash"),
        )
        .add_step(
            Step::new("Test agent_harness_service public MCP agent keys")
                .run(indoc::indoc! {r#"
                    set -euo pipefail
                    RUSTFLAGS='--cfg skip_sqlx_unit_tests' \
                      cargo test -p agent_harness_service public_mcp::agent_keys -- --nocapture
                "#})
                .shell("bash"),
        )
}

/// Unit tests for authorization, session, and harness crates (no Postgres).
fn agent_stack_lib_tests() -> Job {
    Job::default()
        .name("agent stack lib tests")
        .needs(vec![CHANGES.id().to_string()])
        .cond(CHANGES.outputs.agent_stack.read().is_set())
        .runs_on(runners::GITHUB_LINUX)
        .timeout_minutes(120u32)
        .add_env(("SQLX_OFFLINE", "true"))
        .add_env(("CARGO_INCREMENTAL", "0"))
        .add_env(("CARGO_PROFILE_DEV_DEBUG", "0"))
        .add_env(("CARGO_PROFILE_TEST_DEBUG", "0"))
        .add_step(steps::checkout(false, false))
        .add_step(
            Step::new("Prepare system dependencies and disk space")
                .run(indoc::indoc! {r#"
                    set -euo pipefail
                    sudo rm -rf /usr/share/dotnet /usr/local/lib/android /opt/ghc /opt/hostedtoolcache/CodeQL
                    sudo apt-get update
                    sudo apt-get install -y --no-install-recommends \
                      build-essential pkg-config libssl-dev libcurl4-openssl-dev cmake clang protobuf-compiler
                    df -h .
                "#})
                .shell("bash"),
        )
        .add_step(steps::setup_rust_light())
        .add_step(
            SwatinemRustCache::new("Cache Rust dependencies")
                .shared_key("constitor-agent-stack-lib-tests")
                .workspaces(".")
                .step(),
        )
        .add_step(
            Step::new("Install cargo-nextest")
                .run(indoc::indoc! {r#"
                    set -euo pipefail
                    dest="${CARGO_HOME:-$HOME/.cargo}/bin"
                    mkdir -p "$dest"
                    ver=0.9.101
                    curl -LsSf \
                      "https://github.com/nextest-rs/nextest/releases/download/cargo-nextest-${ver}/cargo-nextest-${ver}-x86_64-unknown-linux-gnu.tar.gz" \
                      | tar xz -C "$dest" cargo-nextest
                    cargo nextest --version
                "#})
                .shell("bash"),
        )
        .add_step(
            Step::new("Test macro_authorization (offline unit and axum)")
                .run(indoc::indoc! {r#"
                    set -euo pipefail
                    log="$(mktemp)"
                    set +e
                    cargo nextest run -p macro_authorization --locked --no-tests=pass \
                      --config 'profile.dev.package."*".debug=false' \
                      --test-threads 1 2>&1 | tee "$log"
                    status=${PIPESTATUS[0]}
                    set -e
                    if [ "$status" -ne 0 ]; then
                      exit "$status"
                    fi
                    last_summary="$(grep '^[[:space:]]*Summary' "$log" | tail -1 || true)"
                    if [ -n "$last_summary" ] && echo "$last_summary" | grep -qE '[1-9][0-9]* skipped'; then
                      echo "nextest reported skipped tests" >&2
                      echo "$last_summary" >&2
                      exit 1
                    fi
                "#})
                .shell("bash"),
        )
}

/// Postgres-backed service tests for the agent stack.
fn agent_stack_postgres_tests() -> Job {
    let mut postgres = code_check_cloud_storage::postgres_service();
    postgres.image = POSTGRES_IMAGE.to_string();

    Job::default()
        .name("agent stack Postgres tests")
        .needs(vec![CHANGES.id().to_string()])
        .cond(CHANGES.outputs.agent_stack.read().is_set())
        .runs_on(runners::GITHUB_LINUX)
        .timeout_minutes(30u32)
        // Unset offline mode: these tests use `sqlx::query!` in their bodies, which the
        // test job compiles against live Postgres after migrations (same as
        // `code_check_cloud_storage` test job).
        .add_env(("DATABASE_URL", "postgres://user:password@localhost:5432/macrodb"))
        .add_env(("REDIS_URI", "redis://127.0.0.1:6379"))
        .add_env(("RUST_PACKAGES", AGENT_STACK_RUST_PACKAGES))
        .add_env(("NEXTEST_TEST_THREADS", vars::NEXTEST_TEST_THREADS))
        .add_env(("CARGO_INCREMENTAL", "0"))
        .add_env(("CARGO_PROFILE_DEV_DEBUG", "0"))
        .add_env(("CARGO_PROFILE_TEST_DEBUG", "0"))
        .add_service("postgres", postgres)
        .add_service("redis", code_check_cloud_storage::redis_service())
        .add_step(steps::checkout(false, false))
        .add_step(
            Step::new("Prepare system dependencies and disk space")
                .run(indoc::indoc! {r#"
                    set -euo pipefail
                    sudo rm -rf /usr/share/dotnet /usr/local/lib/android /opt/ghc /opt/hostedtoolcache/CodeQL
                    sudo apt-get update
                    sudo apt-get install -y --no-install-recommends \
                      build-essential pkg-config libssl-dev libcurl4-openssl-dev cmake clang protobuf-compiler
                    df -h .
                "#})
                .shell("bash"),
        )
        .add_step(steps::setup_rust_light())
        .add_step(
            SwatinemRustCache::new("Cache Rust dependencies")
                .shared_key("constitor-harness-postgres-tests")
                .workspaces(".")
                .step(),
        )
        .add_step(
            Step::new("Install just, sqlx-cli, and cargo-nextest")
                .run(indoc::indoc! {r#"
                    set -euo pipefail
                    dest="${CARGO_HOME:-$HOME/.cargo}/bin"
                    mkdir -p "$dest"
                    ver=0.9.101
                    curl -LsSf \
                      "https://github.com/nextest-rs/nextest/releases/download/cargo-nextest-${ver}/cargo-nextest-${ver}-x86_64-unknown-linux-gnu.tar.gz" \
                      | tar xz -C "$dest" cargo-nextest
                    cargo nextest --version
                    curl --proto '=https' --tlsv1.2 -sSf https://just.systems/install.sh | bash -s -- --to "$HOME/.cargo/bin"
                    just --version
                    cargo install sqlx-cli --version 0.8.6 --locked --no-default-features --features rustls,postgres
                    sqlx --version
                "#})
                .shell("bash"),
        )
        .add_step(steps::setup_bun_pinned())
        .add_step(
            Step::new("Install JavaScript dependencies for code-mode assets")
                .run(indoc::indoc! {r#"
                    set -euo pipefail
                    bun install --frozen-lockfile
                    (cd packages/sdk && bun install --frozen-lockfile)
                "#})
                .shell("bash"),
        )
        .add_step(code_check_cloud_storage::configure_postgres())
        .add_step(code_check_cloud_storage::prepare_tests())
        .add_step(
            Step::new("run tests")
                .run(include_str!("scripts/run_constitor_agent_stack_postgres_tests.sh"))
                .shell("bash"),
        )
}

/// Deno / code-execution nextest pass (upstream `test_execution_runtime`), split out
/// so the Postgres job is not blocked on a cold compile of code-mode crates.
fn agent_stack_deno_tests() -> Job {
    let mut postgres = code_check_cloud_storage::postgres_service();
    postgres.image = POSTGRES_IMAGE.to_string();

    Job::default()
        .name("agent stack Deno tests")
        .needs(vec![CHANGES.id().to_string()])
        .cond(CHANGES.outputs.agent_stack.read().is_set())
        .runs_on(runners::GITHUB_LINUX)
        .timeout_minutes(60u32)
        .add_env(("DATABASE_URL", "postgres://user:password@localhost:5432/macrodb"))
        .add_env(("REDIS_URI", "redis://127.0.0.1:6379"))
        .add_env(("RUST_PACKAGES", AGENT_STACK_RUST_PACKAGES))
        .add_env(("NEXTEST_RUN_DENO_TESTS", "true"))
        .add_env(("CARGO_INCREMENTAL", "0"))
        .add_env(("CARGO_PROFILE_DEV_DEBUG", "0"))
        .add_env(("CARGO_PROFILE_TEST_DEBUG", "0"))
        .add_service("postgres", postgres)
        .add_service("redis", code_check_cloud_storage::redis_service())
        .add_step(steps::checkout(false, false))
        .add_step(
            Step::new("Prepare system dependencies and disk space")
                .run(indoc::indoc! {r#"
                    set -euo pipefail
                    sudo rm -rf /usr/share/dotnet /usr/local/lib/android /opt/ghc /opt/hostedtoolcache/CodeQL
                    sudo apt-get update
                    sudo apt-get install -y --no-install-recommends \
                      build-essential pkg-config libssl-dev libcurl4-openssl-dev cmake clang protobuf-compiler
                    df -h .
                "#})
                .shell("bash"),
        )
        .add_step(steps::setup_rust_light())
        .add_step(
            SwatinemRustCache::new("Cache Rust dependencies")
                .shared_key("constitor-agent-stack-deno-tests")
                .workspaces(".")
                .step(),
        )
        .add_step(
            Step::new("Install just, sqlx-cli, and cargo-nextest")
                .run(indoc::indoc! {r#"
                    set -euo pipefail
                    dest="${CARGO_HOME:-$HOME/.cargo}/bin"
                    mkdir -p "$dest"
                    ver=0.9.101
                    curl -LsSf \
                      "https://github.com/nextest-rs/nextest/releases/download/cargo-nextest-${ver}/cargo-nextest-${ver}-x86_64-unknown-linux-gnu.tar.gz" \
                      | tar xz -C "$dest" cargo-nextest
                    cargo nextest --version
                    curl --proto '=https' --tlsv1.2 -sSf https://just.systems/install.sh | bash -s -- --to "$HOME/.cargo/bin"
                    just --version
                    cargo install sqlx-cli --version 0.8.6 --locked --no-default-features --features rustls,postgres
                    sqlx --version
                "#})
                .shell("bash"),
        )
        .add_step(steps::setup_bun_pinned())
        .add_step(
            Step::new("Install JavaScript dependencies for code-mode assets")
                .run(indoc::indoc! {r#"
                    set -euo pipefail
                    bun install --frozen-lockfile
                    (cd packages/sdk && bun install --frozen-lockfile)
                "#})
                .shell("bash"),
        )
        .add_step(code_check_cloud_storage::configure_postgres())
        .add_step(code_check_cloud_storage::prepare_tests())
        .add_step(
            DenolandSetupDeno::new("Set up code execution runtime")
                .deno_version("2.9.6")
                .step(),
        )
        .add_step(
            Step::new("Test Deno sandbox and authenticated SDK execution")
                .run(include_str!("scripts/run_constitor_agent_stack_deno_tests.sh"))
                .shell("bash"),
        )
}

/// `#[sqlx::test]` and integration tests in the `bots` crate.
fn bots_postgres_tests() -> Job {
    let mut postgres = code_check_cloud_storage::postgres_service();
    postgres.image = POSTGRES_IMAGE.to_string();

    Job::default()
        .name("bots Postgres tests")
        .needs(vec![CHANGES.id().to_string()])
        .cond(CHANGES.outputs.bots.read().is_set())
        .runs_on(runners::GITHUB_LINUX)
        .timeout_minutes(120u32)
        .add_env(("DATABASE_URL", "postgres://user:password@localhost:5432/macrodb"))
        .add_env(("CARGO_INCREMENTAL", "0"))
        .add_env(("CARGO_PROFILE_DEV_DEBUG", "0"))
        .add_env(("CARGO_PROFILE_TEST_DEBUG", "0"))
        .add_service("postgres", postgres)
        .add_step(steps::checkout(false, false))
        .add_step(
            Step::new("Prepare system dependencies and disk space")
                .run(indoc::indoc! {r#"
                    set -euo pipefail
                    sudo rm -rf /usr/share/dotnet /usr/local/lib/android /opt/ghc /opt/hostedtoolcache/CodeQL
                    sudo apt-get update
                    sudo apt-get install -y --no-install-recommends \
                      build-essential pkg-config libssl-dev libcurl4-openssl-dev cmake clang protobuf-compiler
                    df -h .
                "#})
                .shell("bash"),
        )
        .add_step(steps::setup_rust_light())
        .add_step(
            SwatinemRustCache::new("Cache Rust dependencies")
                .shared_key("constitor-bots-postgres-tests")
                .workspaces(".")
                .step(),
        )
        .add_step(
            Step::new("Install just and sqlx-cli")
                .run(indoc::indoc! {r#"
                    set -euo pipefail
                    cargo install just --locked
                    cargo install sqlx-cli --version 0.8.6 --locked --no-default-features --features rustls,postgres
                "#})
                .shell("bash"),
        )
        .add_step(
            Step::new("prepare test databases")
                .run(indoc::indoc! {r#"
                    set -euo pipefail
                    just setup_test_envs
                    dated=0
                    for env in $(find crates services -name .env -not -path '*/node_modules/*'); do
                      if grep -q '^DATABASE_URL=' "$env"; then
                        git ls-files -z -- "$(dirname "$env")" | xargs -0 -r touch -c -h
                        dated=$((dated + 1))
                      fi
                    done
                    echo "Rebuilding the $dated crates that check queries against the test database"
                    [ "$dated" -gt 0 ]
                    just initialize_dbs
                    just setup_test_template
                "#})
                .shell("bash"),
        )
        .add_step(
            Step::new("Test bots")
                .run("cargo test -p bots --features realtime --locked")
                .shell("bash"),
        )
}

/// Compile check for the storage services and adapters.
fn storage_services() -> Job {
    Job::default()
        .name("Storage service checks")
        .runs_on(runners::GITHUB_LINUX)
        .timeout_minutes(120u32)
        .add_env(("SQLX_OFFLINE", "true"))
        .add_env(("CARGO_INCREMENTAL", "0"))
        .add_env(("CARGO_PROFILE_DEV_DEBUG", "0"))
        .add_env(("CARGO_PROFILE_TEST_DEBUG", "0"))
        .add_step(steps::checkout(false, false))
        .add_step(
            Step::new("Prepare system dependencies and disk space")
                .run(indoc::indoc! {r#"
                    set -euo pipefail
                    sudo rm -rf /usr/share/dotnet /usr/local/lib/android /opt/ghc /opt/hostedtoolcache/CodeQL
                    sudo apt-get update
                    sudo apt-get install -y --no-install-recommends \
                      build-essential pkg-config libssl-dev libcurl4-openssl-dev cmake clang protobuf-compiler
                    df -h .
                "#})
                .shell("bash"),
        )
        .add_step(steps::setup_rust_light())
        .add_step(steps::setup_bun_pinned())
        .add_step(
            SwatinemRustCache::new("Cache Rust dependencies")
                .shared_key("constitor-storage-services")
                .workspaces(".")
                .step(),
        )
        .add_step(
            Step::new("Install JavaScript dependencies")
                .run(indoc::indoc! {r#"
                    set -euo pipefail
                    bun install --frozen-lockfile
                    (cd packages/sdk && bun install --frozen-lockfile)
                "#})
                .shell("bash"),
        )
        .add_step(
            Step::new("Check storage services and adapters")
                .run("cargo check -p document_storage_service -p call -p documents -p agent_harness_service -p ai_tools --locked")
                .shell("bash"),
        )
}

/// Fails unless every other job succeeded. `always()` keeps it from being
/// skipped, which branch protection would count as a pass.
fn ci_ok() -> Job {
    Job::default()
        .name("ci-ok")
        .needs(vec![
            CHANGES.id().to_string(),
            "storage-tests".to_string(),
            "storage-services".to_string(),
            "agent-stack-lib-tests".to_string(),
            "agent-stack-postgres-tests".to_string(),
            "agent-stack-deno-tests".to_string(),
            "bots-postgres-tests".to_string(),
        ])
        .cond(always())
        .runs_on(runners::GITHUB_LINUX)
        .timeout_minutes(5u32)
        .add_step(
            Step::new("Require every job to succeed")
                .run(indoc::indoc! {r#"
                    set -euo pipefail
                    jq -r 'to_entries[] | "\(.key): \(.value.result)"' <<<"$NEEDS"
                    jq -e '
                      .changes.result == "success" and
                      .["storage-tests"].result == "success" and
                      .["storage-services"].result == "success" and
                      (
                        .["agent-stack-lib-tests"].result == "success" or
                        (
                          .["agent-stack-lib-tests"].result == "skipped" and
                          .changes.outputs.agent_stack == "false"
                        )
                      ) and
                      (
                        .["agent-stack-postgres-tests"].result == "success" or
                        (
                          .["agent-stack-postgres-tests"].result == "skipped" and
                          .changes.outputs.agent_stack == "false"
                        )
                      ) and
                      (
                        .["agent-stack-deno-tests"].result == "success" or
                        (
                          .["agent-stack-deno-tests"].result == "skipped" and
                          .changes.outputs.agent_stack == "false"
                        )
                      ) and
                      (
                        .["bots-postgres-tests"].result == "success" or
                        (
                          .["bots-postgres-tests"].result == "skipped" and
                          .changes.outputs.bots == "false"
                        )
                      )
                    ' <<<"$NEEDS" >/dev/null
                "#})
                .shell("bash")
                .add_env(("NEEDS", to_json(whole_needs()))),
        )
}