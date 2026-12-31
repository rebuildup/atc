use super::*;

const LANG: &str = "Rust (1.85.0)";
const SIZE: usize = 4321;

fn row(id: &str, task: Option<&str>) -> SubmissionRow {
    SubmissionRow {
        submission_id: id.to_owned(),
        task: task.map(str::to_owned),
        language: None,
        code_size: None,
    }
}

fn rich_row(id: &str, task: &str, language: &str, size: u64) -> SubmissionRow {
    SubmissionRow {
        submission_id: id.to_owned(),
        task: Some(task.to_owned()),
        language: Some(language.to_owned()),
        code_size: Some(size),
    }
}

fn before(ids: &[&str]) -> HashSet<String> {
    ids.iter().map(|id| (*id).to_owned()).collect()
}

#[test]
fn pick_rejects_preexisting_same_task_row() {
    // Regression for #666: an unreflected POST must not report
    // the previous submission's verdict.
    let rows = vec![row("100", Some("abc351_a")), row("99", Some("abc351_a"))];
    assert_eq!(
        pick_new_submission(&rows, &before(&["100", "99"]), "abc351_a", LANG, SIZE),
        SubmissionPick::Pending
    );
}

#[test]
fn pick_finds_single_new_same_task_row() {
    // The normal case: exactly one new same-task row whose
    // official metadata matches the submission.
    let rows = vec![
        rich_row("101", "abc351_a", "Rust", SIZE as u64),
        rich_row("100", "abc351_b", "C++", 100),
    ];
    assert_eq!(
        pick_new_submission(&rows, &before(&["99"]), "abc351_a", LANG, SIZE),
        SubmissionPick::Found("101".to_owned())
    );
}

#[test]
fn pick_rejects_single_candidate_with_contradicting_metadata() {
    // Reflection delay: our Rust row has not appeared yet, but
    // an external C++ submit for the same task has. The foreign
    // row is provably not ours — keep polling, never adopt it.
    let rows = vec![rich_row("100", "abc351_a", "C++", 100)];
    assert_eq!(
        pick_new_submission(&rows, &HashSet::new(), "abc351_a", LANG, SIZE),
        SubmissionPick::Pending
    );
    let rows = vec![rich_row("100", "abc351_a", "Rust", 111)];
    assert_eq!(
        pick_new_submission(&rows, &HashSet::new(), "abc351_a", LANG, SIZE),
        SubmissionPick::Pending
    );
}

#[test]
fn pick_rejects_single_candidate_without_metadata() {
    // A lone new row carrying no language/size cells survived
    // only as a wildcard — missing metadata is not proof.
    let rows = vec![row("100", Some("abc351_a"))];
    assert_eq!(
        pick_new_submission(&rows, &HashSet::new(), "abc351_a", LANG, SIZE),
        SubmissionPick::Ambiguous
    );
}

#[test]
fn pick_finds_row_with_partial_metadata() {
    // One present-and-matching cell is positive evidence even
    // when the other cell is absent.
    let mut partial = row("100", Some("abc351_a"));
    partial.language = Some("Rust".to_owned());
    let rows = vec![partial];
    assert_eq!(
        pick_new_submission(&rows, &HashSet::new(), "abc351_a", LANG, SIZE),
        SubmissionPick::Found("100".to_owned())
    );
}

#[test]
fn pick_ignores_task_unknown_and_other_task_rows() {
    // Task-unknown rows and list order are never evidence (#768).
    let rows = vec![row("101", None), row("100", Some("abc351_b"))];
    assert_eq!(
        pick_new_submission(&rows, &HashSet::new(), "abc351_a", LANG, SIZE),
        SubmissionPick::Pending
    );
}

#[test]
fn pick_eliminates_contradicted_rows_around_one_match() {
    // The corroborated row wins once the foreign rows are
    // eliminated by their own contradicting metadata.
    let rows = vec![
        rich_row("103", "abc351_a", "C++", 999),
        rich_row("102", "abc351_a", "Rust", SIZE as u64),
        rich_row("101", "abc351_a", "Go", 55),
    ];
    assert_eq!(
        pick_new_submission(&rows, &HashSet::new(), "abc351_a", LANG, SIZE),
        SubmissionPick::Found("102".to_owned())
    );
}

#[test]
fn pick_is_ambiguous_when_metadata_row_cannot_be_excluded() {
    // A corroborated row plus a metadata-less row: the latter
    // might be ours, so the former is not proven.
    let rows = vec![
        rich_row("102", "abc351_a", "Rust", SIZE as u64),
        row("101", Some("abc351_a")),
    ];
    assert_eq!(
        pick_new_submission(&rows, &HashSet::new(), "abc351_a", LANG, SIZE),
        SubmissionPick::Ambiguous
    );
}

#[test]
fn pick_narrows_multiple_new_rows_by_language() {
    // Concurrent same-task submits (e.g. browser + atc): the row
    // whose language matches the submitted one is provable.
    let rows = vec![
        rich_row("102", "abc351_a", "C++", 100),
        rich_row("101", "abc351_a", "Rust", SIZE as u64),
    ];
    assert_eq!(
        pick_new_submission(&rows, &HashSet::new(), "abc351_a", LANG, SIZE),
        SubmissionPick::Found("101".to_owned())
    );
}

#[test]
fn pick_narrows_by_code_size_when_language_is_ambiguous() {
    let rows = vec![
        rich_row("102", "abc351_a", "Rust", 111),
        rich_row("101", "abc351_a", "Rust", SIZE as u64),
    ];
    assert_eq!(
        pick_new_submission(&rows, &HashSet::new(), "abc351_a", LANG, SIZE),
        SubmissionPick::Found("101".to_owned())
    );
}

#[test]
fn pick_is_ambiguous_when_metadata_cannot_separate() {
    // Same task, same language, same size — nothing proves which
    // row is ours.
    let rows = vec![
        rich_row("102", "abc351_a", "Rust", SIZE as u64),
        rich_row("101", "abc351_a", "Rust", SIZE as u64),
    ];
    assert_eq!(
        pick_new_submission(&rows, &HashSet::new(), "abc351_a", LANG, SIZE),
        SubmissionPick::Ambiguous
    );
}

#[test]
fn pick_stays_pending_when_all_candidates_contradict() {
    // Language says 102, size says 101 — both foreign rows are
    // eliminated, but ours may still be reflecting.
    let rows = vec![
        rich_row("102", "abc351_a", "C++", SIZE as u64),
        rich_row("101", "abc351_a", "Rust", 111),
    ];
    assert_eq!(
        pick_new_submission(&rows, &HashSet::new(), "abc351_a", LANG, SIZE),
        SubmissionPick::Pending
    );
}

#[test]
fn pick_is_ambiguous_when_layout_drops_metadata() {
    // Markup drift: no language/size cells → cannot separate.
    let rows = vec![row("102", Some("abc351_a")), row("101", Some("abc351_a"))];
    assert_eq!(
        pick_new_submission(&rows, &HashSet::new(), "abc351_a", LANG, SIZE),
        SubmissionPick::Ambiguous
    );
}

#[test]
fn delayed_reflection_stays_pending_until_row_appears() {
    // The POST is accepted but the row is not yet visible; later
    // polls see exactly one new same-task row.
    let empty = vec![];
    assert_eq!(
        pick_new_submission(&empty, &HashSet::new(), "abc351_a", LANG, SIZE),
        SubmissionPick::Pending
    );
    let rows = vec![rich_row("100", "abc351_a", "Rust", SIZE as u64)];
    assert_eq!(
        pick_new_submission(&rows, &HashSet::new(), "abc351_a", LANG, SIZE),
        SubmissionPick::Found("100".to_owned())
    );
}

#[test]
fn lang_key_ignores_version_tags_but_not_language_families() {
    assert_eq!(lang_key("Rust (1.85.0)"), lang_key("Rust"));
    assert_eq!(lang_key("C++ (GCC 12.2)"), "c++:gcc");
    assert_ne!(lang_key("C"), lang_key("C++"));
    // CPython, PyPy, and Codon submissions must never share a key.
    assert_eq!(lang_key("Python (PyPy 3.11-v7.3.20)"), "pypy");
    assert_eq!(lang_key("PyPy"), "pypy");
    assert_eq!(lang_key("Python (CPython 3.13.7)"), "python:cpython");
    assert_eq!(lang_key("Python (Codon 0.19.3)"), "python:codon");
    assert_ne!(
        lang_key("Python (CPython 3.13.7)"),
        lang_key("Python (Codon 0.19.3)")
    );
    assert_ne!(
        lang_key("Python (CPython 3.13.7)"),
        lang_key("Python (PyPy 3.11-v7.3.20)")
    );
    // Legacy bare-version spelling stays on the base key.
    assert_eq!(lang_key("Python (3.13.7)"), "python");
}
