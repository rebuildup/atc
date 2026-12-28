//! Human/JSON rendering and the draft-conflict keep/replace choice
//! for `atc submit` (#935). Kept apart from [`super`] so the command
//! core stays under the module size cap.

use std::io::{self, Write};
use std::time::Duration;

use serde_json::json;

use crate::commands::emit;
use crate::ui::{Ui, fmt_elapsed};

use super::{DraftConflict, PreparedHandoff, SubmitReport};

/// Human/JSON rendering for a completed direct-POST submission.
pub(super) fn report_submitted(ui: Ui, json: bool, report: &SubmitReport, elapsed: Duration) {
    let value = json!({
        "contest": report.problem.contest(),
        "task": report.problem.task(),
        "label": report.problem.label,
        "submission_id": report.submission_id,
        "language": report.language,
        "route": report.route,
        "verdict": report.verdict,
        "execution_time_ms": report.exec_ms,
        "elapsed_ms": u64::try_from(elapsed.as_millis()).unwrap_or(u64::MAX),
        "url": report.url,
    });
    emit(json, &value, || {
        println!(
            "{} {} as {}",
            ui.ok("submitted"),
            ui.cyan(&report.problem.display()),
            report.language
        );
        println!("{}", ui.dim(&format!("route: {}", report.route)));
        let mut line = format!("verdict: {}", ui.verdict(&report.verdict));
        if let Some(ms) = report.exec_ms {
            line.push_str(&format!(" ({}ms)", ui.dim(&ms.to_string())));
        }
        line.push_str(&format!(" {}", ui.dim(&fmt_elapsed(report.elapsed))));
        println!("{line}");
        println!("{}", ui.link(&report.url, &report.url));
    });
}

/// Human/JSON rendering for a prepared (never sent) handoff.
pub(super) fn report_prepared(ui: Ui, json: bool, prepared: &PreparedHandoff, elapsed: Duration) {
    let value = json!({
        "status": "prepared",
        "contest": prepared.problem.contest(),
        "task": prepared.problem.task(),
        "label": prepared.problem.label,
        "language": prepared.language,
        "sent": false,
        "elapsed_ms": u64::try_from(elapsed.as_millis()).unwrap_or(u64::MAX),
        "url": prepared.url,
        "handoff_url": prepared.handoff_url,
    });
    emit(json, &value, || {
        println!(
            "{} {} as {} — prepared in the browser, NOT sent {}",
            ui.ok("handoff"),
            ui.cyan(&prepared.problem.display()),
            prepared.language,
            ui.dim(&fmt_elapsed(prepared.elapsed))
        );
        println!(
            "{}",
            ui.dim(
                "the official form was filled and verified; complete the browser \
                 authentication, verify the selection and source, then click \
                 Submit yourself"
            )
        );
        println!("{}", ui.link(&prepared.url, &prepared.url));
        println!(
            "{}",
            ui.dim(&format!(
                "pairing URL (temporary loopback capability, expires in ~10 min): {}",
                prepared.handoff_url
            ))
        );
    });
}

/// The user's answer to a draft conflict (#935).
pub(super) enum DraftChoice {
    /// Leave the browser draft untouched; nothing was sent.
    Keep,
    /// Overwrite the observed draft with the saved source; carries
    /// the approved draft SHA-256.
    Replace(String),
}

/// Prompts for the keep/replace choice on a TTY. Without an
/// interactive terminal, without `--json`, or when the extension
/// reported no draft hash (an approval could not be bound), the
/// answer is always keep.
pub(super) fn draft_conflict_choice(
    ui: Ui,
    conflict: &DraftConflict,
    interactive: bool,
) -> DraftChoice {
    let Some(sha) = conflict.draft_sha256.clone() else {
        return DraftChoice::Keep;
    };
    if !interactive {
        return DraftChoice::Keep;
    }
    println!(
        "{}",
        ui.dim(&format!(
            "the official form for {} already contains a different draft; nothing was changed",
            conflict.problem.key()
        ))
    );
    print!(
        "  {} keep the draft and stop · {} replace it with the saved source: ",
        ui.cyan("[k]"),
        ui.cyan("[r]")
    );
    let _ = io::stdout().flush();
    let mut line = String::new();
    if io::stdin().read_line(&mut line).is_err() {
        return DraftChoice::Keep;
    }
    match line.trim().to_ascii_lowercase().as_str() {
        "r" | "replace" | "yes" => DraftChoice::Replace(sha),
        _ => DraftChoice::Keep,
    }
}

/// Reports the kept-draft outcome: the form was never touched and
/// nothing was sent. Shared by the prompt path, the non-interactive
/// path, and a second conflict after a replace retry.
pub(super) fn report_draft_conflict(
    ui: Ui,
    json: bool,
    conflict: &DraftConflict,
    interactive: bool,
) {
    if json {
        emit(
            true,
            &json!({
                "status": "draft_conflict",
                "contest": conflict.problem.contest(),
                "task": conflict.problem.task(),
                "label": conflict.problem.label,
                "language": conflict.language,
                "draft_sha256": conflict.draft_sha256,
                "sent": false,
                "url": conflict.problem.url(),
            }),
            || {},
        );
        return;
    }
    println!(
        "{} {} — the browser draft was left untouched",
        ui.err("not sent"),
        ui.cyan(&conflict.problem.display())
    );
    println!(
        "{}",
        ui.dim(&format!(
            "the submit tab atc opened still holds the existing draft for {} ({}); \
             nothing on the official form was changed",
            conflict.problem.key(),
            conflict.language
        ))
    );
    if interactive {
        println!(
            "{}",
            ui.dim(
                "rerun `atc submit` to choose replace, or edit the draft in the browser yourself"
            )
        );
    } else {
        println!(
            "{}",
            ui.dim(
                "no interactive terminal was available for the keep/replace choice; \
                 rerun `atc submit` in a terminal to choose"
            )
        );
    }
}
