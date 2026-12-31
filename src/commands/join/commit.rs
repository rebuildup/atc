//! Locked commit phase of `atc join`: collision pre-validation and
//! materialization under the workspace lock (design doc §5.2).
//!
//! Split from `join.rs` for the 500-line cap.

use std::fs;

use crate::error::{AppError, Result};
use crate::parse::problem::ProblemStatement;
use crate::rust_env::ContestEnv;
use crate::state::{WorkspaceRoot, lock_state};
use crate::workspace::manifest::{check_bins, ensure_adoptable, ensure_bins, ensure_package};
use crate::workspace::materialize::{Materialized, is_statement_only, materialize_problem};
use crate::workspace::runtime::Family;
use crate::workspace::{ContestProject, canonical_problem_url};

use super::JoinedProblem;
use super::validate;

/// One fetched problem awaiting the locked commit.
pub(super) struct PendingItem {
    /// Directory label (normalized official label).
    pub(super) label: String,
    /// Task screen name (`abc351_a`).
    pub(super) task: String,
    /// Parsed statement used for materialization.
    pub(super) statement: ProblemStatement,
}

/// Fetched join payload produced outside the workspace lock.
pub(super) enum PendingJoin {
    /// Whole contest: every task statement already fetched.
    Contest {
        /// `AtCoder` contest id.
        contest: String,
        /// Tasks paired with their statements.
        items: Vec<PendingItem>,
    },
    /// Single problem.
    Problem {
        /// `AtCoder` contest id.
        contest: String,
        /// Task screen name.
        task: String,
        /// Directory label.
        label: String,
        /// Parsed statement.
        statement: ProblemStatement,
    },
}

impl PendingJoin {
    pub(super) fn contest(&self) -> &str {
        match self {
            Self::Contest { contest, .. } | Self::Problem { contest, .. } => contest,
        }
    }

    #[cfg(test)]
    pub(super) fn needs_new_package(&self, root: &WorkspaceRoot) -> bool {
        needs_scaffold(&contest_dir_for(root, self.contest()))
    }
}

/// Applies a fetched join under the workspace lock. Everything that
/// can collide is validated *before* the first write: duplicate or
/// case-folded labels, existing problem directories claiming a
/// different task, foreign package directories, symlinked entries,
/// and manifest `[[bin]]` collisions. A validation failure leaves
/// the workspace untouched.
pub(super) fn commit_joins(
    root: &WorkspaceRoot,
    pending: PendingJoin,
    contest_env: Option<&ContestEnv>,
    variant: Option<crate::workspace::runtime::Runtime>,
) -> Result<Vec<JoinedProblem>> {
    // A pre-#774 flat-layout root is detected and refused, never
    // migrated or mixed with new-layout contest packages; its bytes
    // stay untouched (design doc §5.5).
    if crate::workspace::is_legacy_layout(&root.root) {
        return Err(super::legacy_layout_error(root));
    }
    let _lock = lock_state(root)?;
    // A single-problem join carrying an explicit `--language` records
    // that variant as the problem's selection once the commit
    // succeeds (design doc §0.1/§0.2). Contest joins and
    // language-less joins never rewrite existing selections.
    let single_problem = matches!(pending, PendingJoin::Problem { .. });
    let (contest, items) = match pending {
        PendingJoin::Contest { contest, items } => (contest, items),
        PendingJoin::Problem {
            contest,
            task,
            label,
            statement,
        } => (
            contest,
            vec![PendingItem {
                label,
                task,
                statement,
            }],
        ),
    };
    // The variant for new answers: an explicit `--language`/join
    // override wins; otherwise the workspace `runtime` is only the
    // default (design doc §0.1). Existing problems keep their own
    // variants either way.
    let runtime = variant.map_or_else(|| crate::workspace::runtime::resolve(root), Ok)?;
    let ext = runtime.family().extension();
    let contest_dir = contest_dir_for(root, &contest);
    check_standalone_contest_dir(root, &contest_dir, &contest)?;
    // The contest directory itself must not be a link: `ensure_adoptable`
    // also checks, but the write boundary is verified here once for
    // every item below it (design doc §5.6).
    crate::workspace::boundary::reject_symlinked_components(&root.root, &contest_dir)?;
    // The replaced v2.0.0 layout (`<label>/` at package top level) is
    // refused before adoption or any write — never mixed with the
    // `src/` + `cases/` layout (design doc §5.5).
    if !crate::workspace::previous_layout_problem_dirs(&contest_dir).is_empty() {
        return Err(crate::workspace::previous_layout_error(&contest_dir));
    }
    ensure_adoptable(&contest_dir, runtime.family())?;

    // Phase 1 — validate every item against on-disk state. No writes.
    // Claims come from the same collection-wide validated index scope
    // resolution uses, so a join can never create a second claimant
    // for a `(contest, task)` that already owns result/submit-lock
    // keys in *another* package of this collection.
    let claims: std::collections::BTreeMap<String, crate::workspace::ProblemRef> =
        crate::workspace::list_all_problems(root)?
            .into_iter()
            .map(|problem| (problem.key(), problem))
            .collect();
    let needed_bins = validate::validate_items(&contest_dir, &contest, &items, &claims, ext)?;
    if runtime.family() == Family::Rust {
        check_bins(&contest_dir, &needed_bins)?;
    }
    let template = crate::workspace::template::load(root, runtime)?;

    // Phase 2 — write: package skeleton, problem dirs, then (Rust
    // only) one atomic manifest update registering every needed
    // `[[bin]]`. Python/PyPy packages get no Cargo files at all
    // (design doc §0.2).
    let results = materialize_all(
        &contest_dir,
        &contest,
        &items,
        runtime,
        template.as_ref(),
        contest_env,
    )?;
    // The explicit `--language` of a single-problem join *is* the
    // user's variant choice: persist it so later bare `test` /
    // `submit` / TUI keys resolve it without re-specification
    // (design doc §0.1 rule 1). Written under the same workspace
    // lock as the materialization.
    if single_problem
        && let Some(explicit) = variant
        && let Some(joined) = results.first()
        // A statement-only problem never gets a source, so there is
        // no variant to select — recording one would be a dead entry.
        && joined.scaffold
    {
        crate::workspace::variant::selections::set_locked(
            root,
            &format!("{}/{}", joined.contest, joined.task),
            explicit,
        )?;
    }
    Ok(results)
}

/// Phase 2 of `commit_joins`: materialize every validated item into
/// the contest package under the workspace lock. Rust contests get a
/// Cargo package plus one atomic manifest update registering every
/// needed `[[bin]]`; Python/PyPy contests get only the directory and
/// problem bytes (design doc §0.2).
fn materialize_all(
    contest_dir: &std::path::Path,
    contest: &str,
    items: &[PendingItem],
    runtime: crate::workspace::runtime::Runtime,
    template: &str,
    contest_env: Option<&ContestEnv>,
) -> Result<Vec<JoinedProblem>> {
    let ext = runtime.family().extension();
    if runtime.family() == Family::Rust {
        if let Some(contest_env) = contest_env {
            if needs_scaffold(contest_dir) {
                contest_env.create(contest_dir)?;
            } else if !contest_dir.join("Cargo.toml").exists() {
                // A Python-family package gaining its first Rust
                // variant: install the pinned env files without
                // touching the existing sources (design doc §5.2).
                contest_env.install(contest_dir)?;
            }
        }
        let project = ensure_package(contest_dir, contest)?;
        let mut results = Vec::new();
        let mut bin_labels = Vec::new();
        for item in items {
            let scaffold = !is_statement_only(&item.task);
            let materialized = materialize_problem(
                &project,
                &item.statement,
                &item.label,
                ext,
                scaffold.then_some(template),
            )?;
            // A `[[bin]]` is registered only when a `src/<label>.rs`
            // actually exists — statement-only problems and deleted
            // solutions must never leave a broken target in the manifest.
            if project
                .dir
                .join("src")
                .join(format!("{}.rs", item.label))
                .is_file()
            {
                bin_labels.push(item.label.as_str());
            }
            results.push(joined_row(
                contest,
                &item.task,
                &item.label,
                scaffold,
                materialized,
            ));
        }
        ensure_bins(&project.dir, &bin_labels)?;
        Ok(results)
    } else {
        ensure_python_package(contest_dir, contest)?;
        let project = ContestProject {
            dir: contest_dir.to_path_buf(),
            name: contest.to_owned(),
        };
        let mut results = Vec::new();
        for item in items {
            let scaffold = !is_statement_only(&item.task);
            let materialized = materialize_problem(
                &project,
                &item.statement,
                &item.label,
                ext,
                scaffold.then_some(template),
            )?;
            results.push(joined_row(
                contest,
                &item.task,
                &item.label,
                scaffold,
                materialized,
            ));
        }
        Ok(results)
    }
}

/// Python/PyPy contest package skeleton: the directory plus a
/// `.gitignore` for interpreter bytecode caches. No `Cargo.toml`,
/// lockfile, toolchain, or `.cargo` settings are ever generated
/// (design doc §0.2).
fn ensure_python_package(dir: &std::path::Path, contest: &str) -> Result<ContestProject> {
    fs::create_dir_all(dir).map_err(|e| crate::error::io(dir, e))?;
    let gitignore = dir.join(".gitignore");
    if !gitignore.exists() {
        fs::write(&gitignore, "__pycache__/\n").map_err(|e| crate::error::io(&gitignore, e))?;
    }
    Ok(ContestProject {
        dir: dir.to_path_buf(),
        name: contest.to_owned(),
    })
}

fn needs_scaffold(path: &std::path::Path) -> bool {
    match fs::symlink_metadata(path) {
        Ok(meta) => {
            meta.is_dir() && fs::read_dir(path).is_ok_and(|mut items| items.next().is_none())
        }
        Err(e) => e.kind() == std::io::ErrorKind::NotFound,
    }
}

/// Directory the contest package lives in. Collection roots get
/// `<root>/<contest>`; a standalone contest root is its own package
/// (the join must name the same contest).
pub(super) fn contest_dir_for(root: &WorkspaceRoot, contest: &str) -> std::path::PathBuf {
    if crate::workspace::is_contest_package(&root.root) {
        return root.root.clone();
    }
    root.root.join(contest)
}

/// In a standalone contest root, `problem.json` already fixes the
/// official contest id; joining a different contest would mix two
/// contests in one package. Runs before the package is created so a
/// rejected join leaves no skeleton behind.
fn check_standalone_contest_dir(
    root: &WorkspaceRoot,
    contest_dir: &std::path::Path,
    contest: &str,
) -> Result<()> {
    if contest_dir != root.root.as_path() {
        return Ok(());
    }
    let project = ContestProject {
        dir: contest_dir.to_path_buf(),
        name: contest_dir.file_name().map_or_else(
            || contest_dir.display().to_string(),
            |n| n.to_string_lossy().into_owned(),
        ),
    };
    let official = project.official_contest()?;
    if official != contest {
        return Err(AppError::usage(format!(
            "this directory is a standalone contest project for `{official}`; join `{contest}` from a collection root instead"
        )));
    }
    Ok(())
}

fn joined_row(
    contest: &str,
    task: &str,
    label: &str,
    scaffold: bool,
    m: Materialized,
) -> JoinedProblem {
    JoinedProblem {
        label: label.to_owned(),
        contest: contest.to_owned(),
        task: task.to_owned(),
        url: canonical_problem_url(contest, task),
        written: m.written.len(),
        kept: m.kept.len(),
        scaffold,
    }
}
