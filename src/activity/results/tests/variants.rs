//! Per-variant results-store contract tests (design doc §0.5),
//! split from `tests.rs` for the 500-line cap.

use super::*;
use crate::commands::test::engine::Verdict;
use crate::state::WorkspaceRoot;
use crate::workspace::ProblemRef;
use std::fs;

/// A contest package holding *both* `src/a.rs` and `src/a.py` plus
/// sample cases — the mixed-variant fixture for the §0.5 tests.
fn mixed_problem(project: &WorkspaceRoot, contest: &str, task: &str) -> ProblemRef {
    let mut problem = problem(contest, task, "a");
    problem.package = project.root.join(contest);
    let src = problem.package.join("src");
    fs::create_dir_all(&src).expect("src dir");
    fs::write(src.join("a.rs"), "fn main() {}\n").expect("rust source");
    fs::write(src.join("a.py"), "print(1)\n").expect("python source");
    let cases = problem.cases_dir();
    fs::create_dir_all(&cases).expect("cases dir");
    fs::write(cases.join("sample_1.in"), b"1\n").expect("input");
    fs::write(cases.join("sample_1.out"), b"1\n").expect("expected");
    problem
}

/// Design doc §0.5: `tests` is a per-runtime map — a Rust PASS never
/// satisfies the Python variant, and each variant's provenance stays
/// independent.
#[test]
fn per_variant_results_are_independent() {
    use crate::workspace::runtime::Runtime;
    let (_dir, project) = temp_project();
    let p = mixed_problem(&project, "abc351", "abc351_a");
    let pairs = crate::commands::test::cases::collect_cases(&p, None).unwrap();

    // Rust variant first: a full pass under `rust`.
    let rust_attempt = TestAttempt::begin_cases(&p, Runtime::Rust, None, &pairs, None);
    record_test(&project, &[case(&p, Verdict::Pass, true)], &[rust_attempt]).unwrap();
    let stored = read_results(&project, p.contest(), p.task()).unwrap();
    assert!(stored.tests.contains_key("rust"));
    assert!(!stored.tests.contains_key("python"));
    // The Python variant has no record at all — never a borrowed PASS.
    assert_eq!(
        submission_test_status_for(&project, &p, "print(1)\n", Runtime::Python),
        TestStatus::Unverified
    );
    assert_eq!(
        submission_test_status_for(&project, &p, "fn main() {}\n", Runtime::Rust),
        TestStatus::Full
    );

    // Python variant records its own independent result.
    let env = env_identity_for(&project, Runtime::Python);
    let py_attempt = TestAttempt::begin_cases(&p, Runtime::Python, None, &pairs, env);
    record_test(&project, &[case(&p, Verdict::Pass, true)], &[py_attempt]).unwrap();
    let stored = read_results(&project, p.contest(), p.task()).unwrap();
    assert_eq!(stored.tests.len(), 2);
    assert_eq!(stored.tests["python"].runtime, "python");
    assert_eq!(stored.tests["rust"].runtime, "rust");
    assert_eq!(
        submission_test_status_for(&project, &p, "print(1)\n", Runtime::Python),
        TestStatus::Full
    );
    assert_eq!(
        submission_test_status_for(&project, &p, "fn main() {}\n", Runtime::Rust),
        TestStatus::Full
    );

    // Editing the Python source stales only the Python entry.
    fs::write(p.source_path_for(Runtime::Python), "print(2)\n").unwrap();
    assert_eq!(
        submission_test_status_for(&project, &p, "print(2)\n", Runtime::Python),
        TestStatus::Stale
    );
    assert_eq!(
        submission_test_status_for(&project, &p, "fn main() {}\n", Runtime::Rust),
        TestStatus::Full
    );
}

/// Design doc §0.5: a pre-variant file's single `test` slot is
/// attributed to the resolved variant on read, and `record_test`
/// migrates it into the `tests` map.
#[test]
fn legacy_single_slot_is_attributed_and_migrated() {
    use crate::workspace::runtime::Runtime;
    let (_dir, project) = temp_project();
    let a = test_inputs(&project, "abc350", "abc350_a", 1);
    let legacy = ProblemResults {
        problem: a.key(),
        test: Some(TestResultFile {
            all_pass: false,
            cases: Vec::new(),
            runtime: String::new(),
            updated_at_ms: now_ms(),
            provenance: None,
        }),
        ..ProblemResults::default()
    };
    write_results(&project, a.contest(), a.task(), &legacy).expect("old result");

    // Read path: no `tests` map, so the legacy slot answers for the
    // resolved (Rust) variant.
    let stored = read_results(&project, a.contest(), a.task()).unwrap();
    assert!(stored.tests.is_empty());
    assert!(stored.test_for(Runtime::Rust).is_some());
    assert!(stored.selected_test(&a).is_some());

    // A new record migrates the slot into `tests["rust"]` and writes
    // only the map form.
    record_test(
        &project,
        &[case(&a, Verdict::Pass, true)],
        &[TestAttempt::begin(&a, None)],
    )
    .unwrap();
    let stored = read_results(&project, a.contest(), a.task()).unwrap();
    assert!(stored.test.is_none(), "legacy slot must not be rewritten");
    assert!(stored.tests.contains_key("rust"));
    let text = fs::read_to_string(project.result_file(a.contest(), a.task())).unwrap();
    let json: serde_json::Value = serde_json::from_str(&text).unwrap();
    assert!(json.get("test").is_none(), "{text}");
    assert!(json["tests"]["rust"].is_object(), "{text}");
}

/// Design doc §0.5: a legacy record attributed to the wrong variant
/// fails the fingerprint check — `Stale`, never a borrowed `Full`.
#[test]
fn legacy_slot_under_wrong_runtime_is_stale() {
    use crate::workspace::runtime::Runtime;
    let (_dir, project) = temp_project();
    let a = test_inputs(&project, "abc351", "abc351_a", 1);
    let source = "fn main() {}";
    record_test(
        &project,
        &[case(&a, Verdict::Pass, true)],
        &[TestAttempt::begin(&a, None)],
    )
    .unwrap();
    // Rewrap the recorded Rust entry as a legacy single-slot file.
    let stored = read_results(&project, a.contest(), a.task()).unwrap();
    let rust_entry = stored.tests["rust"].clone();
    let legacy = ProblemResults {
        problem: a.key(),
        test: Some(rust_entry),
        ..ProblemResults::default()
    };
    write_results(&project, a.contest(), a.task(), &legacy).unwrap();

    // Resolved variant (Rust) still verifies the record.
    assert_eq!(
        submission_test_status(&project, &a, source),
        TestStatus::Full
    );
    // A foreign runtime gets `Stale` from the fingerprint mismatch —
    // the legacy slot is never trusted across variants.
    assert_eq!(
        submission_test_status_for(&project, &a, source, Runtime::Python),
        TestStatus::Stale
    );
}
