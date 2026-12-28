//! Submit-flow overlay keys: preparing spinner, confirmation,
//! feedback, and the draft-conflict keep/replace choice (#935).

use crossterm::event::{KeyCode, KeyEvent};

use crate::tui::state::{AppState, Overlay, ToastKind};
use crate::tui::worker::Job;

/// Routes one key event for the submit overlays.
pub(super) fn handle(state: &mut AppState, key: KeyEvent) {
    match state.overlay.clone() {
        Overlay::SubmitPreparing { .. } => {
            if matches!(key.code, KeyCode::Esc | KeyCode::Char('n')) {
                state.overlay = Overlay::None;
            }
        }
        Overlay::SubmitConfirm(plan) => match key.code {
            KeyCode::Esc | KeyCode::Char('n') => state.overlay = Overlay::None,
            KeyCode::Enter | KeyCode::Char('y') => {
                state.overlay = Overlay::None;
                super::push(state, Job::Submit(plan));
            }
            _ => {}
        },
        Overlay::SubmitFeedback { browser_url, .. } => match key.code {
            KeyCode::Esc => state.overlay = Overlay::None,
            KeyCode::Char('o') => {
                if let Some(url) = browser_url
                    && let Err(err) = crate::browser::open_url(&url)
                {
                    state.push_toast(ToastKind::Error, err.to_string());
                }
            }
            _ => {}
        },
        Overlay::SubmitDraftChoice { plan, draft_sha256 } => match key.code {
            KeyCode::Esc | KeyCode::Char('k' | 'n') => {
                state.overlay = Overlay::SubmitFeedback {
                    message: format!(
                        "not sent — the browser draft was left untouched\n\
                         the submit tab atc opened still holds the existing draft for {} ({}); \
                         nothing on the official form was changed\n\
                         press s to submit again and choose replace, or edit the draft in the browser yourself",
                        plan.problem.key(),
                        plan.language.name
                    ),
                    browser_url: None,
                };
            }
            KeyCode::Char('r' | 'R') => {
                state.overlay = Overlay::None;
                match draft_sha256 {
                    Some(sha) => super::push(
                        state,
                        Job::SubmitReplace {
                            plan,
                            draft_sha256: sha,
                        },
                    ),
                    None => state.push_toast(
                        ToastKind::Warn,
                        "no draft hash was reported; the draft was kept — replace is unavailable",
                    ),
                }
            }
            _ => {}
        },
        _ => {}
    }
}
