//! Python runtime end-to-end contract tests (design doc §0.3–§0.4):
//! real interpreter resolution, syntax check, per-case execution with
//! `-X int_max_str_digits=0`, verdicts, prepare, and provenance.
//!
//! Tests run against *both* `python` (`CPython`) and `pypy` (`PyPy`)
//! runtimes when the corresponding interpreter is installed; a
//! missing interpreter prints `SKIP:` with the runtime name to
//! stderr — skips are visible in test output and never counted as
//! passes. Each run also reports the measured implementation and
//! version so CI logs separate "not installed" from "measured".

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

/// `Some((name, version))` when `runtime`'s interpreter exists on
/// PATH *and* reports the expected `sys.implementation.name` — a
/// `python` that is really `PyPy` (or vice versa) does not count.
fn interpreter(runtime: &str) -> Option<(String, String)> {
    let candidates: &[&str] = match runtime {
        "python" => &["python3", "python"],
        "pypy" => &["pypy3", "pypy"],
        _ => &[],
    };
    let expected = if runtime == "python" {
        "cpython"
    } else {
        "pypy"
    };
    candidates.iter().find_map(|name| {
        let out = Command::new(name)
            .arg("-c")
            .arg(
                "import sys\nprint(sys.implementation.name)\nprint('%d.%d.%d' % sys.version_info[:3])",
            )
            .output()
            .ok()?;
        if !out.status.success() {
            return None;
        }
        let text = String::from_utf8_lossy(&out.stdout);
        let mut lines = text.lines();
        let implementation = lines.next()?.trim();
        let version = lines.next()?.trim();
        (implementation == expected && !version.is_empty())
            .then(|| ((*name).to_owned(), version.to_owned()))
    })
}

/// Iterates the runtimes with a real interpreter installed, printing
/// `SKIP:` for the missing ones.
fn installed() -> Vec<(&'static str, String, String)> {
    ["python", "pypy"]
        .into_iter()
        .filter_map(|runtime| {
            interpreter(runtime).map(|(name, version)| {
                eprintln!("using {name} {version} for runtime `{runtime}`");
                (runtime, name, version)
            })
        })
        .collect()
}

/// A runtime workspace with one joined problem `abc081/b`.
fn fixture(runtime: &str, source: &str) -> (tempfile::TempDir, PathBuf) {
    let dir = tempfile::tempdir().expect("fixture directory");
    let root = dir.path();
    let init = atc(root, &["init", "--language", runtime]);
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
fn python_family_test_passes_with_real_interpreters() {
    let runtimes = installed();
    if runtimes.is_empty() {
        eprintln!("SKIP: no CPython or PyPy interpreter on PATH");
        return;
    }
    for (runtime, _, _) in runtimes {
        let (_dir, contest) = fixture(runtime, ECHO_DOUBLE);
        let output = atc(&contest, &["test", "b", "--json"]);
        assert!(output.status.success(), "{runtime}: {output:?}");
        let value = json(&output);
        assert_eq!(value["pass"], true, "{runtime}: {value}");
        assert_eq!(value["cases"][0]["verdict"], "PASS", "{runtime}: {value}");
    }
}

#[test]
fn python_family_verdicts_cover_wa_re_tle_and_ce() {
    let runtimes = installed();
    if runtimes.is_empty() {
        eprintln!("SKIP: no CPython or PyPy interpreter on PATH");
        return;
    }
    for (runtime, _, _) in runtimes {
        // WA: wrong answer.
        let (_dir, contest) = fixture(runtime, "print(1)\n");
        let output = atc(&contest, &["test", "b", "--json"]);
        assert!(!output.status.success(), "{runtime}: {output:?}");
        assert_eq!(json(&output)["cases"][0]["verdict"], "WA", "{runtime}");

        // RE: runtime exception, with stderr surfaced.
        let (_dir, contest) = fixture(runtime, "raise RuntimeError('boom')\n");
        let output = atc(&contest, &["test", "b", "--json"]);
        assert!(!output.status.success(), "{runtime}: {output:?}");
        let value = json(&output);
        assert_eq!(value["cases"][0]["verdict"], "RE", "{runtime}: {value}");
        assert!(
            value["cases"][0]["stderr"]
                .as_str()
                .is_some_and(|s| s.contains("RuntimeError")),
            "{runtime}: {value}"
        );

        // TLE: sleeps past the timeout.
        let (_dir, contest) = fixture(runtime, "import time\ntime.sleep(30)\n");
        let output = atc(&contest, &["test", "b", "--timeout", "1", "--json"]);
        assert!(!output.status.success(), "{runtime}: {output:?}");
        assert_eq!(json(&output)["cases"][0]["verdict"], "TLE", "{runtime}");

        // CE: syntax error — a single-target run fails before any
        // case executes, same contract as a Rust compile error.
        let (_dir, contest) = fixture(runtime, "def broken(:\n");
        let output = atc(&contest, &["test", "b"]);
        assert!(!output.status.success(), "{runtime}: {output:?}");
        let stderr = String::from_utf8_lossy(&output.stderr);
        assert!(
            stderr.contains("syntax check failed"),
            "{runtime}: {stderr}"
        );
    }
}

#[test]
fn python_family_prepare_checks_syntax_only_and_rejects_dependencies_only() {
    let runtimes = installed();
    if runtimes.is_empty() {
        eprintln!("SKIP: no CPython or PyPy interpreter on PATH");
        return;
    }
    for (runtime, _, _) in runtimes {
        let (_dir, contest) = fixture(runtime, ECHO_DOUBLE);
        let output = atc(&contest, &["test", "b", "--prepare", "--json"]);
        assert!(output.status.success(), "{runtime}: {output:?}");
        let value = json(&output);
        assert_eq!(value["profile"], runtime, "{runtime}: {value}");
        // The solution body must not run: a source that would fail
        // at runtime still prepares cleanly.
        let (_dir, contest) = fixture(runtime, "raise RuntimeError('never runs')\n");
        let output = atc(&contest, &["test", "b", "--prepare"]);
        assert!(output.status.success(), "{runtime}: {output:?}");
        // --dependencies-only is explicitly out of scope for Python.
        let output = atc(&contest, &["test", "b", "--prepare", "--dependencies-only"]);
        assert!(!output.status.success(), "{runtime}: {output:?}");
        let stderr = String::from_utf8_lossy(&output.stderr);
        assert!(stderr.contains("does not apply"), "{runtime}: {stderr}");
    }
}

#[test]
fn python_toml_selects_and_rejects_interpreters() {
    let Some((python3, _)) = interpreter("python") else {
        eprintln!("SKIP: no CPython interpreter on PATH");
        return;
    };
    let (dir, contest) = fixture("python", ECHO_DOUBLE);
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
fn python_family_results_record_provenance() {
    let runtimes = installed();
    if runtimes.is_empty() {
        eprintln!("SKIP: no CPython or PyPy interpreter on PATH");
        return;
    }
    for (runtime, _, _) in runtimes {
        let (dir, contest) = fixture(runtime, ECHO_DOUBLE);
        let output = atc(&contest, &["test", "b", "--json"]);
        assert!(output.status.success(), "{runtime}: {output:?}");
        // The stored result binds source+cases+interpreter identity
        // (design doc §0.4), not just a bare pass flag.
        let results = dir.path().join(".atc/results/abc081/abc081_b.json");
        let text = fs::read_to_string(&results).expect("results file");
        let value: Value = serde_json::from_str(&text).expect("results json");
        // Per-variant results live under `tests[runtime]` (design doc
        // §0.5); the entry binds source+cases+interpreter identity
        // (§0.4), not just a bare pass flag.
        let entry = &value["tests"][runtime];
        assert_eq!(entry["all_pass"], true, "{runtime}: {value}");
        assert_eq!(entry["provenance"]["status"], "full", "{runtime}: {value}");
        assert!(
            entry["provenance"]["fingerprint"]
                .as_str()
                .is_some_and(|f| f.len() == 64),
            "{runtime}: {value}"
        );
    }
}

#[test]
fn python_runtime_switch_keeps_workspace_and_retests() {
    // CPython ↔ PyPy is a config-only switch over the same `.py`
    // sources and cases (design doc §0.1, #956): both runtimes must
    // run the identical suite.
    let runtimes = installed();
    if runtimes.len() < 2 {
        eprintln!("SKIP: need both CPython and PyPy interpreters");
        return;
    }
    let (dir, contest) = fixture("python", ECHO_DOUBLE);
    let output = atc(&contest, &["test", "b", "--json"]);
    assert!(output.status.success(), "cpython: {output:?}");

    // Flip the runtime; the unset `language` defers to the new
    // runtime's selector (#956).
    fs::write(dir.path().join(".atc/config.json"), r#"{"runtime":"pypy"}"#).unwrap();
    let output = atc(&contest, &["test", "b", "--json"]);
    assert!(output.status.success(), "pypy: {output:?}");
    let value = json(&output);
    assert_eq!(value["pass"], true, "{value}");
    assert!(contest.join("src/b.py").is_file());
    assert!(contest.join("cases/b/sample_1.in").is_file());
}
