//! Scope resolution: which contest/problems the current directory
//! refers to, and how a user-supplied selector maps onto them
//! (design doc §5.3).
//!
//! The boundary is the nearest ancestor owning `.atc/` (the atc root —
//! a collection directory or a standalone contest project) plus the
//! contest packages and problem directories below it. CLI and TUI
//! share [`scope_here`]; neither has a fallback or alias rule of its
//! own.

use std::fs;
use std::path::Path;

use crate::error::{AppError, Result};
use crate::state::{ATC_DIR_NAME, WorkspaceRoot};

use super::variant::VariantRequest;
use super::{ContestProject, ProblemRef, is_contest_package, is_symlink, read_problem};

/// A problem plus the variant request its selector carried (design
/// doc §0.1): `request.explicit` is the `@<runtime>` suffix,
/// `request.family` the `src/<label>.<ext>` extension hint. Commands
/// feed it to [`crate::workspace::variant::resolve`]; an explicit
/// runtime is also persisted to `.atc/selections.json` by
/// [`select_problems`].
#[derive(Clone, Debug)]
pub struct SelectedProblem {
    /// The resolved problem.
    pub problem: ProblemRef,
    /// The variant request the selector implied.
    pub request: VariantRequest,
}

/// Problem accessors (`key()`, `task()`, `source_path()`, field
/// reads) delegate to the wrapped [`ProblemRef`] so selection
/// results drop into existing `ProblemRef` call sites.
impl std::ops::Deref for SelectedProblem {
    type Target = ProblemRef;

    fn deref(&self) -> &ProblemRef {
        &self.problem
    }
}

/// What the current directory resolves to inside an atc root.
#[derive(Clone, Debug)]
pub struct Scope {
    /// The atc root (`.atc/` owner) found from the cwd.
    pub root: WorkspaceRoot,
    /// Resolved scope kind.
    pub kind: ScopeKind,
}

/// Scope kinds, from widest to narrowest.
#[derive(Clone, Debug)]
pub enum ScopeKind {
    /// The atc root itself or a non-package subdirectory of a
    /// collection: commands apply across every contest package.
    Collection,
    /// Inside a contest package but outside any problem case
    /// directory — including `src/` and `cases/` themselves and a
    /// standalone contest root.
    Contest(ContestProject),
    /// Inside a problem case directory `<contest>/cases/<label>`.
    Problem {
        /// Owning contest package.
        contest: ContestProject,
        /// The problem this directory belongs to.
        problem: ProblemRef,
    },
}

/// Finds the nearest ancestor of `cwd` (inclusive) owning `.atc/`.
#[must_use]
pub fn find_root(cwd: &Path) -> Option<WorkspaceRoot> {
    for ancestor in cwd.ancestors() {
        let atc_dir = ancestor.join(ATC_DIR_NAME);
        if atc_dir.is_dir() {
            return Some(WorkspaceRoot {
                root: ancestor.to_path_buf(),
                atc_dir,
            });
        }
    }
    None
}

/// [`find_root`] for the process cwd; errors outside any atc root.
///
/// # Errors
///
/// [`AppError::usage`] when no ancestor owns `.atc/`.
pub fn require_root() -> Result<WorkspaceRoot> {
    let cwd = std::env::current_dir()
        .map_err(|e| AppError::env(format!("cannot determine current directory: {e}")))?;
    find_root(&cwd).ok_or_else(|| {
        AppError::usage(format!(
            "not inside an atc workspace ({}); run `atc init` first",
            cwd.display()
        ))
    })
}

/// Resolves the scope of `cwd` inside `root` (design doc §5.3).
///
/// - Standalone root (the root is itself a contest package): the
///   root directory is [`ScopeKind::Contest`]; `cases/<label>`
///   resolves to [`ScopeKind::Problem`].
/// - Collection root: a child contest package is
///   [`ScopeKind::Contest`], `<contest>/cases/<label>` is
///   [`ScopeKind::Problem`], anything else is
///   [`ScopeKind::Collection`].
///
/// A directory that *is* a problem directory (`problem.json`
/// present) but whose metadata fails validation — or claims a
/// contest different from its package's — is an error, never a
/// silent fall-back to the wider contest scope.
///
/// # Errors
///
/// Invalid problem metadata or contest mismatch.
pub fn resolve_scope(root: &WorkspaceRoot, cwd: &Path) -> Result<Scope> {
    let kind = if looks_like_contest_package(&root.root) {
        resolve_standalone(root, cwd)?
    } else {
        resolve_collection(root, cwd)?
    };
    Ok(Scope {
        root: root.clone(),
        kind,
    })
}

/// [`resolve_scope`] for the process cwd inside `root`.
///
/// # Errors
///
/// I/O failures reading the current directory, invalid problem
/// metadata, contest mismatch.
pub fn scope_here(root: &WorkspaceRoot) -> Result<Scope> {
    let cwd = std::env::current_dir()
        .map_err(|e| AppError::env(format!("cannot determine current directory: {e}")))?;
    resolve_scope(root, &cwd)
}

/// Reads the problem a problem directory resolves to, enforcing the
/// package's single-contest invariant.
fn problem_in_scope(contest: &ContestProject, problem_dir: &Path) -> Result<ProblemRef> {
    let problem = read_problem(problem_dir).map_err(|e| {
        AppError::usage(format!(
            "invalid problem directory `{}`: {e}",
            problem_dir.display()
        ))
    })?;
    let official = contest.official_contest()?;
    if problem.info.contest != official {
        return Err(AppError::usage(format!(
            "problem `{}` in {} claims contest `{}` but its package is `{official}`",
            problem.label,
            problem_dir.display(),
            problem.info.contest
        )));
    }
    Ok(problem)
}

/// Standalone contest root: `root` is the package; `cases/<label>`
/// (at any depth below it) resolves to [`ScopeKind::Problem`].
fn resolve_standalone(root: &WorkspaceRoot, cwd: &Path) -> Result<ScopeKind> {
    let contest = ContestProject {
        dir: root.root.clone(),
        name: dir_name(&root.root),
    };
    let Some(rel) = cwd.strip_prefix(&root.root).ok() else {
        return Ok(ScopeKind::Contest(contest));
    };
    let mut components = rel.components().filter_map(|c| c.as_os_str().to_str());
    let (Some(first), Some(second)) = (components.next(), components.next()) else {
        return Ok(ScopeKind::Contest(contest));
    };
    // Only `cases/<label>` is a problem scope; `src/`, `.atc/`, and
    // every other child stays at contest scope.
    if first != "cases" {
        return Ok(ScopeKind::Contest(contest));
    }
    let problem_dir = root.root.join("cases").join(second);
    if problem_scope_candidate(&problem_dir) {
        let problem = problem_in_scope(&contest, &problem_dir)?;
        return Ok(ScopeKind::Problem { contest, problem });
    }
    Ok(ScopeKind::Contest(contest))
}

/// Collection root: first-level contest packages, `cases/<label>`
/// problem directories below them.
fn resolve_collection(root: &WorkspaceRoot, cwd: &Path) -> Result<ScopeKind> {
    let Some(rel) = cwd.strip_prefix(&root.root).ok() else {
        return Ok(ScopeKind::Collection);
    };
    let mut components = rel.components().filter_map(|c| c.as_os_str().to_str());
    let Some(first) = components.next() else {
        return Ok(ScopeKind::Collection);
    };
    let contest_dir = root.root.join(first);
    // A symlinked directory is never workspace content: commands
    // must not read or write through it outside the collection
    // boundary, and silently widening to collection scope would run
    // against unrelated contests.
    if is_symlink(&contest_dir) {
        return Err(AppError::usage(format!(
            "`{}` is a symlink/junction; refusing to treat it as workspace content",
            contest_dir.display()
        )));
    }
    if !looks_like_contest_package(&contest_dir) {
        return Ok(ScopeKind::Collection);
    }
    let contest = ContestProject {
        dir: contest_dir,
        name: first.to_owned(),
    };
    let Some(second) = components.next() else {
        return Ok(ScopeKind::Contest(contest));
    };
    // `src/` and every non-`cases` child (including stale top-level
    // problem dirs, which fail closed at selection time) stay at
    // contest scope.
    if second != "cases" {
        return Ok(ScopeKind::Contest(contest));
    }
    let Some(third) = components.next() else {
        return Ok(ScopeKind::Contest(contest));
    };
    let problem_dir = contest.dir.join("cases").join(third);
    if problem_scope_candidate(&problem_dir) {
        let problem = problem_in_scope(&contest, &problem_dir)?;
        return Ok(ScopeKind::Problem { contest, problem });
    }
    Ok(ScopeKind::Contest(contest))
}

/// `true` when `dir` is shaped like a contest package — official
/// problem metadata plus a `cases/` tree — even when every
/// `problem.json` inside is broken. [`is_contest_package`] requires
/// at least one *recognized* problem entry; without this wider check
/// a package whose metadata is entirely corrupt would silently widen
/// problem scope to the whole collection instead of erroring on the
/// invalid entry.
///
/// Both source families are covered: Rust packages carry `Cargo.toml`,
/// Python/PyPy packages the same `cases/` + `src/` shape without one
/// (design doc §0.2).
fn looks_like_contest_package(dir: &Path) -> bool {
    is_contest_package(dir)
        || (dir.join("Cargo.toml").is_file() && dir.join("cases").is_dir())
        || (!dir.join("Cargo.toml").is_file()
            && dir.join("cases").is_dir()
            && dir.join("src").is_dir())
}

/// `true` when `problem_dir` must be treated as a problem scope:
/// either it is a symlink (which [`read_problem`] then refuses) or
/// a real directory carrying *any* `problem.json` entry — even an
/// unreadable or linked one. Anything less stays at contest scope;
/// anything more must surface the validation error instead of
/// silently widening to the parent scope.
fn problem_scope_candidate(problem_dir: &Path) -> bool {
    if is_symlink(problem_dir) {
        return true;
    }
    problem_dir.is_dir() && fs::symlink_metadata(problem_dir.join("problem.json")).is_ok()
}

fn dir_name(dir: &Path) -> String {
    dir.file_name().map_or_else(
        || dir.display().to_string(),
        |n| n.to_string_lossy().into_owned(),
    )
}

/// Problems a scoped `test`/`get`-style command operates on, each
/// with the variant request its selector carried.
///
/// `selector: None` applies the scope default: the problem itself in
/// problem scope, every problem of the contest in contest scope, and
/// every joined problem in collection scope. An explicit selector is
/// resolved by [`selector::resolve`]; a `@<runtime>` suffix on it is
/// persisted to `.atc/selections.json` (design doc §0.1 rule 1)
/// before returning, so later bare invocations keep the choice.
///
/// # Errors
///
/// Unknown or ambiguous selectors, empty workspaces, selection
/// persistence failures.
pub fn select_problems(scope: &Scope, selector: Option<&str>) -> Result<Vec<SelectedProblem>> {
    let selected = match selector {
        None => default_problems(scope)?,
        Some(selector) => selector::resolve(&universe(scope)?, selector.trim())?,
    };
    Ok(selected)
}

/// Records the explicit variant of a single, explicitly selected
/// problem in `.atc/selections.json` (design doc §0.1 rule 1).
/// Bulk selections and read-only commands never call this — saved
/// selections are never bulk-rewritten.
///
/// # Errors
///
/// Selection persistence failures.
pub fn persist_selection(root: &WorkspaceRoot, item: &SelectedProblem) -> Result<()> {
    if let Some(runtime) = item.request.explicit {
        crate::workspace::variant::selections::set(root, &item.problem.key(), runtime)?;
    }
    Ok(())
}

/// Applies a `--runtime` restriction (design doc §0.1 rule 1,
/// §0.3): every selected problem is pinned to `runtime` as its
/// explicit variant for this invocation. A selector that already
/// named a *different* `@<runtime>` conflicts — fail closed rather
/// than guess. Callers decide persistence: a `--runtime` flag on a
/// single explicitly named problem is recorded in
/// `.atc/selections.json` (design doc §0.3), while bare and multi
/// runs only filter and never rewrite saved selections.
///
/// # Errors
///
/// [`AppError::usage`] when the selector's explicit variant differs
/// from `runtime`.
pub fn restrict_runtime(
    selected: &mut [SelectedProblem],
    runtime: crate::workspace::runtime::Runtime,
) -> Result<()> {
    for item in selected.iter_mut() {
        if let Some(explicit) = item.request.explicit
            && explicit != runtime
        {
            return Err(AppError::usage(format!(
                "`--runtime {}` conflicts with `{}`'s `@{}` selection; drop one of them",
                runtime.as_str(),
                item.problem.key(),
                explicit.as_str(),
            )));
        }
        item.request.explicit = Some(runtime);
    }
    Ok(())
}

/// The single problem a `submit`-style command targets: the scope
/// default narrowed to exactly one problem.
///
/// # Errors
///
/// Ambiguous or unknown targets; [`AppError::usage`] when the scope
/// default does not identify exactly one problem.
pub fn select_problem(scope: &Scope, selector: Option<&str>) -> Result<SelectedProblem> {
    let problems = select_problems(scope, selector)?;
    match problems.as_slice() {
        [only] => Ok(only.clone()),
        _ => Err(AppError::usage(format!(
            "specify a problem ({} candidates)",
            problems.len()
        ))),
    }
}

/// Scope default with no selector: every problem carries an empty
/// [`VariantRequest`] — resolution falls through to
/// `.atc/selections.json` and the single-family default (design doc
/// §0.1).
fn default_problems(scope: &Scope) -> Result<Vec<SelectedProblem>> {
    let problems: Vec<ProblemRef> = match &scope.kind {
        ScopeKind::Collection => identity_groups(&scope.root)?
            .into_iter()
            .flat_map(|(_, problems)| problems)
            .collect(),
        ScopeKind::Contest(contest) => identity_groups(&scope.root)?
            .into_iter()
            .filter(|(c, _)| c.dir == contest.dir)
            .flat_map(|(_, problems)| problems)
            .collect(),
        // The problem itself is already validated; running the
        // collection index first keeps the "no two solutions share a
        // result key" invariant enforced on every entry path.
        ScopeKind::Problem { problem, .. } => {
            identity_groups(&scope.root)?;
            vec![problem.clone()]
        }
    };
    if problems.is_empty() {
        return Err(AppError::usage(
            "no joined problems; run `atc join <contest-or-task>` first",
        ));
    }
    Ok(problems
        .into_iter()
        .map(|problem| SelectedProblem {
            problem,
            request: VariantRequest::default(),
        })
        .collect())
}

/// The collection-wide validated identity index grouped by package
/// directory — the single deduplicated view shared by scope
/// resolution, selectors, and `atc join`.
/// [`super::list_all_problems`] refuses duplicate `(contest, task)`
/// claims, so no two problems in one collection can ever share a
/// `results/`/`submit/` key.
fn identity_groups(root: &WorkspaceRoot) -> Result<Vec<(ContestProject, Vec<ProblemRef>)>> {
    let mut groups: Vec<(ContestProject, Vec<ProblemRef>)> = Vec::new();
    for problem in super::list_all_problems(root)? {
        let package_dir = problem.package.clone();
        if let Some((_, problems)) = groups
            .iter_mut()
            .find(|(contest, _)| contest.dir == package_dir)
        {
            problems.push(problem);
        } else {
            let name = dir_name(&package_dir);
            groups.push((
                ContestProject {
                    dir: package_dir,
                    name,
                },
                vec![problem],
            ));
        }
    }
    Ok(groups)
}

/// Problems visible to selector resolution for `scope`.
fn universe(scope: &Scope) -> Result<Vec<(ContestProject, Vec<ProblemRef>)>> {
    let groups = identity_groups(&scope.root)?;
    Ok(match &scope.kind {
        ScopeKind::Collection => groups,
        ScopeKind::Contest(contest) | ScopeKind::Problem { contest, .. } => groups
            .into_iter()
            .filter(|(c, _)| c.dir == contest.dir)
            .collect(),
    })
}

mod selector;

#[cfg(test)]
mod tests;
