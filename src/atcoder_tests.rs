//! Official submit form and Rust option contracts.

use super::*;

fn form(fixed_task: &str, options: &str) -> SubmitForm {
    parse_submit_form(&format!(
        r#"<form method="POST" action="/contests/abc350/submit">
        <input name="csrf_token" value="fixture">
        <input name="data.TaskScreenName" value="{fixed_task}">
        <select name="data.LanguageId">{options}</select>
        </form>"#,
    ))
    .expect("parse")
    .expect("form")
}

#[test]
fn exact_versioned_rust_is_taken_from_form_options() {
    let fixture = form(
        "abc350_a",
        r#"<option value="8001">Python (3.11.0)</option>
           <option value="7002">Rust (rustc 1.85.0)</option>
           <option value="7003" disabled>Rust (rustc 1.90.0)</option>"#,
    );
    verify_form_target(&fixture, "abc350", "abc350_a").expect("target");
    let rust = resolve_language_for(&fixture, "Rust", Runtime::Rust).expect("Rust");
    assert_eq!(rust.name, "Rust (rustc 1.85.0)");
    assert_eq!(rust.id, "7002");
    assert_eq!(
        resolve_language_for(&fixture, &rust.name, Runtime::Rust).expect("exact"),
        rust
    );
    assert!(resolve_language_for(&fixture, "Python", Runtime::Rust).is_err());
    assert!(resolve_language_for(&fixture, "rustc", Runtime::Rust).is_err());
    assert!(resolve_language_for(&fixture, "Rust (1.85.0)", Runtime::Rust).is_err());
}

#[test]
fn wrong_task_action_missing_version_and_ambiguous_ids_are_rejected() {
    let mut fixture = form("abc350_b", r#"<option value="7002">Rust (1.85.0)</option>"#);
    assert!(verify_form_target(&fixture, "abc350", "abc350_a").is_err());
    fixture.action = "https://atcoder.jp.example/contests/abc350/submit".to_owned();
    assert!(verify_form_target(&fixture, "abc350", "abc350_b").is_err());

    for options in [
        r#"<option value="7002">Rust</option>"#,
        r#"<option value="invalid">Rust (1.85.0)</option>"#,
        r#"<option value="7002">Rust (1.85.0)</option><option value="7002">Python (3.11.0)</option>"#,
        r#"<option value="7002">Rust (1.85.0)</option><option value="7003">Rust (1.89.0)</option>"#,
    ] {
        assert!(resolve_language_for(&form("abc350_a", options), "rust", Runtime::Rust).is_err());
    }
}

#[test]
fn python_runtime_resolves_only_its_own_implementation() {
    // Real official spellings (#955): CPython, PyPy, and Codon all
    // share the `Python (` prefix, so the implementation label — not
    // the prefix — decides the backend.
    let fixture = form(
        "abc351_a",
        r#"<option value="8001">Python (CPython 3.13.7)</option>
           <option value="8002">Python (PyPy 3.11-v7.3.20)</option>
           <option value="8003">Python (Codon 0.19.3)</option>"#,
    );
    let cpython = resolve_language_for(&fixture, "python", Runtime::Python).expect("cpython");
    assert_eq!(cpython.name, "Python (CPython 3.13.7)");
    assert_eq!(cpython.id, "8001");
    // Exact official display name resolves identically.
    assert_eq!(
        resolve_language_for(&fixture, "Python (CPython 3.13.7)", Runtime::Python).expect("exact"),
        cpython
    );
    // The PyPy runtime keyword selects only the PyPy option.
    let pypy = resolve_language_for(&fixture, "pypy", Runtime::Pypy).expect("pypy");
    assert_eq!(pypy.name, "Python (PyPy 3.11-v7.3.20)");
    assert_eq!(pypy.id, "8002");
    // Cross-runtime keywords and foreign backends are refused —
    // including an explicit Codon selection.
    assert!(resolve_language_for(&fixture, "pypy", Runtime::Python).is_err());
    assert!(resolve_language_for(&fixture, "python", Runtime::Pypy).is_err());
    assert!(resolve_language_for(&fixture, "Codon", Runtime::Python).is_err());
    assert!(resolve_language_for(&fixture, "Python (Codon 0.19.3)", Runtime::Python).is_err());
    assert!(resolve_language_for(&fixture, "Python (Codon 0.19.3)", Runtime::Pypy).is_err());
    // The keyword is case-insensitive like every other query.
    assert_eq!(
        resolve_language_for(&fixture, "Python", Runtime::Python).expect("keyword"),
        cpython
    );
}

#[test]
fn python_impl_labels_and_legacy_spellings() {
    // Codon alone on the form: no CPython/PyPy candidate exists.
    let codon_only = form(
        "abc351_a",
        r#"<option value="8003">Python (Codon 0.19.3)</option>"#,
    );
    assert!(resolve_language_for(&codon_only, "python", Runtime::Python).is_err());
    assert!(resolve_language_for(&codon_only, "pypy", Runtime::Pypy).is_err());

    // Unknown or malformed implementation labels fail closed.
    for bad in ["Python (GraalPy 3.11.0)", "Python (CPython beta)"] {
        let fixture = form(
            "abc351_a",
            &format!(r#"<option value="8001">{bad}</option>"#),
        );
        assert!(
            resolve_language_for(&fixture, "python", Runtime::Python).is_err(),
            "{bad}"
        );
    }

    // The legacy bare-version spelling is CPython (evidence: older
    // official lists used `Python (3.x.y)` before implementation
    // labels were added).
    let legacy = form(
        "abc351_a",
        r#"<option value="8001">Python (3.13.7)</option>"#,
    );
    let resolved =
        resolve_language_for(&legacy, "python", Runtime::Python).expect("legacy cpython");
    assert_eq!(resolved.name, "Python (3.13.7)");
}

#[test]
fn python_ambiguous_versions_and_bad_ids_are_rejected() {
    // Two enabled CPython options: the keyword is ambiguous and the
    // exact name still resolves.
    let fixture = form(
        "abc351_a",
        r#"<option value="8001">Python (CPython 3.13.7)</option>
           <option value="8004">Python (CPython 3.11.0)</option>"#,
    );
    assert!(resolve_language_for(&fixture, "python", Runtime::Python).is_err());
    let exact = resolve_language_for(&fixture, "Python (CPython 3.11.0)", Runtime::Python)
        .expect("exact older version");
    assert_eq!(exact.id, "8004");

    for options in [
        // Unversioned name is not a candidate.
        r#"<option value="8001">Python</option>"#,
        // Shared language id.
        r#"<option value="8001">Python (CPython 3.13.7)</option><option value="8001">Python (PyPy 3.11-v7.3.20)</option>"#,
        // Non-numeric id.
        r#"<option value="x">Python (CPython 3.13.7)</option>"#,
    ] {
        assert!(
            resolve_language_for(&form("abc351_a", options), "python", Runtime::Python).is_err(),
            "{options}"
        );
    }
}
