//! Non-blocking job runner for in-TUI operations.
//!
//! Every job calls the same `commands::*` cores as the CLI on a named
//! `std::thread`; `set_op_source("tui")` marks the resulting
//! `.atc/activities/<pid>-<seq>.json` records so the dashboard can
//! distinguish TUI-spawned work. Progress/results flow back through
//! the shared `.atc/` files — no duplicated business logic, no
//! channels for job state. Completion toasts arrive via `UiMsg`.

use std::sync::Arc;
use std::sync::mpsc::Sender;
use std::thread;

use crate::commands;
use crate::commands::submit::SubmitPlan;
use crate::state::WorkspaceRoot;
use crate::tui::state::ToastKind;

mod jobs;
mod submit;

/// UI-bound message from a finished (or failed) worker job.
#[derive(Debug)]
pub enum UiMsg {
    /// Toast to display (auto-dismiss per kind).
    Toast {
        /// Severity.
        kind: ToastKind,
        /// Message text.
        text: String,
    },
    /// Submission stopped or needs an official-page check.
    SubmitFailed(crate::error::AppError),
    /// Browser handoff prepared the official form — not sent; the
    /// user completes authentication and submits in the browser.
    SubmitHandoff {
        /// Human-readable explanation and next step.
        message: String,
        /// Pairing URL the user may open (TTL-bound, loopback-only).
        browser_url: Option<String>,
    },
    /// The official form kept a different draft at the in-page
    /// confirmation: nothing was sent or changed (#935).
    SubmitDraftConflict {
        /// Human-readable explanation and next step.
        message: String,
    },
    /// Result of checking the official form before TUI confirmation.
    SubmitPrepared {
        /// Opening action tied to this result.
        request: u64,
        /// Verified plan or recovery instructions.
        outcome: crate::error::Result<Arc<SubmitPlan>>,
    },
    /// `atc doctor` rows for the diagnostics modal.
    DoctorDone(Vec<commands::doctor::Check>),
    RustUpdateDone {
        request: u64,
        contest: String,
        result: Result<crate::rust_env::update::Report, String>,
    },
    /// A test or prepare job released its slot in the save scheduler.
    CargoDone,
}

/// A unit of work the UI thread hands to a worker.
#[derive(Clone, Debug)]
pub enum Job {
    /// `atc test [problem]` (None = all joined). `problem` is a
    /// selector string — the official task id is used for
    /// dashboard-spawned jobs since it is unique workspace-wide.
    Test {
        /// Problem selector.
        problem: Option<String>,
        /// Variant pin for save-triggered jobs: tests exactly this
        /// runtime's source *without* persisting a selection — the
        /// saved file chooses the target, not the user's recorded
        /// variant (design doc §0.6). `None` for manual `t`.
        runtime: Option<crate::workspace::runtime::Runtime>,
    },
    /// Explicit preparation or a silent save-triggered prebuild.
    Prepare {
        /// Problem selector, if scoped to a joined contest or solution.
        problem: Option<String>,
        /// Prepare dependencies without running a solution build.
        dependencies_only: bool,
        /// Background prebuilds do not interrupt the editor workflow.
        quiet: bool,
        /// Ephemeral variant pin, same contract as [`Job::Test`].
        runtime: Option<crate::workspace::runtime::Runtime>,
    },
    /// Fetch submit details before the POST path.
    PrepareSubmit {
        /// Pinned problem selection.
        problem: Box<crate::workspace::ProblemRef>,
        /// Requested official Rust option.
        language: String,
        /// Opening action tied to this result.
        request: u64,
    },
    /// Execute the exact TUI-confirmed submission.
    Submit(Arc<SubmitPlan>),
    /// `atc join <target> [--language <runtime>]`.
    Join {
        /// Contest id, problem reference, or problem URL.
        target: String,
        /// Explicit fetch runtime (`join --language`); `None` uses
        /// the workspace default and never records a selection.
        language: Option<crate::workspace::runtime::Runtime>,
    },
    /// `atc get [problem]` (refresh cases).
    Get {
        /// Problem selector.
        problem: Option<String>,
    },
    /// `atc login` (bridge pairing + Turnstile).
    Login,
    /// `atc logout`.
    Logout,
    /// `atc doctor` diagnostics.
    Doctor,
    /// Revalidate the official Rust environment.
    SyncRust,
    /// Inspect the generated Rust files, or apply an inspected plan.
    RustUpdate {
        request: u64,
        contest: String,
        plan: Option<String>,
    },
    /// Refresh `.atc/cache/contests.json` from atcoder.jp (silent).
    FetchContests,
    /// Refresh `.atc/cache/diffs.json` from kenkoooo (silent).
    FetchDiffs,
    /// Refresh `.atc/cache/history_<handle>.json` (silent).
    FetchHistory {
        /// `AtCoder` handle to fetch.
        handle: String,
    },
    /// Refresh `.atc/cache/submissions_<handle>.json` (silent).
    FetchSubmissions {
        /// `AtCoder` handle to fetch.
        handle: String,
    },
    /// Resolve the account handle for a session that lacks one
    /// (cookie imported without `/settings` parse). Silent.
    ResolveHandle,
}

impl Job {
    /// Short label for toasts.
    #[must_use]
    pub fn label(&self) -> String {
        match self {
            Self::Test { problem, .. } => {
                format!("test {}", problem.as_deref().unwrap_or("all"))
            }
            Self::Prepare {
                dependencies_only: true,
                ..
            } => "prepare dependencies".to_owned(),
            Self::Prepare { problem, .. } => {
                format!("prepare {}", problem.as_deref().unwrap_or("solution"))
            }
            Self::PrepareSubmit { problem, .. } => format!("check {}", problem.key()),
            Self::Submit(plan) => format!("submit {}", plan.problem.key()),
            Self::Join { target, language } => match language {
                Some(runtime) => format!("join {target} --language {}", runtime.as_str()),
                None => format!("join {target}"),
            },
            Self::Get { problem } => {
                format!("get {}", problem.as_deref().unwrap_or("all"))
            }
            Self::Login => "login".to_owned(),
            Self::Logout => "logout".to_owned(),
            Self::Doctor => "doctor".to_owned(),
            Self::SyncRust => "sync Rust environment".to_owned(),
            Self::RustUpdate { contest, .. } => format!("update Rust environment for {contest}"),
            Self::FetchContests => "fetch contests".to_owned(),
            Self::FetchDiffs => "fetch diffs".to_owned(),
            Self::FetchHistory { handle } => format!("fetch history {handle}"),
            Self::FetchSubmissions { handle } => format!("fetch submissions {handle}"),
            Self::ResolveHandle => "resolve account".to_owned(),
        }
    }

    /// Cache fetches degrade silently: no success/failure toasts.
    #[must_use]
    pub fn silent(&self) -> bool {
        matches!(
            self,
            Self::PrepareSubmit { .. }
                | Self::Prepare { quiet: true, .. }
                | Self::FetchContests
                | Self::FetchDiffs
                | Self::FetchHistory { .. }
                | Self::FetchSubmissions { .. }
                | Self::ResolveHandle
        )
    }

    pub(crate) fn builds(&self) -> bool {
        matches!(self, Self::Test { .. } | Self::Prepare { .. })
    }
}

/// Spawns `job` on a named worker thread. Completion/failure is
/// reported through `tx` as a toast; job progress lands in
/// `.atc/activities/` via the shared command cores.
pub fn spawn(project: WorkspaceRoot, job: Job, tx: Sender<UiMsg>) {
    let label = job.label();
    thread::Builder::new()
        .name(format!("atc-tui-{label}"))
        .spawn(move || {
            crate::activity::set_op_source("tui");
            let silent = job.silent();
            let outcome = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                jobs::run_job(&project, &job, &tx)
            }));
            if job.builds() {
                send(&tx, UiMsg::CargoDone);
            }
            match outcome {
                // Silent jobs (cache fetches) report nothing at all.
                _ if silent => {}
                // Submit jobs report their own outcome inside run_job.
                Ok(Ok(()))
                    if job.builds() || matches!(job, Job::RustUpdate { .. } | Job::Submit(_)) => {}
                Ok(Ok(())) => send(
                    &tx,
                    UiMsg::Toast {
                        kind: ToastKind::Success,
                        text: format!("{label} finished"),
                    },
                ),
                Ok(Err(err)) if matches!(job, Job::Submit(_)) => {
                    send(&tx, UiMsg::SubmitFailed(err));
                }
                Ok(Err(err)) => send(
                    &tx,
                    UiMsg::Toast {
                        kind: ToastKind::Error,
                        text: format!("{label} failed: {err}"),
                    },
                ),
                Err(_) => send(
                    &tx,
                    UiMsg::Toast {
                        kind: ToastKind::Error,
                        text: format!("{label} panicked"),
                    },
                ),
            }
        })
        .expect("spawn tui worker");
}

fn send(tx: &Sender<UiMsg>, msg: UiMsg) {
    let _ = tx.send(msg);
}

/// Routes command-core notices and warnings to the UI.
fn forward_note(tx: &Sender<UiMsg>, note: &str) {
    if note.contains("http") || note.starts_with("warning") {
        send(
            tx,
            UiMsg::Toast {
                kind: if note.starts_with("warning") {
                    ToastKind::Warn
                } else {
                    ToastKind::Info
                },
                text: note.to_owned(),
            },
        );
    }
}
