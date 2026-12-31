use super::super::preflight;
use super::*;

/// Python submit plan: the runtime keyword resolves the unique
/// versioned `CPython` option; `PyPy`/`Codon`/ambiguous forms are refused
/// (design doc §0.4).
#[test]
fn python_plan_resolves_cpython_and_refuses_other_implementations() {
    let dir = tempfile::tempdir().expect("tempdir");
    init_project(dir.path(), crate::workspace::runtime::Runtime::Python).expect("init");
    fs::write(
        dir.path().join(".atc/config.json"),
        r#"{"runtime":"python","language":"python"}"#,
    )
    .expect("config");
    let root = WorkspaceRoot {
        root: dir.path().to_path_buf(),
        atc_dir: dir.path().join(".atc"),
    };
    let package = root.root.join("abc350");
    fs::create_dir_all(package.join("src")).expect("mkdir src");
    fs::create_dir_all(package.join("cases/a")).expect("mkdir cases");
    write_problem(&package.join("cases/a"), "abc350", "abc350_a");
    fs::write(package.join("src/a.py"), "print(1)\n").expect("source");
    let problem = crate::workspace::ProblemRef {
        package: package.clone(),
        label: "a".to_owned(),
        info: crate::workspace::ProblemInfo {
            contest: "abc350".to_owned(),
            task: "abc350_a".to_owned(),
            url: "https://atcoder.jp/contests/abc350/tasks/abc350_a".to_owned(),
            time_limit: None,
            memory_limit: None,
            score: None,
            samples: 0,
        },
    };
    let source = "print(1)\n".to_owned();
    let form = parsed_form(
        "abc350_a",
        r#"<option value="8001">Python (CPython 3.13.7)</option>
           <option value="8002">Python (PyPy 3.11-v7.3.20)</option>
           <option value="8003">Python (Codon 0.19.3)</option>"#,
        "",
    );
    let plan = preflight::plan_for_form(
        &root,
        problem.clone(),
        crate::workspace::runtime::Runtime::Python,
        source.clone(),
        "python",
        &form,
        true,
    )
    .expect("python plan");
    assert_eq!(plan.language.name, "Python (CPython 3.13.7)");
    assert_eq!(plan.language.id, "8001");
    assert_eq!(plan.runtime, crate::workspace::runtime::Runtime::Python);
    // The PyPy keyword is a different runtime's choice: refused.
    assert!(
        preflight::plan_for_form(
            &root,
            problem.clone(),
            crate::workspace::runtime::Runtime::Python,
            source.clone(),
            "pypy",
            &form,
            true
        )
        .is_err()
    );
    // Codon — alone or by explicit official name — is never a
    // CPython/PyPy submission (#955).
    assert!(
        preflight::plan_for_form(
            &root,
            problem.clone(),
            crate::workspace::runtime::Runtime::Python,
            source.clone(),
            "Python (Codon 0.19.3)",
            &form,
            true
        )
        .is_err()
    );
    let codon_only = parsed_form(
        "abc350_a",
        r#"<option value="8003">Python (Codon 0.19.3)</option>"#,
        "",
    );
    assert!(
        preflight::plan_for_form(
            &root,
            problem,
            crate::workspace::runtime::Runtime::Python,
            source,
            "python",
            &codon_only,
            true
        )
        .is_err()
    );
}
