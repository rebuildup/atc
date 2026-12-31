//! `atc test`: build each selected solution and run its sample cases.

pub(crate) mod build;
pub(crate) mod cases;
pub(crate) mod diff;
pub(crate) mod engine;
mod launch;
mod preparation_cache;
pub(crate) mod prepare;
pub(crate) mod report;
mod run;

use std::fs;
use std::time::{Duration, Instant};

use crate::error::{AppError, Result};
use crate::state::WorkspaceRoot;
use crate::ui::Ui;
use crate::workspace::ProblemRef;
use crate::workspace::runtime::Runtime;
use crate::workspace::scope::{SelectedProblem, require_root, scope_here, select_problems};

use engine::{CaseReport, DependencyBuild, Execution, Progress, TestTiming, execute};

/// Aggregated result of [`run_tests`].
#[derive(Debug)]
pub(crate) struct TestReport {
    /// `true` when every case passed.
    pub all_pass: bool,
    /// Timeout after applying the workspace multiplier.
    pub timeout: Duration,
    /// Per-case results in job order.
    pub cases: Vec<CaseReport>,
    /// Joined problems skipped before any case ran (untestable
    /// scaffold, case-collection failure); empty for single-target
    /// runs, which error instead.
    pub skipped: Vec<SkippedTarget>,
    /// Wall-clock build, execution and total times.
    pub timing: TestTiming,
    pub dependencies: Vec<DependencyBuild>,
}

/// `(targets, skipped)` pair returned by [`select_targets`].
type TargetSelection = (Vec<TestTarget>, Vec<SkippedTarget>);

/// A problem plus the variant [`Runtime`] resolved for this run
/// (design doc §0.1): the engine builds/runs exactly this variant —
/// `src/<label>.rs` under Cargo for `rust`, `src/<label>.py` under
/// the matching interpreter for the Python family.
#[derive(Clone)]
pub(super) struct TestTarget {
    /// The problem under test.
    pub problem: ProblemRef,
    /// The resolved answer variant.
    pub runtime: Runtime,
}

impl TestTarget {
    /// Builds a target from a scope selection, resolving the variant
    /// through the §0.1 priority (explicit request → selections.json
    /// → single-family default).
    fn resolve(root: &WorkspaceRoot, selected: &SelectedProblem) -> Result<Self> {
        let runtime = selected.request.resolve(root, &selected.problem)?;
        Ok(Self {
            problem: selected.problem.clone(),
            runtime,
        })
    }
}

/// A problem `atc test` did not run, with the reason.
#[derive(Debug)]
pub(crate) struct SkippedTarget {
    /// The skipped problem.
    pub problem: ProblemRef,
    /// Why it was skipped.
    pub reason: String,
}

/// Selector and options for one [`run_tests`] invocation: the
/// problem selector, optional single case, per-case timeout, and
/// the `--runtime` variant pin (design doc §0.3).
#[derive(Clone, Copy, Default)]
pub(crate) struct TestRequest<'a> {
    /// Problem selector; `None` = scope default.
    pub problem: Option<&'a str>,
    /// Run only this 1-based case index.
    pub case: Option<usize>,
    /// Per-case timeout before the workspace scale factor.
    pub timeout: Duration,
    /// `--runtime` variant pin; persisted to `selections.json` only
    /// for a single explicitly named problem.
    pub runtime: Option<Runtime>,
    /// `true` suppresses the single-problem `selections.json` write:
    /// save-triggered TUI jobs pin the variant that owns the saved
    /// source without rewriting the user's recorded choice (design
    /// doc §0.6). CLI invocations always leave this `false`.
    pub ephemeral_selection: bool,
}

pub(crate) struct TestEvents<'a> {
    pub phase: &'a (dyn Fn(&str) + Sync),
    pub note: &'a dyn Fn(&str),
    pub finished_target: &'a dyn Fn(&[CaseReport]),
}

/// Runs `atc test [problem] [--case N] [--timeout SECS]`.
///
/// # Errors
///
/// Build failures, missing files, I/O failures, or failing cases.
pub fn run(
    problem: Option<&str>,
    case: Option<usize>,
    timeout: u64,
    verbose: bool,
    json: bool,
    runtime: Option<Runtime>,
) -> Result<()> {
    let ui = Ui::detect(json);
    let root = require_root()?;
    let scope = scope_here(&root)?;
    let spinner = ui.spinner("building");
    let report = run_tests(
        &root,
        &scope,
        &TestRequest {
            problem,
            case,
            timeout: Duration::from_secs(timeout),
            runtime,
            ephemeral_selection: false,
        },
        &TestEvents {
            phase: &|phase| spinner.set_phase(phase),
            note: &|note| spinner.println(note),
            finished_target: &|cases| {
                if !json {
                    report::print_rows(ui, cases, &spinner);
                }
            },
        },
    )?;
    spinner.finish();

    report::render(ui, &report, verbose || case.is_some(), report.timeout, json);
    if !report.all_pass {
        return Err(AppError::usage("some cases failed"));
    }
    Ok(())
}

/// Read-only case inspection using the same target and case ordering as tests.
pub fn list(
    problem: Option<&str>,
    case: Option<usize>,
    json: bool,
    runtime: Option<Runtime>,
) -> Result<()> {
    let root = require_root()?;
    let scope = scope_here(&root)?;
    // `--list` inspects cases, which are variant-independent, but
    // the target list still resolves each variant so an ambiguous
    // problem reports the same reason `atc test` would.
    let mut selected = select_problems(&scope, problem)?;
    if let Some(runtime) = runtime {
        crate::workspace::scope::restrict_runtime(&mut selected, runtime)?;
    }
    let mut targets = Vec::new();
    let mut skipped = Vec::new();
    for selected in selected {
        match TestTarget::resolve(&scope.root, &selected) {
            Ok(target) => targets.push(target),
            Err(err) => skipped.push(SkippedTarget {
                problem: selected.problem,
                reason: err.to_string(),
            }),
        }
    }
    let multi = targets.len() > 1;
    let (sets, mut case_skipped) = cases::collect_all_cases(&targets, case, multi, &|_| {})?;
    skipped.append(&mut case_skipped);
    if sets.is_empty() {
        return Err(AppError::usage(untestable_summary(&skipped)));
    }
    report::list(&sets, &skipped, case, json)
}

/// Core test logic shared by the CLI and the TUI worker: resolves the
/// target problems, builds, runs cases in parallel, evaluates.
/// `problem` is a scope selector (`None` = scope default); `phase`
/// receives progress text and may be called from scoped worker
/// threads. `note` receives human-readable notices (result-recording
/// warnings); it must never write to the terminal directly because
/// TUI workers share this core (design §8.6). Progress is persisted
/// to `.atc/activities/` and finished reports to
/// `.atc/results/<contest>/<task>.json` so the resident TUI can follow
/// along.
///
/// # Errors
///
/// Unknown/ambiguous selector, build/I/O failures.
pub(crate) fn run_tests(
    root: &WorkspaceRoot,
    scope: &crate::workspace::Scope,
    request: &TestRequest<'_>,
    events: &TestEvents<'_>,
) -> Result<TestReport> {
    let started = Instant::now();
    // Resolve the selector once for the activity record: single
    // target only, keyed by the collision-free `contest/task`.
    let problem_key = match select_problems(scope, request.problem) {
        Ok(targets) if targets.len() == 1 => Some(targets[0].problem.key()),
        _ => None,
    };
    // Best-effort: make `.atc/` run state reachable to the paired
    // extension while this command runs; never fatal.
    crate::bridge::ensure_state(root);
    let writer = crate::activity::ActivityWriter::begin(root, "test", problem_key.as_deref());
    let result = run_tests_inner(
        root,
        scope,
        request,
        started,
        &TestEvents {
            phase: &|text| {
                writer.phase(text);
                (events.phase)(text);
            },
            note: events.note,
            finished_target: events.finished_target,
        },
    );
    if let Err(err) = &result {
        writer.set_error(&err.to_string());
    }
    writer.finish();
    result
}

/// Untracked test body; see [`run_tests`].
fn run_tests_inner(
    root: &WorkspaceRoot,
    scope: &crate::workspace::Scope,
    request: &TestRequest<'_>,
    started: Instant,
    events: &TestEvents<'_>,
) -> Result<TestReport> {
    let (targets, mut skipped) = select_targets(scope, request, events.phase)?;
    if targets.is_empty() {
        return Err(AppError::usage(if select_problems(scope, None).is_err() {
            "no joined problems; run `atc join <contest-or-task>` first".to_owned()
        } else {
            untestable_summary(&skipped)
        }));
    }
    let config = crate::config::load_config(root);
    let scaled = request
        .timeout
        .mul_f64(config.timeout_scale.clamp(0.1, 100.0));
    // Only the target about to build is tracked. Slow unrelated targets
    // cannot hold up the first verdict or overwrite a completed attempt.
    let active = std::cell::RefCell::new(None);
    let record = |cases: &[CaseReport], attempt| {
        if let Err(err) = crate::activity::record_test(root, cases, &[attempt]) {
            (events.note)(&format!("warning: could not record test results: {err}"));
        }
    };
    let result = execute(
        root,
        targets,
        request.case,
        scaled,
        config.test_parallelism,
        crate::config::cargo_profile(&config.build_profile),
        &Progress {
            started,
            phase: events.phase,
            note: events.note,
            original_timeout: request.timeout,
            started_target: &|target, pairs, env| {
                active.replace(Some(crate::activity::results::TestAttempt::begin_cases(
                    &target.problem,
                    target.runtime,
                    request.case,
                    pairs,
                    env,
                )));
            },
            finished_target: &|cases| {
                (events.finished_target)(cases);
                if let Some(attempt) = active.take() {
                    record(cases, attempt);
                }
            },
        },
    );
    // A single-target build error and any case I/O error exit before
    // finished_target. Record that attempt so an old PASS cannot survive.
    if let Some(attempt) = active.take() {
        record(&[], attempt);
    }
    let Execution {
        cases,
        skipped: exec_skipped,
        timing,
        dependencies,
    } = result?;
    skipped.extend(exec_skipped);
    if cases.is_empty() {
        return Err(AppError::usage(match request.case {
            Some(n) => format!("no joined problem has case {n}"),
            None => untestable_summary(&skipped),
        }));
    }
    let all_pass = cases.iter().all(|c| c.pass);
    Ok(TestReport {
        all_pass,
        timeout: scaled,
        cases,
        skipped,
        timing,
        dependencies,
    })
}

/// Resolves which joined problems `atc test` runs and which variant
/// of each (design doc §0.1, §0.3). An explicit selector must match
/// *and* resolve a variant — an `@<runtime>` that names a missing
/// source, or an ambiguous problem, fails listing the candidates.
/// The scope-default form skips problems that cannot be tested
/// locally — no usable variant source, zero `.in` inputs, or an
/// ambiguous variant set (e.g. AHC/statement-only tasks) — instead
/// of aborting the whole run, and reports the skips through
/// `phase`.
fn select_targets(
    scope: &crate::workspace::Scope,
    request: &TestRequest<'_>,
    phase: &(dyn Fn(&str) + Sync),
) -> Result<TargetSelection> {
    let mut selected = select_problems(scope, request.problem)?;
    // `--runtime` pins every selected problem to that variant
    // (design doc §0.3): a single explicitly named problem records
    // the choice in `selections.json`, while bare/multi runs only
    // filter — saved selections are never bulk-rewritten.
    if let Some(runtime) = request.runtime {
        crate::workspace::scope::restrict_runtime(&mut selected, runtime)?;
    }
    // A single explicitly named problem records its variant choice
    // (`@<runtime>` or `--runtime`) in `selections.json`; bare and
    // multi runs only filter (design doc §0.1 rule 1, §0.3).
    if request.problem.is_some() && selected.len() == 1 && !request.ephemeral_selection {
        crate::workspace::scope::persist_selection(&scope.root, &selected[0])?;
    }
    if request.problem.is_some() {
        return selected
            .iter()
            .map(|item| TestTarget::resolve(&scope.root, item))
            .collect::<Result<Vec<_>>>()
            .map(|targets| (targets, Vec::new()));
    }
    let mut usable = Vec::new();
    let mut skipped = Vec::new();
    for item in selected {
        let target = match TestTarget::resolve(&scope.root, &item) {
            Ok(target) => target,
            Err(err) => {
                skipped.push(SkippedTarget {
                    problem: item.problem,
                    reason: err.to_string(),
                });
                continue;
            }
        };
        match untestable_reason(&target.problem, target.runtime) {
            Some(reason) => skipped.push(SkippedTarget {
                problem: target.problem,
                reason,
            }),
            None => usable.push(target),
        }
    }
    if !skipped.is_empty() {
        phase(&format!(
            "skipping {}",
            skipped
                .iter()
                .map(|s| format!("{} ({})", s.problem.display(), s.reason))
                .collect::<Vec<_>>()
                .join(", ")
        ));
    }
    Ok((usable, skipped))
}

/// Why `target` cannot run under `atc test`, or `None` when it can:
/// the variant's `src/<label>.<ext>` and at least one `.in` input
/// are the minimum a local run needs. Reasons name the actual gap so
/// bare `atc test` does not misreport a missing scaffold as missing
/// test cases.
fn untestable_reason(problem: &ProblemRef, runtime: Runtime) -> Option<String> {
    // A linked package/metadata/source/case entry is untestable —
    // the explicit-selector path fails hard in `build_problem`,
    // while scope defaults skip it like any other untestable
    // problem (design doc §5.6).
    if problem.verify_files().is_err() {
        return Some("linked file in problem package".to_owned());
    }
    let source = problem.source_path_for(runtime);
    if !source.is_file() {
        return Some(format!(
            "missing {}",
            source
                .strip_prefix(&problem.package)
                .unwrap_or(&source)
                .display()
        ));
    }
    let has_inputs = fs::read_dir(problem.cases_dir()).is_ok_and(|entries| {
        entries.flatten().any(|e| {
            e.path().is_file()
                && e.file_name()
                    .to_str()
                    .is_some_and(|n| n.to_ascii_lowercase().ends_with(".in"))
        })
    });
    if !has_inputs {
        return Some("no sample inputs".to_owned());
    }
    None
}

/// Terminal error when every joined problem was skipped, listing
/// each problem's concrete reason.
fn untestable_summary(skipped: &[SkippedTarget]) -> String {
    if skipped.is_empty() {
        return "no joined problem has local test cases".to_owned();
    }
    let detail = skipped
        .iter()
        .map(|s| format!("{}: {}", s.problem.display(), s.reason))
        .collect::<Vec<_>>()
        .join("; ");
    format!("no joined problem is testable ({detail})")
}
