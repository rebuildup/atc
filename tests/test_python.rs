//! Python runtime end-to-end contract tests (design doc §0.3–§0.4):
//! real interpreter resolution, syntax check, per-case execution with
//! `-X int_max_str_digits=0`, verdicts, prepare, and provenance.
//! Tests skip cleanly when no CPython/PyPy interpreter is installed.

use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};

use serde_json::Value;

fn atc(cwd: &Path, args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_atc"))
        .current_dir(cwd)
        .env_remove("CARGO_TARGET_DIR")
        .args(args)
        .output()
        .expect("run atc")
}

fn json(output: &Output) -> Value {
    serde_json::from_slice(&output.stdout).expect("JSON stdout")
}

/// `Some(path)` when a usable `python`/`python3` (or pypy) exists.
fn interpreter() -> Option<&'static str> {
    ["python3", "python", "pypy3", "pypy"]
        .into_iter()
        .find(|name| {
            Command::new(name)
                .arg("--version")
                .output()
                .is_ok_and(|out| out.status.success())
        })
}

/// A python-runtime workspace with one joined problem `abc081/b`.
fn fixture(source: &str) -> (tempfile::TempDir, PathBuf) {
    let dir = tempfile::tempdir().expect("fixture directory");
    let root = dir.path();
    let init = atc(root, &["init", "--language", "python"]);
    assert!(init.status.success(), "init: {init:?}");
    let contest = root.join("abc081");
    let cases = contest.join("cases/b");
    fs::create_dir_all(&cases).unwrap();
    fs::create_dir_all(contest.join("src")).unwrap();
    fs::write(contest.join("src/b.py"), source).unwrap();
    fs::write(
        cases.join("problem.json"),
        r#"{"contest":"abc081","task":"abc081_b","url":"https://atcoder.jp/contests/abc081/tasks/abc081_b","samples":1}"#,
    )
    .unwrap();
    fs::write(cases.join("sample_1.in"), "1\n").unwrap();
    fs::write(cases.join("sample_1.out"), "2\n").unwrap();
    (dir, contest)
}

const ECHO_DOUBLE: &str = "import sys\nn = int(sys.stdin.read())\nprint(n * 2)\n";

#[test]
fn python_test_passes_with_real_interpreter() {
    let Some(_interp) = interpreter() else {
        eprintln!("skip: no Python interpreter on PATH");
        return;
    };
    let (_dir, contest) = fixture(ECHO_DOUBLE);
    let output = atc(&contest, &["test", "b", "--json"]);
    assert!(output.status.success(), "{output:?}");
    let value = json(&output);
    assert_eq!(value["pass"], true, "{value}");
    assert_eq!(value["cases"][0]["verdict"], "PASS", "{value}");
}

#[test]
fn python_verdicts_cover_wa_re_tle_and_ce() {
    let Some(_interp) = interpreter() else {
        eprintln!("skip: no Python interpreter on PATH");
        return;
    };
    // WA: wrong answer.
    let (_dir, contest) = fixture("print(1)\n");
    let output = atc(&contest, &["test", "b", "--json"]);
    assert!(!output.status.success(), "{output:?}");
    assert_eq!(json(&output)["cases"][0]["verdict"], "WA");

    // RE: runtime exception.
    let (_dir, contest) = fixture("raise RuntimeError('boom')\n");
    let output = atc(&contest, &["test", "b", "--json"]);
    assert!(!output.status.success(), "{output:?}");
    let value = json(&output);
    assert_eq!(value["cases"][0]["verdict"], "RE", "{value}");
    assert!(
        value["cases"][0]["stderr"]
            .as_str()
            .is_some_and(|s| s.contains("RuntimeError")),
        "{value}"
    );

    // TLE: sleeps past the timeout.
    let (_dir, contest) = fixture("import time\ntime.sleep(30)\n");
    let output = atc(&contest, &["test", "b", "--timeout", "1", "--json"]);
    assert!(!output.status.success(), "{output:?}");
    assert_eq!(json(&output)["cases"][0]["verdict"], "TLE");

    // CE: syntax error — a single-target run fails before any case
    // executes, same contract as a Rust compile error.
    let (_dir, contest) = fixture("def broken(:\n");
    let output = atc(&contest, &["test", "b"]);
    assert!(!output.status.success(), "{output:?}");
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(stderr.contains("syntax check failed"), "{stderr}");
}

#[test]
fn python_prepare_checks_syntax_only_and_rejects_dependencies_only() {
    let Some(_interp) = interpreter() else {
        eprintln!("skip: no Python interpreter on PATH");
        return;
    };
    let (_dir, contest) = fixture(ECHO_DOUBLE);
    let output = atc(&contest, &["test", "b", "--prepare", "--json"]);
    assert!(output.status.success(), "{output:?}");
    let value = json(&output);
    assert_eq!(value["profile"], "python", "{value}");
    // The solution body must not run: a source that would fail at
    // runtime still prepares cleanly.
    let (_dir, contest) = fixture("raise RuntimeError('never runs')\n");
    let output = atc(&contest, &["test", "b", "--prepare"]);
    assert!(output.status.success(), "{output:?}");
    // --dependencies-only is explicitly out of scope for Python.
    let output = atc(&contest, &["test", "b", "--prepare", "--dependencies-only"]);
    assert!(!output.status.success(), "{output:?}");
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(stderr.contains("does not apply"), "{stderr}");
}

#[test]
fn python_toml_selects_and_rejects_interpreters() {
    let Some(python3) = interpreter() else {
        eprintln!("skip: no Python interpreter on PATH");
        return;
    };
    let (dir, contest) = fixture(ECHO_DOUBLE);
    let atc_dir = dir.path().join(".atc");
    // A configured interpreter is honored.
    fs::write(
        atc_dir.join("python.toml"),
        format!("interpreter = \"{python3}\"\n"),
    )
    .unwrap();
    let output = atc(&contest, &["test", "b", "--json"]);
    assert!(output.status.success(), "{output:?}");

    // A bogus interpreter is an explicit environment failure.
    fs::write(
        atc_dir.join("python.toml"),
        "interpreter = \"atc-no-such-python\"\n",
    )
    .unwrap();
    let output = atc(&contest, &["test", "b"]);
    assert!(!output.status.success(), "{output:?}");
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(stderr.contains("atc-no-such-python"), "{stderr}");
}

#[test]
fn python_results_record_provenance() {
    let Some(_interp) = interpreter() else {
        eprintln!("skip: no Python interpreter on PATH");
        return;
    };
    let (dir, contest) = fixture(ECHO_DOUBLE);
    let output = atc(&contest, &["test", "b", "--json"]);
    assert!(output.status.success(), "{output:?}");
    // The stored result binds source+cases+interpreter identity
    // (design doc §0.4), not just a bare pass flag.
    let results = dir.path().join(".atc/results/abc081/abc081_b.json");
    let text = fs::read_to_string(&results).expect("results file");
    let value: Value = serde_json::from_str(&text).expect("results json");
    assert_eq!(value["test"]["all_pass"], true, "{value}");
    assert_eq!(value["test"]["provenance"]["status"], "full", "{value}");
    assert!(
        value["test"]["provenance"]["fingerprint"]
            .as_str()
            .is_some_and(|f| f.len() == 64),
        "{value}"
    );
}
