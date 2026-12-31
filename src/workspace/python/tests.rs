//! Tests for interpreter launch-identity binding (#963): the
//! provenance identity must change when the executable file behind a
//! stable path changes, even when the probed implementation and
//! version stay identical.

use super::*;
use crate::state::WorkspaceRoot;
use std::os::unix::fs::PermissionsExt;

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

fn root_with_interpreter(dir: &tempfile::TempDir, program: &Path) -> WorkspaceRoot {
    let atc_dir = dir.path().join(".atc");
    fs::create_dir_all(&atc_dir).expect("mkdir .atc");
    fs::write(
        atc_dir.join("python.toml"),
        format!("interpreter = \"{}\"\n", program.display()),
    )
    .unwrap();
    WorkspaceRoot {
        root: dir.path().to_path_buf(),
        atc_dir,
    }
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
