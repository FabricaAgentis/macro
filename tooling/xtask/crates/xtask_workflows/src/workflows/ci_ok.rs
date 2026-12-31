//! `ci-ok` for pull requests into `main`: the check name branch protection asks
//! for. It verifies nothing yet. `PR CI` stays the gate that runs the real checks
//! on `main`.

use gh_workflow::{Event, Job, Level, MergeGroup, Permissions, PullRequest, Step, Workflow};

use crate::workflows::runners;

/// Build the workflow.
pub fn ci_ok() -> Workflow {
    Workflow::new("ci-ok")
        .permissions(Permissions {
            contents: Some(Level::Read),
            ..Default::default()
        })
        .on(Event::default()
            .merge_group(MergeGroup::default())
            .pull_request(PullRequest::default().add_branch("main")))
        .add_job("ci-ok", report_job())
}

fn report_job() -> Job {
    Job::default()
        .name("ci-ok")
        .runs_on(runners::GITHUB_LINUX)
        .timeout_minutes(5u32)
        .add_step(
            Step::new("Report that nothing is verified yet")
                .run("echo '::notice::ci-ok runs no checks on main yet.'")
                .shell("bash"),
        )
}
