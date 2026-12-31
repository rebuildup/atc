//! Read-only state projection served by the loopback bridge.
//!
//! `.atc/activities/` and `.atc/results/` stay the single source of
//! truth; this module is a *whitelist* view for the MV3 extension —
//! it never writes state and never forwards fields that could carry
//! credentials, local absolute paths, source, or raw stdout
//! (`CaseResult::{cmd,expected,actual,stderr}` are dropped).
//!
//! Free-text fields (`phase`/`notice`/`error`/`route`) are *not*
//! projected at all: activity notices legitimately carry the login
//! pairing URL (service token) and error strings can embed arbitrary
//! command output. Consumers receive typed, length-bounded values
//! only — a coarse `stage` classifier, structured `progress`,
//! `route_kind`/`kind`/`source` enums validated against known tokens,
//! and `failed`/`live` booleans. String fields that remain (`language`,
//! `url`, ids) are charset- or prefix-validated and length-capped.
//!
//! The projection is bounded (activity/problem/case/submit caps,
//! directory-scan and file-size caps, symlink/boundary checks) so the
//! response stays small, the read is cheap enough to run per request,
//! and a hostile or corrupt `.atc/` cannot amplify into an unbounded
//! response.
//!
//! Identity contract (design doc §state-sync): `project.id` is an
//! opaque FNV-1a hash of the canonical workspace root — stable across
//! runs, useless for locating the directory. Consumers must match
//! `problem` (`contest/task`) and contest/task ids against the page
//! they are on; anything that cannot be matched confidently is
//! `unknown`, never guessed.

use std::collections::BTreeMap;
use std::fs;

use serde_json::{Value, json};

use crate::activity::results::{ProblemResults, TestResultFile, TestStatus};
use crate::activity::{activity_live, now_ms, read_activities};
use crate::state::WorkspaceRoot;
use crate::workspace::ProblemRef;
use crate::workspace::runtime::Runtime;
use crate::workspace::variant::VariantRequest;

/// Newest activity records included in one response.
const MAX_ACTIVITIES: usize = 32;
/// Problems included, newest `updated_at_ms` first.
const MAX_PROBLEMS: usize = 64;
/// Cases per problem included (a test file is already small; this is
/// a hard bound against pathological case dirs).
const MAX_CASES: usize = 100;
/// Submit history entries per problem (oldest-first file, newest kept).
const MAX_SUBMITS: usize = 20;
/// Directory entries scanned per `.atc` subtree — a hard bound on
/// enumeration work regardless of directory size.
const MAX_DIR_SCANNED: usize = 4096;
/// Largest single state file read into the projection. Sized so a
/// legitimate large `atc test` result (hundreds of KiB of captured
/// output per case) still projects; only truly pathological files
/// are skipped — and counted, never silently.
const MAX_STATE_FILE_BYTES: u64 = 2 * 1024 * 1024;
/// Cumulative bytes the projection will read across all result
/// files — bounds `/state` latency/memory independent of per-file
/// size. Files past the budget are counted as dropped.
const MAX_STATE_TOTAL_BYTES: u64 = 16 * 1024 * 1024;

/// Builds the `/state` response body for `project`.
#[must_use]
pub(crate) fn project_state(project: &WorkspaceRoot) -> Value {
    let now = now_ms();
    let mut records = read_activities(project);
    // Live records first, then newest — `read_activities` sorts
    // ascending by start time, so truncating it directly would keep
    // the *oldest* jobs and drop the ones a user is watching.
    records.sort_by(|a, b| {
        let la = activity_live(&a.activity, now);
        let lb = activity_live(&b.activity, now);
        lb.cmp(&la)
            .then(b.activity.updated_at_ms.cmp(&a.activity.updated_at_ms))
    });
    let activities_dropped = records.len().saturating_sub(MAX_ACTIVITIES);
    let activities: Vec<Value> = records
        .iter()
        .take(MAX_ACTIVITIES)
        .map(|record| project_activity(record, now))
        .collect();

    // Problem identity map for test-status recomputation: the same
    // `status()` the CLI/TUI use, so a stored PASS that went stale
    // (source/case/interpreter change) is never projected as current
    // (#957). Built once per request; an unscoped workspace yields an
    // empty map and every test reports `unverified`.
    let problems: BTreeMap<String, ProblemRef> = crate::workspace::scope::scope_here(project)
        .and_then(|scope| crate::workspace::scope::select_problems(&scope, None))
        .map(|problems| {
            problems
                .into_iter()
                .map(|selected| (selected.problem.key(), selected.problem))
                .collect()
        })
        .unwrap_or_default();
    let (results, problems_dropped) = project_results(project, &problems);
    json!({
        "version": 1,
        "project": {
            "id": project_id(project),
            "account": account_handle(project),
        },
        "generated_at_ms": now,
        "truncated": {
            "activities": activities_dropped,
            "problems": problems_dropped,
        },
        "activities": activities,
        "results": results,
    })
}

/// One activity record → whitelisted typed fields only. Raw
/// `phase`/`notice`/`error`/`route` text never leaves the process.
fn project_activity(record: &crate::activity::ActivityRecord, now: u64) -> Value {
    let a = &record.activity;
    json!({
        "pid": record.pid,
        "seq": record.seq,
        "kind": kind_token(&a.kind),
        "problem": problem_key_opt(a.problem.as_deref()),
        "stage": stage_of(&a.phase),
        "progress": progress_of(&a.phase),
        "active": a.active,
        "live": activity_live(a, now),
        "started_at_ms": a.started_at_ms,
        "updated_at_ms": a.updated_at_ms,
        "source": source_token(&a.source),
        "route": route_kind(a.route.as_deref()),
        "submission_id": submission_id_opt(a.submission_id.as_deref()),
        "failed": !a.active && a.error.is_some(),
    })
}

/// Opaque, stable per-workspace id: FNV-1a/64 over the canonical root
/// path. Two projects never share an id unless they are the same
/// directory; the id reveals nothing about where that is.
pub(crate) fn project_id(project: &WorkspaceRoot) -> String {
    let path = project
        .root
        .canonicalize()
        .unwrap_or_else(|_| project.root.clone());
    let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
    for byte in path.to_string_lossy().as_bytes() {
        hash ^= u64::from(*byte);
        hash = hash.wrapping_mul(0x0000_0100_0000_01b3);
    }
    format!("{hash:016x}")
}

/// The authenticated account handle, when one is stored — lets the
/// extension show *which* account a project's state belongs to
/// without exposing credentials.
fn account_handle(project: &WorkspaceRoot) -> Value {
    crate::state::load_session_handle(project)
        .map_or(Value::Null, |h| Value::String(bounded_text(&h, 64)))
}

/// Reads every `results/<contest>/<task>.json`, projects each into
/// the whitelist schema, and returns the newest `MAX_PROBLEMS` plus
/// the number dropped by the cap.
fn project_results(
    project: &WorkspaceRoot,
    problems: &BTreeMap<String, ProblemRef>,
) -> (Vec<Value>, usize) {
    let Ok(contests) = fs::read_dir(project.results_dir()) else {
        return (Vec::new(), 0);
    };
    let mut out: Vec<(u64, Value)> = Vec::new();
    let mut scanned = 0usize;
    // Files that exist but cannot be served (oversized, past the
    // total budget, or unparseable) are counted as dropped so the
    // `truncated` block stays honest instead of silently omitting a
    // problem's whole history.
    let mut skipped = 0usize;
    let mut budget = MAX_STATE_TOTAL_BYTES;
    'outer: for contest in contests.flatten() {
        scanned += 1;
        if scanned > MAX_DIR_SCANNED {
            break;
        }
        let contest_dir = contest.path();
        if contest_dir.is_symlink() || !contest_dir.is_dir() {
            continue;
        }
        if project.check_state_path(&contest_dir).is_err() {
            continue;
        }
        let Some(contest_id) = contest.file_name().to_str().map(str::to_owned) else {
            continue;
        };
        if !id_token(&contest_id) {
            continue;
        }
        let Ok(tasks) = fs::read_dir(&contest_dir) else {
            continue;
        };
        for task in tasks.flatten() {
            scanned += 1;
            if scanned > MAX_DIR_SCANNED {
                break 'outer;
            }
            let path = task.path();
            if task.file_type().is_ok_and(|t| t.is_symlink()) {
                continue;
            }
            if path.extension().and_then(|e| e.to_str()) != Some("json") {
                continue;
            }
            if project.check_state_path(&path).is_err() {
                continue;
            }
            let Some(task_id) = path.file_stem().and_then(|s| s.to_str()).map(str::to_owned) else {
                continue;
            };
            if !id_token(&task_id) {
                continue;
            }
            if let Some(entry) = project_result_file(
                project,
                problems,
                &contest_id,
                &task_id,
                &path,
                &mut budget,
                &mut skipped,
            ) {
                out.push(entry);
            }
        }
    }
    out.sort_by_key(|(updated, _)| std::cmp::Reverse(*updated));
    let dropped = out.len().saturating_sub(MAX_PROBLEMS) + skipped;
    out.truncate(MAX_PROBLEMS);
    (out.into_iter().map(|(_, v)| v).collect(), dropped)
}

/// Projects one `results/<contest>/<task>.json` against the
/// cumulative read `budget`. The per-file cap is checked *before*
/// charging so a file `read_state_file` would refuse cannot consume
/// budget and starve later valid results; a file that is admitted
/// but fails to decode still consumed I/O and stays charged.
fn project_result_file(
    project: &WorkspaceRoot,
    problems: &BTreeMap<String, ProblemRef>,
    contest_id: &str,
    task_id: &str,
    path: &std::path::Path,
    budget: &mut u64,
    skipped: &mut usize,
) -> Option<(u64, Value)> {
    let file_len = fs::metadata(path).map_or(u64::MAX, |m| m.len());
    if file_len > MAX_STATE_FILE_BYTES || file_len > *budget {
        *skipped += 1;
        return None;
    }
    *budget = budget.saturating_sub(file_len);
    let Some(text) = read_state_file(path) else {
        *skipped += 1;
        return None;
    };
    let Ok(results) = crate::json::from_str::<ProblemResults>(&text) else {
        *skipped += 1;
        return None;
    };
    Some((
        results.updated_at_ms,
        project_problem(project, problems, contest_id, task_id, &results),
    ))
}

/// Bounded read of one `.atc` state file: regular file, inside the
/// state boundary, size-capped.
fn read_state_file(path: &std::path::Path) -> Option<String> {
    let meta = fs::metadata(path).ok()?;
    if !meta.is_file() || meta.len() > MAX_STATE_FILE_BYTES {
        return None;
    }
    fs::read_to_string(path).ok()
}

/// Whitelist projection of one `ProblemResults` file. Stdout,
/// expected/actual data, reproduction commands, and raw route text
/// stay server-side.
fn project_problem(
    project: &WorkspaceRoot,
    problems: &BTreeMap<String, ProblemRef>,
    contest: &str,
    task: &str,
    results: &ProblemResults,
) -> Value {
    // Per-variant test entries (design doc §0.5): `tests` maps each
    // recorded runtime to its own verdict/provenance so the extension
    // can tell variants apart; `test` stays the selected variant's
    // entry for consumers that only track the current answer.
    let problem = problems.get(&format!("{contest}/{task}"));
    let resolved = problem.and_then(|p| {
        crate::workspace::variant::resolve(project, p, VariantRequest::default()).ok()
    });
    let mut tests = serde_json::Map::new();
    for (key, entry) in &results.tests {
        let runtime = Runtime::parse(key).ok();
        tests.insert(key.clone(), project_test(project, problem, runtime, entry));
    }
    // A legacy single-slot file attributes to the resolved variant;
    // the freshness check inside `project_test` still applies.
    if results.tests.is_empty()
        && let Some(entry) = &results.test
        && let Some(runtime) = resolved
    {
        tests.insert(
            runtime.as_str().to_owned(),
            project_test(project, problem, Some(runtime), entry),
        );
    }
    let test = resolved
        .and_then(|runtime| tests.get(runtime.as_str()).cloned())
        .or_else(|| {
            // Variant unresolvable: still surface a stored legacy
            // slot as unverified rather than dropping it silently.
            if results.tests.is_empty() {
                results
                    .test
                    .as_ref()
                    .map(|entry| project_test(project, problem, None, entry))
            } else {
                None
            }
        });
    // `submits` is oldest-first; keep the newest MAX_SUBMITS so the
    // response stays bounded and shows current history.
    let submits: Vec<Value> = results
        .submits
        .iter()
        .rev()
        .take(MAX_SUBMITS)
        .filter_map(|s| {
            let id = submission_id_opt(Some(&s.submission_id))?;
            Some(json!({
                "submission_id": id,
                "verdict": verdict_token(&s.verdict),
                "runtime": Runtime::parse(&s.runtime).map_or(Value::Null, |r| {
                    Value::String(r.as_str().to_owned())
                }),
                "exec_ms": s.exec_ms,
                "route": route_kind(Some(&s.route)),
                "language": language_token(&s.language),
                "url": atcoder_url(&s.url),
                "elapsed_ms": s.elapsed_ms,
                "at_ms": s.at_ms,
            }))
        })
        .collect::<Vec<_>>()
        .into_iter()
        .rev()
        .collect();
    json!({
        "problem": format!("{contest}/{task}"),
        "contest": contest,
        "task": task,
        "updated_at_ms": results.updated_at_ms,
        "test": test,
        "tests": Value::Object(tests),
        "submits": submits,
    })
}

/// Whitelist projection of one variant's [`TestResultFile`].
/// Stdout, expected/actual data, reproduction commands, and raw
/// route text stay server-side. Freshness is recomputed with the
/// same contract the CLI/TUI apply — pinned to the entry's own
/// `runtime` so a sibling variant's PASS is never borrowed
/// (design doc §0.5, #957).
fn project_test(
    project: &WorkspaceRoot,
    problem: Option<&ProblemRef>,
    runtime: Option<Runtime>,
    entry: &TestResultFile,
) -> Value {
    let status = match (problem, runtime) {
        (Some(problem), Some(runtime)) => {
            entry.status_with_runtime(project, problem, None, runtime)
        }
        _ => TestStatus::Unverified,
    };
    let runtime_label = runtime.map_or_else(
        || {
            if entry.runtime.is_empty() {
                Value::Null
            } else {
                Value::String(entry.runtime.clone())
            }
        },
        |r| Value::String(r.as_str().to_owned()),
    );
    json!({
        "runtime": runtime_label,
        "all_pass": entry.all_pass,
        "status": test_status_token(&status),
        "updated_at_ms": entry.updated_at_ms,
        "cases": entry.cases.iter().take(MAX_CASES).map(|c| json!({
            "case": c.case,
            "verdict": verdict_token(&c.verdict),
            "pass": c.pass,
            "elapsed_ms": c.elapsed_ms,
        })).collect::<Vec<_>>(),
    })
}

mod tokens;

use tokens::{
    atcoder_url, bounded_text, id_token, kind_token, language_token, problem_key_opt, progress_of,
    route_kind, source_token, stage_of, submission_id_opt, test_status_token, verdict_token,
};

#[cfg(test)]
mod tests;
