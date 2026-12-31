//! Validators and classifiers for the `/state` projection: every
//! helper below converts stored free text into typed, bounded values.
//! Anything unrecognized degrades to a safe constant — never to the
//! raw string.

use serde_json::{Value, json};

use crate::activity::results::TestStatus;

// --- validators / classifiers -------------------------------------------
//
// Everything below converts stored free text into typed, bounded
// values. Anything unrecognized degrades to a safe constant — never
// to the raw string.

/// `contest`/`task` path-safe id token.
pub(super) fn id_token(s: &str) -> bool {
    !s.is_empty()
        && s.len() <= 64
        && s.bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'_' || b == b'-')
}

/// `contest/task` problem key, or `None` when either side is not a
/// safe id (prevents path-ish or oversized keys reaching consumers).
pub(super) fn problem_key_opt(key: Option<&str>) -> Value {
    let Some(key) = key else {
        return Value::Null;
    };
    let Some((contest, task)) = key.split_once('/') else {
        return Value::Null;
    };
    if id_token(contest) && id_token(task) {
        Value::String(format!("{contest}/{task}"))
    } else {
        Value::Null
    }
}

/// Activity kind restricted to the known command set.
pub(super) fn kind_token(kind: &str) -> &'static str {
    match kind {
        "test" => "test",
        "submit" => "submit",
        "join" => "join",
        "get" => "get",
        "login" => "login",
        "doctor" => "doctor",
        _ => "unknown",
    }
}

/// Job origin restricted to known sources.
pub(super) fn source_token(source: &str) -> &'static str {
    match source {
        "cli" => "cli",
        "tui" => "tui",
        _ => "unknown",
    }
}

/// Coarse progress stage derived from the free-text phase. The raw
/// phase is never emitted; consumers get this enum plus `progress`.
pub(super) fn stage_of(phase: &str) -> &'static str {
    let p = phase.to_ascii_lowercase();
    if p.contains("building") {
        "building"
    } else if p.contains("running cases") {
        "running_cases"
    } else if p.contains("waiting for turnstile") || p.contains("waiting for sign-in") {
        "waiting_auth"
    } else if p.contains("judging")
        || p.contains("checking judge")
        || p.contains("submission status")
    {
        "judging"
    } else if p.contains("locating submission")
        || p.contains("posting submission")
        || p.contains("fetching submissions")
    {
        "submitting"
    } else if p.contains("fetching") {
        "fetching"
    } else if p.contains("preparing") || p.contains("skipping") {
        "preparing"
    } else if p == "starting" {
        "starting"
    } else {
        "working"
    }
}

/// Structured progress for `running cases N/M` phases.
pub(super) fn progress_of(phase: &str) -> Value {
    let p = phase.to_ascii_lowercase();
    if let Some(rest) = p.strip_prefix("running cases ")
        && let Some((done, total)) = rest.split_once('/')
        && let (Ok(done), Ok(total)) = (done.trim().parse::<u64>(), total.trim().parse::<u64>())
        && total > 0
    {
        return json!({ "done": done, "total": total });
    }
    Value::Null
}

/// Submission route collapsed to an enum — the raw description is
/// free text and stays server-side.
pub(super) fn route_kind(route: Option<&str>) -> Value {
    match route {
        None => Value::Null,
        Some(r) if r.contains("Turnstile") => Value::String("extension_turnstile".to_owned()),
        Some(r) if r.contains("direct POST") => Value::String("direct_post".to_owned()),
        Some(_) => Value::String("other".to_owned()),
    }
}

/// `TestStatus` → stable token for the extension contract. The
/// verdict detail of `Failed` stays server-side like other free
/// text; consumers only need the freshness class.
pub(super) fn test_status_token(status: &TestStatus) -> &'static str {
    match status {
        TestStatus::Full | TestStatus::FullWithPartialRerun => "full",
        TestStatus::Partial => "partial",
        TestStatus::Failed(_) => "failed",
        TestStatus::Stale => "stale",
        TestStatus::Unverified => "unverified",
    }
}

/// Language display name restricted to the charset real `AtCoder`
/// names use (`C++ (GCC 12.2)`, `Python (PyPy 3.10-v7.3.15)`,
/// `F# (GHC 9.4.7)`): ASCII letters/digits plus `space()+-.#,`.
/// Underscores and everything else are rejected — hostile strings
/// degrade to `null` rather than passing through `bounded_text`.
pub(super) fn language_token(name: &str) -> Value {
    let ok = !name.is_empty()
        && name.chars().count() <= 48
        && name.chars().all(|c| {
            c.is_ascii_alphanumeric() || matches!(c, ' ' | '(' | ')' | '+' | '-' | '.' | ',' | '#')
        });
    if ok {
        Value::String(name.to_owned())
    } else {
        Value::Null
    }
}

/// Verdict token restricted to judge-style labels (`AC`, `WJ`,
/// `12/25`, …); anything else becomes `UNKNOWN`.
pub(super) fn verdict_token(verdict: &str) -> String {
    let ok = !verdict.is_empty()
        && verdict.len() <= 16
        && verdict
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'|' || b == b'/');
    if ok {
        verdict.to_owned()
    } else {
        "UNKNOWN".to_owned()
    }
}

/// Submission id restricted to digits.
pub(super) fn submission_id_opt(id: Option<&str>) -> Option<String> {
    let id = id?;
    if !id.is_empty() && id.len() <= 20 && id.bytes().all(|b| b.is_ascii_digit()) {
        Some(id.to_owned())
    } else {
        None
    }
}

/// `AtCoder` submission-page URL or `null` — anything else is dropped.
pub(super) fn atcoder_url(url: &str) -> Value {
    if url.len() <= 200 && url.starts_with("https://atcoder.jp/") {
        Value::String(url.to_owned())
    } else {
        Value::Null
    }
}

/// Truncate to `max_chars` chars and strip control characters —
/// applied to the few bounded display strings that remain.
pub(super) fn bounded_text(text: &str, max_chars: usize) -> String {
    text.chars()
        .filter(|c| !c.is_control())
        .take(max_chars)
        .collect()
}
