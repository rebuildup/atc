//! Submit-flow overlay keys: preparing spinner, confirmation, and
//! feedback. A different browser draft is decided by the in-page
//! confirmation on the official submit page — the TUI only reflects
//! the terminal outcome and never re-runs the submit (#935).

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
        _ => {}
    }
}
