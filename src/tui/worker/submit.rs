//! Submit job execution: runs the confirmed plan through the shared
//! submit core and reports the outcome to the dashboard (#874, #935).

use std::sync::Arc;
use std::sync::mpsc::Sender;

use crate::commands;
use crate::commands::submit::SubmitPlan;
use crate::state::WorkspaceRoot;
use crate::tui::state::ToastKind;
use crate::tui::worker::{UiMsg, forward_note, send};

/// Runs a confirmed submit plan and reports the outcome: a direct
/// POST gets the usual success toast, a prepared browser handoff
/// (#874) opens the feedback modal instead — it is *not* a submission.
pub(super) fn run_submit(
    project: &WorkspaceRoot,
    scope: &crate::workspace::Scope,
    plan: &Arc<SubmitPlan>,
    label: &str,
    draft_approval: Option<&str>,
    tx: &Sender<UiMsg>,
) -> crate::error::Result<()> {
    match commands::submit::submit_solution(
        project,
        scope,
        Some(&plan.problem.key()),
        Some(&plan.requested_language),
        commands::submit::SubmitApproval {
            confirmed: Some(&**plan),
            draft: draft_approval,
        },
        &|_| {},
        &|note| forward_note(tx, note),
    )? {
        commands::submit::SubmitOutcome::Submitted(_) => send(
            tx,
            UiMsg::Toast {
                kind: ToastKind::Success,
                text: format!("{label} finished"),
            },
        ),
        commands::submit::SubmitOutcome::PreparedHandoff(prepared) => {
            send(
                tx,
                UiMsg::SubmitHandoff {
                    message: format!(
                        "not sent — prepared in browser: {} as {}\n\
                         the official form was filled and verified; complete the \
                         browser authentication, verify the selection and source, \
                         then click Submit yourself",
                        prepared.problem.key(),
                        prepared.language
                    ),
                    browser_url: Some(prepared.handoff_url.clone()),
                },
            );
        }
        commands::submit::SubmitOutcome::DraftConflict(conflict) => {
            // The form was not touched; the modal offers keep or a
            // hash-bound replace (#935).
            send(
                tx,
                UiMsg::SubmitDraftChoice {
                    plan: plan.clone(),
                    draft_sha256: conflict.draft_sha256,
                },
            );
        }
    }
    Ok(())
}
