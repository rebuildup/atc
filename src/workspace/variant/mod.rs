//! Per-problem answer-variant resolution (design doc §0.1).
//!
//! A variant is the `(contest, task, runtime)` triple: `rust` sources
//! live at `src/<label>.rs`, `python`/`pypy` share `src/<label>.py`.
//! [`resolve`] applies the §0.1 priority — an explicit request
//! (selector `@<runtime>`, later `--runtime`/TUI picks), then
//! `.atc/selections.json`, then the single-family default — and
//! refuses to guess when Rust and Python sources coexist without a
//! selection.

pub mod selections;

use std::collections::BTreeSet;
use std::path::Path;

use crate::error::{AppError, Result};
use crate::state::{ATC_DIR_NAME, WorkspaceRoot};
use crate::workspace::ProblemRef;
use crate::workspace::runtime::{Family, Runtime};

/// A variant selection request carried from a selector (or, later,
/// a `--runtime` flag / TUI pick): `explicit` is the `@<runtime>`
/// suffix, `family` the `src/<label>.<ext>` extension hint.
#[derive(Clone, Copy, Debug, Default)]
pub struct VariantRequest {
    /// Explicit runtime (`contest/task@pypy`); highest priority.
    pub explicit: Option<Runtime>,
    /// Source-family hint from a `src/<label>.<ext>` selector; it
    /// narrows the candidate set but never errors by itself.
    pub family: Option<Family>,
}

impl VariantRequest {
    /// Resolves this request for `problem` at `root`; see
    /// [`resolve`].
    ///
    /// # Errors
    ///
    /// [`resolve`] failures.
    pub fn resolve(self, root: &WorkspaceRoot, problem: &ProblemRef) -> Result<Runtime> {
        resolve(root, problem, self)
    }
}

/// Runtimes with a real source for `problem`, in stable order:
/// [`Runtime::Rust`] when `src/<label>.rs` exists, then
/// [`Runtime::Python`] and [`Runtime::Pypy`] when `src/<label>.py`
/// exists. Source existence is the variant signal; the Rust
/// `[[bin]]` contract and interpreter checks run at build/submit
/// time exactly as before (design doc §0.1 keeps them part of
/// *execution* readiness, not of variant identity here).
#[must_use]
pub fn available_variants(problem: &ProblemRef) -> Vec<Runtime> {
    let src = problem.package.join("src");
    let mut variants = Vec::with_capacity(3);
    if src.join(format!("{}.rs", problem.label)).is_file() {
        variants.push(Runtime::Rust);
    }
    if src.join(format!("{}.py", problem.label)).is_file() {
        variants.push(Runtime::Python);
        variants.push(Runtime::Pypy);
    }
    variants
}

/// Resolves the active [`Runtime`] for `problem` at `root` (design
/// doc §0.1):
///
/// 1. `request.explicit` wins; an explicit runtime with no matching
///    source is an error, never a silent fallback.
/// 2. `.atc/selections.json` supplies the saved choice when its
///    runtime is still available (a deleted source makes it unset).
/// 3. A single available family defaults: Rust → `rust`; a `.py`
///    source → the root runtime when it is Python-family, else
///    `python` (`CPython`).
/// 4. Rust and Python sources coexisting with no selection is
///    *ambiguous*: the error lists the `key@<runtime>` candidates —
///    atc never guesses.
///
/// `request.family` (the `src/<label>.<ext>` hint) filters the
/// candidate set first; when the filter would empty it, the hint is
/// ignored so legacy `src/<label>.<ext>` selectors keep resolving.
///
/// # Errors
///
/// No usable variant source, an unavailable explicit runtime, or an
/// ambiguous variant set.
pub fn resolve(
    root: &WorkspaceRoot,
    problem: &ProblemRef,
    request: VariantRequest,
) -> Result<Runtime> {
    let mut available = available_variants(problem);
    if let Some(family) = request.family {
        if let Some(explicit) = request.explicit
            && explicit.family() != family
        {
            return Err(AppError::usage(format!(
                "selector asks for a {} source but `{}` selects the {} runtime; drop the `@{}` suffix or the `.{}` source extension",
                family.label().to_lowercase(),
                problem.key(),
                explicit.as_str(),
                explicit.as_str(),
                family.extension(),
            )));
        }
        let narrowed: Vec<Runtime> = available
            .iter()
            .copied()
            .filter(|runtime| runtime.family() == family)
            .collect();
        if !narrowed.is_empty() {
            available = narrowed;
        }
    }
    if available.is_empty() {
        return Err(AppError::usage(format!(
            "no answer source for `{}` (`src/{}.{}` or `src/{}.{}` missing); run `atc join` for this problem",
            problem.key(),
            problem.label,
            Family::Rust.extension(),
            problem.label,
            Family::Python.extension(),
        )));
    }
    if let Some(explicit) = request.explicit {
        return if available.contains(&explicit) {
            Ok(explicit)
        } else {
            Err(AppError::usage(format!(
                "`{}` has no {} source (available: {}); the `@{}` selection cannot be satisfied",
                problem.key(),
                explicit.label(),
                available
                    .iter()
                    .map(|r| format!("`{}{}`", problem.key(), r.as_str()))
                    .collect::<Vec<_>>()
                    .join(", "),
                explicit.as_str(),
            )))
        };
    }
    if let Some(saved) = crate::workspace::variant::selections::get(root, &problem.key())
        && available.contains(&saved)
    {
        return Ok(saved);
    }
    let families: BTreeSet<Family> = available.iter().map(|r| r.family()).collect();
    if families.len() == 1 {
        let family = families.iter().next().copied().unwrap_or(Family::Rust);
        return Ok(match family {
            Family::Rust => Runtime::Rust,
            // `.py`-only problems offer both Python runtimes; the root
            // runtime is the Python-family default, CPython otherwise
            // (design doc §0.1 rule 3).
            Family::Python => {
                let root_runtime = crate::workspace::runtime::resolve(root)?;
                if root_runtime.family() == Family::Python {
                    root_runtime
                } else {
                    Runtime::Python
                }
            }
        });
    }
    Err(ambiguous(problem, &available))
}

/// The ambiguity refusal: names every selectable `key@<runtime>`.
fn ambiguous(problem: &ProblemRef, available: &[Runtime]) -> AppError {
    let candidates = available
        .iter()
        .map(|runtime| format!("`{}{}`", problem.key(), runtime.as_str()))
        .collect::<Vec<_>>()
        .join(", ");
    AppError::usage(format!(
        "ambiguous answer variant for `{}` (Rust and Python sources both exist); select one explicitly ({candidates}) or record a selection",
        problem.key(),
    ))
}

/// Runtimes actually used in `root`'s workspace (design doc §0.3):
/// the configured default for *new* answers plus the resolved
/// variant of every joined problem. Ambiguous or source-less
/// problems contribute nothing beyond the default — doctor must
/// never fail an unused runtime, and a `.py`-only problem in a
/// Rust-default root still counts as Python use.
#[must_use]
pub fn used_runtimes(root: &WorkspaceRoot) -> BTreeSet<Runtime> {
    let mut used = BTreeSet::new();
    if let Ok(runtime) = crate::workspace::runtime::resolve(root) {
        used.insert(runtime);
    }
    if let Ok(problems) = crate::workspace::list_all_problems(root) {
        for problem in &problems {
            if let Ok(runtime) = resolve(root, problem, VariantRequest::default()) {
                used.insert(runtime);
            }
        }
    }
    used
}

/// The atc root owning `package`'s `.atc/` state: the nearest
/// ancestor (inclusive) carrying `.atc/`. Used by
/// [`ProblemRef::source_path`]'s compatibility path, which has no
/// root parameter.
#[must_use]
pub fn root_for(package: &Path) -> Option<WorkspaceRoot> {
    package.ancestors().find_map(|ancestor| {
        let atc_dir = ancestor.join(ATC_DIR_NAME);
        atc_dir.is_dir().then(|| WorkspaceRoot {
            root: ancestor.to_path_buf(),
            atc_dir,
        })
    })
}

/// The variant [`resolve`] picks for `problem` with no explicit
/// request, or `None` when no root is discoverable or resolution
/// fails (e.g. an ambiguous variant). Display-only callers use this;
/// execution paths must call [`resolve`] and handle the error.
#[must_use]
pub fn selected(problem: &ProblemRef) -> Option<Runtime> {
    let root = root_for(&problem.package)?;
    resolve(&root, problem, VariantRequest::default()).ok()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::state::WorkspaceRoot;
    use crate::workspace::{ProblemInfo, canonical_problem_url};
    use std::fs;

    fn root_with_runtime(runtime: &str) -> (tempfile::TempDir, WorkspaceRoot) {
        let dir = tempfile::tempdir().expect("tempdir");
        let atc_dir = dir.path().join(".atc");
        fs::create_dir_all(&atc_dir).expect("mkdir .atc");
        if !runtime.is_empty() {
            fs::write(
                atc_dir.join("config.json"),
                format!(r#"{{"runtime":"{runtime}"}}"#),
            )
            .expect("config");
        }
        let root = WorkspaceRoot {
            root: dir.path().to_path_buf(),
            atc_dir,
        };
        (dir, root)
    }

    /// A contest package `abc351` inside `root` holding problem `a`
    /// (`abc351_a`) with the given source files present.
    fn problem_with(root: &WorkspaceRoot, sources: &[&str]) -> ProblemRef {
        let package = root.root.join("abc351");
        let case_dir = package.join("cases/a");
        fs::create_dir_all(&case_dir).expect("mkdir cases");
        fs::create_dir_all(package.join("src")).expect("mkdir src");
        for ext in sources {
            fs::write(
                package.join("src").join(format!("a.{ext}")),
                "fn main() {}\n",
            )
            .expect("source");
        }
        if sources.contains(&"rs") {
            fs::write(
                package.join("Cargo.toml"),
                "[package]\nname=\"x\"\nversion=\"0.1.0\"\nedition=\"2021\"\n\n[workspace]\n",
            )
            .expect("manifest");
        }
        ProblemRef {
            package,
            label: "a".to_owned(),
            info: ProblemInfo {
                contest: "abc351".to_owned(),
                task: "abc351_a".to_owned(),
                url: canonical_problem_url("abc351", "abc351_a"),
                time_limit: None,
                memory_limit: None,
                score: None,
                samples: 0,
            },
        }
    }

    #[test]
    fn rust_only_resolves_rust() {
        let (_dir, root) = root_with_runtime("");
        let problem = problem_with(&root, &["rs"]);
        assert_eq!(
            resolve(&root, &problem, VariantRequest::default()).expect("resolve"),
            Runtime::Rust
        );
    }

    #[test]
    fn py_only_defaults_to_root_python_family_runtime() {
        for (root_runtime, expected) in [
            ("", Runtime::Python),
            ("rust", Runtime::Python),
            ("python", Runtime::Python),
            ("pypy", Runtime::Pypy),
        ] {
            let (_dir, root) = root_with_runtime(root_runtime);
            let problem = problem_with(&root, &["py"]);
            assert_eq!(
                resolve(&root, &problem, VariantRequest::default()).expect("resolve"),
                expected,
                "root runtime `{root_runtime}`"
            );
        }
    }

    #[test]
    fn mixed_sources_are_ambiguous_until_selected() {
        let (_dir, root) = root_with_runtime("");
        let problem = problem_with(&root, &["rs", "py"]);
        let err = resolve(&root, &problem, VariantRequest::default())
            .expect_err("mixed sources must be ambiguous");
        assert!(err.to_string().contains("ambiguous"), "{err}");
        for runtime in [Runtime::Rust, Runtime::Python, Runtime::Pypy] {
            assert_eq!(
                resolve(
                    &root,
                    &problem,
                    VariantRequest {
                        explicit: Some(runtime),
                        family: None,
                    },
                )
                .expect("explicit"),
                runtime
            );
        }
        // A saved selection resolves the same ambiguity.
        crate::workspace::variant::selections::set(&root, &problem.key(), Runtime::Pypy)
            .expect("set");
        assert_eq!(
            resolve(&root, &problem, VariantRequest::default()).expect("saved"),
            Runtime::Pypy
        );
    }

    #[test]
    fn explicit_runtime_must_exist() {
        let (_dir, root) = root_with_runtime("");
        let problem = problem_with(&root, &["py"]);
        let err = resolve(
            &root,
            &problem,
            VariantRequest {
                explicit: Some(Runtime::Rust),
                family: None,
            },
        )
        .expect_err("rust source missing");
        assert!(err.to_string().contains("no Rust source"), "{err}");
    }

    #[test]
    fn stale_selection_is_unset() {
        let (_dir, root) = root_with_runtime("");
        let problem = problem_with(&root, &["py"]);
        crate::workspace::variant::selections::set(&root, &problem.key(), Runtime::Rust)
            .expect("set");
        // The saved `rust` has no source: treated as unset, Python wins.
        assert_eq!(
            resolve(&root, &problem, VariantRequest::default()).expect("resolve"),
            Runtime::Python
        );
    }

    #[test]
    fn family_hint_narrows_mixed_sources() {
        let (_dir, root) = root_with_runtime("pypy");
        let problem = problem_with(&root, &["rs", "py"]);
        for (family, expected) in [
            (Family::Rust, Runtime::Rust),
            (Family::Python, Runtime::Pypy),
        ] {
            assert_eq!(
                resolve(
                    &root,
                    &problem,
                    VariantRequest {
                        explicit: None,
                        family: Some(family),
                    },
                )
                .expect("hint"),
                expected
            );
        }
        // A hint matching no source is ignored, not an error.
        let py_only = problem_with(&root, &["py"]);
        // `py_only` shares the package with `problem` — rebuild a
        // rust-only problem in a fresh root instead.
        let (_dir2, root2) = root_with_runtime("");
        let rust_only = problem_with(&root2, &["rs"]);
        assert_eq!(
            resolve(
                &root2,
                &rust_only,
                VariantRequest {
                    explicit: None,
                    family: Some(Family::Python),
                },
            )
            .expect("hint ignored"),
            Runtime::Rust
        );
        let _ = py_only;
    }

    #[test]
    fn explicit_family_conflict_is_an_error() {
        let (_dir, root) = root_with_runtime("");
        let problem = problem_with(&root, &["rs", "py"]);
        let err = resolve(
            &root,
            &problem,
            VariantRequest {
                explicit: Some(Runtime::Rust),
                family: Some(Family::Python),
            },
        )
        .expect_err("conflict");
        assert!(
            err.to_string().contains("conflict") || err.to_string().contains("`@"),
            "{err}"
        );
    }

    #[test]
    fn missing_sources_error() {
        let (_dir, root) = root_with_runtime("");
        let problem = problem_with(&root, &[]);
        let err = resolve(&root, &problem, VariantRequest::default()).expect_err("no sources");
        assert!(err.to_string().contains("no answer source"), "{err}");
    }
}
