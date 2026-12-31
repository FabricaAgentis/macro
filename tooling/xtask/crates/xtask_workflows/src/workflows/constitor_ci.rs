//! Constitor CI on standard GitHub-hosted Linux runners: the storage crate tests,
//! the compile check for storage services, and `ci-ok`, the one check that fails
//! unless both succeeded. The repository is public, so these standard runners are
//! free.

use gh_workflow::expr::typed::{always, to_json, whole_needs};
use gh_workflow::{
    Concurrency, Event, Job, Level, MergeGroup, Permissions, PullRequest, Step, Workflow,
    WorkflowDispatch,
};

use crate::workflows::actions::SwatinemRustCache;
use crate::workflows::{runners, steps};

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
        .add_job("storage-tests", storage_tests())
        .add_job("storage-services", storage_services())
        .add_job("ci-ok", ci_ok())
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
            "storage-tests".to_string(),
            "storage-services".to_string(),
        ])
        .cond(always())
        .runs_on(runners::GITHUB_LINUX)
        .timeout_minutes(5u32)
        .add_step(
            Step::new("Require every job to succeed")
                .run(indoc::indoc! {r#"
                    set -euo pipefail
                    jq -r 'to_entries[] | "\(.key): \(.value.result)"' <<<"$NEEDS"
                    jq -e 'all(.[]; .result == "success")' <<<"$NEEDS" >/dev/null
                "#})
                .shell("bash")
                .add_env(("NEEDS", to_json(whole_needs()))),
        )
}
