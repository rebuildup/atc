//! `.atc/python.toml` interpreter configuration and candidate
//! selection (design doc §0.3), split from `mod.rs` for the
//! 500-line cap.
//!
//! Resolution order per runtime: the `[interpreter]` table's
//! `python`/`pypy` pin, then the legacy top-level `interpreter`
//! string when its executable probes as that runtime, then the PATH
//! defaults. The legacy value is probed once per resolved on-disk
//! identity and cached for the process lifetime.

use std::collections::HashMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::Mutex;

use crate::error::{AppError, Result, io};
use crate::state::WorkspaceRoot;
use crate::workspace::boundary;
use crate::workspace::runtime::Runtime;

use super::probe::eval;
use super::{PROBE_CODE, disk_identity, resolve_spec};

/// `.atc/python.toml` interpreter configuration (design doc §0.3):
/// the `[interpreter]` table's per-runtime keys plus the legacy
/// top-level `interpreter` string.
#[derive(Debug, Default)]
struct InterpreterConfig {
    /// `[interpreter] python = "..."`.
    python: Option<String>,
    /// `[interpreter] pypy = "..."`.
    pypy: Option<String>,
    /// Legacy top-level `interpreter = "..."`.
    legacy: Option<String>,
}

impl InterpreterConfig {
    /// The `[interpreter]` value pinned for `runtime`, if any.
    fn pinned(&self, runtime: Runtime) -> Option<&str> {
        match runtime {
            Runtime::Python => self.python.as_deref(),
            Runtime::Pypy => self.pypy.as_deref(),
            Runtime::Rust => None,
        }
    }
}

/// Reads `.atc/python.toml`. A missing file or key means an empty
/// configuration (default discovery). Malformed TOML, a non-string
/// legacy value, a non-table `[interpreter]`, unknown table keys, or
/// empty specs are refused — atc never guesses.
///
/// # Errors
///
/// I/O failures, malformed TOML, malformed `interpreter` values.
fn configured(root: &WorkspaceRoot) -> Result<InterpreterConfig> {
    let path = root.atc_dir().join("python.toml");
    boundary::reject_linked_components(&root.root, &path)?;
    let text = match fs::read_to_string(&path) {
        Ok(text) => text,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
            return Ok(InterpreterConfig::default());
        }
        Err(e) => return Err(io(&path, e)),
    };
    let doc = text.parse::<toml_edit::DocumentMut>().map_err(|e| {
        AppError::usage(format!(
            "{} is malformed ({e}); fix the TOML or remove the file",
            path.display()
        ))
    })?;
    let mut config = InterpreterConfig::default();
    let Some(item) = doc.as_table().get("interpreter") else {
        return Ok(config);
    };
    if let Some(spec) = item.as_str() {
        config.legacy = Some(spec.to_owned());
        return Ok(config);
    }
    let Some(table) = item.as_table_like() else {
        return Err(AppError::usage(format!(
            "`interpreter` in {} must be a single executable name/path string or an `[interpreter]` table with `python`/`pypy` keys",
            path.display()
        )));
    };
    for (key, value) in table.iter() {
        let slot = match key {
            "python" => &mut config.python,
            "pypy" => &mut config.pypy,
            _ => {
                return Err(AppError::usage(format!(
                    "unknown key `{key}` in [interpreter] of {}; supported keys are `python` and `pypy`",
                    path.display()
                )));
            }
        };
        let spec = value
            .as_str()
            .filter(|spec| !spec.trim().is_empty())
            .ok_or_else(|| {
                AppError::usage(format!(
                    "`{key}` in [interpreter] of {} must be a single executable name or path string",
                    path.display()
                ))
            })?;
        *slot = Some(spec.to_owned());
    }
    Ok(config)
}

/// Repair guidance shared by every legacy-`interpreter` failure:
/// the fix is always the per-runtime `[interpreter]` table.
fn legacy_repair(path: &Path) -> String {
    format!(
        "split it into `[interpreter] python = \"...\"` and/or `[interpreter] pypy = \"...\"` in {}",
        path.display()
    )
}

/// Process-lifetime cache of legacy `interpreter` probe results,
/// keyed by the resolved executable's on-disk identity so a replaced
/// binary is re-probed instead of serving a stale implementation
/// (the same binding [`Interpreter::launch_identity`] enforces for
/// recorded results, #963).
type LegacyProbeCache = HashMap<(PathBuf, String), String>;

static LEGACY_PROBES: Mutex<Option<LegacyProbeCache>> = Mutex::new(None);

/// Probes the legacy top-level `interpreter` executable and returns
/// its `sys.implementation.name` (`cpython`, `pypy`, …). Resolution
/// or probe failures are explicit errors carrying the `[interpreter]`
/// repair guidance — a broken legacy value is never silently ignored.
///
/// # Errors
///
/// The spec does not resolve, metadata/probe fails, the probe times
/// out or exits non-zero, or no implementation name is printed.
fn legacy_implementation(root: &WorkspaceRoot, spec: &str) -> Result<String> {
    let path = root.atc_dir().join("python.toml");
    let fail = |detail: String| {
        AppError::usage(format!(
            "legacy `interpreter = \"{spec}\"` in {} {detail}; {}",
            path.display(),
            legacy_repair(&path)
        ))
    };
    let Some(program) = resolve_spec(root, spec) else {
        return Err(fail("does not resolve to an executable".to_owned()));
    };
    let Some(disk) = disk_identity(&program) else {
        return Err(fail(format!(
            "resolved to {} but its metadata is unreadable",
            program.display()
        )));
    };
    let key = (root.root.clone(), disk);
    if let Some(hit) = LEGACY_PROBES
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
        .as_ref()
        .and_then(|cache| cache.get(&key))
    {
        return Ok(hit.clone());
    }
    let probe = eval(&program, PROBE_CODE, &[], &root.root)
        .map_err(|e| fail(format!("cannot be launched: {e}")))?;
    if probe.timed_out {
        return Err(fail("probe timed out".to_owned()));
    }
    if probe.code != Some(0) {
        return Err(fail(format!(
            "probe exited with {:?}: {}",
            probe.code,
            probe.stderr.trim()
        )));
    }
    let implementation = probe
        .stdout
        .lines()
        .next()
        .unwrap_or_default()
        .trim()
        .to_owned();
    if implementation.is_empty() {
        return Err(fail("probe printed no implementation name".to_owned()));
    }
    LEGACY_PROBES
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
        .get_or_insert_with(HashMap::new)
        .insert(key, implementation.clone());
    Ok(implementation)
}

/// Candidate executable names in priority order for `runtime`
/// (design doc §0.3): the `[interpreter]` pin alone, then the legacy
/// `interpreter` when it probes as this runtime, then the PATH
/// defaults.
pub(super) fn candidates(root: &WorkspaceRoot, runtime: Runtime) -> Result<Vec<String>> {
    if runtime == Runtime::Rust {
        return Ok(Vec::new());
    }
    let config = configured(root)?;
    if let Some(spec) = config.pinned(runtime) {
        return Ok(vec![spec.to_owned()]);
    }
    if let Some(legacy) = &config.legacy {
        let implementation = legacy_implementation(root, legacy)?;
        match (runtime, implementation.as_str()) {
            (Runtime::Python, "cpython") | (Runtime::Pypy, "pypy") => {
                return Ok(vec![legacy.clone()]);
            }
            (Runtime::Python | Runtime::Pypy, "cpython" | "pypy") => {}
            _ => {
                return Err(AppError::usage(format!(
                    "legacy `interpreter` in {} probes as `{implementation}`, which is neither CPython nor PyPy; {}",
                    root.atc_dir().join("python.toml").display(),
                    legacy_repair(&root.atc_dir().join("python.toml"))
                )));
            }
        }
    }
    Ok(match runtime {
        Runtime::Python => vec!["python".to_owned(), "python3".to_owned()],
        Runtime::Pypy => vec!["pypy3".to_owned(), "pypy".to_owned()],
        Runtime::Rust => unreachable!("rust returned above"),
    })
}
