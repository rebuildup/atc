//! Phase-1 collision validation for [`super::commit::commit_joins`]:
//! label uniqueness, case-directory identity, slot types, and
//! existing-entry scans — all decided before the first write so a
//! validation failure leaves the workspace untouched.
//!
//! Split from `commit.rs` for the 500-line cap.

use std::fs;

use crate::error::{AppError, Result};
use crate::workspace::materialize::is_statement_only;

use super::commit::PendingItem;

/// Phase-1 collision checks for [`super::commit::commit_joins`]:
/// label uniqueness (post-normalization, case-folded against
/// existing entries) and case-directory identity. Existing
/// `problem.json` claiming a *different* task — or one that cannot
/// be read — is a hard error; the entries are left untouched.
///
/// Returns the labels that will need a `[[bin]]` target (scaffolded
/// problems plus pre-existing `src/<label>.<ext>`), for `check_bins`.
pub(super) fn validate_items<'a>(
    contest_dir: &std::path::Path,
    contest: &str,
    items: &'a [PendingItem],
    claims: &std::collections::BTreeMap<String, crate::workspace::ProblemRef>,
    ext: &str,
) -> Result<Vec<&'a str>> {
    // Duplicate labels inside this join (normalization already
    // lowercases, so `A`/`a` cannot both appear).
    let mut seen = std::collections::BTreeSet::new();
    for item in items {
        if !seen.insert(item.label.as_str()) {
            return Err(AppError::usage(format!(
                "two tasks normalize to the same problem label `{}`",
                item.label
            )));
        }
    }
    // Case-folded clash with an existing `cases/` or `src/` entry
    // that is *not* this label: on case-insensitive filesystems
    // `A/` and `a/` are the same directory, so joining `a` would
    // silently adopt foreign content.
    let existing = existing_entry_names(contest_dir, ext);
    // Existing problem identities inside *this* package, for the
    // single-contest coherence check. Collection-wide `(contest,
    // task)` claims are supplied by the caller's shared index.
    let package_contests = existing_contests(contest_dir);
    // A package is single-contest: joining into a package that
    // already holds problems from any *other* contest would mix
    // identities — refuse instead of writing foreign problems
    // beside them (a package already holding our contest plus a
    // foreign one is itself a collision and is refused too).
    let foreign: Vec<&String> = package_contests
        .iter()
        .filter(|c| c.as_str() != contest)
        .collect();
    if !foreign.is_empty() {
        return Err(AppError::usage(format!(
            "contest package `{}` already holds problems from {}; refusing to join `{contest}` into it",
            contest_dir.display(),
            foreign
                .iter()
                .map(|c| c.as_str())
                .collect::<Vec<_>>()
                .join(", ")
        )));
    }
    let mut needed_bins = Vec::new();
    for item in items {
        let case_dir = contest_dir.join("cases").join(&item.label);
        let source = contest_dir
            .join("src")
            .join(format!("{}.{ext}", item.label));
        // Neither the case directory nor the `src/` tree may be a
        // link escaping the package — checked before any write so a
        // failure leaves every earlier item untouched too.
        crate::workspace::boundary::reject_symlinked_components(contest_dir, &case_dir)?;
        crate::workspace::boundary::reject_symlinked_components(contest_dir, &source)?;
        // Slot types are part of the same Phase-1 plan: a `cases/`
        // or `src/` parent that is a file, a case path that is a
        // file, or a source path that is a directory would only
        // fail mid-write in Phase 2.
        check_dir_slot(&contest_dir.join("cases"))?;
        check_dir_slot(&contest_dir.join("src"))?;
        check_dir_slot(&case_dir)?;
        check_file_slot(&source)?;
        // A *different* entry already claiming this official
        // task — in this package (renamed label) or any other package
        // of the collection (copied package) — makes the re-join
        // ambiguous; never adopt or rename it by guess. Re-joining
        // the same entry is the idempotent path.
        let claim_key = format!("{contest}/{}", item.task);
        if let Some(existing) = claims.get(&claim_key)
            && existing.cases_dir() != case_dir
        {
            return Err(AppError::usage(format!(
                "problem entry `{}` already claims {claim_key}; refusing to also claim it from `{}`",
                existing.cases_dir().display(),
                item.label
            )));
        }
        let mut recognized = false;
        if crate::workspace::is_problem_dir(&case_dir) {
            let existing_info = crate::workspace::read_problem(&case_dir)
                .map_err(|e| {
                    AppError::usage(format!(
                        "existing problem entry `{}` has unreadable metadata: {e}",
                        case_dir.display()
                    ))
                })?
                .info;
            if existing_info.task != item.task || existing_info.contest != contest {
                return Err(AppError::usage(format!(
                    "problem entry `{}` already belongs to {}/{}; refusing to overwrite it with {}",
                    item.label, existing_info.contest, existing_info.task, item.task
                )));
            }
            recognized = true;
        }
        // Case-folded near-miss: an existing entry differing only by
        // case would collide on case-insensitive filesystems. Runs
        // for recognized problems too — existing metadata never
        // exempts the check.
        if existing
            .iter()
            .any(|name| name.eq_ignore_ascii_case(&item.label) && name != &item.label)
        {
            return Err(AppError::usage(format!(
                "problem entry `{}` already exists with different casing",
                item.label
            )));
        }
        if !recognized {
            // An unrecognized counterpart is never silently bound to
            // the official task: a non-empty `cases/<label>/` without
            // valid `problem.json`, or any `src/<label>.<ext>`, has no
            // verified identity. Only an absent or *empty* slot may
            // receive the join (a manually migrated problem is
            // recognized above and keeps working).
            if fs::symlink_metadata(&case_dir).is_ok() {
                // An enumeration failure is not an empty slot:
                // propagate it so Phase 1 fails before any write
                // instead of discovering the problem mid-materialize.
                let mut entries =
                    fs::read_dir(&case_dir).map_err(|e| crate::error::io(&case_dir, e))?;
                if entries.next().is_some() {
                    return Err(AppError::usage(format!(
                        "`{}` contains files but no valid problem.json; move them aside or restore the metadata before joining",
                        case_dir.display()
                    )));
                }
            }
            if fs::symlink_metadata(&source).is_ok() {
                return Err(AppError::usage(format!(
                    "`{}` exists without a recognized `cases/{}` problem; move it aside or restore `cases/{}/problem.json` before joining",
                    source.display(),
                    item.label,
                    item.label
                )));
            }
        }
        if !is_statement_only(&item.task) || source.is_file() {
            needed_bins.push(item.label.as_str());
        }
    }
    Ok(needed_bins)
}

/// Phase-1 slot-type check: an existing path must be a directory.
/// Absent paths are fine — Phase 2 creates them.
fn check_dir_slot(path: &std::path::Path) -> Result<()> {
    match fs::symlink_metadata(path) {
        Ok(meta) if !meta.is_dir() => Err(AppError::usage(format!(
            "`{}` exists but is not a directory",
            path.display()
        ))),
        Ok(_) => Ok(()),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(()),
        Err(e) => Err(crate::error::io(path, e)),
    }
}

/// Phase-1 slot-type check: an existing path must be a regular
/// file. Absent paths are fine — Phase 2 creates them.
fn check_file_slot(path: &std::path::Path) -> Result<()> {
    match fs::symlink_metadata(path) {
        Ok(meta) if !meta.is_file() => Err(AppError::usage(format!(
            "`{}` exists but is not a file",
            path.display()
        ))),
        Ok(_) => Ok(()),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(()),
        Err(e) => Err(crate::error::io(path, e)),
    }
}

/// Entry names that compete with a problem label for the same
/// filesystem slot: `cases/` children (the case directories) and
/// `src/*.<ext>` stems (the solution sources). Used for the
/// case-folded near-miss check in [`validate_items`].
fn existing_entry_names(contest_dir: &std::path::Path, ext: &str) -> Vec<String> {
    let mut names = Vec::new();
    let suffix = format!(".{ext}");
    for sub in ["cases", "src"] {
        let dir = contest_dir.join(sub);
        let Ok(entries) = fs::read_dir(&dir) else {
            continue;
        };
        for entry in entries.flatten() {
            let name = entry.file_name().to_string_lossy().into_owned();
            if sub == "src" {
                // Only `*.<ext>` entries compete for the
                // `src/<label>.<ext>` slot. Other entries — a `src/A/`
                // directory tree, `src/bin/`, non-source files, and
                // sources of the other family — occupy different
                // names and must not case-fold collide with a label.
                let Some(stem) = name.strip_suffix(suffix.as_str()) else {
                    continue;
                };
                if stem.is_empty() {
                    continue;
                }
                names.push(stem.to_owned());
            } else {
                names.push(name);
            }
        }
    }
    names
}

/// Scans `contest_dir/cases/` for recognized problem directories and
/// returns the set of contests they claim. Unreadable `problem.json`
/// entries are not problems atc recognizes; they neither block nor
/// satisfy a claim (a later `atc get`/manual fix repairs them).
fn existing_contests(contest_dir: &std::path::Path) -> std::collections::BTreeSet<String> {
    let mut contests = std::collections::BTreeSet::new();
    let cases_dir = contest_dir.join("cases");
    for entry in fs::read_dir(&cases_dir).into_iter().flatten().flatten() {
        let dir = entry.path();
        if !crate::workspace::is_problem_dir(&dir) {
            continue;
        }
        let Ok(problem) = crate::workspace::read_problem(&dir) else {
            continue;
        };
        contests.insert(problem.info.contest.clone());
    }
    contests
}
