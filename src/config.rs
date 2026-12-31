//! `.atc/config.json`: project-local settings shared by the CLI and
//! the TUI Settings overlay.
//!
//! The file is intentionally NOT gitignored (team/workspace settings
//! persist), unlike `activities/`, `results/`, and `credentials/`.
//! Missing files or missing keys fall back to [`Config::default`];
//! writes are atomic temp-file + rename.

use std::fs;

use serde::{Deserialize, Serialize};

use crate::error::{AppError, Result};
use crate::state::{WorkspaceRoot, atomic_write};

/// `.atc/config.json` content. Every field has a serde default so a
/// partial file still loads.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Config {
    /// Answer runtime (`rust` / `python` / `pypy`); validated
    /// strictly by [`crate::workspace::runtime::resolve`], which is the only
    /// path allowed to interpret it (design doc §0.1).
    pub runtime: String,
    /// `submit` language override (matched against the submit form).
    /// Empty means unset: the request defers to `runtime` (design
    /// doc §0.4), so a Python/PyPy workspace never inherits the
    /// historical `rust` default.
    pub language: String,
    /// Cargo build profile for `test`: `debug` (dev) or `release`.
    pub build_profile: String,
    /// Concurrent sample-case executions for `test`.
    pub test_parallelism: usize,
    /// Multiplier applied to the per-case timeout.
    pub timeout_scale: f64,
    /// Dashboard auto-follows the newest save/activity slug.
    pub auto_follow: bool,
    /// In an opted-in TUI session, test on save instead of only building.
    pub auto_test_on_save: bool,
    /// `submit` warns when the latest local test run did not pass.
    pub submit_require_pass: bool,
    /// TUI theme name (`dark` / `high_contrast` / `minimal`).
    pub theme: String,
    /// TUI density override (`auto` / `compact` / `wide`).
    pub density: String,
}

impl Config {
    /// Effective `submit` language request shared by the CLI, the
    /// TUI, and `submit` (design doc §0.4): an explicit request
    /// wins; otherwise a configured override; an absent override
    /// (`""`) defers to the runtime's pinned selector. A `language`
    /// equal to the workspace runtime's own pinned selector is the
    /// init-written default, not a user override: it defers to the
    /// resolved variant's runtime so a mixed collection can submit
    /// every variant without editing config. A contradictory
    /// configured value is returned unchanged so validation refuses
    /// it instead of silently repairing it.
    pub(crate) fn submit_language<'a>(
        &'a self,
        request: Option<&'a str>,
        runtime: crate::workspace::runtime::Runtime,
    ) -> &'a str {
        let auto_default = crate::workspace::runtime::Runtime::parse(&self.runtime)
            .is_ok_and(|root| root.language_key() == self.language);
        let configured = if self.language.is_empty() || auto_default {
            None
        } else {
            Some(self.language.as_str())
        };
        request.or(configured).unwrap_or_else(|| runtime.as_str())
    }
}

impl Default for Config {
    fn default() -> Self {
        Self {
            runtime: "rust".to_owned(),
            language: String::new(),
            build_profile: "debug".to_owned(),
            test_parallelism: 4,
            timeout_scale: 1.0,
            auto_follow: true,
            auto_test_on_save: false,
            submit_require_pass: true,
            theme: "dark".to_owned(),
            density: "auto".to_owned(),
        }
    }
}

/// Loads `.atc/config.json`; missing or malformed files yield defaults.
#[must_use]
pub fn load_config(project: &WorkspaceRoot) -> Config {
    let Ok(text) = fs::read_to_string(project.config_file()) else {
        return Config::default();
    };
    crate::json::from_str(&text).unwrap_or_default()
}

/// Atomically persists `config` to `.atc/config.json`.
///
/// An existing file that does not deserialize is refused: the
/// in-memory mirror silently falls back to defaults, and writing it
/// back would destroy a possibly recoverable user file (#956).
///
/// # Errors
///
/// Serialization, filesystem, or unparsable-existing-config failures.
pub fn save_config(project: &WorkspaceRoot, config: &Config) -> Result<()> {
    if let Ok(text) = fs::read_to_string(project.config_file())
        && crate::json::from_str::<Config>(&text).is_err()
    {
        return Err(AppError::usage(format!(
            "{} is not a valid config; fix or remove it before saving settings",
            project.config_file().display()
        )));
    }
    let bytes = serde_json::to_vec_pretty(config)
        .map_err(|e| AppError::env(format!("cannot serialize config.json: {e}")))?;
    project.check_state_path(&project.config_file())?;
    atomic_write(&project.config_file(), &bytes, false)
}

/// Cargo profile flag value for `build_profile` (`debug`→`dev`).
#[must_use]
pub fn cargo_profile(build_profile: &str) -> &str {
    match build_profile {
        "release" => "release",
        _ => "dev",
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp_project() -> (tempfile::TempDir, WorkspaceRoot) {
        let dir = tempfile::tempdir().expect("tempdir");
        let atc_dir = dir.path().join(".atc");
        fs::create_dir_all(&atc_dir).expect("mkdir .atc");
        let root = dir.path().to_path_buf();
        (dir, WorkspaceRoot { root, atc_dir })
    }

    #[test]
    fn missing_config_yields_defaults() {
        let (_dir, project) = temp_project();
        let config = load_config(&project);
        assert_eq!(config, Config::default());
        assert_eq!(config.language, "");
        assert_eq!(config.test_parallelism, 4);
        assert!(config.auto_follow);
        assert!(!config.auto_test_on_save);
    }

    #[test]
    fn config_roundtrip_and_partial_load() {
        let (_dir, project) = temp_project();
        let config = Config {
            theme: "high_contrast".to_owned(),
            test_parallelism: 8,
            timeout_scale: 2.0,
            ..Config::default()
        };
        save_config(&project, &config).expect("save");
        let loaded = load_config(&project);
        assert_eq!(loaded, config);
        // Partial file: only overridden keys, rest default.
        fs::write(
            project.config_file(),
            r#"{"theme":"minimal","auto_test_on_save":true}"#,
        )
        .expect("write partial");
        let partial = load_config(&project);
        assert_eq!(partial.theme, "minimal");
        assert!(partial.auto_test_on_save);
        assert_eq!(partial.test_parallelism, 4);
        assert_eq!(partial.language, "");
    }

    #[test]
    fn save_config_refuses_to_clobber_unparsable_file() {
        let (_dir, project) = temp_project();
        fs::write(project.config_file(), "{not json").expect("write");
        let err = save_config(&project, &Config::default()).expect_err("must refuse");
        assert!(err.to_string().contains("not a valid config"), "{err}");
        assert_eq!(
            fs::read_to_string(project.config_file()).expect("read"),
            "{not json"
        );
        // A wrong-typed value is equally refused.
        fs::write(project.config_file(), r#"{"runtime":3}"#).expect("write");
        assert!(save_config(&project, &Config::default()).is_err());
        // A valid partial file still saves normally.
        fs::write(project.config_file(), r#"{"theme":"dark"}"#).expect("write");
        save_config(&project, &Config::default()).expect("valid save");
    }

    #[test]
    fn submit_language_resolution() {
        let mut config = Config::default();
        let runtime = crate::workspace::runtime::Runtime::Python;
        // Unset override defers to the runtime keyword.
        assert_eq!(config.submit_language(None, runtime), "python");
        assert_eq!(
            config.submit_language(None, crate::workspace::runtime::Runtime::Pypy),
            "pypy"
        );
        assert_eq!(
            config.submit_language(None, crate::workspace::runtime::Runtime::Rust),
            "rust"
        );
        // The init-written default (`language` == the workspace
        // runtime's pinned selector) is not a user override: it
        // defers to each resolved variant's runtime so mixed
        // collections submit Rust and Python without config edits.
        config.language = "rust".to_owned();
        assert_eq!(config.submit_language(None, runtime), "python");
        assert_eq!(
            config.submit_language(None, crate::workspace::runtime::Runtime::Pypy),
            "pypy"
        );
        // A genuinely configured override still wins — including a
        // contradictory one, which validation refuses rather than
        // silently repairing.
        config.language = "pypy".to_owned();
        assert_eq!(config.submit_language(None, runtime), "pypy");
        assert_eq!(config.submit_language(Some("rust"), runtime), "rust");
    }

    #[test]
    fn malformed_config_yields_defaults() {
        let (_dir, project) = temp_project();
        fs::write(project.config_file(), "{not json").expect("write");
        assert_eq!(load_config(&project), Config::default());
    }
}
