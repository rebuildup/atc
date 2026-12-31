//! Variant picker (`v` / rail badge click) and editor launch (`e`)
//! for the selected problem (design doc §0.6). Split from
//! `input.rs` for the 500-line cap.

use crossterm::event::{KeyCode, KeyEvent};

use crate::activity::results::TestStatus;
use crate::state::WorkspaceRoot;
use crate::tui::state::{AppState, Overlay, ToastKind, VariantRow};
use crate::workspace::variant;
use crate::workspace::variant::VariantRequest;
use crate::workspace::variant::selections;

/// `v`: opens the variant picker for the selected problem, listing
/// `variant::available_variants` with each variant's last local-test
/// verdict. Problems without any variant source only get a warning.
pub(crate) fn open_picker(state: &mut AppState, project: &WorkspaceRoot) {
    let Some(problem) = state.selected_entry().cloned() else {
        state.push_toast(ToastKind::Warn, "no problem selected");
        return;
    };
    let runtimes = variant::available_variants(&problem);
    if runtimes.is_empty() {
        state.push_toast(
            ToastKind::Warn,
            format!("no answer source for {}", problem.key()),
        );
        return;
    }
    let rows: Vec<VariantRow> = runtimes
        .iter()
        .map(|&runtime| VariantRow {
            runtime,
            badge: variant_badge(state, project, &problem, runtime),
        })
        .collect();
    let current = variant::resolve(project, &problem, VariantRequest::default()).ok();
    // Start the cursor on the current variant when there is one.
    let index = current
        .and_then(|rt| rows.iter().position(|row| row.runtime == rt))
        .unwrap_or(0);
    state.overlay = Overlay::VariantPicker {
        problem: problem.key(),
        index,
        rows,
        current,
    };
}

/// `e`: opens the selected problem's selected-variant source in the
/// user's editor (`$VISUAL`/`$EDITOR`/OS default, detached — never
/// blocks or waits, design doc §0.6). An unresolvable variant falls
/// back to the deterministic `source_path()` guess so *some* answer
/// file still opens.
pub(crate) fn open_editor(state: &mut AppState, project: &WorkspaceRoot) {
    let Some(problem) = state.selected_entry().cloned() else {
        state.push_toast(ToastKind::Warn, "no problem selected");
        return;
    };
    let path = variant::resolve(project, &problem, VariantRequest::default()).map_or_else(
        |_| problem.source_path(),
        |runtime| problem.source_path_for(runtime),
    );
    if let Err(err) = crate::tui::editor::open(&path) {
        state.push_toast(ToastKind::Warn, format!("editor failed: {err}"));
    }
}

/// Variant-picker keys: ↑↓/j/k move, Enter/Space persist the choice
/// to `.atc/selections.json`, Esc closes.
pub(crate) fn handle(state: &mut AppState, project: &WorkspaceRoot, key: KeyEvent) {
    let Overlay::VariantPicker {
        problem,
        index,
        rows,
        current,
    } = state.overlay.clone()
    else {
        return;
    };
    match key.code {
        KeyCode::Esc => {
            state.overlay = Overlay::None;
        }
        KeyCode::Up | KeyCode::Char('k') => {
            state.overlay = Overlay::VariantPicker {
                problem,
                index: index.saturating_sub(1),
                rows,
                current,
            };
        }
        KeyCode::Down | KeyCode::Char('j') => {
            state.overlay = Overlay::VariantPicker {
                problem,
                index: (index + 1).min(rows.len().saturating_sub(1)),
                rows,
                current,
            };
        }
        KeyCode::Enter | KeyCode::Char(' ') => {
            let Some(row) = rows.get(index) else {
                state.overlay = Overlay::None;
                return;
            };
            let runtime = row.runtime;
            state.overlay = Overlay::None;
            match selections::set(project, &problem, runtime) {
                Ok(()) => state.push_toast(
                    ToastKind::Success,
                    format!("{} → {}", problem, runtime.as_str()),
                ),
                Err(err) => {
                    state.push_toast(ToastKind::Warn, format!("selection not saved: {err}"));
                }
            }
        }
        _ => {}
    }
}

/// Verdict badge for one variant's stored test entry, mirroring
/// [`AppState::test_label`]'s mapping. `—` when the variant was
/// never tested.
fn variant_badge(
    state: &AppState,
    project: &WorkspaceRoot,
    problem: &crate::workspace::ProblemRef,
    runtime: crate::workspace::runtime::Runtime,
) -> String {
    let Some(entry) = state
        .results
        .get(&problem.key())
        .and_then(|results| results.test_for(runtime))
    else {
        return "—".to_owned();
    };
    let status = entry.status_with_runtime(project, problem, None, runtime);
    let cases_empty = entry.cases.is_empty();
    match status {
        TestStatus::Stale => "STALE".to_owned(),
        TestStatus::Unverified => "UNVERIFIED".to_owned(),
        TestStatus::Partial => "PARTIAL".to_owned(),
        TestStatus::FullWithPartialRerun => "PASS*".to_owned(),
        TestStatus::Full => "PASS".to_owned(),
        TestStatus::Failed(_) if cases_empty => "UNRUN".to_owned(),
        TestStatus::Failed(code) => code,
    }
}
