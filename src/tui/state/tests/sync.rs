//! File synchronization tests.

use std::fs;

use super::seed_problem;
use crate::activity::results::{TestAttempt, fixture_case, record_test};
use crate::cache::Submission;
use crate::commands::test::engine::Verdict;
use crate::state::WorkspaceRoot;
use crate::tui::state::{AppState, Follow, fixture_state, temp_project};

fn seed_submissions(project: &WorkspaceRoot, handle: &str) {
    let dir = crate::cache::cache_dir(project);
    fs::create_dir_all(&dir).expect("cache dir");
    let subs = vec![Submission {
        id: 1,
        contest: "abc351".to_owned(),
        problem: "abc351_a".to_owned(),
        epoch_second: 1_700_000_000,
        result: "AC".to_owned(),
        language: "Rust".to_owned(),
        exec_ms: Some(10),
    }];
    let bytes = serde_json::to_vec(&subs).expect("json");
    fs::write(crate::cache::submissions_file(project, handle), bytes).expect("write");
}

/// Logout clears the in-memory profile data; logging back in as the
/// same handle must reload it even though the cache file's mtime is
/// unchanged (the disk mirror is authoritative, the mtime map is only
/// a reload shortcut).
#[test]
fn profile_reloads_after_relogin_with_unchanged_cache() {
    let (_dir, project) = temp_project();
    seed_submissions(&project, "alice");
    let mut s = fixture_state(&[]);
    s.account = Some("alice".to_owned());
    s.sync_profile(&project);
    assert_eq!(s.submissions.len(), 1);

    s.account = None;
    s.sync_profile(&project);
    assert_eq!(s.submissions, Vec::<Submission>::new());

    s.account = Some("alice".to_owned());
    s.sync_profile(&project);
    assert_eq!(
        s.submissions.len(),
        1,
        "submissions must reload after re-login"
    );
}

/// The detail panel resolves the `.out` sibling case-insensitively,
/// like the test engine's `expected_for` — `FOO.OUT` must be found
/// for a `FOO.IN` input on case-sensitive filesystems.
#[test]
fn detail_reads_uppercase_out_sibling() {
    let (_dir, project) = temp_project();
    let case_dir = seed_problem(&project, "abc351", "a");
    fs::write(case_dir.join("FOO.IN"), "1\n").expect("in");
    fs::write(case_dir.join("FOO.OUT"), "2\n").expect("out");
    let mut s = fixture_state(&[]);
    s.sync(&project);
    let detail = s.detail.as_ref().expect("detail");
    assert_eq!(detail.cases.len(), 1);
    assert_eq!(detail.cases[0].input.trim(), "1");
    assert_eq!(
        detail.cases[0].expected.trim(),
        "2",
        "expected must resolve FOO.OUT for FOO.IN"
    );
}

fn seed_rail_passes(project: &WorkspaceRoot, rows: usize) -> AppState {
    for label in ["a", "b", "c"] {
        let cases = seed_problem(project, "abc351", label);
        fs::write(cases.join("sample_1.in"), "1\n").unwrap();
        fs::write(cases.join("sample_1.out"), "1\n").unwrap();
    }
    let mut state = fixture_state(&[]);
    state.rail_rows = rows;
    state.sync(project);
    state.select(state.index_of("abc351/abc351_a").unwrap());
    for problem in &state.problems {
        record_test(
            project,
            &[fixture_case(problem, Verdict::Pass, true)],
            &[TestAttempt::begin(problem, None)],
        )
        .unwrap();
    }
    state.sync(project);
    state
}

fn assert_rail_labels(state: &AppState, expected: [&str; 3], context: &str) {
    assert_eq!(state.selected_entry().unwrap().key(), "abc351/abc351_a");
    assert_eq!(state.follow, Follow::Pin);
    let labels =
        ["abc351/abc351_a", "abc351/abc351_b", "abc351/abc351_c"].map(|key| state.test_label(key));
    assert_eq!(labels, expected, "{context}");
}

#[test]
fn nonselected_rail_refreshes_after_case_and_source_changes() {
    let (_dir, project) = temp_project();
    let mut state = seed_rail_passes(&project, 3);
    let current = ["PASS", "PASS", "PASS"];
    let changed_b = ["PASS", "STALE", "PASS"];
    assert_rail_labels(&state, current, "initial");

    let cases = project.root.join("abc351/cases/b");
    for name in ["sample_1.out", "sample_1.in"] {
        let path = cases.join(name);
        fs::write(&path, "2\n").unwrap();
        state.sync(&project);
        assert_rail_labels(&state, changed_b, name);
        fs::write(&path, "1\n").unwrap();
        state.sync(&project);
        assert_rail_labels(&state, current, "sample restored");
    }

    for name in ["custom.in", "custom.out"] {
        fs::write(cases.join(name), "1\n").unwrap();
    }
    state.sync(&project);
    assert_rail_labels(&state, changed_b, "custom pair added");
    for name in ["custom.in", "custom.out"] {
        fs::remove_file(cases.join(name)).unwrap();
    }
    state.sync(&project);
    assert_rail_labels(&state, current, "custom pair removed");

    for name in ["sample_1.in", "sample_1.out"] {
        fs::remove_file(cases.join(name)).unwrap();
    }
    state.sync(&project);
    assert_rail_labels(&state, changed_b, "sample pair removed");
    for name in ["sample_1.in", "sample_1.out"] {
        fs::write(cases.join(name), "1\n").unwrap();
    }
    state.sync(&project);
    assert_rail_labels(&state, current, "sample pair restored");

    let source = project.root.join("abc351/src/b.rs");
    let original = fs::metadata(&source).unwrap();
    let modified = original.modified().unwrap();
    fs::write(&source, "fn main (){}\n").unwrap();
    fs::OpenOptions::new()
        .write(true)
        .open(&source)
        .unwrap()
        .set_modified(modified)
        .unwrap();
    let edited = fs::metadata(&source).unwrap();
    assert_eq!(edited.len(), original.len());
    assert_eq!(edited.modified().unwrap(), modified);
    state.sync(&project);
    assert_rail_labels(
        &state,
        changed_b,
        "source edited at the same size and mtime",
    );
}

#[test]
fn nonselected_rail_only_verifies_the_viewport_and_selection() {
    let (_dir, project) = temp_project();
    let mut state = seed_rail_passes(&project, 2);
    let top = ["PASS", "PASS", "UNVERIFIED"];
    assert_rail_labels(&state, top, "C offscreen");

    state.rail_scroll_by(1, 2);
    assert_rail_labels(&state, top, "C exposed before sync");
    state.sync(&project);
    assert_rail_labels(&state, ["PASS", "PASS", "PASS"], "C in viewport");

    state.rail_scroll_by(-1, 2);
    state.sync(&project);
    assert_rail_labels(&state, top, "C offscreen again");
}
