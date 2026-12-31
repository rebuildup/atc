//! Source-family recognition and per-package variant legality
//! (design doc §0.1, §0.2, §5).
//!
//! Split from `mod.rs` for the 500-line cap. Since v3.6.0 a contest
//! package is *not* bound to one source family: `src/` may hold
//! `.rs` and `.py` answers for different problems — or variants of
//! the same problem — as long as every source is a recognized
//! `<label>.<ext>` form. The remaining package-level rule is the
//! Cargo contract: `.rs` sources require the package's `Cargo.toml`
//! (a Rust variant makes the package a Cargo package, §0.2), while
//! `.py` sources need none. [`package_family`] still answers "does
//! this package carry the Rust/Cargo contract or pure-Python
//! evidence" for callers that need one family (adoption checks,
//! legacy display paths); per-problem variant resolution lives in
//! [`crate::workspace::variant`].

use std::fs;
use std::path::Path;

use crate::error::{AppError, Result};
use crate::state::WorkspaceRoot;
use crate::workspace::runtime::Family;

use super::ProblemRef;
use super::{previous_layout_problem_dirs, problem_dirs};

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

/// The [`Family`] a `src/` entry name belongs to, or `None` for
/// names that are not variant sources (unknown extensions, dot
/// files, extensionless entries). Case-insensitive like the rest of
/// the workspace's source recognition.
#[must_use]
pub fn source_family(name: &str) -> Option<Family> {
    let ext = Path::new(name)
        .extension()
        .map(|ext| ext.to_string_lossy().into_owned())?;
    if ext.eq_ignore_ascii_case("rs") {
        Some(Family::Rust)
    } else if ext.eq_ignore_ascii_case("py") {
        Some(Family::Python)
    } else {
        None
    }
}

/// Per-package variant legality (design doc §0.1, §0.2): every
/// regular file directly inside a package's `src/` that claims a
/// variant family must satisfy the package contract — `.rs`
/// sources require the package's `Cargo.toml` (any Rust variant
/// makes the package a Cargo package), `.py` sources need none.
/// Files that are not variant sources at all (unknown extensions,
/// dot files, subdirectories such as `src/bin/`) are ignored here:
/// the adoptability scan refuses them when *joining*, and they are
/// never mistaken for answers.
///
/// # Errors
///
/// [`AppError::usage`] naming the package and the offending rule.
fn check_package_sources(dir: &Path) -> Result<()> {
    let Ok(entries) = fs::read_dir(dir.join("src")) else {
        return Ok(());
    };
    let manifest = dir.join("Cargo.toml").is_file();
    for entry in entries.flatten() {
        let Ok(file_type) = entry.file_type() else {
            continue;
        };
        if !file_type.is_file() {
            continue;
        }
        let Some(name) = entry.file_name().to_str().map(str::to_owned) else {
            continue;
        };
        if source_family(&name) == Some(Family::Rust) && !manifest {
            return Err(AppError::usage(format!(
                "contest package `{}` holds Rust sources but no `Cargo.toml`; a Rust variant requires the Cargo package contract — restore the manifest or move the `.rs` files out",
                dir.display(),
            )));
        }
    }
    Ok(())
}

/// Enforces per-problem variant legality across every contest
/// package visible from `root` (design doc §0.1, §0.2): mixed
/// Rust/Python `src/` trees are legal, but a `.rs` source without
/// the package's `Cargo.toml` is a form mismatch and is refused
/// before any write, execution, or submission. The workspace
/// `runtime` no longer constrains existing problems — it is only
/// the default for *new* answers.
///
/// # Errors
///
/// [`check_package_sources`] failures.
pub fn check_source_family(_root: &WorkspaceRoot, problems: &[ProblemRef]) -> Result<()> {
    let mut seen = std::collections::BTreeSet::new();
    for problem in problems {
        if seen.insert(problem.package.clone()) {
            check_package_sources(&problem.package)?;
        }
    }
    Ok(())
}
