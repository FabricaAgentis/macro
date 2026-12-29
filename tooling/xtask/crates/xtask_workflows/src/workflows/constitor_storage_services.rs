//! Constitor compile check for storage services on standard GitHub-hosted Linux runners.
//! The repository is public, so these standard runners are free.

use gh_workflow::{
    Concurrency, Event, Job, Level, Permissions, PullRequest, Step, Workflow, WorkflowDispatch,
};

use crate::workflows::actions::SwatinemRustCache;
use crate::workflows::{runners, steps};

/// Build the workflow.
pub fn constitor_storage_services() -> Workflow {
    Workflow::new("Constitor storage service checks")
        .permissions(Permissions {
            contents: Some(Level::Read),
            ..Default::default()
        })
        .on(Event::default()
            .pull_request(PullRequest::default().add_branch("constitor"))
            .workflow_dispatch(WorkflowDispatch::default()))
        .concurrency(
            Concurrency::new("constitor-storage-services-${{ github.ref }}").cancel_in_progress(true),
        )
        .add_job(
            "storage-services",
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
                ),
        )
}
