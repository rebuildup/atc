//! Selection-persistence contract tests (#979, design doc §0.1
//! rule 1, §0.2): a *single-problem* join with an explicit
//! `--language` records that variant in `.atc/selections.json` so
//! later bare `test`/`submit`/TUI operations resolve it without
//! re-specification. Contest joins, language-less joins, and joins
//! that fail never rewrite existing selections.

use std::fs;

use super::super::commit::PendingJoin;
use super::*;
use crate::state::WorkspaceRoot;
use crate::workspace::runtime::Runtime;
use crate::workspace::variant::VariantRequest;
use crate::workspace::variant::selections;

/// [`commit_joins`] with an explicit variant argument (the tests
/// helper in `mod.rs` always passes `None`).
fn commit_variant(
    root: &WorkspaceRoot,
    pending: PendingJoin,
    variant: Option<Runtime>,
) -> crate::error::Result<Vec<super::super::JoinedProblem>> {
    super::super::commit::commit_joins(root, pending, None, variant)
}

/// The joined problem as the workspace index sees it.
fn joined_problem(root: &WorkspaceRoot, contest: &str, task: &str) -> crate::workspace::ProblemRef {
    crate::workspace::list_all_problems(root)
        .expect("list problems")
        .into_iter()
        .find(|p| p.contest() == contest && p.task() == task)
        .expect("joined problem")
}

#[test]
fn explicit_language_join_records_the_variant_selection() {
    // Rust-default root + `join --language pypy`: the `.py` source
    // lands and `pypy` — not the CPython single-family default —
    // becomes the recorded selection.
    let (_dir, root) = temp_root();
    commit_variant(
        &root,
        pending_problem("abc351", "abc351_a", "a"),
        Some(Runtime::Pypy),
    )
    .expect("join");
    let contest = root.root.join("abc351");
    assert!(contest.join("src/a.py").is_file());
    assert!(!contest.join("src/a.rs").exists());
    assert_eq!(
        selections::get(&root, "abc351/abc351_a"),
        Some(Runtime::Pypy)
    );
    // End-to-end: bare variant resolution picks the recorded pypy.
    let problem = joined_problem(&root, "abc351", "abc351_a");
    assert_eq!(
        crate::workspace::variant::resolve(&root, &problem, VariantRequest::default())
            .expect("resolve"),
        Runtime::Pypy
    );
}

#[test]
fn python_root_join_with_explicit_cpython_records_python() {
    // PyPy-default root + `join --language python`: CPython is the
    // recorded selection even though the root default is PyPy.
    let (_dir, root) = temp_root();
    fs::write(root.atc_dir.join("config.json"), r#"{"runtime":"pypy"}"#).expect("config");
    commit_variant(
        &root,
        pending_problem("abc351", "abc351_a", "a"),
        Some(Runtime::Python),
    )
    .expect("join");
    assert_eq!(
        selections::get(&root, "abc351/abc351_a"),
        Some(Runtime::Python)
    );
    let problem = joined_problem(&root, "abc351", "abc351_a");
    assert_eq!(
        crate::workspace::variant::resolve(&root, &problem, VariantRequest::default())
            .expect("resolve"),
        Runtime::Python
    );
}

#[test]
fn language_less_and_contest_joins_record_no_selection() {
    let (_dir, root) = temp_root();
    // Single problem, no `--language`: materializes with the default
    // but must not record a selection.
    commit_variant(&root, pending_problem("abc351", "abc351_a", "a"), None).expect("join");
    assert_eq!(selections::get(&root, "abc351/abc351_a"), None);
    // Contest join *with* an explicit variant is still a bulk join:
    // no per-problem selection is written.
    commit_variant(
        &root,
        pending_contest("abc352", &[("abc352_a", "a"), ("abc352_b", "b")]),
        Some(Runtime::Pypy),
    )
    .expect("contest join");
    for task in ["abc352_a", "abc352_b"] {
        assert_eq!(
            selections::get(&root, &format!("abc352/{task}")),
            None,
            "{task}"
        );
    }
    assert!(!root.selections_file().exists());
}

#[test]
fn rejoin_with_another_language_moves_the_selection_both_ways() {
    let (_dir, root) = temp_root();
    // Rust → Python: the second explicit join adds `a.py` beside
    // `a.rs` and moves the selection to python.
    commit_variant(&root, pending_problem("abc351", "abc351_a", "a"), None).expect("join");
    assert!(root.root.join("abc351/src/a.rs").is_file());
    commit_variant(
        &root,
        pending_problem("abc351", "abc351_a", "a"),
        Some(Runtime::Python),
    )
    .expect("python join");
    let contest = root.root.join("abc351");
    assert!(contest.join("src/a.rs").is_file(), "rust source preserved");
    assert!(contest.join("src/a.py").is_file());
    assert_eq!(
        selections::get(&root, "abc351/abc351_a"),
        Some(Runtime::Python)
    );
    // Python → Rust and back: every explicit re-join re-records.
    commit_variant(
        &root,
        pending_problem("abc351", "abc351_a", "a"),
        Some(Runtime::Rust),
    )
    .expect("rust re-join");
    assert_eq!(
        selections::get(&root, "abc351/abc351_a"),
        Some(Runtime::Rust)
    );
    commit_variant(
        &root,
        pending_problem("abc351", "abc351_a", "a"),
        Some(Runtime::Pypy),
    )
    .expect("pypy re-join");
    assert_eq!(
        selections::get(&root, "abc351/abc351_a"),
        Some(Runtime::Pypy)
    );
    // A language-less re-join keeps the recorded selection.
    commit_variant(&root, pending_problem("abc351", "abc351_a", "a"), None).expect("re-join");
    assert_eq!(
        selections::get(&root, "abc351/abc351_a"),
        Some(Runtime::Pypy)
    );
}

#[test]
fn explicit_join_preserves_other_problems_selections() {
    let (_dir, root) = temp_root();
    // A prior explicit selection on a different problem survives a
    // new explicit join (the locked read-modify-write keeps every
    // entry it cannot interpret, and every key it can).
    selections::set(&root, "abc351/abc351_b", Runtime::Python).expect("seed");
    commit_variant(
        &root,
        pending_problem("abc351", "abc351_a", "a"),
        Some(Runtime::Rust),
    )
    .expect("join");
    assert_eq!(
        selections::get(&root, "abc351/abc351_a"),
        Some(Runtime::Rust)
    );
    assert_eq!(
        selections::get(&root, "abc351/abc351_b"),
        Some(Runtime::Python)
    );
}

#[test]
fn failed_join_records_no_selection() {
    let (_dir, root) = temp_root();
    // Two tasks normalizing to the same label fail Phase-1
    // validation before any write — including the selection write.
    let err = commit_variant(
        &root,
        pending_contest("abc351", &[("abc351_a", "a"), ("abc351_a", "a")]),
        Some(Runtime::Rust),
    )
    .expect_err("duplicate label must fail");
    assert!(err.to_string().contains("same problem label"), "{err}");
    assert!(!root.selections_file().exists());
}
