//! Human/JSON rendering for `atc submit` outcomes (#935). Kept apart
//! from [`super`] so the command core stays under the module size cap.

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

/// Reports the kept-draft outcome: the in-page confirmation kept the
/// browser draft (or timed out) and nothing was sent or changed.
pub(super) fn report_draft_conflict(ui: Ui, json: bool, conflict: &DraftConflict) {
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
    println!(
        "{}",
        ui.dim(
            "the keep/replace choice is made in the browser's in-page confirmation; \
             to prepare the saved source instead, edit or clear the draft there and \
             run `atc submit` again"
        )
    );
}
