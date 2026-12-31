//! WorkspaceRoot-scoped `atc doctor` checks: workspace, config, session,
//! bridge, extension, state dir, and the live `AtCoder` probe.
//! Split from `doctor.rs` to keep each file under the line gate.

use std::fs::{self, File};
use std::io::{ErrorKind, Read};
use std::path::{Path, PathBuf};

use serde_json::json;

use super::Check;
use crate::http::{AuthState, Client};
use crate::state::{WorkspaceRoot, load_bridge, load_session};
use crate::workspace::find_root;

pub(super) fn project_checks() -> Vec<Check> {
    let cwd = std::env::current_dir().unwrap_or_else(|_| PathBuf::from("."));
    match find_root(&cwd) {
        Some(project) => project_detail_checks(&project),
        None => vec![Check::fail(
            "project",
            "not inside an atc workspace; run `atc init` first".to_owned(),
        )],
    }
}

fn project_detail_checks(project: &WorkspaceRoot) -> Vec<Check> {
    let mut checks = vec![
        Check::ok("project", project.root.display().to_string()),
        contest_checks(project),
        config_check(project),
        if load_session(project).is_some() {
            Check::ok("session", "credential stored".to_owned())
        } else {
            Check::warn("session", "not logged in (run `atc login`)".to_owned())
        },
        match load_bridge(project) {
            Some(info) => Check::ok("bridge", format!("127.0.0.1:{} configured", info.port)),
            None => Check::warn("bridge", "no bridge.json yet".to_owned()),
        },
        extension_check(project),
        atc_dir_check(project),
    ];
    if load_session(project).is_some() {
        checks.push(atcoder_check(project));
    }
    checks
}

/// Contest-package sanity: since v3.6.0 (design doc §0.2, §5) a
/// package may carry Rust and/or Python variants — `Cargo.toml` is
/// required only when `src/` holds `.rs` sources, and `.py`-only or
/// mixed packages are both legal regardless of the workspace
/// `runtime`. Warn when none exist yet (fresh `atc init`) and when a
/// package holds Rust sources without the Cargo contract.
fn contest_checks(project: &WorkspaceRoot) -> Check {
    let contests = crate::workspace::list_contests(project);
    if contests.is_empty() {
        return Check::warn(
            "workspace",
            "no contest packages yet; run `atc join <contest>`".to_owned(),
        );
    }
    let bad: Vec<String> = contests
        .iter()
        .filter(|c| rust_sources_without_manifest(c))
        .map(|c| c.name.clone())
        .collect();
    if bad.is_empty() {
        Check::ok(
            "workspace",
            format!("{} contest package(s)", contests.len()),
        )
    } else {
        Check::warn(
            "workspace",
            format!(
                "contest package(s) hold Rust sources without Cargo.toml: {}",
                bad.join(", ")
            ),
        )
    }
}

/// `true` when the package's `src/` holds a `.rs` file but the
/// package has no `Cargo.toml` — the one package shape the variant
/// contract refuses (design doc §0.2).
fn rust_sources_without_manifest(contest: &crate::workspace::ContestProject) -> bool {
    if contest.dir.join("Cargo.toml").is_file() {
        return false;
    }
    fs::read_dir(contest.dir.join("src")).is_ok_and(|entries| {
        entries.flatten().any(|entry| {
            entry.file_type().is_ok_and(|t| t.is_file())
                && entry
                    .file_name()
                    .to_str()
                    .is_some_and(|name| name.to_ascii_lowercase().ends_with(".rs"))
        })
    })
}

/// `.atc/config.json` sanity: `load_config` silently falls back to
/// defaults on malformed JSON and unknown enum-ish values, so a
/// hand-edited typo (e.g. `build_profile: "releas"` silently building
/// `dev`) would otherwise go unnoticed.
fn config_check(project: &WorkspaceRoot) -> Check {
    let path = project.config_file();
    let Ok(text) = std::fs::read_to_string(&path) else {
        return Check::ok("config", "defaults (no config.json)".to_owned());
    };
    let value: serde_json::Value = match serde_json::from_str::<serde_json::Value>(&text) {
        Ok(value) if value.is_object() => value,
        Ok(_) => {
            return Check::warn(
                "config",
                format!("{} is not an object; defaults in use", path.display()),
            );
        }
        Err(e) => {
            return Check::warn(
                "config",
                format!("{} malformed ({e}); defaults in use", path.display()),
            );
        }
    };
    let mut unknown = Vec::new();
    for (key, allowed) in [
        ("build_profile", &["debug", "release"][..]),
        ("theme", &["dark", "high_contrast", "minimal"][..]),
        ("density", &["auto", "compact", "wide"][..]),
    ] {
        if let Some(v) = value.get(key).and_then(serde_json::Value::as_str)
            && !allowed.contains(&v)
        {
            unknown.push(format!("{key} `{v}`"));
        }
    }
    if unknown.is_empty() {
        Check::ok("config", path.display().to_string())
    } else {
        Check::warn(
            "config",
            format!(
                "{}: unrecognized {} (defaults apply)",
                path.display(),
                unknown.join(", ")
            ),
        )
    }
}

fn extension_check(project: &WorkspaceRoot) -> Check {
    const VERSION: &str = env!("CARGO_PKG_VERSION");
    let manifest = project.atc_dir().join("browser-extension/manifest.json");
    let read = if project.check_state_path(&manifest).is_ok() {
        read_extension_version(&manifest)
    } else {
        Err(ExtensionManifest::Invalid)
    };
    let (check, status, exported_version) = match read {
        Ok(version) if version == VERSION => (
            Check::ok("extension", format!("exported version {version} matches atc")),
            "matching",
            Some(version),
        ),
        Ok(version) => (
            Check::warn(
                "extension",
                format!("exported version {version} differs from atc {VERSION}; run `atc extension` and reload the same browser entry"),
            ),
            "mismatch",
            Some(version),
        ),
        Err(ExtensionManifest::Missing) => (
            Check::warn("extension", "not exported (run `atc extension`)".to_owned()),
            "missing",
            None,
        ),
        Err(ExtensionManifest::Invalid) => (
            Check::warn(
                "extension",
                "exported manifest is invalid or unreadable; check .atc/browser-extension for links and permissions, then run `atc extension` and reload".to_owned(),
            ),
            "invalid",
            None,
        ),
    };
    check.with_data(json!({
        "status": status,
        "binary_version": VERSION,
        "exported_version": exported_version,
    }))
}

enum ExtensionManifest {
    Missing,
    Invalid,
}

fn read_extension_version(path: &Path) -> std::result::Result<String, ExtensionManifest> {
    const MAX_MANIFEST_BYTES: u64 = 64 * 1024;
    #[derive(serde::Deserialize)]
    struct Manifest {
        version: String,
    }
    let metadata = fs::symlink_metadata(path).map_err(|err| {
        if err.kind() == ErrorKind::NotFound {
            ExtensionManifest::Missing
        } else {
            ExtensionManifest::Invalid
        }
    })?;
    if !metadata.is_file() || metadata.len() > MAX_MANIFEST_BYTES {
        return Err(ExtensionManifest::Invalid);
    }
    let mut bytes = Vec::new();
    File::open(path)
        .and_then(|file| file.take(MAX_MANIFEST_BYTES + 1).read_to_end(&mut bytes))
        .map_err(|_| ExtensionManifest::Invalid)?;
    if u64::try_from(bytes.len()).unwrap_or(u64::MAX) > MAX_MANIFEST_BYTES {
        return Err(ExtensionManifest::Invalid);
    }
    let manifest: Manifest =
        serde_json::from_slice(&bytes).map_err(|_| ExtensionManifest::Invalid)?;
    if !valid_extension_version(&manifest.version) {
        return Err(ExtensionManifest::Invalid);
    }
    Ok(manifest.version)
}

fn valid_extension_version(version: &str) -> bool {
    let mut count = 0;
    let mut nonzero = false;
    for part in version.split('.') {
        count += 1;
        if count > 4
            || part.len() > 5
            || part.is_empty()
            || !part.bytes().all(|b| b.is_ascii_digit())
            || (part.len() > 1 && part.starts_with('0'))
        {
            return false;
        }
        match part.parse::<u16>() {
            Ok(value) => nonzero |= value != 0,
            Err(_) => return false,
        }
    }
    nonzero
}

fn atc_dir_check(project: &WorkspaceRoot) -> Check {
    let probe = project.atc_dir().join(".write-probe");
    if let Err(e) = project.check_state_path(&probe) {
        return Check::fail(
            "state-dir",
            format!("{} unsafe: {e}", project.atc_dir().display()),
        );
    }
    match std::fs::write(&probe, b"") {
        Ok(()) => {
            let _ = std::fs::remove_file(&probe);
            Check::ok(
                "state-dir",
                format!("{} writable", project.atc_dir().display()),
            )
        }
        Err(e) => Check::fail(
            "state-dir",
            format!("{} not writable: {e}", project.atc_dir().display()),
        ),
    }
}

fn atcoder_check(project: &WorkspaceRoot) -> Check {
    let client = Client::new(project.clone());
    match client.check_session() {
        Ok((AuthState::Authenticated, _)) => Check::ok("atcoder", "session live".to_owned()),
        Ok(_) => Check::warn("atcoder", "session rejected; run `atc login`".to_owned()),
        Err(e) => Check::warn("atcoder", format!("check failed: {e}")),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn extension_check_reports_absent_invalid_drift_and_match() {
        let dir = tempfile::tempdir().expect("tempdir");
        let project = WorkspaceRoot {
            root: dir.path().to_path_buf(),
            atc_dir: dir.path().join(".atc"),
        };
        let export = project.atc_dir().join("browser-extension");
        fs::create_dir_all(&export).expect("export dir");
        let path = export.join("manifest.json");
        let missing = extension_check(&project);
        assert!(missing.warn);
        assert_eq!(missing.data.expect("data")["status"], "missing");

        for contents in [
            r#"{"version":"PRIVATE\nauthor"}"#,
            r#"{"version":340}"#,
            r#"{"name":"missing version"}"#,
            r#"{"version":"3.04.0"}"#,
            r#"{"version":"65536.1"}"#,
            r#"{"version":"0.0"}"#,
            r#"{"version":"3.4.0","version":"3.3.0"}"#,
        ] {
            fs::write(&path, contents).expect("invalid manifest");
            let invalid = extension_check(&project);
            assert!(invalid.warn);
            assert!(!invalid.detail.contains("PRIVATE"));
            let data = invalid.data.expect("data");
            assert_eq!(data["status"], "invalid");
            assert!(data["exported_version"].is_null());
        }
        let oversized = format!(r#"{{"version":"3.3.0","name":"{}"}}"#, "x".repeat(65536));
        fs::write(&path, oversized).expect("oversized manifest");
        assert_eq!(
            extension_check(&project).data.expect("data")["status"],
            "invalid"
        );

        let current_version = env!("CARGO_PKG_VERSION");
        fs::write(&path, r#"{"version":"1.2.3"}"#).expect("old manifest");
        let mismatch = extension_check(&project);
        assert!(mismatch.warn);
        assert!(mismatch.detail.contains("reload"));
        let data = mismatch.data.expect("data");
        assert_eq!(data["exported_version"], "1.2.3");
        assert_eq!(data["binary_version"], current_version);
        assert_eq!(data["status"], "mismatch");

        fs::write(&path, json!({"version": current_version}).to_string())
            .expect("current manifest");
        let matching = extension_check(&project);
        assert!(matching.ok);
        assert_eq!(matching.data.expect("data")["status"], "matching");
    }

    #[test]
    fn extension_check_refuses_linked_export_directory() {
        let dir = tempfile::tempdir().expect("tempdir");
        let other = tempfile::tempdir().expect("other");
        let project = WorkspaceRoot {
            root: dir.path().to_path_buf(),
            atc_dir: dir.path().join(".atc"),
        };
        fs::create_dir(&project.atc_dir).expect("state dir");
        let export = project.atc_dir().join("browser-extension");
        fs::write(other.path().join("manifest.json"), r#"{"version":"1.2.3"}"#)
            .expect("outside file");
        #[cfg(unix)]
        std::os::unix::fs::symlink(other.path(), &export).expect("linked export");
        #[cfg(windows)]
        crate::workspace::boundary::junction_for_test(&export, other.path());
        let check = extension_check(&project);
        assert!(check.warn);
        let data = check.data.expect("data");
        assert_eq!(data["status"], "invalid");
        assert!(data["exported_version"].is_null());
        #[cfg(windows)]
        fs::remove_dir(export).expect("unlink junction");
    }
}
