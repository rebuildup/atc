//! Submit confirmation and recovery render contracts.

use super::*;
use crate::activity::results::{TestAttempt, TestStatus, fixture_case, record_test};
use crate::commands::submit::plan_for_fixture;
use crate::commands::test::engine::Verdict;
use crate::tui::state::temp_project;

#[test]
fn a_save_while_confirming_invalidates_the_display_not_the_pinned_plan() {
    let (_dir, project) = temp_project();
    let mut state = fixture_state(&["b"]);
    let mut problem = state.problems[0].clone();
    problem.package = project.root.join("abc351");
    std::fs::create_dir_all(problem.package.join("src")).unwrap();
    std::fs::write(
        problem.package.join("Cargo.toml"),
        "[package]\nname = \"abc351\"\nversion = \"0.1.0\"\n[workspace]\n",
    )
    .unwrap();
    std::fs::write(problem.source_path(), "fn main() {}").unwrap();
    let cases = problem.cases_dir();
    std::fs::create_dir_all(&cases).unwrap();
    std::fs::write(
        cases.join("problem.json"),
        serde_json::to_vec(&problem.info).unwrap(),
    )
    .unwrap();
    std::fs::write(cases.join("sample_1.in"), "1\n").unwrap();
    std::fs::write(cases.join("sample_1.out"), "1\n").unwrap();
    let pass = fixture_case(&problem, Verdict::Pass, true);
    record_test(
        &project,
        std::slice::from_ref(&pass),
        &[TestAttempt::begin(&problem, None)],
    )
    .unwrap();
    let plan = std::sync::Arc::new(plan_for_fixture(problem.clone(), TestStatus::Full));
    state.overlay = Overlay::SubmitConfirm(plan.clone());
    state.sync(&project);
    let (initial, _) = draw(&state, 80, 24);
    assert!(initial.contains("all cases passed"), "{initial}");
    println!("{initial}");
    let running = TestAttempt::begin(&problem, None);
    std::fs::write(problem.source_path(), "fn main() { panic!(); }").unwrap();
    state.sync(&project);
    let (text, _) = draw(&state, 80, 24);
    assert!(text.contains("UNVERIFIED"), "{text}");
    assert!(!text.contains("all cases passed"), "{text}");
    assert_eq!(plan.test, TestStatus::Full);
    println!("{text}");
    record_test(&project, &[pass], &[running]).unwrap();
    state.overlay = Overlay::None;
    state.sync(&project);
    let (late, _) = draw(&state, 80, 24);
    assert!(
        late.contains("STALE") && late.contains("was PASS"),
        "{late}"
    );
    println!("{late}");
}

#[test]
fn confirmation_shows_the_pinned_target_official_language_and_test_failure() {
    let mut state = fixture_state(&["a", "b"]);
    let plan = plan_for_fixture(
        state.problems[0].clone(),
        TestStatus::Failed("TLE".to_owned()),
    );
    state.overlay = Overlay::SubmitConfirm(std::sync::Arc::new(plan));
    state.selected = 1;
    let (text, _) = draw(&state, 100, 30);
    assert!(text.contains("abc351/abc351_a"), "{text}");
    assert!(text.contains("a.rs"), "{text}");
    assert!(text.contains("Rust (1.89.0) (ID 6900)"), "{text}");
    assert!(text.contains("latest test failed (TLE)"), "{text}");
}

#[test]
fn feedback_shows_the_explicit_official_page_action() {
    let mut state = fixture_state(&["a"]);
    let url = "https://atcoder.jp/contests/abc351/tasks/abc351_a";
    state.overlay = Overlay::SubmitFeedback {
        message: format!("not sent: official authentication required\n{url}"),
        browser_url: Some(url.to_owned()),
    };
    let (text, _) = draw(&state, 100, 30);
    assert!(text.contains("not sent"), "{text}");
    assert!(text.contains(url), "{text}");
    assert!(text.contains("open official page"), "{text}");
    assert!(!text.contains("#atc-"), "{text}");
}

#[test]
fn confirmation_dispatches_the_pinned_plan_after_selection_changes() {
    use crate::tui::worker::Job;
    use crossterm::event::{KeyCode, KeyEvent};

    let mut state = fixture_state(&["a", "b"]);
    let (_dir, project) = temp_project();
    let plan = plan_for_fixture(state.problems[0].clone(), TestStatus::Partial);
    let pinned = std::sync::Arc::new(plan);
    state.overlay = Overlay::SubmitConfirm(pinned.clone());
    state.selected = 1;
    crate::tui::input::handle_key(
        &mut state,
        &project,
        KeyEvent::new(KeyCode::Enter, KeyModifiers::NONE),
        &Rects::empty(),
    );
    assert!(matches!(
        state.pending_jobs.as_slice(),
        [Job::Submit(queued)] if std::sync::Arc::ptr_eq(queued, &pinned)
    ));
}
