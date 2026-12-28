//! Submit-handoff routes (`/submit/handoff*`): the trial-bound
//! protocol that lets the paired extension prepare the official
//! submit form in the user's browser when the form requires
//! browser-side authentication (#874).
//!
//! Lifecycle: `POST /submit/handoff` (service token) stores a
//! pending record and returns a trial id; the extension claims it
//! once via `POST /submit/handoff/claim` (handoff token only — the
//! browser-held capability from the URL fragment), receives the
//! payload exactly once, fills the official form, and reports the
//! outcome via `POST /submit/handoff/ack`. The CLI polls
//! `GET /submit/handoff/status` (service token) until the record is
//! acked or the TTL sweeps it.
//!
//! The payload — including the source — lives only in this bridge
//! instance's memory: it is never written to `.atc/`, never placed
//! in a URL or log line, and is returned exactly once by `claim`.
//! Records expire after [`HANDOFF_TTL_MS`]; a restarted bridge
//! forgets every trial, so a stale handoff URL can never fill a
//! form against an attempt that no longer exists.

use std::collections::HashMap;
use std::net::TcpStream;

use serde_json::{Value, json};

use super::http::write_json;
use super::{HANDOFF_TTL_MS, MAX_HANDOFFS, Shared, random_token};
use crate::activity::now_ms;
use crate::error::Result;

/// Outcome values the extension may ack. `filled` means the form
/// fields were written and read back verified — it does *not* mean
/// anything was submitted; the user still completes authentication
/// and clicks Submit on the official page.
const KNOWN_RESULTS: &[&str] = &[
    "filled",
    "cancelled",
    "mismatch",
    "draft_exists",
    "draft_changed",
    "error",
];

/// One pending/claimed/acked handoff attempt.
#[derive(Clone)]
pub struct HandoffRecord {
    /// Creation time, unix ms — drives the TTL sweep.
    pub created_at_ms: u64,
    /// Contest id (e.g. `abc350`).
    pub contest: String,
    /// Task screen name (e.g. `abc350_a`).
    pub task: String,
    /// Official `data.LanguageId` option value.
    pub language_id: String,
    /// Official language display name, for the extension's
    /// option-text verification.
    pub language_name: String,
    /// Local source to place in the editor (memory only).
    pub source: String,
    /// Expected signed-in account handle when known.
    pub expected_account: Option<String>,
    /// Hex SHA-256 of `source`, verified by the extension after
    /// filling so a truncated/edited write can never ack `filled`.
    /// The digest covers the LF-normalized source — line-ending
    /// normalization is part of the handoff identity (#935).
    pub source_sha256: String,
    /// User-approved draft replacement (#935): when true the
    /// extension may overwrite a *different* existing draft, bound
    /// to [`Self::expected_draft_sha256`].
    pub allow_replace: bool,
    /// SHA-256 of the LF-normalized draft the user approved
    /// replacing; the extension refuses to write when the observed
    /// draft no longer matches.
    pub expected_draft_sha256: Option<String>,
    /// Lifecycle state.
    pub status: HandoffStatus,
}

/// Handoff lifecycle: `Pending` → `Claimed` (payload delivered) →
/// `Done` (outcome acked). `Claimed` without an ack still resolves
/// to `pending`-like polling until the TTL.
#[derive(Clone)]
pub enum HandoffStatus {
    /// Created, not yet claimed by the extension.
    Pending,
    /// Payload delivered once; awaiting the outcome ack.
    Claimed,
    /// Terminal outcome reported by the extension.
    Done {
        /// One of [`KNOWN_RESULTS`].
        result: String,
        /// SHA-256 the extension read back, when reported.
        source_sha256: Option<String>,
        /// SHA-256 of the draft observed at decision time, reported
        /// with `draft_exists`/`draft_changed` so the CLI can bind a
        /// replace approval to exactly that draft (#935).
        draft_sha256: Option<String>,
        /// Short machine-safe detail (no source, no secrets).
        detail: Option<String>,
    },
}

/// In-memory handoff store; records never touch disk.
#[derive(Default)]
pub struct HandoffSlot {
    /// Live records keyed by unguessable trial id.
    pub records: HashMap<String, HandoffRecord>,
}

/// Fields accepted by `POST /submit/handoff`.
pub struct HandoffRequest {
    /// See [`HandoffRecord`].
    pub contest: String,
    /// See [`HandoffRecord`].
    pub task: String,
    /// See [`HandoffRecord`].
    pub language_id: String,
    /// See [`HandoffRecord`].
    pub language_name: String,
    /// See [`HandoffRecord`].
    pub source: String,
    /// See [`HandoffRecord`].
    pub expected_account: Option<String>,
    /// See [`HandoffRecord`].
    pub source_sha256: String,
    /// See [`HandoffRecord`].
    pub allow_replace: bool,
    /// See [`HandoffRecord`].
    pub expected_draft_sha256: Option<String>,
}

/// Drops records older than [`HANDOFF_TTL_MS`]; called under the
/// handoff lock by every accessor.
fn sweep(slot: &mut HandoffSlot) {
    let now = now_ms();
    slot.records
        .retain(|_, r| now.saturating_sub(r.created_at_ms) <= HANDOFF_TTL_MS);
}

fn safe_id(value: &str, max: usize) -> bool {
    !value.is_empty()
        && value.len() <= max
        && value
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'_' || b == b'-')
}

fn sha256_hex(value: &str) -> bool {
    value.len() == 64
        && value
            .bytes()
            .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
}

/// Validates and stores a handoff request, returning the minted
/// trial id. `Err` carries the HTTP status + message for the route.
fn create_state(state: &Shared, req: HandoffRequest) -> std::result::Result<String, (u16, String)> {
    if !safe_id(&req.contest, 64)
        || !safe_id(&req.task, 64)
        || !safe_id(&req.language_id, 32)
        || req.language_name.is_empty()
        || req.language_name.len() > 128
        || req.language_name.chars().any(char::is_control)
        || req.source.len() > 512 * 1024
        || !sha256_hex(&req.source_sha256)
        || req
            .expected_account
            .as_deref()
            .is_some_and(|a| !safe_id(a, 64))
        // A draft-hash binding without the replace flag is a
        // malformed approval — fail closed (#935).
        || (req.expected_draft_sha256.is_some() && !req.allow_replace)
        || req
            .expected_draft_sha256
            .as_deref()
            .is_some_and(|s| !sha256_hex(s))
    {
        return Err((400, "invalid handoff payload".to_owned()));
    }
    let trial = random_token().map_err(|e| (500, e.to_string()))?;
    let mut guard = state
        .handoffs
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    sweep(&mut guard);
    if guard.records.len() >= MAX_HANDOFFS {
        return Err((429, "too many pending handoffs".to_owned()));
    }
    guard.records.insert(
        trial.clone(),
        HandoffRecord {
            created_at_ms: now_ms(),
            contest: req.contest,
            task: req.task,
            language_id: req.language_id,
            language_name: req.language_name,
            source: req.source,
            expected_account: req.expected_account,
            source_sha256: req.source_sha256,
            allow_replace: req.allow_replace,
            expected_draft_sha256: req.expected_draft_sha256,
            status: HandoffStatus::Pending,
        },
    );
    Ok(trial)
}

/// `POST /submit/handoff` → `{trial}`: registers a pending form
/// preparation for the extension to claim.
pub(super) fn route_create(state: &Shared, body: &[u8], stream: &mut TcpStream) -> Result<()> {
    let parsed = serde_json::from_slice::<Value>(body).ok().and_then(|v| {
        let get = |key: &str| v.get(key).and_then(Value::as_str).map(str::to_owned);
        // `expected_draft_sha256` present-but-not-a-string must fail
        // the parse (→ 400), never silently degrade to "absent".
        let expected_draft_sha256 = match v.get("expected_draft_sha256") {
            None | Some(Value::Null) => None,
            Some(val) => Some(val.as_str()?.to_owned()),
        };
        Some(HandoffRequest {
            contest: get("contest")?,
            task: get("task")?,
            language_id: get("language_id")?,
            language_name: get("language_name")?,
            source: get("source")?,
            expected_account: get("expected_account"),
            source_sha256: get("source_sha256")?,
            allow_replace: v
                .get("allow_replace")
                .and_then(Value::as_bool)
                .unwrap_or(false),
            expected_draft_sha256,
        })
    });
    match parsed {
        Some(req) => match create_state(state, req) {
            Ok(trial) => write_json(stream, 200, &json!({"trial": trial})),
            Err((status, error)) => write_json(stream, status, &json!({"error": error})),
        },
        None => write_json(stream, 400, &json!({"error": "invalid handoff payload"})),
    }
}

/// Status snapshot for the CLI poll. `pending`/`claimed` keep the
/// caller waiting; terminal outcomes carry `result` (+ optional
/// `detail`). Unknown or swept trials are 404.
pub(super) fn route_status(query: &str, state: &Shared, stream: &mut TcpStream) -> Result<()> {
    let trial = query
        .split('&')
        .find_map(|pair| pair.strip_prefix("trial=").map(str::to_owned));
    let Some(trial) = trial.filter(|t| !t.is_empty()) else {
        return write_json(stream, 400, &json!({"error": "missing trial"}));
    };
    let mut guard = state
        .handoffs
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    sweep(&mut guard);
    let Some(record) = guard.records.get(&trial) else {
        return write_json(stream, 404, &json!({"error": "unknown or expired trial"}));
    };
    match &record.status {
        HandoffStatus::Pending => write_json(stream, 200, &json!({"status": "pending"})),
        HandoffStatus::Claimed => write_json(stream, 200, &json!({"status": "claimed"})),
        HandoffStatus::Done {
            result,
            source_sha256,
            draft_sha256,
            detail,
        } => write_json(
            stream,
            200,
            &json!({
                "status": result,
                "source_sha256": source_sha256,
                "draft_sha256": draft_sha256,
                "detail": detail,
            }),
        ),
    }
}

/// `POST /submit/handoff/claim` → payload once. Atomically flips
/// `Pending` → `Claimed`; a second claim (another tab, a replayed
/// request) gets 409, an unknown/expired trial 404.
pub(super) fn route_claim(state: &Shared, body: &[u8], stream: &mut TcpStream) -> Result<()> {
    let trial = serde_json::from_slice::<Value>(body)
        .ok()
        .and_then(|v| v.get("trial").and_then(Value::as_str).map(str::to_owned));
    let Some(trial) = trial.filter(|t| !t.is_empty()) else {
        return write_json(stream, 400, &json!({"error": "missing trial"}));
    };
    let mut guard = state
        .handoffs
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    sweep(&mut guard);
    let Some(record) = guard.records.get_mut(&trial) else {
        return write_json(stream, 404, &json!({"error": "unknown or expired trial"}));
    };
    if !matches!(record.status, HandoffStatus::Pending) {
        return write_json(stream, 409, &json!({"error": "trial already claimed"}));
    }
    record.status = HandoffStatus::Claimed;
    write_json(
        stream,
        200,
        &json!({
            "contest": record.contest,
            "task": record.task,
            "language_id": record.language_id,
            "language_name": record.language_name,
            "source": record.source,
            "expected_account": record.expected_account,
            "source_sha256": record.source_sha256,
            "allow_replace": record.allow_replace,
            "expected_draft_sha256": record.expected_draft_sha256,
        }),
    )
}

/// `POST /submit/handoff/ack` `{trial, result, source_sha256?,
/// draft_sha256?, detail?}`: records the extension's outcome exactly once. A second
/// ack (or an ack for a pending/unknown trial) is rejected so a
/// stale tab can never overwrite the real outcome.
pub(super) fn route_ack(state: &Shared, body: &[u8], stream: &mut TcpStream) -> Result<()> {
    let parsed = serde_json::from_slice::<Value>(body).ok().and_then(|v| {
        let trial = v.get("trial")?.as_str()?.to_owned();
        let result = v.get("result")?.as_str()?.to_owned();
        if !KNOWN_RESULTS.contains(&result.as_str()) {
            return None;
        }
        let detail = v
            .get("detail")
            .and_then(Value::as_str)
            .map(|d| d.chars().take(200).collect::<String>());
        let sha = v
            .get("source_sha256")
            .and_then(Value::as_str)
            .filter(|s| sha256_hex(s))
            .map(str::to_owned);
        let draft_sha = v
            .get("draft_sha256")
            .and_then(Value::as_str)
            .filter(|s| sha256_hex(s))
            .map(str::to_owned);
        Some((trial, result, sha, draft_sha, detail))
    });
    let Some((trial, result, sha, draft_sha, detail)) = parsed else {
        return write_json(stream, 400, &json!({"error": "invalid ack"}));
    };
    let mut guard = state
        .handoffs
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    sweep(&mut guard);
    let Some(record) = guard.records.get_mut(&trial) else {
        return write_json(stream, 404, &json!({"error": "unknown or expired trial"}));
    };
    if !matches!(record.status, HandoffStatus::Claimed) {
        return write_json(stream, 409, &json!({"error": "trial not awaiting ack"}));
    }
    record.status = HandoffStatus::Done {
        result,
        source_sha256: sha,
        draft_sha256: draft_sha,
        detail,
    };
    write_json(stream, 200, &json!({"ok": true}))
}
