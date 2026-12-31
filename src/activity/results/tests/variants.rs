//! Per-variant results-store contract tests (design doc §0.5),
//! split from `tests.rs` for the 500-line cap.

use super::*;
use crate::commands::test::engine::Verdict;
use crate::state::WorkspaceRoot;
use crate::workspace::ProblemRef;
use crate::workspace::runtime::Runtime;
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

/// Re-wraps the recorded `tests[runtime]` entry as a pre-variant
/// single-slot file — the v3.5.0 on-disk shape (#978 fixtures).
fn rewrap_as_legacy(project: &WorkspaceRoot, problem: &ProblemRef, runtime: Runtime) {
    let stored = read_results(project, problem.contest(), problem.task()).unwrap();
    let entry = stored.tests[runtime.as_str()].clone();
    write_results(
        project,
        problem.contest(),
        problem.task(),
        &ProblemResults {
            problem: problem.key(),
            test: Some(entry),
            ..ProblemResults::default()
        },
    )
    .unwrap();
}

/// Records one passing attempt for `runtime` on `problem`.
fn record_pass(project: &WorkspaceRoot, problem: &ProblemRef, runtime: Runtime) {
    let pairs = crate::commands::test::cases::collect_cases(problem, None).unwrap();
    let env = env_identity_for(project, runtime);
    record_test(
        project,
        &[case(problem, Verdict::Pass, true)],
        &[TestAttempt::begin_cases(
            problem, runtime, None, &pairs, env,
        )],
    )
    .unwrap();
}

/// Design doc §0.5 / #978: a v3.5.0 Rust PASS survives a first
/// `test @python` — the legacy slot is attributed by its stored
/// fingerprint, never by the currently resolved variant or run order.
#[test]
fn legacy_rust_pass_survives_first_python_run() {
    use crate::workspace::runtime::Runtime;
    let (_dir, project) = temp_project();
    let a = test_inputs(&project, "abc350", "abc350_a", 1);
    record_pass(&project, &a, Runtime::Rust);
    rewrap_as_legacy(&project, &a, Runtime::Rust);

    // Add the Python variant, then run it FIRST — the order that
    // used to move the Rust verdict into `tests.python` and lose it.
    fs::write(a.package.join("src/a.py"), "print(1)\n").expect("python source");
    record_pass(&project, &a, Runtime::Python);

    let stored = read_results(&project, a.contest(), a.task()).unwrap();
    assert!(stored.test.is_none(), "attributed slot must migrate");
    assert!(
        stored.tests.contains_key("rust"),
        "legacy Rust verdict must be preserved: {stored:?}"
    );
    assert!(stored.tests.contains_key("python"));
    assert_eq!(
        submission_test_status_for(&project, &a, "fn main() {}", Runtime::Rust),
        TestStatus::Full
    );
    assert_eq!(
        submission_test_status_for(&project, &a, "print(1)\n", Runtime::Python),
        TestStatus::Full
    );
}

/// #978 reverse direction: a legacy Python PASS survives a first
/// `test @rust`. Skips when no `CPython` is resolvable — without an
/// interpreter identity the `.py` snapshot cannot be attributed
/// uniquely against `PyPy` and the record stays unattributed by design.
#[test]
fn legacy_python_pass_survives_first_rust_run() {
    use crate::workspace::runtime::Runtime;
    let (_dir, project) = temp_project();
    if env_identity_for(&project, Runtime::Python).is_none() {
        return;
    }
    // Python-only package: `src/a.py` + cases, no `a.rs`.
    let mut a = problem("abc351", "abc351_a", "a");
    a.package = project.root.join("abc351");
    let src = a.package.join("src");
    fs::create_dir_all(&src).expect("src dir");
    fs::write(src.join("a.py"), "print(1)\n").expect("python source");
    let cases = a.cases_dir();
    fs::create_dir_all(&cases).expect("cases dir");
    fs::write(cases.join("sample_1.in"), b"1\n").expect("input");
    fs::write(cases.join("sample_1.out"), b"1\n").expect("expected");
    record_pass(&project, &a, Runtime::Python);
    rewrap_as_legacy(&project, &a, Runtime::Python);

    // Add the Rust variant, then run it FIRST.
    fs::write(src.join("a.rs"), "fn main() {}\n").expect("rust source");
    record_pass(&project, &a, Runtime::Rust);

    let stored = read_results(&project, a.contest(), a.task()).unwrap();
    assert!(stored.test.is_none(), "attributed slot must migrate");
    assert!(
        stored.tests.contains_key("python"),
        "legacy Python verdict must be preserved: {stored:?}"
    );
    assert!(stored.tests.contains_key("rust"));
}

/// #978: `python` and `pypy` share `src/a.py`, so attribution
/// hinges on the interpreter identity inside the fingerprint. A
/// legacy `.py` record made under `PyPy` must land in `tests.pypy`,
/// never `tests.python`. Skips when `CPython` is unresolvable — with
/// no interpreter identities at all the two snapshots are identical
/// and the record stays unattributed by design.
#[test]
fn legacy_pypy_record_attributes_to_pypy_not_python() {
    let (_dir, project) = temp_project();
    if env_identity_for(&project, Runtime::Python).is_none() {
        return;
    }
    let mut a = problem("abc352", "abc352_a", "a");
    a.package = project.root.join("abc352");
    let src = a.package.join("src");
    fs::create_dir_all(&src).expect("src dir");
    fs::write(src.join("a.py"), "print(1)\n").expect("python source");
    let cases = a.cases_dir();
    fs::create_dir_all(&cases).expect("cases dir");
    fs::write(cases.join("sample_1.in"), b"1\n").expect("input");
    fs::write(cases.join("sample_1.out"), b"1\n").expect("expected");
    record_pass(&project, &a, Runtime::Pypy);
    rewrap_as_legacy(&project, &a, Runtime::Pypy);

    // A CPython run first must not claim the PyPy record.
    record_pass(&project, &a, Runtime::Python);

    let stored = read_results(&project, a.contest(), a.task()).unwrap();
    assert!(stored.test.is_none(), "attributed slot must migrate");
    assert!(
        stored.tests.contains_key("pypy"),
        "legacy PyPy verdict must be preserved: {stored:?}"
    );
    assert!(stored.tests.contains_key("python"));
    assert!(!stored.tests.contains_key("rust"));
}

/// #978: a legacy record with no usable fingerprint stays in the
/// `test` slot unattributed — preserved on disk, never overwritten
/// or mistaken for the new variant's result.
#[test]
fn legacy_slot_without_fingerprint_is_preserved_unattributed() {
    use crate::workspace::runtime::Runtime;
    let (_dir, project) = temp_project();
    let a = test_inputs(&project, "abc350", "abc350_a", 1);
    write_results(
        &project,
        a.contest(),
        a.task(),
        &ProblemResults {
            problem: a.key(),
            test: Some(TestResultFile {
                all_pass: true,
                cases: Vec::new(),
                runtime: String::new(),
                provenance: None,
                updated_at_ms: now_ms(),
            }),
            ..ProblemResults::default()
        },
    )
    .unwrap();

    record_pass(&project, &a, Runtime::Rust);

    let stored = read_results(&project, a.contest(), a.task()).unwrap();
    assert!(stored.test.is_some(), "unattributed record must be kept");
    assert!(stored.tests.contains_key("rust"));
    let text = fs::read_to_string(project.result_file(a.contest(), a.task())).unwrap();
    let json: serde_json::Value = serde_json::from_str(&text).unwrap();
    assert!(json.get("test").is_some(), "{text}");
}

/// #978: a legacy record whose source changed since the run matches
/// no variant — it stays unattributed even after other variants
/// record results, and re-attributes if the source is restored.
#[test]
fn legacy_slot_with_changed_source_is_preserved_then_reattributed() {
    use crate::workspace::runtime::Runtime;
    let (_dir, project) = temp_project();
    let a = test_inputs(&project, "abc350", "abc350_a", 1);
    record_pass(&project, &a, Runtime::Rust);
    rewrap_as_legacy(&project, &a, Runtime::Rust);

    // Source drifted since the recorded run: fingerprint matches
    // nothing, so the first foreign run must not claim it.
    fs::write(
        a.source_path_for(Runtime::Rust),
        "fn main() { println!(\"x\"); }",
    )
    .expect("edit rust source");
    fs::write(a.package.join("src/a.py"), "print(1)\n").expect("python source");
    record_pass(&project, &a, Runtime::Python);

    let stored = read_results(&project, a.contest(), a.task()).unwrap();
    assert!(stored.test.is_some(), "drifted record stays unattributed");
    assert!(!stored.tests.contains_key("rust"));
    assert!(stored.tests.contains_key("python"));

    // Restoring the exact bytes makes the fingerprint match again;
    // the next record migrates the legacy entry to `tests.rust`.
    fs::write(a.source_path_for(Runtime::Rust), "fn main() {}").expect("restore");
    record_pass(&project, &a, Runtime::Python);
    let stored = read_results(&project, a.contest(), a.task()).unwrap();
    assert!(stored.test.is_none());
    assert!(stored.tests.contains_key("rust"));
    assert!(stored.tests.contains_key("python"));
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
