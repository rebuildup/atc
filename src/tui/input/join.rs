//! Join modal (`J` / palette) key handling, including the `Tab`
//! language cycle that mirrors CLI `join --language` (design doc
//! §0.1/§0.6). Split from `input.rs` for the 500-line cap.

use crossterm::event::{KeyCode, KeyEvent, KeyModifiers};

use super::push;
use crate::tui::state::{AppState, Overlay};
use crate::tui::worker::Job;
use crate::workspace::runtime::Runtime;

/// Join-modal keys: printable input appends to the target, `Enter`
/// queues `Job::Join`, `Esc` closes. `Tab` cycles the language
/// (`None` workspace default → `rust` → `python` → `pypy` → default);
/// an explicit language reaches the shared join core as
/// `join --language`, so a single-problem join records the variant
/// selection in `.atc/selections.json` exactly like the CLI
/// (design doc §0.1/§0.6).
pub(crate) fn join_key(
    state: &mut AppState,
    key: KeyEvent,
    mut input: String,
    mut language: Option<Runtime>,
) {
    match key.code {
        KeyCode::Esc => state.overlay = Overlay::None,
        KeyCode::Tab => {
            language = next_join_language(language);
            state.overlay = Overlay::Join { input, language };
        }
        KeyCode::Enter => {
            let target = input.trim().to_owned();
            state.overlay = Overlay::None;
            if !target.is_empty() {
                push(state, Job::Join { target, language });
            }
        }
        KeyCode::Backspace => {
            input.pop();
            state.overlay = Overlay::Join { input, language };
        }
        KeyCode::Char(c) if !key.modifiers.contains(KeyModifiers::CONTROL) => {
            input.push(c);
            state.overlay = Overlay::Join { input, language };
        }
        _ => state.overlay = Overlay::Join { input, language },
    }
}

/// `Tab` order for the join modal's language picker: workspace
/// default first, then every runtime (design doc §0.6).
fn next_join_language(current: Option<Runtime>) -> Option<Runtime> {
    match current {
        None => Some(Runtime::Rust),
        Some(Runtime::Rust) => Some(Runtime::Python),
        Some(Runtime::Python) => Some(Runtime::Pypy),
        Some(Runtime::Pypy) => None,
    }
}
