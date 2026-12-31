//! `atc submit`: POST the solution to `AtCoder` and poll the judge.

mod handoff;
mod judge;
mod preflight;
mod report;

pub(crate) use handoff::PreparedHandoff;
#[cfg(test)]
pub(crate) use preflight::plan_for_fixture;
pub(crate) use preflight::{SubmitPlan, prepare_confirmation};

use report::{report_draft_conflict, report_prepared, report_submitted};

use std::time::{Duration, Instant};

use crate::atcoder;
use crate::error::{AppError, Result};
use crate::http::Client;
use crate::parse::submit::{LanguageOption, PostOutcome, SubmitForm, classify_post_response};
use crate::state::WorkspaceRoot;
use crate::ui::Ui;
use crate::workspace::ProblemRef;
use crate::workspace::scope::{require_root, scope_here, select_problem};

/// Terminal outcome of [`submit_solution`]. The direct POST path
/// yields [`SubmitOutcome::Submitted`]; a form that requires browser
/// authentication yields [`SubmitOutcome::PreparedHandoff`] — the
/// official form was filled and verified in the browser, but nothing
/// was submitted (#874). When the form already holds a *different*
/// draft the outcome is [`SubmitOutcome::DraftConflict`]: the user
/// kept the draft in the browser's in-page confirmation and nothing
/// on the form was changed (#935).
#[derive(Debug)]
pub(crate) enum SubmitOutcome {
    /// Submission `POST`ed and the judge verdict observed.
    Submitted(SubmitReport),
    /// Browser handoff prepared the official form; the user must
    /// complete authentication and click Submit themselves.
    PreparedHandoff(PreparedHandoff),
    /// The official form holds a different draft the user kept at the
    /// in-page confirmation; nothing was sent or changed.
    DraftConflict(DraftConflict),
}

/// Optional authorizations carried into one submit attempt: the
/// TUI-pinned confirmation plan. A draft keep/replace decision is
/// never carried here — it is made by the user inside the official
/// page on the same document and trial (#935 re-audit).
#[derive(Clone, Copy, Default)]
pub(crate) struct SubmitApproval<'a> {
    /// TUI-confirmed plan re-verified before sending.
    pub confirmed: Option<&'a SubmitPlan>,
}

/// What one submit attempt targets: the problem selector, the
/// `--language` form override, and the `--runtime` variant pin
/// (design doc §0.1, §0.4). `runtime` is persisted to
/// `selections.json` only when `problem` names a single explicit
/// problem — bare and scope-default submits only filter (§0.3).
#[derive(Clone, Copy, Default)]
pub(crate) struct SubmitTarget<'a> {
    /// Problem selector (`contest/task`, task id, label, …);
    /// `None` applies the scope default.
    pub problem: Option<&'a str>,
    /// `--language` matched against the official submit form.
    pub language: Option<&'a str>,
    /// `--runtime` variant pin; conflicts with a different `@runtime`
    /// selector suffix are refused.
    pub runtime: Option<crate::workspace::runtime::Runtime>,
}

/// A draft conflict on the official submit form (#935): the user
/// kept the existing browser draft at the in-page confirmation (or
/// let it time out); nothing was sent or changed. Carries the
/// observed draft hash for reporting.
#[derive(Debug)]
pub(crate) struct DraftConflict {
    /// The submitted problem.
    pub problem: ProblemRef,
    /// Official language display name used.
    pub language: String,
    /// SHA-256 of the LF-normalized observed draft the user kept —
    /// identifies the exact draft for the conflict report.
    pub draft_sha256: Option<String>,
}

/// Judge polling cap.
const POLL_TIMEOUT: Duration = Duration::from_secs(600);
/// Final outcome of the direct POST path.
#[derive(Debug)]
pub(crate) struct SubmitReport {
    /// The submitted problem.
    pub problem: ProblemRef,
    /// New submission id on `AtCoder`.
    pub submission_id: String,
    /// Language display name used.
    pub language: String,
    /// Submission route description.
    pub route: String,
    /// Judge verdict code (`AC`, `WJ`, …).
    pub verdict: String,
    /// Variant runtime the plan submitted (design doc §0.4) —
    /// recorded on the results entry so submit history stays
    /// per-variant (design doc §0.5).
    pub runtime: crate::workspace::runtime::Runtime,
    /// Execution time reported by the judge, ms.
    pub exec_ms: Option<u64>,
    /// Submission page URL.
    pub url: String,
    /// Total wall-clock time.
    pub elapsed: Duration,
}

/// Runs `atc submit [problem] [--language PATTERN] [--runtime RUNTIME]`.
///
/// # Errors
///
/// Usage, auth, network, judge, or store failures.
pub fn run(
    problem: Option<&str>,
    language: Option<&str>,
    runtime: Option<crate::workspace::runtime::Runtime>,
    json: bool,
) -> Result<()> {
    let ui = Ui::detect(json);
    let root = require_root()?;
    let scope = scope_here(&root)?;
    let started = Instant::now();
    let spinner = ui.spinner("fetching submit form");
    // A different existing draft is decided by the user inside the
    // official page itself (#935 re-audit): the CLI/TUI only reflects
    // the waiting state and the terminal outcome — it never re-runs
    // the submit core to carry a replace approval.
    let outcome = submit_solution(
        &root,
        &scope,
        SubmitTarget {
            problem,
            language,
            runtime,
        },
        SubmitApproval { confirmed: None },
        &|phase| spinner.set_phase(phase),
        &|note| {
            if !json {
                spinner.println(&ui.dim(note));
            }
        },
    )?;
    spinner.finish();

    match outcome {
        SubmitOutcome::Submitted(report) => {
            report_submitted(ui, json, &report, started.elapsed());
        }
        SubmitOutcome::PreparedHandoff(prepared) => {
            report_prepared(ui, json, &prepared, started.elapsed());
        }
        SubmitOutcome::DraftConflict(conflict) => {
            // Reached when the in-page confirmation kept or timed out
            // the existing draft — nothing on the form was changed.
            report_draft_conflict(ui, json, &conflict);
        }
    }
    Ok(())
}

/// Core submit logic shared by the CLI and the TUI worker.
///
/// `phase` receives progress updates; `note` receives human-readable notices.
///
/// `approval.confirmed` re-verifies a TUI-pinned plan.
///
/// # Errors
///
/// Usage, auth, network, judge, Turnstile, or store failures.
pub(crate) fn submit_solution(
    root: &WorkspaceRoot,
    scope: &crate::workspace::Scope,
    target: SubmitTarget<'_>,
    approval: SubmitApproval<'_>,
    phase: &(dyn Fn(&str) + Sync),
    note: &(dyn Fn(&str) + Sync),
) -> Result<SubmitOutcome> {
    let problem_key = select_problem(scope, target.problem)
        .ok()
        .map(|p| p.problem.key());
    // Best-effort: make `.atc/` run state reachable to the paired
    // extension while this command runs — in the shared core so CLI
    // and TUI submits (including Turnstile-free ones) hold the same
    // contract. Never fatal.
    crate::bridge::ensure_state(root);
    let writer = crate::activity::ActivityWriter::begin(root, "submit", problem_key.as_deref());
    let result = submit_solution_inner(
        root,
        scope,
        target,
        approval,
        &|text| {
            writer.phase(text);
            phase(text);
        },
        &|text| {
            writer.notice(text);
            note(text);
        },
    );
    match &result {
        Ok(SubmitOutcome::Submitted(report)) => {
            if let Err(err) = crate::activity::record_submit(root, &report.problem, report) {
                // Route through `note`, never stderr: TUI workers
                // share this core and a raw `eprintln!` would corrupt
                // the alternate-screen display (design §8.6).
                note(&format!("warning: could not record submit result: {err}"));
            }
        }
        // A prepared handoff or draft conflict is not a submission:
        // there is no verdict to record — the activity log already
        // carries the phase/notice trail from the worker.
        Ok(SubmitOutcome::PreparedHandoff(_) | SubmitOutcome::DraftConflict(_)) | Err(_) => {}
    }
    if let Err(err) = &result {
        writer.set_error(&err.to_string());
    }
    writer.finish();
    result
}

/// Resolves the submit target to a verified [`SubmitPlan`] plus the
/// fetched official form. The selected problem's variant resolves
/// before anything is fetched: an ambiguous or unavailable variant
/// fails the submit with its candidates — atc never guesses which
/// source to send (design doc §0.1 rule 4, §0.4). `--runtime` pins
/// the variant for this submission; an explicitly named problem
/// records the choice in `selections.json` while the scope-default
/// form only filters (§0.3).
fn verified_plan(
    root: &WorkspaceRoot,
    scope: &crate::workspace::Scope,
    target: SubmitTarget<'_>,
    confirmed: Option<&SubmitPlan>,
    phase: &(dyn Fn(&str) + Sync),
) -> Result<(SubmitPlan, SubmitForm)> {
    let mut selected = select_problem(scope, target.problem).map_err(not_sent)?;
    if let Some(flag) = target.runtime {
        crate::workspace::scope::restrict_runtime(std::slice::from_mut(&mut selected), flag)
            .map_err(not_sent)?;
    }
    // An explicitly named problem records its variant choice —
    // `@<runtime>` in the selector or `--runtime` — while the
    // scope-default form only filters (§0.1 rule 1, §0.3).
    if target.problem.is_some() {
        crate::workspace::scope::persist_selection(root, &selected).map_err(not_sent)?;
    }
    let runtime = selected
        .request
        .resolve(root, &selected.problem)
        .map_err(not_sent)?;
    let problem = selected.problem;
    let config = crate::config::load_config(root);
    let requested = config.submit_language(target.language, runtime);
    atcoder::validate_request(requested, runtime).map_err(not_sent)?;
    let source = preflight::read_source(&problem, runtime)?;
    if let Some(confirmed) = confirmed {
        confirmed.check_source(&problem, &source)?;
    }
    let client = Client::new(root.clone());
    phase("fetching submit form");
    let form = preflight::fetch_form(&client, &problem, runtime)?;
    let plan = preflight::plan_for_form(
        root,
        problem,
        runtime,
        source,
        requested,
        &form,
        config.submit_require_pass,
    )?;
    if let Some(confirmed) = confirmed {
        confirmed.check_language(&plan.language)?;
    }
    Ok((plan, form))
}

/// Untracked submit body; see [`submit_solution`].
fn submit_solution_inner(
    root: &WorkspaceRoot,
    scope: &crate::workspace::Scope,
    target: SubmitTarget<'_>,
    approval: SubmitApproval<'_>,
    phase: &(dyn Fn(&str) + Sync),
    note: &(dyn Fn(&str) + Sync),
) -> Result<SubmitOutcome> {
    let confirmed = approval.confirmed;
    let started = Instant::now();
    let (plan, form) = verified_plan(root, scope, target, confirmed, phase)?;
    let client = Client::new(root.clone());
    let problem = &plan.problem;
    let runtime = plan.runtime;
    note(&plan.description());
    if form.requires_browser {
        // Turnstile boundary (#874): never POST, never stop at manual
        // instructions — hand the verified plan to the paired browser
        // extension, which fills the official form for the user to
        // authenticate and submit themselves.
        phase("official form requires browser authentication");
        match handoff::run(root, &plan, &client, phase, note)? {
            handoff::HandoffResult::Prepared(prepared) => {
                return Ok(SubmitOutcome::PreparedHandoff(*prepared));
            }
            handoff::HandoffResult::DraftConflict { draft_sha256 } => {
                return Ok(SubmitOutcome::DraftConflict(DraftConflict {
                    problem: plan.problem.clone(),
                    language: plan.language.name.clone(),
                    draft_sha256,
                }));
            }
        }
    }
    require_direct_form(problem, &form, Some(&plan.language), runtime)?;
    let route = "atc CLI direct POST".to_owned();
    crate::activity::publish_route(&route);

    // Serialize baseline → POST → id discovery per (contest, task,
    // runtime) variant so a concurrent CLI/TUI submit for the same
    // variant cannot interleave and make either submission
    // unprovable (#768, design doc §0.4). The baseline is taken
    // inside the lock, immediately before the POST.
    let submit_lock = crate::state::lock_submit(root, problem.contest(), problem.task(), runtime)
        .map_err(not_sent)?;
    phase("fetching submissions baseline");
    // The baseline is required: without it `discover_submission`
    // cannot prove which row is ours, so abort *before* the POST
    // rather than create an untracked submission.
    let before = judge::snapshot_submissions(&client, problem.contest()).map_err(not_sent)?;

    if plan.warn_on_test {
        let current = plan.current_test_status(root);
        if !current.passed() {
            if confirmed.is_some_and(|confirmed| confirmed.test.passed()) {
                return Err(not_sent(AppError::usage(format!(
                    "local test status changed ({}); reopen submit to review it",
                    current.text()
                ))));
            }
            note(&format!(
                "warning: {} (submit_require_pass)",
                current.text()
            ));
        }
    }
    phase("posting submission");
    let endpoint = format!("https://atcoder.jp/contests/{}/submit", problem.contest());
    post_plan(&client, &endpoint, &plan, form.csrf_token)?;
    phase("locating submission");
    let submission_id = judge::discover_submission(
        &client,
        problem,
        &before,
        &plan.language.name,
        plan.source_len(),
    )
    .map_err(|err| outcome_unknown(problem, &err.to_string()))?;
    // The id is proven; publish it so the activity record (and the
    // `/state` projection) can bind the official verdict exactly.
    crate::activity::publish_submission_id(&submission_id);
    // The id is proven; verdict polling is unambiguous and may take
    // minutes, so the per-task lock is released first.
    drop(submit_lock);
    let (verdict, exec_ms) =
        judge::poll_verdict(&client, problem.contest(), &submission_id, phase).map_err(|err| {
            AppError::env(format!("submission {submission_id} sent; verdict unavailable ({err}); check your submissions"))
                .with_browser_url(judge::submissions_url(problem.contest()))
        })?;
    let url = format!(
        "https://atcoder.jp/contests/{}/submissions/{}",
        problem.contest(),
        submission_id
    );

    Ok(SubmitOutcome::Submitted(SubmitReport {
        problem: plan.problem,
        submission_id,
        language: plan.language.name,
        route,
        verdict,
        runtime: plan.runtime,
        exec_ms,
        url,
        elapsed: started.elapsed(),
    }))
}

fn not_sent(err: AppError) -> AppError {
    err.context("not sent")
}

fn manual_recovery(
    problem: &ProblemRef,
    reason: AppError,
    verified_language: Option<&LanguageOption>,
    runtime: crate::workspace::runtime::Runtime,
) -> AppError {
    let language = verified_language.map_or_else(
        || runtime.label().to_owned(),
        |language| format!("{} (ID {})", language.name, language.id),
    );
    AppError::usage(format!(
        "not sent: {reason}\nOpen the official form for {}. Complete authentication, select {language} (browser selection unverified), then paste and verify the contents of {} before clicking Submit yourself.",
        problem.key(),
        // The plan's variant source when known; the caller passes
        // the runtime-resolved path through `source_path_for`.
        problem
            .source_path_for(runtime)
            .display(),
    ))
    .with_browser_url(problem.url().to_owned())
}

fn require_direct_form(
    problem: &ProblemRef,
    form: &SubmitForm,
    language: Option<&LanguageOption>,
    runtime: crate::workspace::runtime::Runtime,
) -> Result<()> {
    if form.requires_browser {
        return Err(manual_recovery(
            problem,
            AppError::usage("the official form requires browser authentication (Turnstile)"),
            language,
            runtime,
        ));
    }
    Ok(())
}

fn outcome_unknown(problem: &ProblemRef, reason: &str) -> AppError {
    AppError::env(format!(
        "submit outcome unknown ({reason}); check your submissions before retrying"
    ))
    .with_browser_url(judge::submissions_url(problem.contest()))
}

fn post_plan(client: &Client, endpoint: &str, plan: &SubmitPlan, csrf: String) -> Result<()> {
    plan.verify_source()?;
    post_once(client, endpoint, &plan.problem, &plan.fields(csrf))
}

fn post_once(
    client: &Client,
    endpoint: &str,
    problem: &ProblemRef,
    fields: &[(String, String)],
) -> Result<()> {
    let response = client
        .post_form(endpoint, fields)
        .map_err(|_| outcome_unknown(problem, "no classifiable POST response"))?;
    match classify_post_response(&response, problem.contest()) {
        PostOutcome::Accepted { .. } => Ok(()),
        PostOutcome::Rejected { reason } => Err(AppError::usage(format!(
            "AtCoder rejected the submission for {}: {reason}",
            problem.task()
        ))),
        PostOutcome::Unknown { reason } => Err(outcome_unknown(problem, &reason)),
    }
}

#[cfg(test)]
mod tests;
