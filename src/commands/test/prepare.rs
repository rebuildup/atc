//! Explicit preparation shared by the CLI and TUI.

use std::fs;
use std::path::Path;
use std::process::Command;
use std::time::Instant;

use serde::Serialize;

use crate::config::{cargo_profile, load_config};
use crate::error::{AppError, Result, io};
use crate::workspace::runtime::Family;
use crate::workspace::scope::{require_root, scope_here, select_problem};
use crate::workspace::{ProblemRef, Scope, ScopeKind};

use super::build::{DependencyArtifacts, build_bin, build_problem, cargo_output};
use super::engine::millis;
use super::preparation_cache::{Destination, Preparation};

#[derive(Debug, Serialize)]
pub(crate) struct Prepared {
    pub target: String,
    pub profile: Option<String>,
    pub dependencies_only: bool,
    pub elapsed_ms: u64,
    artifacts: Option<DependencyArtifacts>,
    note: Option<String>,
}

impl std::fmt::Display for Prepared {
    fn fmt(&self, out: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        if let Some(profile) = &self.profile {
            if let Some(artifacts) = self.artifacts {
                write!(
                    out,
                    "prepared {} ({profile}) in {} ms · Cargo fresh {} · rebuilt {}",
                    self.target, self.elapsed_ms, artifacts.fresh, artifacts.rebuilt
                )?;
            } else {
                write!(
                    out,
                    "prepared {} ({profile}) in {} ms",
                    self.target, self.elapsed_ms
                )?;
            }
        } else {
            write!(
                out,
                "fetched dependencies for {} in {} ms",
                self.target, self.elapsed_ms
            )?;
        }
        if let Some(note) = &self.note {
            write!(out, " · {note}")?;
        }
        Ok(())
    }
}

pub(crate) fn run(
    selector: Option<&str>,
    dependencies_only: bool,
    runtime: Option<crate::workspace::runtime::Runtime>,
    json: bool,
) -> Result<()> {
    let root = require_root()?;
    let scope = scope_here(&root)?;
    let ui = crate::ui::Ui::detect(json);
    let mut spinner = None;
    let prepared = prepare(
        &scope,
        selector,
        dependencies_only,
        runtime,
        true,
        |phase, next| {
            if let Some(previous) = spinner.take() {
                crate::ui::Spinner::finish(previous);
            }
            let active = ui.spinner("waiting (progress unavailable)");
            if active.active() {
                active.println(&format!(
                    "{}; on success: {next}",
                    super::report::safe_line(phase)
                ));
            }
            spinner = Some(active);
        },
    );
    if let Some(active) = spinner {
        active.finish();
    }
    let prepared = prepared?;
    crate::commands::emit(json, &serde_json::json!(prepared), || {
        println!("{prepared}");
    });
    Ok(())
}

/// A selected solution uses the exact same build path as a test —
/// its resolved variant (design doc §0.3). Dependency preparation
/// can also compile a dedicated Cargo template before any contest
/// has been joined.
pub(crate) fn prepare(
    scope: &Scope,
    selector: Option<&str>,
    dependencies_only: bool,
    runtime_flag: Option<crate::workspace::runtime::Runtime>,
    persist_selection: bool,
    mut announce: impl FnMut(&str, &str),
) -> Result<Prepared> {
    let started = Instant::now();
    let config = load_config(&scope.root);
    let profile = cargo_profile(&config.build_profile);
    if !dependencies_only || selector.is_some() {
        // A selected problem prepares exactly its resolved variant:
        // `rust` builds through Cargo like `atc test`, a Python-family
        // variant gets a syntax check under its own runtime, and
        // `--dependencies-only` applies to Rust variants only.
        let mut selected = select_problem(scope, selector)?;
        // `--runtime` pins the variant exactly like `atc test`
        // (design doc §0.3): a single explicitly named problem
        // records the choice in `selections.json`.
        if let Some(flag) = runtime_flag {
            crate::workspace::scope::restrict_runtime(std::slice::from_mut(&mut selected), flag)?;
        }
        // `persist_selection` is `false` only for save-triggered TUI
        // jobs: their variant pin targets the saved source without
        // rewriting the recorded choice (design doc §0.6).
        if selector.is_some() && persist_selection {
            crate::workspace::scope::persist_selection(&scope.root, &selected)?;
        }
        let runtime = selected.request.resolve(&scope.root, &selected.problem)?;
        let problem = selected.problem;
        if dependencies_only {
            if runtime.family() == Family::Python {
                return Err(AppError::usage(format!(
                    "`--dependencies-only` does not apply to the `{}` variant",
                    runtime.as_str()
                )));
            }
            let dir = problem.package.clone();
            announce(
                &format!("Fetch only (no build): {}", dir.display()),
                "atc test <problem> --prepare",
            );
            return fetch(&dir, dir.display().to_string(), false, started, None);
        }
        if runtime.family() == Family::Python {
            return prepare_python(&scope.root, &problem, runtime, started, announce);
        }
        announce(
            &format!("Compile solution {}", problem.key()),
            "atc test <problem>",
        );
        let built = build_problem(&scope.root, &problem, runtime, profile)?;
        return Ok(Prepared {
            target: problem.display(),
            profile: Some(profile.to_owned()),
            dependencies_only,
            elapsed_ms: millis(started.elapsed()),
            artifacts: None,
            note: built.preparation_note,
        });
    }

    if matches!(scope.kind, ScopeKind::Collection) {
        announce("Compile collection dependencies", "atc join <contest>");
        return prepare_collection(&scope.root, profile, started, announce);
    }

    let dir = match &scope.kind {
        ScopeKind::Collection => unreachable!("handled collection preparation"),
        ScopeKind::Contest(contest) | ScopeKind::Problem { contest, .. } => contest.dir.clone(),
    };
    let manifest = dir.join("Cargo.toml");
    scope.root.check_state_path(&manifest)?;
    if !manifest.is_file() {
        return Err(AppError::usage(
            "no Cargo.toml here; specify a joined problem or run dependency preparation from the workspace root",
        ));
    }
    announce(
        &format!("Fetch only (no build): {}", dir.display()),
        "atc test <problem> --prepare",
    );
    fetch(&dir, dir.display().to_string(), false, started, None)
}

/// Python `--prepare`: a syntax check of the selected variant's
/// source only — the solution body never runs, no `__pycache__` is
/// written, and `--dependencies-only` is explicitly out of scope
/// (design doc §0.3).
fn prepare_python(
    root: &crate::state::WorkspaceRoot,
    problem: &ProblemRef,
    runtime: crate::workspace::runtime::Runtime,
    started: Instant,
    mut announce: impl FnMut(&str, &str),
) -> Result<Prepared> {
    problem.verify_files()?;
    let source = problem.source_path_for(runtime);
    if !source.is_file() {
        return Err(AppError::usage(format!(
            "no solution file {} (statement-only problem?)",
            source.display()
        )));
    }
    announce(
        &format!("Syntax check {}", problem.key()),
        "atc test <problem>",
    );
    let interpreter = crate::workspace::python::resolve(root, runtime)?;
    crate::workspace::python::syntax_check(&interpreter, &source, &problem.package).map_err(
        |detail| {
            AppError::env(format!(
                "{}: python syntax check failed\n{detail}",
                problem.display()
            ))
        },
    )?;
    Ok(Prepared {
        target: problem.display(),
        profile: Some(runtime.as_str().to_owned()),
        dependencies_only: false,
        elapsed_ms: millis(started.elapsed()),
        artifacts: None,
        note: Some("syntax check only; solution was not executed".to_owned()),
    })
}

fn prepare_collection(
    root: &crate::state::WorkspaceRoot,
    profile: &str,
    started: Instant,
    mut announce: impl FnMut(&str, &str),
) -> Result<Prepared> {
    let (env, description) = crate::rust_env::for_preparation(root)?;
    let cache = root.atc_dir().join("cache");
    root.check_state_path(&cache)?;
    fs::create_dir_all(&cache).map_err(|error| io(&cache, error))?;
    let staging = tempfile::Builder::new()
        .prefix("prepare-")
        .tempdir_in(&cache)
        .map_err(|error| io(&cache, error))?;
    let dir = staging.path().join("package");
    env.create(&dir)?;
    let src = dir.join("src");
    fs::create_dir(&src).map_err(|error| io(&src, error))?;
    let main = src.join("main.rs");
    fs::write(&main, b"fn main() {}\n").map_err(|error| io(&main, error))?;
    crate::commands::doctor::check_rust_override(&dir)?;
    let destination = Destination::inspect(root, &dir, true)?;
    if destination.outputs_into(staging.path()) {
        announce(
            "Collection: switching to fetch only (temporary output)",
            "atc test <problem> --prepare",
        );
        return fetch(
            &dir,
            description,
            true,
            started,
            Some("Cargo output is inside the temporary package; compilation would not survive preparation".to_owned()),
        );
    }
    let built = build_bin(
        root,
        &dir,
        profile,
        "atc-preparation",
        destination.target_override(),
        true,
    )?;
    Preparation::save(root, &dir, profile, destination)?;
    Ok(Prepared {
        target: format!("competition dependencies for {description}"),
        profile: Some(profile.to_owned()),
        dependencies_only: true,
        elapsed_ms: millis(started.elapsed()),
        artifacts: Some(built.dependencies),
        note: None,
    })
}

fn fetch(
    dir: &Path,
    target: String,
    locked: bool,
    started: Instant,
    note: Option<String>,
) -> Result<Prepared> {
    let mut command = Command::new("cargo");
    command.arg("fetch").current_dir(dir);
    if locked {
        command.arg("--locked");
    }
    let output = cargo_output(&mut command)?;
    if !output.status.success() {
        let diagnostic = super::report::cargo_diagnostic(&output.stdout, &output.stderr);
        return Err(AppError::env(format!(
            "cargo fetch failed for {}\n{diagnostic}",
            dir.display()
        )));
    }
    Ok(Prepared {
        target,
        profile: None,
        dependencies_only: true,
        elapsed_ms: millis(started.elapsed()),
        artifacts: None,
        note,
    })
}
