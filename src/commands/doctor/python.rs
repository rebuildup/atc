//! Python/PyPy interpreter check for `atc doctor` (design doc §0.3):
//! the selected runtime, the resolved executable, the measured
//! version, and the official reference version.

use crate::state::WorkspaceRoot;
use crate::workspace::python;
use crate::workspace::runtime::Runtime;

use super::Check;

/// Reports the workspace's Python interpreter: resolution failures
/// (missing executable, wrong implementation, Python 2, probe
/// failure) are hard failures; a version differing from the official
/// reference is a warning because local Python 3 practice stays
/// valid — atc just never claims official-environment equivalence.
pub(super) fn interpreter_check(project: &WorkspaceRoot, runtime: Runtime) -> Check {
    match python::resolve(project, runtime) {
        Ok(interpreter) => {
            let (official, _) = python::official_reference(runtime);
            let detail = format!(
                "{} {} via {} selected by `{}` (official reference {})",
                runtime_label(runtime),
                interpreter.version,
                interpreter.program.display(),
                interpreter.spec,
                official
            );
            if python::matches_official(runtime, &interpreter.version) {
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
