//! `AtCoder` endpoint operations built on [`crate::http::Client`].
//!
//! Thin wrappers: fetch → parse → typed result. All URLs are relative
//! to [`crate::http::ATCODER_BASE`].

use std::sync::Mutex;
use std::sync::atomic::{AtomicUsize, Ordering};

use crate::error::{AppError, Result};
use crate::http::{ATCODER_BASE, AuthState, Client};
use crate::parse::problem::{
    ProblemStatement, TaskSummary, parse_problem_statement, parse_task_list,
};
use crate::parse::site::{account_from_settings, extract_csrf_token, registerable};
use crate::parse::submit::{
    LanguageOption, StatusClass, SubmissionRow, SubmitForm, classify_status_html,
    parse_my_submissions, parse_submit_form,
};
use crate::workspace::runtime::{Family, Runtime};
use serde_json::Value;

/// `GET /contests/{contest}/tasks` → task list.
///
/// # Errors
///
/// Transport, HTTP, or parse failures.
pub fn task_list(client: &Client, contest: &str) -> Result<Vec<TaskSummary>> {
    let url = format!("{ATCODER_BASE}/contests/{contest}/tasks");
    let response = client.get(&url)?;
    if response.status != 200 {
        return Err(AppError::env(format!(
            "cannot fetch task list for `{contest}` (http {})",
            response.status
        )));
    }
    parse_task_list(&response.text())
}

/// `GET /contests/{contest}` → registration signal + CSRF token.
///
/// # Errors
///
/// Transport or HTTP failures.
pub fn contest_page(client: &Client, contest: &str) -> Result<ContestPage> {
    let url = format!("{ATCODER_BASE}/contests/{contest}");
    let response = client.get(&url)?;
    if response.status != 200 {
        return Err(AppError::env(format!(
            "cannot fetch contest `{contest}` (http {})",
            response.status
        )));
    }
    let html = response.text();
    Ok(ContestPage {
        registerable: registerable(&html, contest),
        csrf_token: extract_csrf_token(&html),
    })
}

/// Facts from `GET /contests/{contest}`.
#[derive(Debug)]
pub struct ContestPage {
    /// Page offers the register action (open contest, not entered).
    pub registerable: bool,
    /// Embedded CSRF token for the register POST.
    pub csrf_token: Option<String>,
}

/// Official contest registration: `POST /contests/{contest}/register`.
/// Never retried; ended contests never reach this (no register link).
///
/// # Errors
///
/// Auth, transport, or unexpected-status failures.
pub fn register(client: &Client, contest: &str) -> Result<RegisterOutcome> {
    client.ensure_authenticated()?;
    let page = contest_page(client, contest)?;
    let csrf = page.csrf_token.ok_or_else(|| {
        AppError::usage(format!(
            "contest `{contest}` page has no csrf_token; run `atc login` and retry"
        ))
    })?;
    let url = format!("{ATCODER_BASE}/contests/{contest}/register");
    let response = client.post_form(&url, &[("csrf_token".to_owned(), csrf)])?;
    Ok(match response.status {
        300..=399 => RegisterOutcome::Registered,
        200 => RegisterOutcome::AlreadyRegistered,
        status => {
            return Err(AppError::env(format!(
                "register POST for `{contest}` returned HTTP {status}"
            )));
        }
    })
}

/// Outcome of [`register`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RegisterOutcome {
    /// POST accepted (redirect away from register).
    Registered,
    /// Already entered (200 re-render).
    AlreadyRegistered,
}

/// `GET /contests/{contest}/tasks/{task}` → parsed statement.
///
/// # Errors
///
/// Transport, HTTP, or parse failures.
pub fn statement(client: &Client, contest: &str, task: &str) -> Result<ProblemStatement> {
    let url = format!("{ATCODER_BASE}/contests/{contest}/tasks/{task}");
    let response = client.get(&url)?;
    if response.status != 200 {
        return Err(AppError::env(format!(
            "cannot fetch problem `{task}` (http {})",
            response.status
        )));
    }
    parse_problem_statement(&response.text(), contest, task)
}

/// Maximum concurrent statement fetches in [`statements`].
const FETCH_WORKERS: usize = 4;

/// Fetches every `(contest, task)` statement with up to
/// [`FETCH_WORKERS`] concurrent requests (`std::thread::scope`, no
/// async runtime), reporting `done/total` progress through `phase`.
/// Results stay in target order; the first failure in that order is
/// returned once every fetch has settled.
///
/// # Errors
///
/// The first transport/HTTP/parse failure in target order.
pub fn statements(
    client: &Client,
    targets: &[(&str, &str)],
    phase: &(dyn Fn(&str) + Sync),
) -> Result<Vec<ProblemStatement>> {
    let total = targets.len();
    let slots: Vec<Mutex<Option<Result<ProblemStatement>>>> =
        targets.iter().map(|_| Mutex::new(None)).collect();
    let next = AtomicUsize::new(0);
    let done = AtomicUsize::new(0);
    std::thread::scope(|scope| {
        for _ in 0..FETCH_WORKERS.min(total.max(1)) {
            scope.spawn(|| {
                loop {
                    let index = next.fetch_add(1, Ordering::Relaxed);
                    let Some(&(contest, task)) = targets.get(index) else {
                        break;
                    };
                    let statement = statement(client, contest, task);
                    *slots[index]
                        .lock()
                        .unwrap_or_else(std::sync::PoisonError::into_inner) = Some(statement);
                    let finished = done.fetch_add(1, Ordering::Relaxed) + 1;
                    phase(&format!("fetching statements {finished}/{total}"));
                }
            });
        }
    });
    slots
        .into_iter()
        .map(|slot| {
            slot.into_inner()
                .unwrap_or_else(std::sync::PoisonError::into_inner)
                .unwrap_or_else(|| {
                    Err(AppError::env(
                        "statement fetch thread did not run".to_owned(),
                    ))
                })
        })
        .collect()
}

/// Fetches the target form without following redirects. The contest
/// form is a fallback only when the task page has no submit form.
pub fn submit_form(client: &Client, contest: &str, task: &str) -> Result<SubmitForm> {
    submit_form_at(client, ATCODER_BASE, contest, task)
}

fn submit_form_at(client: &Client, base: &str, contest: &str, task: &str) -> Result<SubmitForm> {
    let task_url = format!("{base}/contests/{contest}/tasks/{task}");
    let submit_url = format!("{base}/contests/{contest}/submit");
    for url in [&task_url, &submit_url] {
        let response = client.get_no_redirect(url)?;
        if response.status != 200 {
            return Err(AppError::env(format!(
                "cannot fetch submit form for {contest}/{task} (HTTP {})",
                response.status
            )));
        }
        if let Some(form) = parse_submit_form(&response.text())? {
            verify_form_target(&form, contest, task)?;
            return Ok(form);
        }
    }
    Err(AppError::usage(format!(
        "official submit form missing for {contest}/{task}"
    )))
}

pub(crate) fn verify_form_target(form: &SubmitForm, contest: &str, task: &str) -> Result<()> {
    let path = form
        .action
        .strip_prefix(ATCODER_BASE)
        .unwrap_or(&form.action);
    let path = path.split_once('?').map_or(path, |(path, _)| path);
    if path != format!("/contests/{contest}/submit") {
        return Err(AppError::usage(format!(
            "official form has an unexpected submit action for {contest}"
        )));
    }
    match form.fixed_task.as_deref() {
        Some(fixed)
            if fixed == task
                && (form.tasks.is_empty() || form.tasks.iter().all(|value| value == task)) =>
        {
            Ok(())
        }
        None if form
            .tasks
            .iter()
            .filter(|value| value.as_str() == task)
            .count()
            == 1 =>
        {
            Ok(())
        }
        _ => Err(AppError::usage(format!(
            "official form does not uniquely identify task {task}"
        ))),
    }
}

pub(crate) fn validate_rust_request(query: &str) -> Result<()> {
    let query = normalize_language(query);
    if query == "rust" || rust_with_version(&query) {
        Ok(())
    } else {
        Err(AppError::usage(
            "submission uses a .rs source; use `--language rust` or an exact official Rust version",
        ))
    }
}

/// Resolves the official language option for the workspace runtime
/// (design doc §0.4). Rust keeps the strict versioned matching; the
/// Python family resolves the unique versioned option of the
/// runtime's implementation — `python` means `CPython` only, `pypy`
/// `PyPy` only — by exact display name or keyword, never by partial
/// match (Codon and other backends cannot be selected by guess).
pub fn resolve_language_for<'a>(
    form: &'a SubmitForm,
    query: &str,
    runtime: Runtime,
) -> Result<&'a LanguageOption> {
    validate_request(query, runtime)?;
    let query = normalize_language(query);
    let mut matches = form.languages.iter().filter(|option| {
        let name = normalize_language(&option.name);
        !option.name.chars().any(char::is_control)
            && match runtime.family() {
                Family::Rust => rust_with_version(&name) && (query == "rust" || name == query),
                Family::Python => {
                    python_impl(&name) == Some(python_impl_name(runtime))
                        && (query == runtime.as_str() || name == query)
                }
            }
    });
    let kind = match runtime.family() {
        Family::Rust => "Rust",
        Family::Python => "Python",
    };
    let Some(language) = matches.next() else {
        return Err(AppError::usage(format!(
            "no matching versioned {kind} option on the official form"
        )));
    };
    if matches.next().is_some() {
        return Err(AppError::usage(format!(
            "ambiguous {kind} options on the official form; specify the exact {kind} name and version"
        )));
    }
    if !language
        .id
        .parse::<u64>()
        .is_ok_and(|id| id > 0 && id.to_string() == language.id)
        || form
            .languages
            .iter()
            .filter(|option| option.id == language.id)
            .count()
            != 1
    {
        return Err(AppError::usage(format!(
            "official {kind} option has an invalid or shared language ID"
        )));
    }
    Ok(language)
}

/// Request validation for the workspace runtime's language family
/// (design doc §0.4): the keyword (`rust`/`python`/`pypy`) or an
/// exact official display name of that family; anything else is
/// refused before the form is even fetched.
pub(crate) fn validate_request(query: &str, runtime: Runtime) -> Result<()> {
    match runtime.family() {
        Family::Rust => validate_rust_request(query),
        Family::Python => {
            let query = normalize_language(query);
            let expected = python_impl_name(runtime);
            if query == runtime.as_str() || python_impl(&query) == Some(expected) {
                Ok(())
            } else {
                Err(AppError::usage(format!(
                    "submission uses a .py source; use `--language {}` or an exact official {} name",
                    runtime.as_str(),
                    match runtime {
                        Runtime::Python => "CPython",
                        Runtime::Pypy => "PyPy",
                        Runtime::Rust => unreachable!(),
                    }
                )))
            }
        }
    }
}

/// `sys.implementation`-level identity of a Python runtime.
fn python_impl_name(runtime: Runtime) -> &'static str {
    match runtime {
        Runtime::Python => "cpython",
        Runtime::Pypy => "pypy",
        Runtime::Rust => unreachable!("rust is not a python runtime"),
    }
}

/// Classifies an official language display name into its Python
/// implementation. Recognized spellings: `Python (CPython
/// 3.13.7)`, `Python (PyPy 3.11-v7.3.20)`, `PyPy (...)`, and the
/// legacy bare-version `Python (3.13.7)` (`CPython`). Any other
/// implementation label — `Codon` included — yields `None`, so a
/// foreign backend can never be selected by partial match or
/// attributed to CPython/PyPy. Only versioned names qualify.
fn python_impl(name: &str) -> Option<&'static str> {
    let name = normalize_language(name);
    let versioned = |inner: &str| !inner.is_empty() && inner.chars().any(|c| c.is_ascii_digit());
    if let Some(inner) = name
        .strip_prefix("pypy (")
        .and_then(|rest| rest.strip_suffix(')'))
    {
        return versioned(inner).then_some("pypy");
    }
    let inner = name
        .strip_prefix("python (")
        .and_then(|rest| rest.strip_suffix(')'))?;
    if !versioned(inner) {
        return None;
    }
    let inner = inner.trim_start();
    if inner.starts_with("pypy") {
        return Some("pypy");
    }
    if inner.starts_with("cpython") {
        return Some("cpython");
    }
    if inner.chars().next().is_some_and(|c| c.is_ascii_digit()) {
        return Some("cpython");
    }
    None
}

fn normalize_language(name: &str) -> String {
    name.split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
        .to_ascii_lowercase()
}

fn rust_with_version(name: &str) -> bool {
    let Some(toolchain) = name
        .strip_prefix("rust (")
        .and_then(|name| name.strip_suffix(')'))
    else {
        return false;
    };
    let version = toolchain.strip_prefix("rustc ").unwrap_or(toolchain);
    let version = version.split_whitespace().next().unwrap_or_default();
    let parts: Vec<_> = version.split('.').collect();
    parts.len() == 3 && parts.iter().all(|part| part.parse::<u32>().is_ok())
}

/// `GET /contests/{contest}/submissions/me` → newest-first rows.
///
/// # Errors
///
/// Transport, HTTP, or parse failures.
pub fn my_submissions(client: &Client, contest: &str) -> Result<Vec<SubmissionRow>> {
    let url = format!("{ATCODER_BASE}/contests/{contest}/submissions/me");
    let response = client.get(&url)?;
    if response.status != 200 {
        return Err(AppError::env(format!(
            "cannot fetch submissions for `{contest}` (http {})",
            response.status
        )));
    }
    parse_my_submissions(&response.text())
}

/// `GET /contests/{contest}/submissions/me/status/json` for the given
/// submission ids.
///
/// # Errors
///
/// Transport, HTTP, or JSON failures.
pub fn submission_status(
    client: &Client,
    contest: &str,
    submission_ids: &[String],
) -> Result<StatusSnapshot> {
    let mut url =
        format!("{ATCODER_BASE}/contests/{contest}/submissions/me/status/json?reload=true");
    for id in submission_ids {
        url.push_str(&format!("&sids[]={id}"));
    }
    let response = client.get(&url)?;
    if response.status != 200 {
        return Err(AppError::env(format!(
            "cannot fetch submission status (http {})",
            response.status
        )));
    }
    let json: Value = serde_json::from_slice(&response.body)
        .map_err(|err| AppError::env(format!("cannot parse status/json: {err}")))?;
    let interval_ms = json.get("Interval").and_then(Value::as_u64).or_else(|| {
        json.get("Interval")
            .and_then(Value::as_i64)
            .and_then(|v| u64::try_from(v).ok())
    });
    let mut entries = Vec::new();
    if let Some(results) = json.get("Result").and_then(Value::as_object) {
        for (_, entry) in results {
            let detail = entry
                .get("Html")
                .and_then(Value::as_array)
                .and_then(|items| items.get(1))
                .and_then(Value::as_str)
                .map(str::to_owned);
            entries.push(StatusEntry {
                class: entry
                    .get("Html")
                    .map_or(StatusClass::Unknown, classify_status_html),
                detail,
            });
        }
    }
    Ok(StatusSnapshot {
        interval_ms,
        entries,
    })
}

/// One `status/json` entry.
#[derive(Debug)]
pub struct StatusEntry {
    /// Classified verdict state.
    pub class: StatusClass,
    /// Secondary payload once final, e.g. `"123 ms 456 KB"`.
    pub detail: Option<String>,
}

/// `status/json` snapshot.
#[derive(Debug)]
pub struct StatusSnapshot {
    /// Server-suggested poll interval; `None` when judging finished.
    pub interval_ms: Option<u64>,
    /// Per-submission entries.
    pub entries: Vec<StatusEntry>,
}

/// Liveness + account check: `GET /settings`.
///
/// # Errors
///
/// Transport, HTTP, or challenge failures.
pub fn check_session(client: &Client) -> Result<(AuthState, Option<String>)> {
    let (state, response) = client.check_session()?;
    let account =
        (state == AuthState::Authenticated).then(|| account_from_settings(&response.text()));
    Ok((state, account.flatten()))
}

#[cfg(test)]
#[path = "atcoder_tests.rs"]
mod tests;
