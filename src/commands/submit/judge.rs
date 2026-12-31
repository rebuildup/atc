//! Submission discovery and judge polling for `atc submit`.
//!
//! Split from `mod.rs` to keep both files under the 500-line cap.

use std::collections::HashSet;
use std::time::{Duration, Instant};

use crate::atcoder;
use crate::error::{AppError, Result};
use crate::http::Client;
use crate::parse::submit::{StatusClass, SubmissionRow};
use crate::workspace::ProblemRef;

/// Consecutive `status/json` fetch failures tolerated inside the
/// judge-wait window before giving up. Session expiry (`usage`
/// errors) still aborts immediately.
const STATUS_FETCH_FAILURES: u32 = 5;

/// Fetches `submissions/me` ids with a small retry budget. Called
/// before the submit POST; a persistent failure aborts the submit so
/// the new submission never goes untracked.
pub(super) fn snapshot_submissions(client: &Client, contest: &str) -> Result<HashSet<String>> {
    let mut last_err = None;
    for _ in 0..3 {
        match atcoder::my_submissions(client, contest) {
            Ok(rows) => return Ok(rows.into_iter().map(|r| r.submission_id).collect()),
            Err(err) => last_err = Some(err),
        }
        std::thread::sleep(Duration::from_millis(500));
    }
    Err(last_err.unwrap_or_else(|| AppError::env("submissions snapshot failed")))
}

/// Outcome of matching `submissions/me` rows against the pre-POST
/// baseline for one task.
#[derive(Debug, PartialEq, Eq)]
pub(super) enum SubmissionPick {
    /// Exactly one provable new submission id.
    Found(String),
    /// No new same-task row observed yet; keep polling.
    Pending,
    /// New same-task rows exist but none is provably ours.
    Ambiguous,
}

/// Picks the submission created by this POST from `submissions/me`
/// rows: only ids absent from the pre-POST `before` snapshot AND
/// linked to `task` can be ours — task-unknown rows and list order
/// are never evidence (#768).
///
/// Every candidate is checked against the official row metadata
/// this POST produced (language key, exact code size):
///
/// - a row whose *present* metadata contradicts the submission is
///   eliminated — it is provably not ours;
/// - a consistent row counts as corroborated only when it carries at
///   least one metadata cell (a row surviving solely on missing
///   cells is not proof);
/// - exactly one consistent, corroborated row is [`SubmissionPick::Found`];
/// - no consistent row at all means ours may still be reflecting —
///   [`SubmissionPick::Pending`];
/// - anything else (several consistent rows, or a lone row without
///   metadata) is [`SubmissionPick::Ambiguous`].
///
/// This is inference from official list metadata, not causal proof:
/// the list exposes no direct "created by this POST" id, so an
/// external submit with identical task/language/size cannot be
/// distinguished, and browser submits are outside the per-task
/// lock. Those limits are documented in `docs/v2-design.md` §4.
fn pick_new_submission(
    rows: &[SubmissionRow],
    before: &HashSet<String>,
    task: &str,
    language: &str,
    source_len: usize,
) -> SubmissionPick {
    let candidates: Vec<&SubmissionRow> = rows
        .iter()
        .filter(|row| !before.contains(&row.submission_id) && row.task.as_deref() == Some(task))
        .collect();
    if candidates.is_empty() {
        return SubmissionPick::Pending;
    }
    let wanted_lang = lang_key(language);
    let wanted_size = u64::try_from(source_len).ok();
    let consistent: Vec<&&SubmissionRow> = candidates
        .iter()
        .filter(|row| {
            row.language
                .as_deref()
                .is_none_or(|lang| lang_key(lang) == wanted_lang)
                && row.code_size.is_none_or(|size| Some(size) == wanted_size)
        })
        .collect();
    if consistent.is_empty() {
        // Every new same-task row contradicts the submitted
        // language/size — none is ours, but ours may still be
        // reflecting. Keep polling.
        return SubmissionPick::Pending;
    }
    let corroborated = consistent
        .iter()
        .filter(|row| row.language.is_some() || row.code_size.is_some())
        .count();
    match (consistent.len(), corroborated) {
        (1, 1) => SubmissionPick::Found(consistent[0].submission_id.clone()),
        _ => SubmissionPick::Ambiguous,
    }
}

/// Comparison key for a language display name: lowercase, ASCII
/// parenthesized tags stripped, whitespace collapsed. `Rust
/// (1.85.0)` and `Rust` compare equal; `C` and `C++` do not.
/// `PyPy` is kept distinct from `CPython`: stripping the
/// parenthesized tag would collapse `Python (PyPy 3.11-v7.3.20)`
/// and `Python (CPython 3.13.7)` onto the same `python` key and let a
/// submission be attributed to the wrong implementation (#950).
/// An alphabetic tag names the implementation (`CPython`, `Codon`,
/// ...): it stays in the key (`python:codon`), so foreign backends
/// can never share `CPython`'s attribution key; version-only tags
/// (`Python (3.13.7)`, `Rust (1.89.0)`) collapse to the base (#955).
fn lang_key(value: &str) -> String {
    let lower = value.to_lowercase();
    if lower.contains("pypy") {
        return "pypy".to_owned();
    }
    let mut out = String::with_capacity(value.len());
    let mut depth = 0u32;
    for c in value.chars() {
        match c {
            '(' => depth += 1,
            ')' => depth = depth.saturating_sub(1),
            _ if depth == 0 => out.push(c.to_ascii_lowercase()),
            _ => {}
        }
    }
    let base = out.split_whitespace().collect::<Vec<_>>().join(" ");
    let impl_name = value
        .split('(')
        .nth(1)
        .and_then(|rest| rest.split(')').next())
        .map(str::trim)
        .filter(|tag| tag.chars().next().is_some_and(|c| c.is_ascii_alphabetic()))
        .and_then(|tag| tag.split_whitespace().next())
        .map(str::to_lowercase);
    match impl_name {
        Some(impl_name) if !impl_name.is_empty() => format!("{base}:{impl_name}"),
        _ => base,
    }
}

/// Official `submissions/me` URL for manual verification when the
/// new submission id cannot be proven.
pub(super) fn submissions_url(contest: &str) -> String {
    format!("https://atcoder.jp/contests/{contest}/submissions/me")
}

/// Finds the submission id created by this POST among `submissions/me`
/// rows, retrying transient fetch failures inside the poll window.
///
/// An accepted POST whose id stays unproven is an error, never a
/// success report: no result is recorded and nothing is re-POSTed
/// (#768).
pub(super) fn discover_submission(
    client: &Client,
    problem: &ProblemRef,
    before: &HashSet<String>,
    language: &str,
    source_len: usize,
) -> Result<String> {
    for _ in 0..10 {
        if let Ok(rows) = atcoder::my_submissions(client, problem.contest()) {
            match pick_new_submission(&rows, before, problem.task(), language, source_len) {
                SubmissionPick::Found(id) => return Ok(id),
                SubmissionPick::Ambiguous => {
                    return Err(AppError::env(
                        "new submission id could not be identified from the submissions list (ambiguous or insufficient official metadata)",
                    ));
                }
                SubmissionPick::Pending => {}
            }
        }
        std::thread::sleep(Duration::from_secs(1));
    }
    Err(AppError::env(
        "new submission id could not be identified from the submissions list",
    ))
}

/// Polls `status/json` until a terminal verdict or timeout. Returns
/// the verdict code and the execution time in ms when reported.
///
/// Transient fetch failures (`env` errors: transport, HTTP, parse)
/// are retried within the deadline — a single blip during a
/// multi-minute judge wait must not lose an already-accepted
/// submission. User-fixable errors (expired session) and persistent
/// failures abort with the submission URL so the verdict stays
/// reachable.
pub(super) fn poll_verdict(
    client: &Client,
    contest: &str,
    submission_id: &str,
    phase: &(dyn Fn(&str) + Sync),
) -> Result<(String, Option<u64>)> {
    let started = Instant::now();
    let deadline = started + super::POLL_TIMEOUT;
    let mut interval = Duration::from_secs(2);
    let mut failures = 0u32;
    loop {
        let snapshot = match atcoder::submission_status(
            client,
            contest,
            &[submission_id.to_owned()],
        ) {
            Ok(snapshot) => {
                failures = 0;
                snapshot
            }
            Err(err) => {
                if err.code() != 2 {
                    return Err(err);
                }
                failures += 1;
                if failures > STATUS_FETCH_FAILURES || Instant::now() >= deadline {
                    return Err(AppError::env(format!(
                        "lost contact with the judge for submission {submission_id} ({err}); check https://atcoder.jp/contests/{contest}/submissions/{submission_id}"
                    )));
                }
                phase("submission status fetch failed; retrying");
                std::thread::sleep(interval);
                continue;
            }
        };
        if let Some(ms) = snapshot.interval_ms {
            interval = Duration::from_millis(ms.max(500));
        }
        for entry in &snapshot.entries {
            match &entry.class {
                StatusClass::Final(code) => {
                    return Ok((code.clone(), exec_time_ms(entry.detail.as_deref())));
                }
                StatusClass::Judging => {
                    phase("judging WJ");
                }
                StatusClass::Unknown => {
                    phase("checking judge status");
                }
            }
        }
        if Instant::now() >= deadline {
            return Err(verdict_timeout_error(contest, submission_id));
        }
        std::thread::sleep(interval);
    }
}

/// Timeout error naming the submission so its verdict stays
/// reachable on `AtCoder`.
fn verdict_timeout_error(contest: &str, submission_id: &str) -> AppError {
    AppError::env(format!(
        "judge result timed out for submission {submission_id}; check https://atcoder.jp/contests/{contest}/submissions/{submission_id}"
    ))
}

/// Extracts `N` from a `"N ms …"` detail payload.
fn exec_time_ms(detail: Option<&str>) -> Option<u64> {
    let detail = detail?;
    let (num, _) = detail.split_once(" ms")?;
    num.trim().parse::<u64>().ok()
}

#[cfg(test)]
#[path = "judge_tests.rs"]
mod tests;
