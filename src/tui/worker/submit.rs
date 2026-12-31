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
/// A draft conflict is terminal here too: the keep/replace choice
/// already happened inside the official page on the same document
/// and trial, so the TUI never re-runs the submit (#935 re-audit).
pub(super) fn run_submit(
    project: &WorkspaceRoot,
    scope: &crate::workspace::Scope,
    plan: &Arc<SubmitPlan>,
    label: &str,
    tx: &Sender<UiMsg>,
) -> crate::error::Result<()> {
    match commands::submit::submit_solution(
        project,
        scope,
        commands::submit::SubmitTarget {
            problem: Some(&plan.problem.key()),
            language: Some(&plan.requested_language),
            // Pin the variant the confirmed plan was built for: a
            // selections.json change between prepare and submit must
            // not silently switch which source is sent.
            runtime: Some(plan.runtime),
        },
        commands::submit::SubmitApproval {
            confirmed: Some(&**plan),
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
            send(
                tx,
                UiMsg::SubmitDraftConflict {
                    message: format!(
                        "not sent — the browser draft was left untouched\n\
                         the submit tab atc opened still holds the existing draft for {} ({}); \
                         nothing on the official form was changed\n\
                         the keep/replace choice is made in the browser's in-page \
                         confirmation; to prepare the saved source instead, edit or \
                         clear the draft there and submit again",
                        conflict.problem.key(),
                        conflict.language
                    ),
                },
            );
        }
    }
    Ok(())
}
