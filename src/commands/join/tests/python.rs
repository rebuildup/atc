//! Python/PyPy commit-phase contract tests (design doc §0.1–§0.2,
//! §0.3): Cargo-free materialization, per-problem variant coexistence
//! (a `.py` package does not block a Rust join and vice versa), and
//! the evidence-free package deferral — all through the same
//! [`commit_joins`] core the CLI and TUI share.

use std::fs;

use super::*;

/// A root whose `.atc/config.json` selects the `python` runtime.
fn python_root() -> (tempfile::TempDir, WorkspaceRoot) {
    let (dir, root) = temp_root();
    fs::write(root.atc_dir.join("config.json"), r#"{"runtime":"python"}"#).expect("config");
    (dir, root)
}

/// A Cargo-free contest package holding one recognized problem and
/// one `.py` solution — positive Python evidence.
fn python_package(root: &WorkspaceRoot, name: &str) -> PathBuf {
    let dir = root.root.join(name);
    write_problem(&dir.join("cases/b"), name, &format!("{name}_b"));
    fs::create_dir_all(dir.join("src")).expect("mkdir src");
    fs::write(dir.join("src/b.py"), "print(1)\n").expect("src/b.py");
    dir
}

#[test]
fn python_join_materializes_py_without_any_cargo_files() {
    let (_dir, root) = python_root();
    commit_joins(
        &root,
        pending_contest("abc351", &[("abc351_a", "a"), ("abc351_ex", "ex")]),
    )
    .expect("python join");
    let contest = root.root.join("abc351");
    assert_eq!(
        fs::read_to_string(contest.join("src/a.py")).expect("src/a.py"),
        crate::workspace::template::DEFAULT_PY
    );
    assert!(contest.join("cases/a/problem.json").is_file());
    // Statement-only `_ex` tasks get case metadata but no source.
    assert!(contest.join("cases/ex/problem.json").is_file());
    assert!(!contest.join("src/ex.py").exists());
    // No Cargo artifacts anywhere in the package (design doc §0.2).
    for absent in [
        "Cargo.toml",
        "Cargo.lock",
        ".cargo",
        "rust.toml",
        "template.rs",
        "src/a.rs",
    ] {
        assert!(!contest.join(absent).exists(), "{absent} must not exist");
    }
    assert!(
        fs::read_to_string(contest.join(".gitignore"))
            .expect("gitignore")
            .contains("__pycache__/"),
        "python package ignores bytecode caches"
    );
    // `problem.json` stays runtime-agnostic: no runtime key, no
    // absolute paths (design doc §0.1).
    let meta = fs::read_to_string(contest.join("cases/a/problem.json")).expect("problem.json");
    assert!(!meta.contains("\"runtime\""), "{meta}");
    assert!(!meta.contains(&root.root.display().to_string()), "{meta}");
}

#[test]
fn python_join_copies_template_py_verbatim() {
    let (_dir, root) = python_root();
    let template = "# 日本語\r\n\r\ndef solve() -> int:\r\n    return 0\r\n";
    fs::write(root.atc_dir.join("template.py"), template).expect("template.py");
    commit_joins(&root, pending_problem("abc351", "abc351_a", "a")).expect("join");
    assert_eq!(
        fs::read(root.root.join("abc351/src/a.py")).expect("src/a.py"),
        template.as_bytes()
    );
}

#[test]
fn python_join_into_existing_python_package_keeps_sources() {
    let (_dir, root) = python_root();
    let contest = python_package(&root, "abc351");
    commit_joins(&root, pending_problem("abc351", "abc351_a", "a")).expect("join");
    assert_eq!(
        fs::read_to_string(contest.join("src/b.py")).expect("b.py"),
        "print(1)\n"
    );
    assert!(contest.join("src/a.py").is_file());
    assert!(!contest.join("Cargo.toml").exists());
}

#[test]
fn rust_join_adds_a_rust_variant_beside_python_sources() {
    // §0.3: the root `runtime` only defaults *new* answers. A
    // package holding `.py` sources does not block a Rust join —
    // the contest package may carry both variants (design doc §5).
    let (_dir, root) = temp_root();
    let contest = python_package(&root, "abc351");
    commit_joins(&root, pending_problem("abc351", "abc351_a", "a"))
        .expect("mixed-family package accepts a rust join");
    assert!(contest.join("src/a.rs").is_file());
    assert!(contest.join("Cargo.toml").is_file());
    assert_eq!(
        fs::read_to_string(contest.join("src/b.py")).expect("b.py"),
        "print(1)\n"
    );
}

#[test]
fn python_join_adds_a_python_variant_beside_rust_sources() {
    let (_dir, root) = python_root();
    let contest = package_dir(&root.root, "abc351");
    write_problem(&contest.join("cases/a"), "abc351", "abc351_a");
    fs::create_dir_all(contest.join("src")).expect("mkdir src");
    fs::write(contest.join("src/a.rs"), "fn main() {}\n").expect("src/a.rs");
    let joined = commit_joins(&root, pending_problem("abc351", "abc351_b", "b"))
        .expect("mixed-family package accepts a python join");
    assert!(joined[0].scaffold);
    assert!(contest.join("src/b.py").is_file());
    assert_eq!(
        fs::read_to_string(contest.join("src/a.rs")).expect("a.rs"),
        "fn main() {}\n"
    );
}

#[test]
fn evidence_free_package_takes_the_workspace_runtime() {
    // A `cases/` + `problem.json` tree without `src/` evidence is a
    // skeleton awaiting adoption: the workspace runtime decides its
    // family — Rust gets Cargo files, Python gets none.
    for (runtime, config, source, cargo) in [
        ("rust", None, "src/a.rs", true),
        ("python", Some(r#"{"runtime":"python"}"#), "src/a.py", false),
    ] {
        let (_dir, root) = temp_root();
        if let Some(config) = config {
            fs::write(root.atc_dir.join("config.json"), config).expect("config");
        }
        let contest = root.root.join("abc351");
        write_problem(&contest.join("cases/a"), "abc351", "abc351_a");
        commit_joins(&root, pending_problem("abc351", "abc351_a", "a"))
            .unwrap_or_else(|e| panic!("{runtime} join: {e}"));
        assert!(contest.join(source).is_file(), "{runtime}: {source}");
        assert_eq!(contest.join("Cargo.toml").is_file(), cargo, "{runtime}");
    }
}

#[test]
fn python_rejoin_is_idempotent_and_keeps_user_bytes() {
    let (_dir, root) = python_root();
    let contest = root.root.join("abc351");
    commit_joins(&root, pending_problem("abc351", "abc351_a", "a")).expect("join");
    fs::write(contest.join("src/a.py"), "print(\"mine\")\n").expect("user source");
    commit_joins(&root, pending_problem("abc351", "abc351_a", "a")).expect("re-join");
    assert_eq!(
        fs::read_to_string(contest.join("src/a.py")).expect("src/a.py"),
        "print(\"mine\")\n"
    );
    // A `.py` source never satisfies a `[[bin]]`-style claim and no
    // Cargo manifest appears on re-join either.
    assert!(!contest.join("Cargo.toml").exists());
}
