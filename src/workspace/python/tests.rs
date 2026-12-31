//! Tests for interpreter launch-identity binding (#963): the
//! provenance identity must change when the executable file behind a
//! stable path changes, even when the probed implementation and
//! version stay identical.

use super::*;
use crate::state::WorkspaceRoot;
use std::os::unix::fs::PermissionsExt;

/// A fake interpreter reporting `implementation`/`version`/`pypy`.
fn fake_impl(path: &Path, implementation: &str, version: &str, pypy: &str) {
    fs::write(
        path,
        format!("#!/bin/sh\nif [ \"$1\" = \"-c\" ]; then printf '{implementation}\\n{version}\\n{pypy}\\n'; else cat; fi\n"),
    )
    .unwrap();
    fs::set_permissions(path, fs::Permissions::from_mode(0o755)).unwrap();
}

/// A fake `CPython`: answers the version probe with fixed output and
/// `cat`s stdin for case runs. `pad` changes the file bytes (and size)
/// without changing the reported implementation/version.
fn fake_python(path: &Path, pad: &str) {
    fs::write(
        path,
        format!("#!/bin/sh\n# {pad}\nif [ \"$1\" = \"-c\" ]; then printf 'cpython\\n3.13.7\\n\\n'; else cat; fi\n"),
    )
    .unwrap();
    fs::set_permissions(path, fs::Permissions::from_mode(0o755)).unwrap();
}

fn root_with_toml(dir: &tempfile::TempDir, toml: &str) -> WorkspaceRoot {
    let atc_dir = dir.path().join(".atc");
    fs::create_dir_all(&atc_dir).expect("mkdir .atc");
    fs::write(atc_dir.join("python.toml"), toml).unwrap();
    WorkspaceRoot {
        root: dir.path().to_path_buf(),
        atc_dir,
    }
}

fn root_with_interpreter(dir: &tempfile::TempDir, program: &Path) -> WorkspaceRoot {
    root_with_toml(dir, &format!("interpreter = \"{}\"\n", program.display()))
}

#[cfg(unix)]
#[test]
fn same_path_same_version_replacement_changes_identity() {
    let dir = tempfile::tempdir().expect("tempdir");
    let program = dir.path().join("fake-python");
    fake_python(&program, "v1");
    let root = root_with_interpreter(&dir, &program);

    let before = fingerprint(&root, Runtime::Python).expect("fingerprint before");
    assert!(before.contains("3.13.7"), "{before}");

    // Same path, same probed implementation and version — only the
    // file bytes (and mtime) differ. The pre-#963 fingerprint
    // (path+version only) could not tell these apart.
    fake_python(&program, "v2-different-bytes");
    let after = fingerprint(&root, Runtime::Python).expect("fingerprint after");
    assert_ne!(before, after, "replaced interpreter kept identity");
}

#[cfg(unix)]
#[test]
fn interpreter_disappearance_is_unknown_env() {
    let dir = tempfile::tempdir().expect("tempdir");
    let program = dir.path().join("fake-python");
    fake_python(&program, "v1");
    let root = root_with_interpreter(&dir, &program);
    assert!(fingerprint(&root, Runtime::Python).is_some());

    fs::remove_file(&program).unwrap();
    assert_eq!(fingerprint(&root, Runtime::Python), None);
}

#[cfg(unix)]
#[test]
fn unchanged_interpreter_identity_is_stable() {
    let dir = tempfile::tempdir().expect("tempdir");
    let program = dir.path().join("fake-python");
    fake_python(&program, "v1");
    let root = root_with_interpreter(&dir, &program);

    let first = fingerprint(&root, Runtime::Python).expect("first");
    let second = fingerprint(&root, Runtime::Python).expect("second");
    assert_eq!(first, second);
}

/// Design doc §0.3: `[interpreter] python`/`pypy` pin each runtime
/// independently.
#[cfg(unix)]
#[test]
fn interpreter_table_pins_each_runtime() {
    let dir = tempfile::tempdir().expect("tempdir");
    let cpython = dir.path().join("fake-cpython");
    let pypy = dir.path().join("fake-pypy");
    fake_impl(&cpython, "cpython", "3.13.7", "");
    fake_impl(&pypy, "pypy", "3.11.13", "7.3.20");
    let root = root_with_toml(
        &dir,
        &format!(
            "[interpreter]\npython = \"{}\"\npypy = \"{}\"\n",
            cpython.display(),
            pypy.display()
        ),
    );

    let python = resolve(&root, Runtime::Python).expect("python resolve");
    assert_eq!(python.program, cpython);
    assert_eq!(python.spec, cpython.display().to_string());
    let pypy_interp = resolve(&root, Runtime::Pypy).expect("pypy resolve");
    assert_eq!(pypy_interp.program, pypy);
}

/// Design doc §0.3: the legacy top-level `interpreter` applies only
/// to the runtime its executable probes as; the other runtime falls
/// back to PATH discovery (never the mismatched executable).
#[cfg(unix)]
#[test]
fn legacy_interpreter_binds_only_the_matching_runtime() {
    let dir = tempfile::tempdir().expect("tempdir");
    let cpython = dir.path().join("fake-cpython");
    fake_impl(&cpython, "cpython", "3.13.7", "");
    let root = root_with_interpreter(&dir, &cpython);

    let python = resolve(&root, Runtime::Python).expect("python resolve");
    assert_eq!(python.program, cpython);
    // `pypy` must not borrow the CPython executable: either PATH
    // discovery fails (no PyPy installed) or it resolves a different
    // program — never the legacy spec.
    if let Ok(interp) = resolve(&root, Runtime::Pypy) {
        assert_ne!(interp.program, cpython);
    }
}

/// A legacy `interpreter` that probes as `PyPy` binds `pypy`, not
/// `python`.
#[cfg(unix)]
#[test]
fn legacy_pypy_interpreter_binds_pypy() {
    let dir = tempfile::tempdir().expect("tempdir");
    let pypy = dir.path().join("fake-pypy");
    fake_impl(&pypy, "pypy", "3.11.13", "7.3.20");
    let root = root_with_interpreter(&dir, &pypy);

    let interp = resolve(&root, Runtime::Pypy).expect("pypy resolve");
    assert_eq!(interp.program, pypy);
    if let Ok(found) = resolve(&root, Runtime::Python) {
        assert_ne!(found.program, pypy);
    }
}

/// An unresolvable legacy `interpreter` fails with repair guidance
/// pointing at the `[interpreter]` table — never a silent fallback.
#[cfg(unix)]
#[test]
fn unresolvable_legacy_interpreter_fails_with_guidance() {
    let dir = tempfile::tempdir().expect("tempdir");
    let root = root_with_interpreter(&dir, &dir.path().join("missing-python"));
    let err = resolve(&root, Runtime::Python).expect_err("must fail");
    let text = err.to_string();
    assert!(text.contains("legacy `interpreter"), "{text}");
    assert!(text.contains("[interpreter] python"), "{text}");
}

/// Unknown keys in `[interpreter]` are refused, not ignored.
#[cfg(unix)]
#[test]
fn unknown_interpreter_table_key_is_rejected() {
    let dir = tempfile::tempdir().expect("tempdir");
    let root = root_with_toml(&dir, "[interpreter]\nrust = \"cargo\"\n");
    let err = resolve(&root, Runtime::Python).expect_err("must fail");
    assert!(err.to_string().contains("unknown key `rust`"), "{err}");
}

/// A non-string `[interpreter]` value is refused.
#[cfg(unix)]
#[test]
fn non_string_interpreter_value_is_rejected() {
    let dir = tempfile::tempdir().expect("tempdir");
    let root = root_with_toml(&dir, "[interpreter]\npython = 3\n");
    let err = resolve(&root, Runtime::Python).expect_err("must fail");
    assert!(err.to_string().contains("python"), "{err}");
}
