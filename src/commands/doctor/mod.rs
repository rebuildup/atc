//! `atc doctor`: environment and project diagnostics.

use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};
use std::time::{Duration, Instant};

use serde_json::{Value, json};

use crate::browser;
use crate::commands::emit;
use crate::error::Result;
use crate::http::ATCODER_BASE;
mod binary;
mod project;
mod python;
mod rust;
use crate::ui::Ui;
use crate::workspace::runtime;

#[derive(Clone, Debug)]
pub(crate) struct Check {
    /// Check label.
    pub name: &'static str,
    /// Passed.
    pub ok: bool,
    /// Warning (non-fatal).
    pub warn: bool,
    /// Human-readable detail.
    pub detail: String,
    /// Structured evidence for checks with explicit requested and observed values.
    pub data: Option<Value>,
}

impl Check {
    fn ok(name: &'static str, detail: String) -> Self {
        Self {
            name,
            ok: true,
            warn: false,
            detail,
            data: None,
        }
    }
    fn warn(name: &'static str, detail: String) -> Self {
        Self {
            name,
            ok: false,
            warn: true,
            detail,
            data: None,
        }
    }
    fn fail(name: &'static str, detail: String) -> Self {
        Self {
            name,
            ok: false,
            warn: false,
            detail,
            data: None,
        }
    }

    fn with_data(mut self, data: Value) -> Self {
        self.data = Some(data);
        self
    }
}

/// Runs `atc doctor`.
///
/// # Errors
///
/// Only catastrophic failures; individual checks degrade to
/// warn/fail rows.
/// Runs every diagnostic check and returns the rows (CLI prints,
/// TUI modal renders).
#[must_use]
pub(crate) fn diagnose() -> Vec<Check> {
    let mut checks = vec![
        Check::warn(
            "scope",
            "browser extension: unverified; submission readiness: unverified".to_owned(),
        )
        .with_data(json!({
            "browser_extension": "unverified",
            "submission_readiness": "unverified",
        })),
    ];
    let root = std::env::current_dir()
        .ok()
        .and_then(|cwd| crate::workspace::find_root(&cwd));
    // Design doc §0.3: inspect the runtimes the workspace actually
    // uses — the configured default for new answers plus every
    // resolved problem variant — never an unused runtime's missing
    // toolchain. Outside a workspace the legacy Rust checks apply.
    let (rust_used, python_runtimes) = match &root {
        Some(root) => {
            let used = crate::workspace::variant::used_runtimes(root);
            let python: Vec<runtime::Runtime> = used
                .iter()
                .copied()
                .filter(|r| r.family() == runtime::Family::Python)
                .collect();
            (used.contains(&runtime::Runtime::Rust), python)
        }
        None => (true, Vec::new()),
    };
    checks.extend(env_checks(rust_used));
    checks.extend(project::project_checks());
    if let Some(root) = &root {
        for runtime in python_runtimes {
            checks.push(python::interpreter_check(root, runtime));
        }
    }
    if rust_used && let Ok(cwd) = std::env::current_dir() {
        checks.extend(rust::checks(&cwd));
    }
    checks.push(network_check());
    checks
}

/// Runs `atc doctor`.
///
/// # Errors
///
/// Only catastrophic failures; individual checks degrade to
/// warn/fail rows.
pub fn run(json: bool) -> Result<()> {
    let ui = Ui::detect(json);
    let checks = diagnose();

    let failed = checks.iter().filter(|c| !c.ok && !c.warn).count();
    let value = json!({
        "checks": checks.iter().map(|c| {
            let mut value = json!({
                "name": c.name,
                "status": if c.ok { "ok" } else if c.warn { "warn" } else { "fail" },
                "detail": c.detail,
            });
            if let Some(data) = &c.data {
                value["data"] = data.clone();
            }
            value
        }).collect::<Vec<Value>>(),
    });
    emit(json, &value, || {
        for c in &checks {
            let (mark, style) = if c.ok {
                ("ok  ", crate::ui::Style::Ok)
            } else if c.warn {
                ("warn", crate::ui::Style::Warn)
            } else {
                ("FAIL", crate::ui::Style::Err)
            };
            println!("{} {:<10} {}", ui.paint(mark, style), c.name, c.detail);
        }
        let summary = if failed == 0 {
            ui.ok("doctor: all required checks passed")
        } else {
            ui.err("doctor: fix FAIL rows above")
        };
        println!("{summary}");
    });
    if failed > 0 {
        return Err(crate::error::AppError::usage("doctor found failures"));
    }
    Ok(())
}

pub(crate) fn check_rust_override(dir: &Path) -> Result<()> {
    let override_name = std::env::var("RUSTUP_TOOLCHAIN").ok();
    rust::check_explicit_override(dir, override_name.as_deref())
}

fn env_checks(rust: bool) -> Vec<Check> {
    let mut checks = vec![binary::binary_check()];
    if rust {
        let cargo_ok = push_tool_check(&mut checks, "cargo", &["--version"]);
        push_tool_check(&mut checks, "rustc", &["--version"]);
        if !cargo_ok && let Some(check) = rustup_home_check() {
            checks.push(check);
        }
    } else {
        // Rust/Cargo is not part of any used variant's execution
        // contract; missing tools must not read as failures (design
        // doc §0.3).
        checks.push(Check::ok(
            "cargo",
            "no Rust answer variant in use".to_owned(),
        ));
        checks.push(Check::ok(
            "rustc",
            "no Rust answer variant in use".to_owned(),
        ));
    }
    checks.push(Check::ok("browser", browser::detect_browser().to_owned()));
    checks
}

/// Appends a `tool_check` row; returns whether the probe passed.
fn push_tool_check(checks: &mut Vec<Check>, name: &'static str, args: &[&str]) -> bool {
    let check = tool_check(name, args);
    let ok = check.ok;
    checks.push(check);
    ok
}

/// `rustup-home` diagnostic (#772): when `cargo --version` fails and
/// `RUSTUP_HOME` points at a home with no default toolchain — the
/// signature of a rustup proxy resolving through a redirected home
/// (e.g. mise `[env]` on Windows) — name the cause and the fix.
/// Silent when the home is healthy or the env var is unset.
fn rustup_home_check() -> Option<Check> {
    let home = std::env::var_os("RUSTUP_HOME").map(PathBuf::from)?;
    rustup_home_diagnosis(&home).map(|detail| Check::warn("rustup-home", detail))
}

/// Inspects a rustup home directory; `Some(detail)` when it has no
/// `default_toolchain` configured. Split from the env read so the
/// verdict is unit-testable.
fn rustup_home_diagnosis(home: &Path) -> Option<String> {
    let settings = fs::read_to_string(home.join("settings.toml")).unwrap_or_default();
    if settings
        .lines()
        .any(|line| line.trim_start().starts_with("default_toolchain"))
    {
        return None;
    }
    let toolchains = fs::read_dir(home.join("toolchains")).map_or(0, |entries| {
        entries.filter_map(std::result::Result::ok).count()
    });
    Some(format!(
        "RUSTUP_HOME={} has no default toolchain ({toolchains} installed); \
         if cargo/rustc are rustup proxies this is why `cargo --version` fails — \
         run `rustup default stable` in this environment or align RUSTUP_HOME \
         with your real toolchain",
        home.display()
    ))
}

#[cfg(unix)]
fn is_executable(path: &Path) -> bool {
    use std::os::unix::fs::PermissionsExt;
    fs::metadata(path).is_ok_and(|meta| meta.is_file() && meta.permissions().mode() & 0o111 != 0)
}

#[cfg(not(unix))]
fn is_executable(path: &Path) -> bool {
    path.is_file()
}

fn network_check() -> Check {
    // Shared bounded fetch: bounded DNS pool + total body deadline,
    // so a trickling response cannot hang `atc doctor`.
    match crate::http::fetch_text(ATCODER_BASE, Duration::from_secs(10)) {
        Ok(_) => Check::ok("network", ATCODER_BASE.to_owned()),
        Err(e) => Check::warn("network", format!("{ATCODER_BASE}: {e}")),
    }
}

/// Cap for every diagnostic subprocess (`--version` probes, the
/// PowerShell alias check): a shim that blocks on network or a
/// lock must not hang `atc doctor` (or the TUI Doctor job) forever.
const PROBE_TIMEOUT: Duration = Duration::from_secs(10);

/// `Command::output` with a hard deadline: polls `try_wait` and
/// kills the child on expiry. `Ok(None)` means timed out; spawn
/// errors propagate as `Err`.
fn output_bounded(cmd: &mut Command, cap: Duration) -> std::io::Result<Option<Output>> {
    use std::io::{Read, Seek};
    fn captured(mut file: fs::File) -> std::io::Result<Vec<u8>> {
        let limit = file.metadata()?.len().min(1024 * 1024);
        file.rewind()?;
        let mut bytes = Vec::new();
        file.take(limit).read_to_end(&mut bytes)?;
        Ok(bytes)
    }
    // Anonymous files have no EOF dependency on inherited pipe handles.
    let stdout = tempfile::tempfile()?;
    let stderr = tempfile::tempfile()?;
    let deadline = Instant::now() + cap;
    let mut child = cmd
        .stdout(stdout.try_clone()?)
        .stderr(stderr.try_clone()?)
        .spawn()?;
    loop {
        match child.try_wait() {
            Ok(Some(status)) => {
                return Ok(Some(Output {
                    status,
                    stdout: captured(stdout)?,
                    stderr: captured(stderr)?,
                }));
            }
            Ok(None) if Instant::now() < deadline => {
                std::thread::sleep(Duration::from_millis(25));
            }
            Ok(None) => {
                let _ = child.kill();
                let _ = child.wait();
                return Ok(None);
            }
            Err(e) => return Err(e),
        }
    }
}

fn tool_check(name: &'static str, args: &[&str]) -> Check {
    match output_bounded(
        without_tool_install(Command::new(name).args(args)),
        PROBE_TIMEOUT,
    ) {
        Ok(Some(out)) if out.status.success() => {
            let first = String::from_utf8_lossy(&out.stdout)
                .lines()
                .next()
                .unwrap_or_default()
                .trim()
                .to_owned();
            Check::ok(name, first)
        }
        Ok(Some(_)) => Check::warn(name, "present but --version failed".to_owned()),
        Ok(None) => Check::warn(
            name,
            format!("timed out after {}s", PROBE_TIMEOUT.as_secs()),
        ),
        Err(e) => Check::warn(name, format!("not found ({e})")),
    }
}

fn without_tool_install(cmd: &mut Command) -> &mut Command {
    cmd.env("RUSTUP_AUTO_INSTALL", "0")
        .env("MISE_AUTO_INSTALL", "false")
        .env("CARGO_NET_OFFLINE", "true")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rustup_home_diagnosis_flags_home_without_default() {
        // Empty/missing home — the mise `[env]` redirection case.
        let dir = tempfile::tempdir().expect("tempdir");
        let detail = rustup_home_diagnosis(dir.path()).expect("must diagnose");
        assert!(detail.contains("no default toolchain"));
        assert!(detail.contains("rustup default stable"));
        // A configured default toolchain is healthy — silent.
        std::fs::write(
            dir.path().join("settings.toml"),
            "default_toolchain = \"stable-x86_64-pc-windows-msvc\"\n",
        )
        .expect("write settings");
        assert!(rustup_home_diagnosis(dir.path()).is_none());
    }

    #[cfg(unix)]
    #[test]
    fn output_bounded_returns_without_waiting_for_descendants() {
        let started = Instant::now();
        let result = output_bounded(
            Command::new("sh").args(["-c", "echo ready; sleep 15 &"]),
            PROBE_TIMEOUT,
        )
        .expect("spawn shell")
        .expect("shell must finish within the probe deadline");
        assert_eq!(result.stdout, b"ready\n");
        assert!(
            started.elapsed() < PROBE_TIMEOUT,
            "waited for the descendant"
        );
    }

    #[cfg(unix)]
    #[test]
    fn output_bounded_kills_hung_child() {
        let started = Instant::now();
        let result = output_bounded(Command::new("sleep").arg("30"), Duration::from_millis(200))
            .expect("spawn sleep");
        assert!(result.is_none(), "hung child must time out");
        assert!(
            started.elapsed() < Duration::from_secs(5),
            "timeout must actually bound the wait"
        );
    }

    #[cfg(unix)]
    #[test]
    fn output_bounded_returns_fast_child_output() {
        let result = output_bounded(Command::new("echo").arg("hi"), Duration::from_secs(5))
            .expect("spawn echo")
            .expect("echo exits");
        assert!(result.status.success());
        assert_eq!(String::from_utf8_lossy(&result.stdout).trim(), "hi");
    }
}
