//! Per-problem launch preparation for [`super::engine`]: the Rust
//! Cargo build or the Python/PyPy interpreter + syntax check.
//! Split from `engine.rs` for the 500-line cap.

use std::collections::BTreeMap;
use std::fs;
use std::path::PathBuf;

use crate::error::{AppError, Result, io};
use crate::state::WorkspaceRoot;
use crate::workspace::ProblemRef;
use crate::workspace::runtime::{Family, Runtime};

use super::build::{BuiltBin, build_problem};
use super::engine::CaseJob;

/// How one problem's cases are launched: a built Rust binary or a
/// verified Python/PyPy interpreter plus script (design doc §0.3).
pub(super) enum Launch {
    /// Cargo-built `[[bin]]` executable.
    Rust(BuiltBin),
    /// Interpreter program, `-X int_max_str_digits=0` + script args,
    /// and the contest cwd.
    Python {
        /// Resolved interpreter executable.
        program: PathBuf,
        /// `case_args` output for the problem's source.
        args: Vec<std::ffi::OsString>,
        /// Contest package directory.
        cwd: PathBuf,
    },
}

/// Verified interpreters shared across one `atc test` run, keyed by
/// variant runtime (design doc §0.3: the same runtime's interpreter
/// resolves once per run; `python` and `pypy` never share an entry).
pub(super) type Interpreters = BTreeMap<Runtime, crate::workspace::python::Interpreter>;

/// Prepares `problem`'s `runtime` variant for its case runs: the
/// `rust` variant goes through the Cargo build; a Python-family
/// variant verifies the `.py` source syntax once per runtime with
/// the shared interpreter (resolved lazily on first use) and never
/// executes the solution body.
pub(super) fn prepare_launch(
    root: &WorkspaceRoot,
    problem: &ProblemRef,
    runtime: Runtime,
    profile: &str,
    interpreters: &mut Interpreters,
) -> Result<Launch> {
    if runtime.family() == Family::Rust {
        return build_problem(root, problem, runtime, profile).map(Launch::Rust);
    }
    problem.verify_files()?;
    let source = problem.source_path_for(runtime);
    if !source.is_file() {
        return Err(AppError::usage(format!(
            "no solution file {} (statement-only problem?)",
            source.display()
        )));
    }
    let interp = match interpreters.entry(runtime) {
        std::collections::btree_map::Entry::Occupied(entry) => entry.into_mut(),
        std::collections::btree_map::Entry::Vacant(entry) => {
            entry.insert(crate::workspace::python::resolve(root, runtime)?)
        }
    };
    crate::workspace::python::syntax_check(interp, &source, &problem.package).map_err(
        |detail| {
            AppError::env(format!(
                "{}: python syntax check failed\n{detail}",
                problem.display()
            ))
        },
    )?;
    Ok(Launch::Python {
        program: interp.program.clone(),
        args: crate::workspace::python::case_args(&source),
        cwd: problem.package.clone(),
    })
}

/// Builds the per-case jobs for one prepared problem.
pub(super) fn case_jobs(
    problem: &ProblemRef,
    runtime: Runtime,
    cases: Vec<(PathBuf, PathBuf)>,
    only_case: Option<usize>,
    exe: PathBuf,
    args: Vec<std::ffi::OsString>,
    cwd: Option<PathBuf>,
) -> Result<Vec<CaseJob>> {
    cases
        .into_iter()
        .enumerate()
        .map(|(index, (input, expected))| {
            Ok(CaseJob {
                problem: problem.clone(),
                runtime,
                case: only_case.unwrap_or(index + 1),
                exe: exe.clone(),
                args: args.clone(),
                cwd: cwd.clone(),
                input,
                expected: fs::read_to_string(&expected).map_err(|e| io(&expected, e))?,
            })
        })
        .collect()
}
