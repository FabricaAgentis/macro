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

use crate::workflows::actions::{DornyPathsFilter, SwatinemRustCache};
use crate::workflows::code_check_cloud_storage;
use crate::workflows::{runners, steps};

struct PathsFilterOutputs {
    bots: JobOutput<Flag>,
}

const PATHS_FILTER: JobHandle<PathsFilterOutputs> = JobHandle::new(
    "paths-filter",
    PathsFilterOutputs {
        bots: JobOutput::new("paths-filter", "bots"),
    },
);

struct BotsPathFilterOutputs {
    bots: StepOutput<Flag>,
}

const BOTS_PATH_FILTER: StepHandle<BotsPathFilterOutputs> = StepHandle::new(
    "filter",
    BotsPathFilterOutputs {
        bots: StepOutput::new("filter", "bots"),
    },
);

/// Digest-pinned PostgreSQL 14 image (pgvector), matching production major version.
const POSTGRES_IMAGE: &str = "pgvector/pgvector:pg14@sha256:191aad5c6a538ab0d596b8bc43e15a10f447a4788b274b7f680399ad9c4028d9";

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
        .add_job(PATHS_FILTER, paths_filter())
        .add_job("storage-tests", storage_tests())
        .add_job("storage-services", storage_services())
        .add_job("harness-postgres-tests", harness_postgres_tests())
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
            PATHS_FILTER.outputs.bots.name(),
            BOTS_PATH_FILTER.outputs.bots.read(),
        )
        .add_step(steps::checkout(false, false))
        .add_step(bots_paths_filter())
}

fn bots_paths_filter() -> Step<Use> {
    DornyPathsFilter::new(
        "Filter bots-related paths",
        indoc::indoc! {r#"
            bots:
              - 'Cargo.lock'
              - 'crates/bots/**'
              - 'crates/ai_toolset/**'
              - 'crates/bot_id/**'
              - 'crates/bot_token/**'
              - 'crates/channels/**'
              - 'crates/connection_gateway_client/**'
              - 'crates/entity_access/**'
              - 'crates/entity_registry/**'
              - 'crates/harness_id/**'
              - 'crates/harnesses/**'
              - 'crates/kafka_util/**'
              - 'crates/macro_authorization/**'
              - 'crates/macro_db_migrator/**'
              - 'crates/macro_event_broker/**'
              - 'crates/macro_event_topics/**'
              - 'crates/macro_user_id/**'
              - 'crates/macro_uuid/**'
              - 'crates/messages/**'
              - 'crates/model-entity/**'
              - 'crates/model-error-response/**'
              - 'crates/model_owner/**'
              - '.github/workflows/constitor-ci.yml'
              - 'tooling/xtask/crates/xtask_workflows/src/workflows/constitor_ci.rs'
        "#},
    )
    .step()
    .id(BOTS_PATH_FILTER.id())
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

/// `#[sqlx::test]` modules in `agent_harness_service` that are skipped on the storage-tests job.
fn harness_postgres_tests() -> Job {
    let mut postgres = code_check_cloud_storage::postgres_service();
    postgres.image = POSTGRES_IMAGE.to_string();

    Job::default()
        .name("agent_harness_service Postgres tests")
        .runs_on(runners::GITHUB_LINUX)
        .timeout_minutes(120u32)
        // Unset offline mode: these tests use `sqlx::query!` in their bodies, which the
        // test job compiles against live Postgres after migrations (same as
        // `code_check_cloud_storage` test job).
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
                .shared_key("constitor-harness-postgres-tests")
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
            Step::new("Test agent_harness_service sqlx modules")
                .run(indoc::indoc! {r#"
                    set -euo pipefail
                    cargo test -p agent_harness_service --lib --locked -- \
                      anthropic_gateway::brain:: \
                      captcha_gateway:: \
                      cognition::api::stream::chat_message:: \
                      computers::default_agent:: \
                      computers::presence:: \
                      computers::screen::socket:: \
                      fireworks_gateway:: \
                      harness_bindings:: \
                      scheduling::routine_suggestions:: \
                      solver_runs:: \
                      --test-threads 4
                "#})
                .shell("bash"),
        )
}

/// `#[sqlx::test]` and integration tests in the `bots` crate.
fn bots_postgres_tests() -> Job {
    let mut postgres = code_check_cloud_storage::postgres_service();
    postgres.image = POSTGRES_IMAGE.to_string();

    Job::default()
        .name("bots Postgres tests")
        .needs(vec![PATHS_FILTER.id().to_string()])
        .cond(PATHS_FILTER.outputs.bots.read().is_set())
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
            "paths-filter".to_string(),
            "storage-tests".to_string(),
            "storage-services".to_string(),
            "harness-postgres-tests".to_string(),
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
                    jq -e 'all(.[]; .result == "success" or .result == "skipped")' <<<"$NEEDS" >/dev/null
                "#})
                .shell("bash")
                .add_env(("NEEDS", to_json(whole_needs()))),
        )
}