//! `atc init`: scaffold the atc workspace for the selected runtime.

use std::path::PathBuf;

use serde_json::json;

use crate::commands::emit;
use crate::error::{AppError, Result};
use crate::state::WorkspaceRoot;
use crate::workspace::init_project;
use crate::workspace::runtime::{Family, Runtime};

/// Runs `atc init [dir] [--language rust|python|pypy]`.
///
/// The runtime is fixed once chosen: re-initializing with a
/// different `--language` than the stored `runtime` is refused
/// without touching config, sources, or templates (design doc
/// §0.1). Existing contest packages must already match the
/// effective runtime's source family — `atc init` never converts
/// or mixes Rust and Python workspaces.
///
/// # Errors
///
/// Runtime/config conflicts, mixed or mismatched existing packages,
/// existing ancestor workspaces, or I/O failures.
pub fn run(dir: Option<PathBuf>, language: Option<String>, json: bool) -> Result<()> {
    let target =
        dir.unwrap_or_else(|| std::env::current_dir().unwrap_or_else(|_| PathBuf::from(".")));
    let requested = language.as_deref().map(Runtime::parse).transpose()?;
    let runtime = select_runtime(&target, requested)?;
    let outcome = init_project(&target, runtime)?;
    persist_runtime(
        &outcome.root,
        runtime,
        requested.is_some() || outcome.created,
    )?;
    let template = crate::workspace::template::file_name(runtime);
    let value = json!({
        "root": outcome.root.display().to_string(),
        "created": outcome.created,
        "runtime": runtime.as_str(),
    });
    emit(json, &value, || {
        if outcome.created {
            println!("initialized atc workspace at {}", outcome.root.display());
        } else {
            println!(
                "atc workspace already present at {}",
                outcome.root.display()
            );
        }
        println!("from the workspace directory:");
        println!("  atc doctor          check your setup");
        println!("  atc join abc350_a   start a practice problem without signing in");
        println!("  atc extension      export the browser extension for login");
        println!("  .atc/{template}   edit your solution template before joining");
        if runtime.family() == Family::Rust {
            println!(
                "  atc test --prepare --dependencies-only   compile dependencies here before a contest"
            );
        }
    });
    Ok(())
}

/// Decides the effective runtime before anything is written: an
/// explicit `--language` wins but must not contradict the stored
/// `runtime`; without a flag the stored runtime is kept; neither
/// means `rust`. Existing contest packages must already belong to
/// the effective family — a Python contest tree adopted with the
/// Rust default (or vice versa) is refused with the matching
/// `--language` hint.
fn select_runtime(target: &std::path::Path, requested: Option<Runtime>) -> Result<Runtime> {
    let preview = WorkspaceRoot {
        root: target.to_path_buf(),
        atc_dir: target.join(crate::state::ATC_DIR_NAME),
    };
    let stored = if preview.config_file().is_file() {
        Some(crate::workspace::runtime::resolve(&preview)?)
    } else {
        None
    };
    let runtime = match (requested, stored) {
        (Some(requested), Some(stored)) if requested != stored => {
            return Err(AppError::usage(format!(
                "workspace runtime is already `{}`; `atc init --language {}` would change it — atc never switches runtimes in place, use a separate collection",
                stored.as_str(),
                requested.as_str(),
            )));
        }
        (Some(requested), _) => requested,
        (None, Some(stored)) => stored,
        (None, None) => Runtime::Rust,
    };
    let families = crate::workspace::package_families(&preview);
    let mut distinct = families.iter().collect::<std::collections::BTreeSet<_>>();
    if distinct.len() > 1 {
        return Err(AppError::usage(format!(
            "{} already contains both Rust and Python contest packages; atc keeps one source format per root — split them into separate collections",
            target.display()
        )));
    }
    if let Some(actual) = distinct.pop_first()
        && *actual != runtime.family()
    {
        let hint = match actual {
            Family::Rust => "rust",
            Family::Python => "python",
        };
        return Err(AppError::usage(format!(
            "{} contains {} contest packages but no matching runtime is selected; re-run `atc init --language {hint}` (or `pypy`) to adopt them explicitly",
            target.display(),
            actual.label(),
        )));
    }
    Ok(runtime)
}

/// Writes `runtime` (and the derived `language` key on fresh or
/// explicitly re-selected workspaces) into `.atc/config.json`,
/// preserving every other setting.
fn persist_runtime(root: &std::path::Path, runtime: Runtime, explicit: bool) -> Result<()> {
    let project = WorkspaceRoot {
        root: root.to_path_buf(),
        atc_dir: root.join(crate::state::ATC_DIR_NAME),
    };
    if !explicit && project.config_file().is_file() {
        return Ok(());
    }
    let mut config = if project.config_file().is_file() {
        crate::config::load_config(&project)
    } else {
        crate::config::Config::default()
    };
    runtime.as_str().clone_into(&mut config.runtime);
    if explicit {
        runtime.language_key().clone_into(&mut config.language);
    }
    crate::config::save_config(&project, &config)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    /// Writes a valid `cases/<label>/problem.json` claiming
    /// `contest`/`task` — the official-identity evidence that makes
    /// a directory a contest package.
    fn write_problem(package: &std::path::Path, contest: &str, task: &str) {
        let dir = package
            .join("cases")
            .join(task.rsplit('_').next().unwrap_or(task));
        fs::create_dir_all(&dir).expect("mkdir problem");
        let info = crate::workspace::ProblemInfo {
            contest: contest.to_owned(),
            task: task.to_owned(),
            url: format!("https://atcoder.jp/contests/{contest}/tasks/{task}"),
            time_limit: None,
            memory_limit: None,
            score: None,
            samples: 0,
        };
        fs::write(
            dir.join("problem.json"),
            serde_json::to_string_pretty(&info).expect("json"),
        )
        .expect("problem.json");
    }

    fn init(dir: &std::path::Path, language: Option<&str>) -> Result<()> {
        run(Some(dir.to_path_buf()), language.map(str::to_owned), true)
    }

    fn config(dir: &std::path::Path) -> serde_json::Value {
        serde_json::from_str(
            &fs::read_to_string(dir.join(".atc/config.json")).expect("config.json"),
        )
        .expect("config json")
    }

    #[test]
    fn python_init_writes_runtime_and_py_template_without_rust_settings() {
        let dir = tempfile::tempdir().expect("tempdir");
        init(dir.path(), Some("python")).expect("init python");
        let atc = dir.path().join(".atc");
        assert!(atc.join("template.py").is_file());
        assert!(!atc.join("template.rs").exists());
        assert!(!atc.join("rust.toml").exists());
        let config = config(dir.path());
        assert_eq!(config["runtime"], "python");
        assert_eq!(config["language"], "python");
    }

    #[test]
    fn pypy_shares_the_python_workspace_shape() {
        let dir = tempfile::tempdir().expect("tempdir");
        init(dir.path(), Some("pypy")).expect("init pypy");
        let atc = dir.path().join(".atc");
        assert!(atc.join("template.py").is_file());
        assert!(!atc.join("rust.toml").exists());
        let config = config(dir.path());
        assert_eq!(config["runtime"], "pypy");
        assert_eq!(config["language"], "pypy");
    }

    #[test]
    fn default_init_stays_rust_and_old_configs_keep_working() {
        let dir = tempfile::tempdir().expect("tempdir");
        init(dir.path(), None).expect("init");
        let atc = dir.path().join(".atc");
        assert!(atc.join("template.rs").is_file());
        assert!(atc.join("rust.toml").is_file());
        assert_eq!(config(dir.path())["runtime"], "rust");
        // A pre-v3.5.0 config without `runtime` still resolves Rust;
        // a flagless re-init preserves the file untouched.
        fs::write(
            atc.join("config.json"),
            r#"{"language":"rust","build_profile":"debug"}"#,
        )
        .expect("legacy config");
        init(dir.path(), None).expect("re-init keeps rust");
        let project = WorkspaceRoot {
            root: dir.path().to_path_buf(),
            atc_dir: atc.clone(),
        };
        assert_eq!(
            crate::workspace::runtime::resolve(&project).expect("resolve"),
            Runtime::Rust
        );
    }

    #[test]
    fn conflicting_reinit_is_refused_without_touching_files() {
        let dir = tempfile::tempdir().expect("tempdir");
        init(dir.path(), Some("python")).expect("init python");
        let before = fs::read(dir.path().join(".atc/config.json")).expect("config");
        let err = init(dir.path(), Some("rust")).expect_err("runtime switch must fail");
        assert!(err.to_string().contains("already `python`"), "{err}");
        assert_eq!(
            fs::read(dir.path().join(".atc/config.json")).expect("config"),
            before,
            "refused re-init leaves config untouched"
        );
        // Re-selecting the same runtime is idempotent; a flagless
        // re-init keeps the stored runtime.
        init(dir.path(), Some("python")).expect("same runtime re-init");
        init(dir.path(), None).expect("flagless re-init keeps python");
        assert_eq!(config(dir.path())["runtime"], "python");
    }

    #[test]
    fn init_adopts_a_standalone_python_contest_root() {
        let dir = tempfile::tempdir().expect("tempdir");
        let contest = dir.path();
        fs::create_dir_all(contest.join("cases/a")).expect("cases");
        fs::create_dir_all(contest.join("src")).expect("src");
        fs::write(contest.join("src/a.py"), "print(1)\n").expect("src/a.py");
        write_problem(contest, "abc351", "abc351_a");
        // Without `--language` the Rust default conflicts with the
        // Python evidence and is refused with the matching hint.
        let err = init(contest, None).expect_err("mismatched runtime must fail");
        assert!(err.to_string().contains("--language python"), "{err}");
        assert!(!contest.join(".atc").exists());
        init(contest, Some("python")).expect("explicit python init");
        assert!(contest.join(".atc/template.py").is_file());
        assert_eq!(config(contest)["runtime"], "python");
    }

    #[test]
    fn init_refuses_a_mixed_family_root() {
        let dir = tempfile::tempdir().expect("tempdir");
        // Rust package: manifest + problem + `.rs` source.
        let rust_pkg = dir.path().join("abc350");
        fs::create_dir_all(rust_pkg.join("cases/a")).expect("cases");
        fs::create_dir_all(rust_pkg.join("src")).expect("src");
        fs::write(rust_pkg.join("Cargo.toml"), "[package]\nname=\"x\"\n").expect("manifest");
        fs::write(rust_pkg.join("src/a.rs"), "fn main() {}\n").expect("src");
        write_problem(&rust_pkg, "abc350", "abc350_a");
        // Python package: Cargo-free + problem + `.py` source.
        let py_pkg = dir.path().join("abc351");
        fs::create_dir_all(py_pkg.join("cases/a")).expect("cases");
        fs::create_dir_all(py_pkg.join("src")).expect("src");
        fs::write(py_pkg.join("src/a.py"), "print(1)\n").expect("src");
        write_problem(&py_pkg, "abc351", "abc351_a");
        let err = init(dir.path(), None).expect_err("mixed root must fail");
        assert!(err.to_string().contains("both Rust and Python"), "{err}");
        assert!(!dir.path().join(".atc").exists());
    }
}
