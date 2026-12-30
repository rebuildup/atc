//! Answer-language runtime selection (design doc §0.1).
//!
//! `.atc/config.json`'s `runtime` key picks the single answer format
//! of an atc root: `rust` (Cargo packages, `src/<label>.rs`),
//! `python` (`CPython`, `src/<label>.py`), or `pypy` (`PyPy`, same `.py`
//! sources). A missing key or file means `rust`, preserving every
//! pre-v3.5.0 workspace. Unknown values and malformed config are
//! refused with concrete guidance — never silently downgraded to
//! Rust.

use std::fs;

use serde_json::Value;

use crate::error::{AppError, Result, io};
use crate::state::WorkspaceRoot;

/// The runtime recorded in `.atc/config.json`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Runtime {
    /// Rust/Cargo backend (`src/<label>.rs`).
    Rust,
    /// `CPython` backend (`src/<label>.py`).
    Python,
    /// `PyPy` backend (`src/<label>.py`).
    Pypy,
}

/// The on-disk source family a runtime produces. `CPython` and `PyPy`
/// share `.py` sources and the same workspace shape; only execution
/// and submission differ.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Family {
    /// `src/<label>.rs` inside a Cargo contest package.
    Rust,
    /// `src/<label>.py` inside a Cargo-free contest package.
    Python,
}

impl Runtime {
    /// Parses a `runtime` config value. Unknown spellings are an
    /// error — there is no fallback guess.
    ///
    /// # Errors
    ///
    /// [`AppError::usage`] for any value outside `rust`/`python`/`pypy`.
    pub fn parse(value: &str) -> Result<Self> {
        match value {
            "rust" => Ok(Self::Rust),
            "python" => Ok(Self::Python),
            "pypy" => Ok(Self::Pypy),
            _ => Err(AppError::usage(format!(
                "unknown runtime `{value}` in .atc/config.json; use `rust`, `python`, or `pypy`"
            ))),
        }
    }

    /// Canonical config value.
    #[must_use]
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Rust => "rust",
            Self::Python => "python",
            Self::Pypy => "pypy",
        }
    }

    /// Source family this runtime materializes and executes.
    #[must_use]
    pub fn family(self) -> Family {
        match self {
            Self::Rust => Family::Rust,
            Self::Python | Self::Pypy => Family::Python,
        }
    }

    /// `config.language` key written for a fresh or explicitly
    /// re-selected runtime: the runtime-pinned submission selector
    /// (design doc §0.4 — `python` means `CPython` only, `pypy` `PyPy`
    /// only; they are not form patterns).
    #[must_use]
    pub fn language_key(self) -> &'static str {
        self.as_str()
    }
}

impl Family {
    /// Solution source extension (`rs` / `py`).
    #[must_use]
    pub fn extension(self) -> &'static str {
        match self {
            Self::Rust => "rs",
            Self::Python => "py",
        }
    }

    /// Human-readable format name for diagnostics.
    #[must_use]
    pub fn label(self) -> &'static str {
        match self {
            Self::Rust => "Rust",
            Self::Python => "Python",
        }
    }
}

/// Resolves the workspace runtime from `.atc/config.json` (design
/// doc §0.1). Missing file or missing `runtime` key means `rust`;
/// a malformed file, a non-object document, a non-string `runtime`,
/// or an unknown value is refused with repair guidance.
///
/// # Errors
///
/// I/O failures, malformed config, unknown runtime.
pub fn resolve(root: &WorkspaceRoot) -> Result<Runtime> {
    let path = root.config_file();
    crate::workspace::boundary::reject_linked_components(&root.root, &path)?;
    let text = match fs::read_to_string(&path) {
        Ok(text) => text,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(Runtime::Rust),
        Err(e) => return Err(io(&path, e)),
    };
    let value: Value = serde_json::from_str(&text).map_err(|e| {
        AppError::usage(format!(
            "{} is malformed ({e}); fix the JSON or remove the file — atc will not guess a runtime",
            path.display()
        ))
    })?;
    let Some(object) = value.as_object() else {
        return Err(AppError::usage(format!(
            "{} must contain a JSON object; fix the file or remove it",
            path.display()
        )));
    };
    match object.get("runtime") {
        None | Some(Value::Null) => Ok(Runtime::Rust),
        Some(Value::String(value)) => Runtime::parse(value),
        Some(_) => Err(AppError::usage(format!(
            "`runtime` in {} must be a string (`rust`, `python`, or `pypy`)",
            path.display()
        ))),
    }
}

/// Refuses a command whose execution/submission backend is still
/// Rust-only. Used by `test`, `test --prepare`, and `submit` until
/// their Python paths land; workspace commands (`init`, `join`,
/// `get`) are runtime-agnostic and never call this.
///
/// # Errors
///
/// [`AppError::usage`] naming the unsupported runtime.
pub fn require_rust(root: &WorkspaceRoot, command: &str) -> Result<()> {
    let runtime = resolve(root)?;
    if runtime.family() != Family::Rust {
        return Err(AppError::usage(format!(
            "`{command}` does not support the `{}` runtime",
            runtime.as_str()
        )));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn root_with_config(text: Option<&str>) -> (tempfile::TempDir, WorkspaceRoot) {
        let dir = tempfile::tempdir().expect("tempdir");
        let atc_dir = dir.path().join(".atc");
        fs::create_dir_all(&atc_dir).expect("mkdir .atc");
        if let Some(text) = text {
            fs::write(atc_dir.join("config.json"), text).expect("write config");
        }
        let root = WorkspaceRoot {
            root: dir.path().to_path_buf(),
            atc_dir,
        };
        (dir, root)
    }

    #[test]
    fn missing_config_and_key_mean_rust() {
        let (_dir, root) = root_with_config(None);
        assert_eq!(resolve(&root).expect("resolve"), Runtime::Rust);
        let (_dir, root) = root_with_config(Some(r#"{"theme":"dark"}"#));
        assert_eq!(resolve(&root).expect("resolve"), Runtime::Rust);
    }

    #[test]
    fn runtimes_roundtrip() {
        for (value, runtime) in [
            ("rust", Runtime::Rust),
            ("python", Runtime::Python),
            ("pypy", Runtime::Pypy),
        ] {
            let (_dir, root) = root_with_config(Some(&format!(r#"{{"runtime":"{value}"}}"#)));
            assert_eq!(resolve(&root).expect("resolve"), runtime);
            assert_eq!(runtime.as_str(), value);
        }
    }

    #[test]
    fn unknown_runtime_is_refused_not_defaulted() {
        let (_dir, root) = root_with_config(Some(r#"{"runtime":"codon"}"#));
        let err = resolve(&root).expect_err("unknown runtime must fail");
        assert!(err.to_string().contains("codon"), "{err}");
    }

    #[test]
    fn malformed_and_non_object_config_are_refused() {
        for text in ["{not json", "[1,2]", r#"{"runtime":3}"#] {
            let (_dir, root) = root_with_config(Some(text));
            assert!(resolve(&root).is_err(), "{text} must fail");
        }
    }

    #[test]
    fn families_share_extensions() {
        assert_eq!(Runtime::Rust.family().extension(), "rs");
        assert_eq!(Runtime::Python.family().extension(), "py");
        assert_eq!(Runtime::Pypy.family().extension(), "py");
        assert_eq!(Runtime::Python.family(), Runtime::Pypy.family());
    }
}
