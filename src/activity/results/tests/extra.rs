//! Boundary and interpreter-provenance edge tests, split from
//! `tests.rs` for the 500-line cap.

use super::*;

#[cfg(unix)]
#[test]
fn record_test_refuses_linked_results_dir() {
    let (dir, project) = temp_project();
    let outside = dir.path().join("outside-results");
    fs::create_dir_all(&outside).expect("mkdir outside");
    std::os::unix::fs::symlink(&outside, project.results_dir()).expect("symlink results");
    let a = problem("abc350", "abc350_a", "a");

    let err = record_test(
        &project,
        &[case(&a, Verdict::Pass, true)],
        &[TestAttempt::begin(&a, None)],
    )
    .expect_err("linked results dir must be refused");
    assert!(err.to_string().contains("symlink"), "{err}");
    // Nothing was written through the link.
    assert!(fs::read_dir(&outside).expect("outside").next().is_none());
}

#[cfg(windows)]
#[test]
fn record_test_refuses_junctioned_results_dir() {
    let (dir, project) = temp_project();
    let outside = dir.path().join("outside-results");
    fs::create_dir_all(&outside).expect("mkdir outside");
    crate::workspace::boundary::junction_for_test(&project.results_dir(), &outside);
    let a = problem("abc350", "abc350_a", "a");

    let err = record_test(
        &project,
        &[case(&a, Verdict::Pass, true)],
        &[TestAttempt::begin(&a, None)],
    )
    .expect_err("junctioned results dir must be refused");
    assert!(err.to_string().contains("symlink/junction"), "{err}");
    assert!(fs::read_dir(&outside).expect("outside").next().is_none());
}

/// Design doc §0.4: a Python result's fingerprint binds the resolved
/// interpreter identity, so switching interpreters (or losing the
/// interpreter) turns a recorded full pass stale instead of silently
/// presenting it as current. Uses a fake `python` so the probe is
/// deterministic; unix-only for the shebang/exec bit.
#[cfg(unix)]
#[test]
fn python_interpreter_change_invalidates_full_pass() {
    use std::os::unix::fs::PermissionsExt;

    let (_dir, project) = temp_project();
    fs::write(
        project.atc_dir.join("config.json"),
        r#"{"runtime":"python"}"#,
    )
    .unwrap();
    let fake_a = project.root.join("fake-python-a.sh");
    let fake_b = project.root.join("fake-python-b.sh");
    for (path, version) in [(&fake_a, "3.13.7"), (&fake_b, "3.13.8")] {
        fs::write(
            path,
            format!("#!/bin/sh\nif [ \"$1\" = \"-c\" ]; then printf 'cpython\\n{version}\\n'; else cat; fi\n"),
        )
        .unwrap();
        fs::set_permissions(path, fs::Permissions::from_mode(0o755)).unwrap();
    }
    fs::write(
        project.atc_dir.join("python.toml"),
        format!("interpreter = \"{}\"\n", fake_a.display()),
    )
    .unwrap();

    // Cargo-free package with Python evidence: `src/a.py` + cases.
    let mut p = problem("abc351", "abc351_a", "a");
    p.package = project.root.join("abc351");
    let src = p.package.join("src");
    fs::create_dir_all(&src).unwrap();
    fs::write(src.join("a.py"), "print(1)\n").unwrap();
    let cases = p.cases_dir();
    fs::create_dir_all(&cases).unwrap();
    fs::write(cases.join("sample_1.in"), b"1\n").unwrap();
    fs::write(cases.join("sample_1.out"), b"1\n").unwrap();
    fs::write(
        cases.join("problem.json"),
        r#"{"contest":"abc351","task":"abc351_a","url":"https://atcoder.jp/contests/abc351/tasks/abc351_a","samples":1}"#,
    )
    .unwrap();
    assert_eq!(
        crate::workspace::package_family(&p.package),
        Some(crate::workspace::runtime::Family::Python)
    );

    let pairs = crate::commands::test::cases::collect_cases(&p, None).unwrap();
    let attempt = TestAttempt::begin_cases(
        &p,
        crate::workspace::runtime::Runtime::Python,
        None,
        &pairs,
        env_identity(&project, &p),
    );
    assert!(attempt.env.is_some(), "python env identity");
    record_test(&project, &[case(&p, Verdict::Pass, true)], &[attempt]).unwrap();
    let source = "print(1)\n";
    assert_eq!(
        submission_test_status(&project, &p, source),
        TestStatus::Full
    );

    // A different interpreter spec resolves a different identity →
    // the stored fingerprint no longer matches.
    fs::write(
        project.atc_dir.join("python.toml"),
        format!("interpreter = \"{}\"\n", fake_b.display()),
    )
    .unwrap();
    assert_eq!(
        submission_test_status(&project, &p, source),
        TestStatus::Stale
    );
}
