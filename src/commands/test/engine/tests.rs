//! Engine tests, split from `engine.rs` for the 500-line cap.

use super::*;

fn run(timed_out: bool, code: Option<i32>) -> CaseRun {
    CaseRun {
        timed_out,
        exit_code: code,
        input_digest: ring::digest::digest(&ring::digest::SHA256, b""),
        input: String::new(),
        stdout: String::new(),
        stderr: String::new(),
        elapsed: Duration::from_millis(1),
        timing: CaseTiming::default(),
    }
}

#[test]
fn verdict_matrix() {
    assert_eq!(
        verdict_of(&run(false, Some(0)), "1\n", "1\n"),
        Verdict::Pass
    );
    assert_eq!(verdict_of(&run(false, Some(0)), "1\n", "2\n"), Verdict::Wa);
    assert_eq!(verdict_of(&run(false, Some(1)), "1\n", "1\n"), Verdict::Re);
    assert_eq!(verdict_of(&run(true, None), "1\n", "1\n"), Verdict::Tle);
}

/// The judge ignores per-line trailing whitespace, a missing
/// final newline, and CRLF — local verdicts must match.
#[test]
fn verdict_ignores_trailing_whitespace_like_the_judge() {
    assert_eq!(
        verdict_of(&run(false, Some(0)), "1 2\n3\n", "1 2\n3"),
        Verdict::Pass
    );
    assert_eq!(
        verdict_of(&run(false, Some(0)), "1\n3\n", "1 \t\n3\r\n"),
        Verdict::Pass
    );
    // Interior whitespace and content still count.
    assert_eq!(
        verdict_of(&run(false, Some(0)), "1 2\n", "1  2\n"),
        Verdict::Wa
    );
    assert_eq!(
        verdict_of(&run(false, Some(0)), "1\n\n3\n", "1\n3\n"),
        Verdict::Wa
    );
}

#[cfg(unix)]
fn fake_python_pair(dir: &std::path::Path) -> (std::path::PathBuf, std::path::PathBuf) {
    use std::os::unix::fs::PermissionsExt;

    // fake_b is a *different file* reporting the same version: only
    // reachable if a mid-run re-resolution picks it up.
    let fake_b = dir.join("fake-python-b");
    fs::write(
        &fake_b,
        "#!/bin/sh\nif [ \"$1\" = \"-c\" ]; then printf 'cpython\\n3.13.7\\n\\n'; else cat; fi\n",
    )
    .unwrap();
    fs::set_permissions(&fake_b, fs::Permissions::from_mode(0o755)).unwrap();
    // The first case run rewrites python.toml to fake_b — the
    // mid-run configuration change from the #963 finding. Case runs
    // take the `else cat` branch ($1 is `-X`, not `-c`).
    let fake = dir.join("fake-python");
    fs::write(
        &fake,
        format!(
            "#!/bin/sh\nif [ \"$1\" = \"-c\" ]; then printf 'cpython\\n3.13.7\\n\\n'; else if [ ! -f \"{dir}/.mutated\" ]; then touch \"{dir}/.mutated\"; echo \"interpreter = \\\"{fb}\\\"\" > \"{dir}/.atc/python.toml\"; fi; cat; fi\n",
            dir = dir.display(),
            fb = fake_b.display(),
        ),
    )
    .unwrap();
    fs::set_permissions(&fake, fs::Permissions::from_mode(0o755)).unwrap();
    (fake, fake_b)
}

#[cfg(unix)]
fn python_target(dir: &std::path::Path, label: &str) -> ProblemRef {
    use crate::workspace::ProblemInfo;

    let package = dir.join("abc999");
    let src = package.join("src");
    fs::create_dir_all(&src).unwrap();
    fs::write(src.join(format!("{label}.py")), "print(1)\n").unwrap();
    let cases_dir = package.join("cases").join(label);
    fs::create_dir_all(&cases_dir).unwrap();
    fs::write(cases_dir.join("sample_1.in"), b"1\n").unwrap();
    fs::write(cases_dir.join("sample_1.out"), b"1\n").unwrap();
    fs::write(
        cases_dir.join("problem.json"),
        format!(
            r#"{{"contest":"abc999","task":"abc999_{label}","url":"https://atcoder.jp/contests/abc999/tasks/abc999_{label}","samples":1}}"#
        ),
    )
    .unwrap();
    ProblemRef {
        package,
        label: label.to_owned(),
        info: ProblemInfo {
            contest: "abc999".to_owned(),
            task: format!("abc999_{label}"),
            url: String::new(),
            time_limit: None,
            memory_limit: None,
            score: None,
            samples: 1,
        },
    }
}

/// Multi-target Python runs must record the identity of the
/// interpreter the cases actually launched — resolved once for the
/// whole run — not a per-target config re-resolution (#963). A
/// mid-run `python.toml`/PATH change can therefore never bind a
/// later target's provenance to an environment it did not execute
/// under; the finish-time re-resolution only turns that divergence
/// into Stale.
#[cfg(unix)]
#[test]
fn python_targets_bind_launch_identity() {
    let dir = tempfile::tempdir().expect("tempdir");
    let atc_dir = dir.path().join(".atc");
    fs::create_dir_all(&atc_dir).unwrap();
    fs::write(atc_dir.join("config.json"), r#"{"runtime":"python"}"#).unwrap();
    let (fake, fake_b) = fake_python_pair(dir.path());
    fs::write(
        atc_dir.join("python.toml"),
        format!("interpreter = \"{}\"\n", fake.display()),
    )
    .unwrap();
    let root = WorkspaceRoot {
        root: dir.path().to_path_buf(),
        atc_dir,
    };
    let targets = vec![
        super::super::TestTarget {
            problem: python_target(dir.path(), "a"),
            runtime: crate::workspace::runtime::Runtime::Python,
        },
        super::super::TestTarget {
            problem: python_target(dir.path(), "b"),
            runtime: crate::workspace::runtime::Runtime::Python,
        },
    ];

    let envs = std::cell::RefCell::new(Vec::new());
    let phase = |_: &str| {};
    let note = |_: &str| {};
    let started_target =
        |_: &super::super::TestTarget, _: &[cases::CasePair], env: Option<String>| {
            envs.borrow_mut().push(env);
        };
    let finished_target = |_: &[CaseReport]| {};
    let execution = execute(
        &root,
        targets,
        None,
        Duration::from_secs(10),
        2,
        "debug",
        &Progress {
            started: Instant::now(),
            phase: &phase,
            note: &note,
            started_target: &started_target,
            original_timeout: Duration::from_secs(10),
            finished_target: &finished_target,
        },
    )
    .expect("execute");

    assert!(
        execution.cases.iter().all(|row| row.pass),
        "{:?}",
        execution
            .cases
            .iter()
            .map(|r| r.verdict)
            .collect::<Vec<_>>()
    );
    let envs = envs.into_inner();
    assert_eq!(envs.len(), 2);
    // Both targets ran under the interpreter resolved once at run
    // start (fake), even though python.toml now names fake_b: the
    // second target's provenance must not adopt the new config.
    let first = envs[0].as_ref().expect("python launch env");
    assert!(first.contains(&fake.display().to_string()), "{first}");
    assert!(!first.contains(&fake_b.display().to_string()), "{first}");
    assert_eq!(envs[1].as_ref(), Some(first), "mid-run env drift recorded");
    // A fresh resolution now yields fake_b — proving the recorded
    // env is the launch identity, not a re-resolution.
    let fresh =
        crate::workspace::python::fingerprint(&root, crate::workspace::runtime::Runtime::Python)
            .expect("fresh fingerprint");
    assert!(fresh.contains(&fake_b.display().to_string()), "{fresh}");
    assert_ne!(*first, fresh);
}
