//! Python/PyPy interpreter resolution for `atc test`, `atc test
//! --prepare`, and `atc doctor` (design doc §0.3).
//!
//! The workspace selects an interpreter through `.atc/python.toml`'s
//! optional `interpreter` key — a single executable name or path, no
//! shell strings, arguments, or command templates. Unset, `CPython`
//! discovers `python` then `python3` on `PATH`; `PyPy` discovers
//! `pypy3` then `pypy`. The first resolvable candidate is verified by
//! `sys.implementation.name` and version: a wrong implementation, an
//! unlaunchable executable, or Python 2 is an explicit failure, and
//! atc never falls back to a different implementation.

mod probe;

use std::collections::HashMap;
use std::ffi::OsString;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::Mutex;

use crate::error::{AppError, Result, io};
use crate::state::WorkspaceRoot;
use crate::workspace::boundary;
use crate::workspace::runtime::Runtime;

use self::probe::eval;

/// Official judge reference versions from the `AtCoder` language list
/// (design doc §0.3): `CPython` 3.13.7 and `PyPy` 3.11-v7.3.20 — the
/// `PyPy` label pins *both* the Python compatibility version and the
/// `PyPy` implementation release. A local mismatch is reported, never
/// a reason to refuse Python 3 practice.
const OFFICIAL: &[(&str, &str, &str, &str)] = &[
    ("python", "CPython 3.13.7", "3.13.7", ""),
    ("pypy", "PyPy 3.11-v7.3.20", "3.11", "7.3.20"),
];

/// A verified interpreter: resolved executable plus the measured
/// implementation and version reported by the probe.
#[derive(Clone, Debug)]
pub struct Interpreter {
    /// Resolved executable path (PATH search or configured path).
    pub program: PathBuf,
    /// `sys.implementation.name` measured by the probe.
    pub implementation: String,
    /// `major.minor.patch` measured by the probe.
    pub version: String,
    /// `sys.pypy_version_info` (`major.minor.patch`) on `PyPy`;
    /// `None` on `CPython` or when the attribute is unreadable — the
    /// official `PyPy` match is never claimed without it (#957).
    pub pypy_version: Option<String>,
    /// The spec that resolved (`interpreter` config value or a
    /// default candidate name).
    pub spec: String,
}

/// Arguments that run `script` under the official judge flag
/// `-X int_max_str_digits=0` (design doc §0.3). Shared by every
/// interpreter of the Python family.
#[must_use]
pub fn case_args(script: &Path) -> Vec<OsString> {
    vec![
        OsString::from("-X"),
        OsString::from("int_max_str_digits=0"),
        script.as_os_str().to_os_string(),
    ]
}

impl Interpreter {
    /// Stable environment identity for test provenance: runtime,
    /// resolved executable, measured implementation/version, and the
    /// fixed execution flag (design doc §0.4).
    #[must_use]
    pub fn fingerprint(&self, runtime: Runtime) -> String {
        format!(
            "{}|{}|{}|{}|{}|-X int_max_str_digits=0",
            runtime.as_str(),
            self.program.display(),
            self.implementation,
            self.version,
            self.pypy_version.as_deref().unwrap_or("-"),
        )
    }

    /// Provenance identity of *this* interpreter instance: the
    /// on-disk identity of the resolved executable (path, mtime,
    /// size) plus the probed implementation/version. Binding the
    /// file identity means a same-path replacement — even one that
    /// reports the same implementation and version — produces a
    /// different identity, so results recorded under the old file
    /// go stale instead of passing under an unverified environment
    /// (#963). `None` when the executable's metadata cannot be read:
    /// an unknown environment is never recorded as a known one.
    #[must_use]
    pub fn launch_identity(&self, runtime: Runtime) -> Option<String> {
        Some(format!(
            "{}|{}",
            disk_identity(&self.program)?,
            self.fingerprint(runtime)
        ))
    }
}

/// Official reference for `runtime`: display label, expected Python
/// compatibility version, and expected `PyPy` implementation version
/// (`""` for `CPython`, which has no separate implementation line).
#[must_use]
pub fn official_reference(runtime: Runtime) -> (&'static str, &'static str, &'static str) {
    OFFICIAL
        .iter()
        .find(|(name, _, _, _)| *name == runtime.as_str())
        .map_or(("unknown", "", ""), |(_, label, version, pypy)| {
            (*label, *version, *pypy)
        })
}

/// `true` when the measured interpreter matches the official
/// reference on *both* axes (design doc §0.3, #957): the Python
/// compatibility version — exact for `CPython`, `major.minor` prefix
/// for `PyPy` — and, for `PyPy`, the `PyPy` implementation release.
/// An unreadable implementation version never counts as a match.
#[must_use]
pub fn matches_official(runtime: Runtime, interpreter: &Interpreter) -> bool {
    let (_, python_expected, pypy_expected) = official_reference(runtime);
    let python_matches = if runtime == Runtime::Pypy {
        interpreter
            .version
            .split('.')
            .take(2)
            .collect::<Vec<_>>()
            .join(".")
            == python_expected
    } else {
        interpreter.version == python_expected
    };
    if !python_matches {
        return false;
    }
    if pypy_expected.is_empty() {
        return true;
    }
    interpreter.pypy_version.as_deref() == Some(pypy_expected)
}

/// Reads `.atc/python.toml`'s optional `interpreter` value. Missing
/// file or key means `None` (default discovery); malformed TOML or a
/// non-string value is refused — atc never guesses.
///
/// # Errors
///
/// I/O failures, malformed TOML, non-string `interpreter`.
fn configured(root: &WorkspaceRoot) -> Result<Option<String>> {
    let path = root.atc_dir().join("python.toml");
    boundary::reject_linked_components(&root.root, &path)?;
    let text = match fs::read_to_string(&path) {
        Ok(text) => text,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(None),
        Err(e) => return Err(io(&path, e)),
    };
    let doc = text.parse::<toml_edit::DocumentMut>().map_err(|e| {
        AppError::usage(format!(
            "{} is malformed ({e}); fix the TOML or remove the file",
            path.display()
        ))
    })?;
    match doc.as_table().get("interpreter") {
        None => Ok(None),
        Some(item) => item.as_str().map(str::to_owned).map(Some).ok_or_else(|| {
            AppError::usage(format!(
                "`interpreter` in {} must be a single executable name or path string",
                path.display()
            ))
        }),
    }
}

/// Candidate executable names in priority order: the configured
/// value alone, or the runtime defaults.
fn candidates(root: &WorkspaceRoot, runtime: Runtime) -> Result<Vec<String>> {
    if let Some(spec) = configured(root)? {
        return Ok(vec![spec]);
    }
    Ok(match runtime {
        Runtime::Python => vec!["python".to_owned(), "python3".to_owned()],
        Runtime::Pypy => vec!["pypy3".to_owned(), "pypy".to_owned()],
        Runtime::Rust => Vec::new(),
    })
}

/// Resolves one candidate to an executable path: a path-like spec
/// (absolute or containing a separator) resolves against the atc
/// root; a bare name searches `PATH`.
fn resolve_spec(root: &WorkspaceRoot, spec: &str) -> Option<PathBuf> {
    let path_like = Path::new(spec).is_absolute()
        || spec.contains('/')
        || (cfg!(windows) && spec.contains('\\'));
    if path_like {
        let path = Path::new(spec);
        let path = if path.is_absolute() {
            path.to_path_buf()
        } else {
            root.root.join(path)
        };
        return executable(&path);
    }
    for dir in std::env::split_paths(&std::env::var_os("PATH").unwrap_or_default()) {
        if let Some(found) = executable(&dir.join(spec)) {
            return Some(found);
        }
    }
    None
}

/// `path` when it names an executable file. On extensionless specs
/// Windows executables are tried with the common suffixes.
fn executable(path: &Path) -> Option<PathBuf> {
    if path.is_file() {
        return Some(path.to_path_buf());
    }
    if path.extension().is_none() {
        for ext in ["exe", "cmd", "bat"] {
            let candidate = path.with_extension(ext);
            if candidate.is_file() {
                return Some(candidate);
            }
        }
    }
    None
}

const PROBE_CODE: &str = "import sys\n\
     print(sys.implementation.name)\n\
     print('%d.%d.%d' % sys.version_info[:3])\n\
     v = getattr(sys, 'pypy_version_info', None)\n\
     print('%d.%d.%d' % tuple(v[:3]) if v else '')";

/// Resolves and verifies the workspace interpreter for `runtime`
/// (design doc §0.3). The first resolvable candidate is probed;
/// verification failures are explicit errors, never a silent retry
/// against a different implementation.
///
/// # Errors
///
/// No candidate resolves, the probe fails or times out, the
/// implementation differs from `runtime`, or the version is not
/// Python 3.
pub fn resolve(root: &WorkspaceRoot, runtime: Runtime) -> Result<Interpreter> {
    if runtime == Runtime::Rust {
        return Err(AppError::usage(
            "the `rust` runtime has no Python interpreter",
        ));
    }
    let specs = candidates(root, runtime)?;
    for spec in &specs {
        let Some(program) = resolve_spec(root, spec) else {
            continue;
        };
        return verify(root, runtime, program, spec);
    }
    Err(AppError::env(format!(
        "no {} interpreter found (tried {}); install one or set `interpreter` in {}",
        runtime.as_str(),
        specs.join(", "),
        root.atc_dir().join("python.toml").display()
    )))
}

/// Probes `program` and checks it is the expected implementation on
/// Python 3.
fn verify(
    root: &WorkspaceRoot,
    runtime: Runtime,
    program: PathBuf,
    spec: &str,
) -> Result<Interpreter> {
    let expected = match runtime {
        Runtime::Python => "cpython",
        Runtime::Pypy => "pypy",
        Runtime::Rust => unreachable!("rust has no interpreter"),
    };
    let probe = eval(&program, PROBE_CODE, &[], &root.root).map_err(|e| {
        AppError::env(format!(
            "interpreter `{spec}` ({}) cannot be launched: {e}",
            program.display()
        ))
    })?;
    if probe.timed_out {
        return Err(AppError::env(format!(
            "interpreter probe for `{spec}` timed out"
        )));
    }
    if probe.code != Some(0) {
        return Err(AppError::env(format!(
            "interpreter `{spec}` ({}) exited with {:?}: {}",
            program.display(),
            probe.code,
            probe.stderr.trim()
        )));
    }
    let mut lines = probe.stdout.lines();
    let implementation = lines.next().unwrap_or_default().trim().to_owned();
    let version = lines.next().unwrap_or_default().trim().to_owned();
    let pypy_version = lines
        .next()
        .map(str::trim)
        .filter(|line| !line.is_empty())
        .map(str::to_owned);
    let major = version.split('.').next().unwrap_or_default();
    if major != "3" {
        return Err(AppError::env(format!(
            "`{spec}` reports Python {version}; the `{}` runtime requires Python 3",
            runtime.as_str()
        )));
    }
    if implementation != expected {
        return Err(AppError::env(format!(
            "`{spec}` is {implementation}, but the `{}` runtime requires {expected}",
            runtime.as_str()
        )));
    }
    Ok(Interpreter {
        program,
        implementation,
        version,
        pypy_version,
        spec: spec.to_owned(),
    })
}

/// Syntax-checks `source` with `interpreter` from `cwd` (the contest
/// package dir). Returns the interpreter's stderr on failure so the
/// caller can surface it as CE detail.
///
/// # Errors
///
/// `Err(String)` with the compiler diagnostic when the source does
/// not parse; spawn/probe failures as [`AppError`].
pub fn syntax_check(
    interpreter: &Interpreter,
    source: &Path,
    cwd: &Path,
) -> std::result::Result<(), String> {
    let code = "import sys\ncompile(open(sys.argv[1], 'rb').read(), sys.argv[1], 'exec')";
    let args = vec![source.as_os_str().to_os_string()];
    let probe = eval(&interpreter.program, code, &args, cwd).map_err(|e| e.to_string())?;
    if probe.timed_out {
        return Err("syntax check timed out".to_owned());
    }
    if probe.code == Some(0) {
        Ok(())
    } else {
        Err(probe.stderr.trim().to_owned())
    }
}

/// Process-lifetime cache of verified interpreter fingerprints so
/// repeated provenance/status checks do not re-probe the interpreter.
/// Only successful resolutions are cached; failures recompute. The
/// key binds the resolved executable's path, mtime, and size, so a
/// replaced/updated interpreter or a changed `PATH`/config
/// resolution invalidates the entry instead of serving a stale
/// fingerprint (#957).
type FingerprintCache = HashMap<(PathBuf, String, String), String>;

static FINGERPRINTS: Mutex<Option<FingerprintCache>> = Mutex::new(None);

/// On-disk identity of `program`: resolved path, modification time,
/// and length. `None` when metadata cannot be read — the caller
/// treats that as "environment unknown", never as a cache hit or a
/// recorded identity.
fn disk_identity(program: &Path) -> Option<String> {
    let meta = fs::metadata(program).ok()?;
    let modified = meta
        .modified()
        .ok()?
        .duration_since(std::time::UNIX_EPOCH)
        .ok()?
        .as_nanos();
    Some(format!("{}|{modified}|{}", program.display(), meta.len()))
}

/// Cheap on-disk identity of the executable `resolve` would pick:
/// resolved path plus mtime and length. `None` when no candidate
/// resolves or metadata cannot be read — the caller treats that as
/// "environment unknown", never as a cache hit.
fn resolution_identity(root: &WorkspaceRoot, runtime: Runtime) -> Option<String> {
    for spec in candidates(root, runtime).ok()? {
        let Some(program) = resolve_spec(root, &spec) else {
            continue;
        };
        return disk_identity(&program);
    }
    None
}

/// The provenance environment identity for `runtime` at `root`, or
/// `None` when the interpreter cannot be resolved (which makes any
/// recorded Python result stale rather than silently trusted).
#[must_use]
pub fn fingerprint(root: &WorkspaceRoot, runtime: Runtime) -> Option<String> {
    let disk = resolution_identity(root, runtime)?;
    let key = (root.root.clone(), runtime.as_str().to_owned(), disk);
    if let Some(hit) = FINGERPRINTS
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
        .as_ref()
        .and_then(|cache| cache.get(&key))
    {
        return Some(hit.clone());
    }
    // The recorded identity binds the launch instance's on-disk
    // identity (path+mtime+size), not just the probed version, so a
    // same-path interpreter replacement invalidates prior results
    // (#963).
    let identity = resolve(root, runtime)
        .ok()
        .and_then(|interp| interp.launch_identity(runtime));
    if let Some(identity) = &identity {
        FINGERPRINTS
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .get_or_insert_with(HashMap::new)
            .insert(key, identity.clone());
    }
    identity
}

#[cfg(all(test, unix))]
mod tests;
