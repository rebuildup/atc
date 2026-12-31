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

/// Terminal result of [`run`]: either the form was prepared and
/// verified, or the user kept a different existing draft at the
/// in-page confirmation (#935).
#[derive(Debug)]
pub(crate) enum HandoffResult {
    /// Form fields written and read-back verified; not submitted.
    /// Boxed: `PreparedHandoff` is large next to `DraftConflict`.
    Prepared(Box<PreparedHandoff>),
    /// The form already held different source and the in-page
    /// confirmation kept it; nothing was changed. `draft_sha256`
    /// identifies the exact draft the user kept for reporting.
    DraftConflict {
        /// SHA-256 of the LF-normalized observed draft.
        draft_sha256: Option<String>,
    },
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
    /// The form already held different source; the in-page
    /// confirmation kept it (or timed out). Carries the observed
    /// draft hash for the conflict report (#935).
    DraftExists {
        /// SHA-256 of the LF-normalized observed draft, when reported.
        draft_sha256: Option<String>,
    },
    /// The draft drifted from the snapshot shown at the in-page
    /// confirmation; nothing was overwritten. `detail` is the
    /// extension's machine-safe phase note when the bridge forwarded
    /// one, so the CLI does not mislabel every drift as a confirmation
    /// failure (#935 real-form re-audit).
    DraftChanged {
        /// Short phase detail reported by the extension.
        detail: Option<String>,
    },
    /// Extension-side failure.
    Error,
}

impl HandoffOutcome {
    fn parse(status: &str, draft_sha256: Option<String>, detail: Option<String>) -> Option<Self> {
        match status {
            "filled" => Some(Self::Filled),
            "cancelled" => Some(Self::Cancelled),
            "mismatch" => Some(Self::Mismatch),
            "draft_exists" => Some(Self::DraftExists { draft_sha256 }),
            "draft_changed" => Some(Self::DraftChanged { detail }),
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
/// In-page keep/replace confirmation window. When it lapses the
/// extension resolves to keep — the safe outcome — and reports the
/// observed draft hash for the CLI/TUI conflict report.
const CONFIRM_TIMEOUT_MS: u64 = 120_000;

/// Runs the handoff flow for a `requires_browser` form. Returns the
/// prepared report on `filled`; a different existing draft the user
/// kept surfaces as [`HandoffResult::DraftConflict`]; every other
/// terminal state is a `not sent` error carrying the problem URL and
/// manual copy instructions.
///
/// The keep/replace decision for a different existing draft is made
/// by the user inside the official page itself (#935 re-audit): the
/// extension shows an in-page confirmation on the same document and
/// trial, so no approval ever travels through CLI/TUI or the bridge.
///
/// # Errors
///
/// Bridge/transport failures, unsupported bridge, timeout, or a
/// non-`filled`/non-conflict outcome — all reported as `not sent`.
pub(crate) fn run(
    root: &WorkspaceRoot,
    plan: &SubmitPlan,
    client: &Client,
    phase: &(dyn Fn(&str) + Sync),
    note: &(dyn Fn(&str) + Sync),
) -> Result<HandoffResult> {
    let started = Instant::now();
    plan.verify_source()?;
    let slot = crate::bridge::ensure(root).map_err(|err| {
        manual_recovery(
            &plan.problem,
            AppError::env(format!(
                "cannot reach the atc bridge for browser handoff ({err})"
            )),
            Some(&plan.language),
            plan.runtime,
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
            plan.runtime,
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
    // Handoff source identity is LF-normalized: the extension
    // normalizes the payload, the browser draft, and the read-back
    // identically, so a Windows CRLF file and an LF editor draft are
    // the same bytes (#935). `plan.verify_source()` above still
    // guards the raw local file — this hash is transport integrity
    // for the normalized text only.
    let normalized = normalize_source(plan.source_text());
    let source_sha256 = sha256_hex(&normalized);
    phase("registering browser handoff");
    let trial = create_handoff(
        &info,
        plan,
        &normalized,
        &source_sha256,
        expected_account.as_deref(),
    )
    .map_err(|err| handoff_setup_error(&plan.problem, &plan.language, plan.runtime, err))?;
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
            plan.runtime,
            "the handoff expired or the bridge restarted; run `atc submit` again".to_owned(),
        ),
        PollError::Timeout => manual_recovery(
            &plan.problem,
            AppError::env(
                "no browser extension claimed the handoff in time; check the submit tab \
                     atc opened — the extension may still complete it there, and the \
                     official submissions page shows whether anything was sent",
            ),
            Some(&plan.language),
            plan.runtime,
        ),
        PollError::Transport(message) => handoff_setup_error(
            &plan.problem,
            &plan.language,
            plan.runtime,
            format!("handoff status poll failed ({message})"),
        ),
    })?;
    match outcome {
        HandoffOutcome::Filled => Ok(HandoffResult::Prepared(Box::new(PreparedHandoff {
            problem: plan.problem.clone(),
            language: plan.language.name.clone(),
            url: plan.problem.url().to_owned(),
            handoff_url,
            elapsed: started.elapsed(),
        }))),
        HandoffOutcome::DraftExists { draft_sha256 } => {
            Ok(HandoffResult::DraftConflict { draft_sha256 })
        }
        other => Err(outcome_error(
            &plan.problem,
            &plan.language,
            plan.runtime,
            other,
        )),
    }
}

/// `not sent` error for a non-`filled` terminal outcome, with the
/// manual copy instructions every failure path shares.
fn outcome_error(
    problem: &ProblemRef,
    language: &crate::parse::submit::LanguageOption,
    runtime: crate::workspace::runtime::Runtime,
    outcome: HandoffOutcome,
) -> AppError {
    let reason = match outcome {
        HandoffOutcome::Cancelled => "cancelled in the browser".to_owned(),
        HandoffOutcome::Mismatch => {
            "the official page did not match the expected target".to_owned()
        }
        HandoffOutcome::DraftExists { .. } => {
            // Unreachable: `run` returns DraftConflict for this
            // outcome; kept for exhaustiveness.
            "the official form already contains different source; nothing was overwritten"
                .to_owned()
        }
        HandoffOutcome::DraftChanged { detail } => {
            detail.filter(|d| !d.is_empty()).unwrap_or_else(|| {
                "the browser draft changed while atc was preparing the form".to_owned()
            })
        }
        HandoffOutcome::Error => "the browser extension reported an error".to_owned(),
        HandoffOutcome::Filled => unreachable!("filled is not an error"),
    };
    manual_recovery(
        problem,
        AppError::usage(format!("browser handoff {reason}")),
        Some(language),
        runtime,
    )
}

/// Setup-phase failure (bridge unreachable, unsupported bridge,
/// invalid payload): same recovery surface as a form mismatch.
fn handoff_setup_error(
    problem: &ProblemRef,
    language: &crate::parse::submit::LanguageOption,
    runtime: crate::workspace::runtime::Runtime,
    reason: String,
) -> AppError {
    manual_recovery(problem, AppError::env(reason), Some(language), runtime)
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

/// `POST /submit/handoff` on the (owned or remote) bridge. `source`
/// is the LF-normalized text. No draft-replace approval is ever sent:
/// the keep/replace decision happens inside the official page on the
/// same document and trial (#935 re-audit).
fn create_handoff(
    info: &BridgeInfo,
    plan: &SubmitPlan,
    source: &str,
    source_sha256: &str,
    expected_account: Option<&str>,
) -> std::result::Result<String, String> {
    let mut body = json!({
        "contest": plan.problem.contest(),
        "task": plan.problem.task(),
        "language_id": plan.language.id,
        "language_name": plan.language.name,
        "source": source,
        "source_sha256": source_sha256,
        "confirm_timeout_ms": CONFIRM_TIMEOUT_MS,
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
                // The bridge only forwards well-formed digests; the
                // extra check keeps a forged/malformed peer from
                // smuggling an unbound approval upward.
                let draft_sha256 = value
                    .get("draft_sha256")
                    .and_then(Value::as_str)
                    .filter(|s| is_sha256_hex(s))
                    .map(str::to_owned);
                let detail = value
                    .get("detail")
                    .and_then(Value::as_str)
                    .map(str::to_owned);
                if let Some(outcome) = HandoffOutcome::parse(status, draft_sha256, detail) {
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

/// Lowercase hex SHA-256 digest check (64 chars, `[0-9a-f]`).
fn is_sha256_hex(value: &str) -> bool {
    value.len() == 64
        && value
            .bytes()
            .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
}

/// LF-normalizes line endings for the handoff payload: `\r\n` and
/// lone `\r` both become `\n`, matching the extension's
/// `s.replace(/\r\n?/g, '\n')`. The browser write target, the draft
/// comparison, and the read-back hash all share this identity, so a
/// CRLF local file and an LF editor draft compare equal (#935).
fn normalize_source(source: &str) -> String {
    source.replace("\r\n", "\n").replace('\r', "\n")
}

/// Lowercase hex SHA-256 of the source bytes — the same digest the
/// extension computes in the page before acking `filled`. Applied to
/// the LF-normalized source (see [`normalize_source`]).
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

#[cfg(test)]
mod tests {
    use super::{HandoffOutcome, normalize_source};

    #[test]
    fn outcome_parse_covers_draft_states() {
        let sha = "a".repeat(64);
        assert_eq!(
            HandoffOutcome::parse("draft_exists", Some(sha.clone()), None),
            Some(HandoffOutcome::DraftExists {
                draft_sha256: Some(sha.clone())
            })
        );
        assert_eq!(
            HandoffOutcome::parse("draft_exists", None, None),
            Some(HandoffOutcome::DraftExists { draft_sha256: None })
        );
        assert_eq!(
            HandoffOutcome::parse(
                "draft_changed",
                None,
                Some("source changed during preparation".to_owned())
            ),
            Some(HandoffOutcome::DraftChanged {
                detail: Some("source changed during preparation".to_owned())
            })
        );
        assert_eq!(
            HandoffOutcome::parse("filled", None, None),
            Some(HandoffOutcome::Filled)
        );
        assert_eq!(HandoffOutcome::parse("bogus", None, None), None);
    }

    #[test]
    fn normalize_source_makes_crlf_lf_equivalent() {
        assert_eq!(normalize_source("a\r\nb\rc\nd"), "a\nb\nc\nd");
        assert_eq!(normalize_source("a\nb\n"), "a\nb\n");
        // The digest identity: CRLF and LF forms hash identically.
        assert_eq!(
            super::sha256_hex(&normalize_source("x\r\ny\r\n")),
            super::sha256_hex(&normalize_source("x\ny\n"))
        );
    }
}
