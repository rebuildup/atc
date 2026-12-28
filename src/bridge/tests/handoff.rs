//! Submit-handoff route tests (#874): trial lifecycle, token
//! scoping, and payload validation for `/submit/handoff*`.

use std::time::Duration;

use serde_json::{Value, json};

use super::super::Bridge;
use super::{get, post, post_with, temp_project};

fn handoff_body() -> Value {
    json!({
        "contest": "abc350",
        "task": "abc350_a",
        "language_id": "6900",
        "language_name": "Rust (1.89.0)",
        "source": "fn main() {}",
        "source_sha256": "a".repeat(64),
        "expected_account": "tourist",
    })
}

#[test]
fn handoff_lifecycle_is_trial_scoped() {
    let (_dir, project) = temp_project();
    let bridge = Bridge::start(&project).expect("bridge");
    let info = bridge.info().clone();
    assert_ne!(info.handoff_token, "");
    assert_ne!(info.handoff_token, info.service_token);
    assert_ne!(info.handoff_token, info.state_token);

    // Create + status are service-token routes.
    let (status, body) = post(&info, "/submit/handoff", &handoff_body());
    assert_eq!(status, 200);
    let trial = body.unwrap()["trial"].as_str().unwrap().to_owned();
    let (status, body) = get(&info, &format!("/submit/handoff/status?trial={trial}"));
    assert_eq!(status, 200);
    assert_eq!(body.unwrap()["status"], "pending");

    // Claim/ack are handoff-token-only: the service and state tokens
    // must both be refused so bridge.json alone can never fill a form.
    for token in [&info.service_token, &info.state_token] {
        let (status, _) = post_with(
            &info,
            "/submit/handoff/claim",
            token,
            &json!({"trial": trial}),
        );
        assert_eq!(status, 401, "claim must reject non-handoff token");
        let (status, _) = post_with(
            &info,
            "/submit/handoff/ack",
            token,
            &json!({"trial": trial, "result": "filled"}),
        );
        assert_eq!(status, 401, "ack must reject non-handoff token");
    }
    // And the handoff token reaches nothing else.
    for path in [
        "/state",
        "/submit/handoff",
        "/submit/handoff/status?trial=x",
    ] {
        let result = ureq::get(&format!("http://127.0.0.1:{}{path}", info.port))
            .timeout(Duration::from_secs(5))
            .set("Authorization", &format!("Bearer {}", info.handoff_token))
            .call();
        let status = match result {
            Ok(resp) => resp.status(),
            Err(ureq::Error::Status(code, _)) => code,
            Err(err) => panic!("GET {path} failed: {err}"),
        };
        assert_eq!(status, 401, "handoff token must not reach {path}");
    }

    // Claim delivers the payload exactly once.
    let (status, body) = post_with(
        &info,
        "/submit/handoff/claim",
        &info.handoff_token,
        &json!({"trial": trial}),
    );
    assert_eq!(status, 200);
    let body = body.unwrap();
    assert_eq!(body["contest"], "abc350");
    assert_eq!(body["task"], "abc350_a");
    assert_eq!(body["language_id"], "6900");
    assert_eq!(body["source"], "fn main() {}");
    assert_eq!(body["expected_account"], "tourist");
    assert_eq!(body["source_sha256"], "a".repeat(64));
    // Draft-replace fields default to off/absent (#935).
    assert_eq!(body["allow_replace"], false);
    assert_eq!(body["expected_draft_sha256"], Value::Null);

    // Second claim (replay/second tab) is a conflict, never a refill.
    let (status, _) = post_with(
        &info,
        "/submit/handoff/claim",
        &info.handoff_token,
        &json!({"trial": trial}),
    );
    assert_eq!(status, 409);

    // Claimed state is observable but not terminal.
    let (status, body) = get(&info, &format!("/submit/handoff/status?trial={trial}"));
    assert_eq!(status, 200);
    assert_eq!(body.unwrap()["status"], "claimed");

    // Ack records the outcome; a second ack cannot overwrite it.
    let (status, _) = post_with(
        &info,
        "/submit/handoff/ack",
        &info.handoff_token,
        &json!({"trial": trial, "result": "filled", "source_sha256": "b".repeat(64)}),
    );
    assert_eq!(status, 200);
    let (status, body) = get(&info, &format!("/submit/handoff/status?trial={trial}"));
    assert_eq!(status, 200);
    let body = body.unwrap();
    assert_eq!(body["status"], "filled");
    assert_eq!(body["source_sha256"], "b".repeat(64));
    let (status, _) = post_with(
        &info,
        "/submit/handoff/ack",
        &info.handoff_token,
        &json!({"trial": trial, "result": "error"}),
    );
    assert_eq!(status, 409);
}

#[test]
fn handoff_rejects_bad_payloads_and_unknown_trials() {
    let (_dir, project) = temp_project();
    let bridge = Bridge::start(&project).expect("bridge");
    let info = bridge.info().clone();

    // Missing/invalid fields never mint a trial.
    for body in [
        json!({}),
        json!({"contest": "abc350"}),
        json!({
            "contest": "abc 350",
            "task": "abc350_a",
            "language_id": "1",
            "language_name": "Rust",
            "source": "x",
            "source_sha256": "a".repeat(64),
        }),
        json!({
            "contest": "abc350",
            "task": "abc350_a",
            "language_id": "1",
            "language_name": "Rust",
            "source": "x",
            "source_sha256": "not-hex",
        }),
        json!({
            "contest": "abc350",
            "task": "abc350_a",
            "language_id": "1",
            "language_name": "Rust",
            "source": "x",
            "source_sha256": "a".repeat(64),
            "expected_account": "bad account!",
        }),
    ] {
        let (status, _) = post(&info, "/submit/handoff", &body);
        assert_eq!(status, 400, "payload {body} must be rejected");
    }

    // Unknown trials: claim/ack 404, status 404, ack-before-claim 409.
    let bogus = "0".repeat(48);
    let (status, _) = post_with(
        &info,
        "/submit/handoff/claim",
        &info.handoff_token,
        &json!({"trial": bogus}),
    );
    assert_eq!(status, 404);
    let (status, _) = post_with(
        &info,
        "/submit/handoff/ack",
        &info.handoff_token,
        &json!({"trial": bogus, "result": "filled"}),
    );
    assert_eq!(status, 404);
    let (status, _) = get(&info, &format!("/submit/handoff/status?trial={bogus}"));
    assert_eq!(status, 404);

    let (status, body) = post(&info, "/submit/handoff", &handoff_body());
    assert_eq!(status, 200);
    let trial = body.unwrap()["trial"].as_str().unwrap().to_owned();
    // Ack before claim: the trial is Pending, not awaiting an outcome.
    let (status, _) = post_with(
        &info,
        "/submit/handoff/ack",
        &info.handoff_token,
        &json!({"trial": trial, "result": "filled"}),
    );
    assert_eq!(status, 409);
    // Garbage result values are rejected at parse time.
    let (status, _) = post_with(
        &info,
        "/submit/handoff/claim",
        &info.handoff_token,
        &json!({"trial": trial}),
    );
    assert_eq!(status, 200);
    let (status, _) = post_with(
        &info,
        "/submit/handoff/ack",
        &info.handoff_token,
        &json!({"trial": trial, "result": "submitted"}),
    );
    assert_eq!(status, 400);
}

#[test]
fn handoff_draft_approval_and_outcome_round_trip() {
    let (_dir, project) = temp_project();
    let bridge = Bridge::start(&project).expect("bridge");
    let info = bridge.info().clone();

    // A replace approval flows through create → claim unchanged.
    let mut body = handoff_body();
    body["allow_replace"] = json!(true);
    body["expected_draft_sha256"] = json!("c".repeat(64));
    let (status, body) = post(&info, "/submit/handoff", &body);
    assert_eq!(status, 200);
    let trial = body.unwrap()["trial"].as_str().unwrap().to_owned();
    let (status, body) = post_with(
        &info,
        "/submit/handoff/claim",
        &info.handoff_token,
        &json!({"trial": trial}),
    );
    assert_eq!(status, 200);
    let body = body.unwrap();
    assert_eq!(body["allow_replace"], true);
    assert_eq!(body["expected_draft_sha256"], "c".repeat(64));

    // `draft_changed` is a known result; `draft_sha256` rides the
    // ack into the status snapshot the CLI polls (#935).
    let (status, _) = post_with(
        &info,
        "/submit/handoff/ack",
        &info.handoff_token,
        &json!({
            "trial": trial,
            "result": "draft_changed",
            "draft_sha256": "d".repeat(64),
            "detail": "draft changed since approval",
        }),
    );
    assert_eq!(status, 200);
    let (status, body) = get(&info, &format!("/submit/handoff/status?trial={trial}"));
    assert_eq!(status, 200);
    let body = body.unwrap();
    assert_eq!(body["status"], "draft_changed");
    assert_eq!(body["draft_sha256"], "d".repeat(64));
    assert_eq!(body["detail"], "draft changed since approval");

    // A malformed draft_sha256 in the ack is dropped, never stored.
    let (status, body) = post(&info, "/submit/handoff", &handoff_body());
    assert_eq!(status, 200);
    let trial = body.unwrap()["trial"].as_str().unwrap().to_owned();
    let (status, _) = post_with(
        &info,
        "/submit/handoff/claim",
        &info.handoff_token,
        &json!({"trial": trial}),
    );
    assert_eq!(status, 200);
    let (status, _) = post_with(
        &info,
        "/submit/handoff/ack",
        &info.handoff_token,
        &json!({
            "trial": trial,
            "result": "draft_exists",
            "draft_sha256": "not-hex",
        }),
    );
    assert_eq!(status, 200);
    let (status, body) = get(&info, &format!("/submit/handoff/status?trial={trial}"));
    assert_eq!(status, 200);
    assert_eq!(body.unwrap()["draft_sha256"], Value::Null);
}

#[test]
fn handoff_rejects_malformed_draft_approval() {
    let (_dir, project) = temp_project();
    let bridge = Bridge::start(&project).expect("bridge");
    let info = bridge.info().clone();

    for extra in [
        // Draft-hash binding without allow_replace fails closed.
        json!({"expected_draft_sha256": "b".repeat(64)}),
        // Malformed draft hash is rejected even with allow_replace.
        json!({
            "allow_replace": true,
            "expected_draft_sha256": "not-hex",
        }),
        // Non-string draft hash never degrades to "absent".
        json!({
            "allow_replace": true,
            "expected_draft_sha256": 42,
        }),
    ] {
        let mut body = handoff_body();
        for (key, value) in extra.as_object().expect("object") {
            body[key] = value.clone();
        }
        let (status, _) = post(&info, "/submit/handoff", &body);
        assert_eq!(status, 400, "payload {body} must be rejected");
    }
}
