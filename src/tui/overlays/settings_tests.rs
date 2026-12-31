use super::*;
use crate::tui::state::fixture_state;

/// A config value outside the preset list (custom `language`
/// override) must survive the first cycle: `+1` lands on the
/// first option, `-1` on the last — never silently on index 1.
#[test]
fn cycle_from_unknown_value_goes_to_endpoint() {
    let mut state = fixture_state(&["a"]);
    state.config.language = "Python (CPython 3.13.7)".to_owned();
    assert!(cycle(&mut state, 0, 0, 1));
    assert_eq!(state.config.language, "");

    let mut state = fixture_state(&["a"]);
    state.config.language = "Python (CPython 3.13.7)".to_owned();
    assert!(cycle(&mut state, 0, 0, -1));
    assert_eq!(state.config.language, "rust");
}

/// `auto` (unset `language`) and the runtime keyword cycle with
/// wraparound for a Rust workspace.
#[test]
fn cycle_language_auto_and_runtime_key() {
    let mut state = fixture_state(&["a"]);
    assert_eq!(state.config.language, "");
    cycle(&mut state, 0, 0, 1);
    assert_eq!(state.config.language, "rust");
    cycle(&mut state, 0, 0, 1);
    assert_eq!(state.config.language, "");
    cycle(&mut state, 0, 0, -1);
    assert_eq!(state.config.language, "rust");
}

/// Python-family workspaces get a `runtime` row (`CPython` ↔
/// `PyPy`) instead of the Rust-only `build_profile` row, and the
/// language row only offers that runtime's selector (#956).
#[test]
fn python_workspace_rows_offer_runtime_not_build_profile() {
    let mut state = fixture_state(&["a"]);
    state.config.runtime = "python".to_owned();
    let labels: Vec<_> = flat(&state)
        .into_iter()
        .filter(|row| row.section == 0)
        .map(|row| row.label)
        .collect();
    assert_eq!(labels, ["language", "runtime"]);

    // Switching runtime clears the language override in the
    // same applied change (one atomic save downstream).
    state.config.language = "Python (CPython 3.13.7)".to_owned();
    assert!(cycle(&mut state, 0, 1, 1));
    assert_eq!(state.config.runtime, "pypy");
    assert_eq!(state.config.language, "");
    // The language row now offers the PyPy selector.
    cycle(&mut state, 0, 0, 1);
    assert_eq!(state.config.language, "pypy");
    cycle(&mut state, 0, 0, 1);
    assert_eq!(state.config.language, "");
}

/// `runtime` is the default for NEW answers in every workspace
/// (design doc §0.6): all three runtimes cycle, the switch clears
/// the `language` override atomically, and `build_profile` stays
/// Rust-only.
#[test]
fn rust_workspace_runtime_row_cycles_all_families() {
    let state = fixture_state(&["a"]);
    let labels: Vec<_> = flat(&state)
        .into_iter()
        .filter(|row| row.section == 0)
        .map(|row| row.label)
        .collect();
    assert_eq!(labels, ["language", "runtime", "build_profile"]);

    let mut state = fixture_state(&["a"]);
    state.config.language = "rust".to_owned();
    // rust -> python clears the override in the same applied change.
    assert!(cycle(&mut state, 0, 1, 1));
    assert_eq!(state.config.runtime, "python");
    assert_eq!(state.config.language, "");
    // python -> pypy -> rust wraps through the whole family list.
    assert!(cycle(&mut state, 0, 1, 1));
    assert_eq!(state.config.runtime, "pypy");
    assert!(cycle(&mut state, 0, 1, 1));
    assert_eq!(state.config.runtime, "rust");
}
