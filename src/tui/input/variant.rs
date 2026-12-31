//! Variant picker (`v` / rail badge click) and editor launch (`e`)
//! for the selected problem (design doc §0.6). Split from
//! `input.rs` for the 500-line cap.

use crossterm::event::{KeyCode, KeyEvent};

use super::push;
use crate::activity::results::TestStatus;
use crate::state::WorkspaceRoot;
use crate::tui::state::{AppState, Overlay, ToastKind, VariantRow};
use crate::workspace::runtime::Runtime;
use crate::workspace::variant;
use crate::workspace::variant::VariantRequest;
use crate::workspace::variant::selections;

/// Every runtime the picker can offer, in display order. Python and
/// `PyPy` share the `.py` source, so they are separate rows only when
/// the source exists — or as two fetch targets when it does not.
const ALL_RUNTIMES: [Runtime; 3] = [Runtime::Rust, Runtime::Python, Runtime::Pypy];

/// `v`: opens the variant picker for the selected problem. Rows
/// cover every runtime: existing variants show their last local-test
/// verdict, not-yet-created languages are marked `created: false`
/// and fetch their source through the join core on Enter — adding
/// another language to an existing problem never leaves the TUI
/// (design doc §0.6). Problems whose task can never carry a source
/// (statement-only `_ex`) and have none still only get a warning.
pub(crate) fn open_picker(state: &mut AppState, project: &WorkspaceRoot) {
    let Some(problem) = state.selected_entry().cloned() else {
        state.push_toast(ToastKind::Warn, "no problem selected");
        return;
    };
    let available = variant::available_variants(&problem);
    let has_py = available.contains(&Runtime::Python);
    let created = |runtime: Runtime| match runtime {
        Runtime::Rust => available.contains(&Runtime::Rust),
        Runtime::Python | Runtime::Pypy => has_py,
    };
    let rows: Vec<VariantRow> = ALL_RUNTIMES
        .iter()
        .map(|&runtime| VariantRow {
            runtime,
            created: created(runtime),
            badge: if created(runtime) {
                variant_badge(state, project, &problem, runtime)
            } else {
                "—".to_owned()
            },
        })
        .collect();
    if rows.iter().all(|row| !row.created)
        && crate::workspace::materialize::is_statement_only(problem.task())
    {
        state.push_toast(
            ToastKind::Warn,
            format!("no answer source for {}", problem.key()),
        );
        return;
    }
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

/// `e`: queues the selected problem's selected-variant source for
/// the configured editor (`$VISUAL`/`$EDITOR`/OS default). The run
/// loop suspends the dashboard, runs the editor on the tty, and
/// restores — terminal editors like `vim` work (design doc §0.6).
/// An unresolvable variant (ambiguous sources, no source at all)
/// never falls back to an arbitrary `.rs`/`.py`: the variant picker
/// opens instead so the user picks or fetches a variant explicitly.
pub(crate) fn open_editor(state: &mut AppState, project: &WorkspaceRoot) {
    let Some(problem) = state.selected_entry().cloned() else {
        state.push_toast(ToastKind::Warn, "no problem selected");
        return;
    };
    match variant::resolve(project, &problem, VariantRequest::default()) {
        Ok(runtime) => {
            state.editor_request = Some(problem.source_path_for(runtime));
        }
        Err(err) => {
            open_picker(state, project);
            if !matches!(state.overlay, Overlay::VariantPicker { .. }) {
                state.push_toast(
                    ToastKind::Warn,
                    format!("cannot resolve a variant for {}: {err}", problem.key()),
                );
            }
        }
    }
}

/// Variant-picker keys: ↑↓/j/k move, Enter/Space persist an existing
/// variant's choice to `.atc/selections.json` — or, for a runtime
/// whose source does not exist yet, queue a single-problem join in
/// that language so the shared commit records the selection
/// (design doc §0.1/§0.6). Esc closes.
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
            let created = row.created;
            state.overlay = Overlay::None;
            if created {
                match selections::set(project, &problem, runtime) {
                    Ok(()) => state.push_toast(
                        ToastKind::Success,
                        format!("{} → {}", problem, runtime.as_str()),
                    ),
                    Err(err) => {
                        state.push_toast(ToastKind::Warn, format!("selection not saved: {err}"));
                    }
                }
                return;
            }
            // Fetch the missing variant through the same join core
            // the CLI and the `J` modal use: the problem URL parses
            // unambiguously back to `(contest, task)`, and the
            // explicit language makes the commit record the
            // selection once the source lands.
            let target = state
                .problems
                .iter()
                .find(|entry| entry.key() == problem)
                .map(|entry| {
                    let url = entry.url();
                    if url.is_empty() {
                        entry.task().to_owned()
                    } else {
                        url.to_owned()
                    }
                });
            match target {
                Some(target) => push(
                    state,
                    crate::tui::worker::Job::Join {
                        target,
                        language: Some(runtime),
                    },
                ),
                None => state.push_toast(
                    ToastKind::Warn,
                    format!(
                        "{problem} is no longer joined; cannot fetch {}",
                        runtime.as_str()
                    ),
                ),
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
