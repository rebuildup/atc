//! Source-family recognition and the one-family-per-root rule
//! (design doc §0.1, §0.2).
//!
//! Split from `mod.rs` for the 500-line cap. A contest package's
//! family is grounded in official problem metadata —
//! `cases/<label>/problem.json` — plus source-file evidence, never
//! in directory names alone: Rust packages carry `Cargo.toml` +
//! `src/<label>.rs`, Python/PyPy packages are Cargo-free with
//! `src/<label>.py`.

use std::fs;
use std::path::Path;

use crate::error::{AppError, Result};
use crate::state::WorkspaceRoot;
use crate::workspace::runtime::Family;

use super::ProblemRef;
use super::{list_contests, previous_layout_problem_dirs, problem_dirs};

/// `true` when `dir` is shaped like a contest package: official
/// problem metadata under `cases/` — for Rust also the replaced
/// v2.0.0 top-level layout, which stays visible so commands refuse
/// it with migration guidance.
///
/// Recognition deliberately ignores the source family: a Cargo-free
/// `cases/` tree is a contest package even before its first `src/`
/// file exists (all-statement-only Python contests, or a skeleton
/// awaiting its first join). [`package_family`] then resolves the
/// family from evidence, deferring ambiguous directories to the
/// workspace runtime.
#[must_use]
pub fn is_contest_package(dir: &Path) -> bool {
    if dir.join("Cargo.toml").is_file() {
        return problem_dirs(dir).next().is_some() || !previous_layout_problem_dirs(dir).is_empty();
    }
    problem_dirs(dir).next().is_some()
}

/// Source-family evidence found directly inside `dir/src/`: `.py`
/// files mark Python, `.rs` files mark Rust. Returns `None` when
/// both or neither are present — a mixed or empty `src/` carries no
/// single-family signal and is verified by the adoptability scan.
fn src_family_evidence(dir: &Path) -> Option<Family> {
    let mut rust = false;
    let mut python = false;
    for entry in fs::read_dir(dir.join("src"))
        .into_iter()
        .flatten()
        .flatten()
    {
        if !entry.file_type().is_ok_and(|t| t.is_file()) {
            continue;
        }
        let name = entry.file_name();
        let Some(name) = name.to_str() else {
            continue;
        };
        let ext = std::path::Path::new(name)
            .extension()
            .map(|ext| ext.to_string_lossy().into_owned())
            .unwrap_or_default();
        rust |= ext.eq_ignore_ascii_case("rs");
        python |= ext.eq_ignore_ascii_case("py");
    }
    match (rust, python) {
        (true, false) => Some(Family::Rust),
        (false, true) => Some(Family::Python),
        _ => None,
    }
}

/// The source family a contest package directory belongs to
/// (design doc §0.2), from positive evidence only:
///
/// - `Cargo.toml` + `cases/` → [`Family::Rust`];
/// - no manifest + `src/*.py` → [`Family::Python`];
/// - no manifest + `src/*.rs` → [`Family::Rust`] (a Rust skeleton
///   mid-migration whose manifest is not written yet);
/// - no manifest + no `src/` evidence → `None`: the directory takes
///   the workspace runtime's family (see [`effective_family`]).
///
/// Returns `None` when `dir` is not a contest package at all.
#[must_use]
pub fn package_family(dir: &Path) -> Option<Family> {
    if !is_contest_package(dir) {
        return None;
    }
    if dir.join("Cargo.toml").is_file() {
        return Some(Family::Rust);
    }
    src_family_evidence(dir)
}

/// Enforces the one-source-family-per-root rule (design doc §0.1):
/// every contest package visible from `root` must match the
/// configured runtime's family. A root mixing Rust and Python
/// packages — or holding packages of a different family than the
/// selected runtime — fails before any write, execution, or
/// submission; existing content is left untouched. Packages without
/// family evidence defer to the runtime and never mismatch.
///
/// # Errors
///
/// [`crate::workspace::runtime::resolve`] failures (malformed config, unknown
/// runtime) and family mismatches.
pub fn check_source_family(root: &WorkspaceRoot, problems: &[ProblemRef]) -> Result<()> {
    let runtime = crate::workspace::runtime::resolve(root)?;
    let mut seen = std::collections::BTreeSet::new();
    for problem in problems {
        if !seen.insert(problem.package.clone()) {
            continue;
        }
        if let Some(actual) = package_family(&problem.package)
            && actual != runtime.family()
        {
            return Err(AppError::usage(format!(
                "contest package `{}` uses {} sources but this workspace runtime is `{}`; keep one source format per atc root — move the package to a separate collection or re-run `atc init --language <runtime>` here",
                problem.package.display(),
                actual.label(),
                runtime.as_str(),
            )));
        }
    }
    Ok(())
}

/// Source families of every contest package under `root` with
/// positive evidence, used by `atc init` to refuse mixed or
/// mismatched workspaces before any `.atc/` state is written.
/// Evidence-free packages defer to the chosen runtime and are not
/// listed. Unlike [`super::list_all_problems`] this does not require
/// valid `problem.json` content — package *shape* is what init must
/// agree with.
#[must_use]
pub fn package_families(root: &WorkspaceRoot) -> Vec<Family> {
    list_contests(root)
        .iter()
        .filter_map(|contest| package_family(&contest.dir))
        .collect()
}
