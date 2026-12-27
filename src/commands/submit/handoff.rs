//! Browser handoff for submit forms that require browser-side
//! authentication (#874).
//!
//! When the official form carries a Turnstile challenge the direct
//! POST path cannot run. Instead of stopping at manual instructions,
//! this module registers a trial-scoped handoff on the loopback
//! bridge, opens the official submit page with a TTL-bound pairing
//! fragment, and polls until the paired extension reports the
//! outcome. The extension verifies the contest/task, the Rust
//! language option, and the source (SHA-256 read-back) before
//! acking `filled`; the user then completes authentication and
//! clicks Submit on the official page. Nothing here ever POSTs the
//! submission, clicks the official submit control, or retries.

use std::time::{Duration, Instant};

use serde_json::{Value, json};

use crate::atcoder;
use crate::browser;
use crate::error::{AppError, Result};
use crate::http::Client;
use crate::state::{BridgeInfo, WorkspaceRoot, load_session_handle};
use crate::workspace::ProblemRef;

use super::manual_recovery;
use super::preflight::SubmitPlan;

/// Outcome of a completed handoff: the form was prepared and
/// verified in the browser, but nothing was submitted.
#[derive(Debug)]
pub(crate) struct PreparedHandoff {
    /// The submitted problem.
    pub problem: ProblemRef,
    /// Official language display name used.
    pub language: String,
    /// Official problem page URL (recovery surface).
    pub url: String,
    /// The TTL-bound pairing URL that was opened (recovery surface).
    pub handoff_url: String,
    /// Total wall-clock time.
    pub elapsed: Duration,
}

/// Terminal outcome reported by the extension via the bridge.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum HandoffOutcome {
    /// Form fields written and read-back verified.
    Filled,
    /// User/extension aborted before filling.
    Cancelled,
    /// Page/form/account did not match the expected target.
    Mismatch,
    /// The form already held different source; nothing overwritten.
    DraftExists,
    /// Extension-side failure.
    Error,
}

impl HandoffOutcome {
    fn parse(status: &str) -> Option<Self> {
        match status {
            "filled" => Some(Self::Filled),
            "cancelled" => Some(Self::Cancelled),
            "mismatch" => Some(Self::Mismatch),
            "draft_exists" => Some(Self::DraftExists),
            "error" => Some(Self::Error),
            _ => None,
        }
    }
}

/// Poll cadence and deadline. The bridge record TTL is 10 min; the
/// poll stops just before it so a swept trial surfaces as 404
/// rather than a silent timeout.
const POLL_INTERVAL: Duration = Duration::from_millis(700);
const POLL_TIMEOUT: Duration = Duration::from_secs(9 * 60 + 30);
/// Fragment expiry shown to the extension (ms epoch), matching the
/// bridge record TTL.
const FRAGMENT_TTL_MS: u64 = 10 * 60 * 1000;

/// Runs the handoff flow for a `requires_browser` form. Returns the
/// prepared report on `filled`; every other terminal state is a
/// `not sent` error carrying the problem URL and manual copy
/// instructions.
///
/// # Errors
///
/// Bridge/transport failures, unsupported bridge, timeout, or a
/// non-`filled` outcome — all reported as `not sent`.
pub(crate) fn run(
    root: &WorkspaceRoot,
    plan: &SubmitPlan,
    client: &Client,
    phase: &(dyn Fn(&str) + Sync),
    note: &(dyn Fn(&str) + Sync),
) -> Result<PreparedHandoff> {
    let started = Instant::now();
    plan.verify_source()?;
    let slot = crate::bridge::ensure(root).map_err(|err| {
        manual_recovery(
            &plan.problem,
            AppError::env(format!(
                "cannot reach the atc bridge for browser handoff ({err})"
            )),
            Some(&plan.language),
        )
    })?;
    let info = slot.info().clone();
    if info.handoff_token.is_empty() {
        return Err(manual_recovery(
            &plan.problem,
            AppError::env(
                "the running bridge predates submit handoff; update atc, run `atc extension`, \
                 reload the extension, and retry",
            ),
            Some(&plan.language),
        ));
    }
    // Expected account: prefer a fresh `/settings` read (the session
    // may have rotated since login), fall back to the stored handle,
    // and omit the check entirely when neither resolves — the
    // extension then verifies only that a signed-in account link is
    // present on the page.
    let expected_account = atcoder::check_session(client)
        .ok()
        .and_then(|(_, account)| account)
        .or_else(|| load_session_handle(root));
    let source_sha256 = sha256_hex(plan.source_text());
    phase("registering browser handoff");
    let trial = create_handoff(&info, plan, &source_sha256, expected_account.as_deref())
        .map_err(|err| handoff_setup_error(&plan.problem, &plan.language, err))?;
    let expires_ms = now_ms().saturating_add(FRAGMENT_TTL_MS);
    let handoff_url = browser::handoff_url(
        plan.problem.contest(),
        info.port,
        &info.handoff_token,
        expires_ms,
        &trial,
    );
    if let Err(err) = browser::open_url(&handoff_url) {
        note(&format!(
            "note: could not open the browser ({err}); open this URL manually (it expires in ~10 minutes): {handoff_url}"
        ));
    }
    note(&format!(
        "handoff: waiting for the browser extension to prepare {} ({}); the pairing URL is a temporary loopback capability, not a credential",
        plan.problem.key(),
        plan.language.name
    ));
    phase("waiting for the browser extension");
    let outcome = poll_status(&info, &trial).map_err(|err| match err {
        PollError::Expired => handoff_setup_error(
            &plan.problem,
            &plan.language,
            "the handoff expired or the bridge restarted; run `atc submit` again".to_owned(),
        ),
        PollError::Timeout => manual_recovery(
            &plan.problem,
            AppError::env(
                "no browser extension claimed the handoff in time; if the tab is still open \
                     it may complete late — check the official submissions page before retrying",
            ),
            Some(&plan.language),
        ),
        PollError::Transport(message) => handoff_setup_error(
            &plan.problem,
            &plan.language,
            format!("handoff status poll failed ({message})"),
        ),
    })?;
    match outcome {
        HandoffOutcome::Filled => Ok(PreparedHandoff {
            problem: plan.problem.clone(),
            language: plan.language.name.clone(),
            url: plan.problem.url().to_owned(),
            handoff_url,
            elapsed: started.elapsed(),
        }),
        other => Err(outcome_error(&plan.problem, &plan.language, other)),
    }
}

/// `not sent` error for a non-`filled` terminal outcome, with the
/// manual copy instructions every failure path shares.
fn outcome_error(
    problem: &ProblemRef,
    language: &crate::parse::submit::LanguageOption,
    outcome: HandoffOutcome,
) -> AppError {
    let reason = match outcome {
        HandoffOutcome::Cancelled => "cancelled in the browser".to_owned(),
        HandoffOutcome::Mismatch => {
            "the official page did not match the expected target".to_owned()
        }
        HandoffOutcome::DraftExists => {
            "the official form already contains different source; nothing was overwritten"
                .to_owned()
        }
        HandoffOutcome::Error => "the browser extension reported an error".to_owned(),
        HandoffOutcome::Filled => unreachable!("filled is not an error"),
    };
    manual_recovery(
        problem,
        AppError::usage(format!("browser handoff {reason}")),
        Some(language),
    )
}

/// Setup-phase failure (bridge unreachable, unsupported bridge,
/// invalid payload): same recovery surface as a form mismatch.
fn handoff_setup_error(
    problem: &ProblemRef,
    language: &crate::parse::submit::LanguageOption,
    reason: String,
) -> AppError {
    manual_recovery(problem, AppError::env(reason), Some(language))
}

/// Bridge round-trip helper: `(status, parsed body)`; transport
/// failures are `Err`.
fn call(result: std::result::Result<ureq::Response, ureq::Error>) -> Result<(u16, Option<Value>)> {
    let resp = match result {
        Ok(resp) | Err(ureq::Error::Status(_, resp)) => resp,
        Err(ureq::Error::Transport(err)) => {
            return Err(AppError::env(format!("bridge request failed: {err}")));
        }
    };
    let status = resp.status();
    let text = resp.into_string().unwrap_or_default();
    Ok((status, serde_json::from_str::<Value>(&text).ok()))
}

fn post(info: &BridgeInfo, path: &str, token: &str, body: &Value) -> Result<(u16, Option<Value>)> {
    call(
        ureq::post(&format!("http://127.0.0.1:{}{path}", info.port))
            .timeout(Duration::from_secs(20))
            .set("Authorization", &format!("Bearer {token}"))
            .set("Content-Type", "application/json")
            .send_string(&body.to_string()),
    )
}

fn get(info: &BridgeInfo, path: &str) -> Result<(u16, Option<Value>)> {
    call(
        ureq::get(&format!("http://127.0.0.1:{}{path}", info.port))
            .timeout(Duration::from_secs(20))
            .set("Authorization", &format!("Bearer {}", info.service_token))
            .call(),
    )
}

/// `POST /submit/handoff` on the (owned or remote) bridge.
fn create_handoff(
    info: &BridgeInfo,
    plan: &SubmitPlan,
    source_sha256: &str,
    expected_account: Option<&str>,
) -> std::result::Result<String, String> {
    let mut body = json!({
        "contest": plan.problem.contest(),
        "task": plan.problem.task(),
        "language_id": plan.language.id,
        "language_name": plan.language.name,
        "source": plan.source_text(),
        "source_sha256": source_sha256,
    });
    if let Some(account) = expected_account {
        body["expected_account"] = json!(account);
    }
    match post(info, "/submit/handoff", &info.service_token, &body) {
        Ok((200, body)) => body
            .and_then(|v| v.get("trial")?.as_str().map(str::to_owned))
            .ok_or_else(|| "bridge returned no trial".to_owned()),
        Ok((404, _)) => Err(
            "the running bridge does not support submit handoff; update atc, run `atc extension`, \
             reload the extension, and retry"
                .to_owned(),
        ),
        Ok((status, _)) => Err(format!("bridge rejected handoff (HTTP {status})")),
        Err(err) => Err(format!("bridge request failed: {err}")),
    }
}

enum PollError {
    Expired,
    Timeout,
    Transport(String),
}

/// Polls `GET /submit/handoff/status` until a terminal outcome, the
/// record disappears (404), or the deadline passes.
fn poll_status(info: &BridgeInfo, trial: &str) -> std::result::Result<HandoffOutcome, PollError> {
    let deadline = Instant::now() + POLL_TIMEOUT;
    loop {
        match get(info, &format!("/submit/handoff/status?trial={trial}")) {
            Ok((200, body)) => {
                let value = body.unwrap_or(Value::Null);
                let status = value.get("status").and_then(Value::as_str).unwrap_or("");
                if let Some(outcome) = HandoffOutcome::parse(status) {
                    return Ok(outcome);
                }
            }
            Ok((404, _)) => return Err(PollError::Expired),
            Ok((status, _)) => return Err(PollError::Transport(format!("HTTP {status}"))),
            Err(err) => return Err(PollError::Transport(err.to_string())),
        }
        if Instant::now() >= deadline {
            return Err(PollError::Timeout);
        }
        std::thread::sleep(POLL_INTERVAL);
    }
}

/// Lowercase hex SHA-256 of the source bytes — the same digest the
/// extension computes in the page before acking `filled`.
fn sha256_hex(source: &str) -> String {
    use std::fmt::Write as _;

    use ring::digest::{SHA256, digest};
    let hash = digest(&SHA256, source.as_bytes());
    hash.as_ref().iter().fold(String::new(), |mut out, b| {
        let _ = write!(out, "{b:02x}");
        out
    })
}

fn now_ms() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| u64::try_from(d.as_millis()).unwrap_or(u64::MAX))
}
