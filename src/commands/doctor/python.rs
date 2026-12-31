//! Python/PyPy interpreter check for `atc doctor` (design doc §0.3):
//! the selected runtime, the resolved executable, the measured
//! versions, and the official reference versions.

use crate::state::WorkspaceRoot;
use crate::workspace::python;
use crate::workspace::runtime::Runtime;

use super::Check;

/// Reports the workspace's Python interpreter: resolution failures
/// (missing executable, wrong implementation, Python 2, probe
/// failure) are hard failures; a version differing from the official
/// reference is a warning because local Python 3 practice stays
/// valid — atc just never claims official-environment equivalence.
/// For `PyPy` both the Python compatibility version and the `PyPy`
/// implementation release are compared; an unreadable implementation
/// version is reported as unverified, never as a match (#957).
pub(super) fn interpreter_check(project: &WorkspaceRoot, runtime: Runtime) -> Check {
    match python::resolve(project, runtime) {
        Ok(interpreter) => {
            let (official, _, pypy_expected) = python::official_reference(runtime);
            let mut detail = format!(
                "{} {} via {} selected by `{}` (official reference {})",
                runtime_label(runtime),
                interpreter.version,
                interpreter.program.display(),
                interpreter.spec,
                official
            );
            if !pypy_expected.is_empty() {
                match interpreter.pypy_version.as_deref() {
                    Some(measured) => {
                        detail.push_str(&format!("; PyPy {measured} (official {pypy_expected})"));
                    }
                    None => detail.push_str("; PyPy implementation version unverified"),
                }
            }
            if python::matches_official(runtime, &interpreter) {
                Check::ok("python-runtime", detail)
            } else {
                Check::warn("python-runtime", detail)
            }
        }
        Err(err) => Check::fail("python-runtime", err.to_string()),
    }
}

fn runtime_label(runtime: Runtime) -> &'static str {
    match runtime {
        Runtime::Python => "CPython",
        Runtime::Pypy => "PyPy",
        Runtime::Rust => "Rust",
    }
}
