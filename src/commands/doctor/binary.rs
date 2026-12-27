use std::collections::HashSet;
use std::fs::{self, File};
use std::io::{self, Read, Seek, SeekFrom};
use std::path::{Path, PathBuf};

use serde_json::json;

use super::{Check, is_executable};

const VERSION: &str = env!("CARGO_PKG_VERSION");
const ATC: &str = if cfg!(windows) { "atc.exe" } else { "atc" };
const MISE: &str = if cfg!(windows) { "mise.exe" } else { "mise" };
const PATH_NAMES: &[&str] = if cfg!(windows) {
    &[ATC, "atc.bat", "atc.cmd", "atc.ps1", "atc.com"]
} else {
    &[ATC]
};

#[derive(Default)]
struct PathScan {
    /// Index in `path_dirs` of the first directory yielding the
    /// running binary itself (`None` = not directly on PATH).
    own_at: Option<usize>,
    /// Index in `path_dirs` of the first directory yielding a mise
    /// shim (`None` = no shim on PATH).
    shim_at: Option<usize>,
    conflicts: Vec<String>,
    shims: Vec<String>,
    uncertain: Vec<String>,
}

impl PathScan {
    /// `true` when a directly resolvable `atc` binary precedes every
    /// mise shim on PATH, so `atc` cannot silently resolve through
    /// per-directory tool selection. With no direct binary at all —
    /// or a shim listed first — the selected version is unverified.
    fn own_shadows_shims(&self) -> bool {
        match (self.own_at, self.shim_at) {
            (Some(own), Some(shim)) => own < shim,
            (Some(_), None) => true,
            _ => false,
        }
    }
}

pub(super) fn binary_check() -> Check {
    let exe = match std::env::current_exe() {
        Ok(exe) => exe,
        Err(e) => {
            return Check::fail("binary", format!("atc {VERSION}: cannot locate: {e}"))
                .with_data(json!({ "version": VERSION }));
        }
    };
    let path_dirs = std::env::var_os("PATH")
        .map(|path| std::env::split_paths(&path).collect::<Vec<_>>())
        .unwrap_or_default();
    let scan = path_scan(&path_dirs, &exe);
    let location = if scan.own_shadows_shims() {
        "on PATH"
    } else {
        "not directly on PATH"
    };
    let mut detail = format!("atc {VERSION}: {} ({location})", exe.display());
    if !scan.shims.is_empty() {
        detail.push_str(&format!(
            "; mise shim in PATH (selected version unverified): {}",
            scan.shims.join(", ")
        ));
    }
    if !scan.conflicts.is_empty() {
        detail.push_str(&format!(
            "; conflicting `atc` in PATH: {}",
            scan.conflicts.join(", ")
        ));
    }
    if !scan.uncertain.is_empty() {
        detail.push_str(&format!(
            "; unverified `atc` wrapper or shim in PATH: {}",
            scan.uncertain.join(", ")
        ));
    }
    let check =
        if scan.own_shadows_shims() && scan.conflicts.is_empty() && scan.uncertain.is_empty() {
            Check::ok("binary", detail)
        } else {
            Check::warn("binary", detail)
        };
    check.with_data(json!({
        "version": VERSION,
        "path": exe,
        "own_on_path": scan.own_shadows_shims(),
        "conflicts": scan.conflicts,
        "shims": scan.shims,
        "uncertain": scan.uncertain,
    }))
}

fn path_scan(path_dirs: &[PathBuf], exe: &Path) -> PathScan {
    let mise_binaries = path_dirs
        .iter()
        .filter_map(|dir| fs::canonicalize(dir.join(MISE)).ok())
        .filter(|path| native_executable(path))
        .collect::<HashSet<_>>();
    let mut shim_binaries = mise_binaries.clone();
    if cfg!(windows) {
        shim_binaries.extend(
            mise_binaries
                .iter()
                .filter_map(|mise| fs::canonicalize(mise.with_file_name("mise-shim.exe")).ok())
                .filter(|path| native_executable(path)),
        );
    }
    let configured_shims = std::env::var_os("MISE_SHIMS_DIR")
        .map(PathBuf::from)
        .into_iter()
        .chain(std::env::var_os("MISE_DATA_DIR").map(|path| PathBuf::from(path).join("shims")))
        .filter_map(|dir| fs::canonicalize(dir).ok())
        .collect::<HashSet<_>>();
    let own = fs::canonicalize(exe).ok();
    let mut scan = PathScan::default();
    let mut seen = HashSet::new();
    for (index, dir) in path_dirs.iter().enumerate() {
        let shim_dir = is_shim_dir(dir)
            || fs::canonicalize(dir)
                .is_ok_and(|d| configured_shims.contains(&d) || is_shim_dir(&d));
        for name in PATH_NAMES {
            let candidate = dir.join(name);
            if !seen.insert(candidate.clone()) || !is_executable(&candidate) {
                continue;
            }
            let resolved = fs::canonicalize(&candidate).ok();
            if candidate == exe || resolved.as_ref().is_some_and(|p| Some(p) == own.as_ref()) {
                scan.own_at.get_or_insert(index);
            } else if resolved.as_ref().is_some_and(|path| {
                shim_binaries.contains(path)
                    || (shim_dir
                        && (named_mise_target(path) && native_executable(path)
                            || shim_binaries.iter().any(|mise| files_match(path, mise))))
            }) {
                scan.shim_at.get_or_insert(index);
                scan.shims.push(candidate.display().to_string());
            } else if shim_dir || !native_executable(&candidate) {
                scan.uncertain.push(candidate.display().to_string());
            } else {
                scan.conflicts.push(candidate.display().to_string());
            }
        }
    }
    scan
}

fn named_mise_target(path: &Path) -> bool {
    path.file_name()
        .and_then(|name| name.to_str())
        .is_some_and(|name| {
            name.eq_ignore_ascii_case(MISE)
                || (cfg!(windows) && name.eq_ignore_ascii_case("mise-shim.exe"))
        })
}

fn is_shim_dir(dir: &Path) -> bool {
    dir.ends_with(Path::new("mise").join("shims"))
}

fn files_match(left: &Path, right: &Path) -> bool {
    const MAX_SHIM_BYTES: u64 = 128 * 1024 * 1024;
    fn compare(left: &Path, right: &Path) -> io::Result<bool> {
        let (mut left, mut right) = (File::open(left)?, File::open(right)?);
        let (left_meta, right_meta) = (left.metadata()?, right.metadata()?);
        let mut remaining = left_meta.len();
        if remaining > MAX_SHIM_BYTES || remaining != right_meta.len() {
            return Ok(false);
        }
        let (mut a, mut b) = ([0; 8192], [0; 8192]);
        while remaining > 0 {
            let n = usize::try_from(remaining.min(8192)).unwrap_or(8192);
            left.read_exact(&mut a[..n])?;
            right.read_exact(&mut b[..n])?;
            if a[..n] != b[..n] {
                return Ok(false);
            }
            remaining -= n as u64;
        }
        Ok(true)
    }
    compare(left, right).unwrap_or(false)
}

fn native_executable(path: &Path) -> bool {
    fn header(path: &Path) -> io::Result<bool> {
        let mut file = File::open(path)?;
        let mut magic = [0; 4];
        file.read_exact(&mut magic)?;
        if cfg!(windows) {
            if !magic.starts_with(b"MZ") {
                return Ok(false);
            }
            file.seek(SeekFrom::Start(0x3c))?;
            file.read_exact(&mut magic)?;
            file.seek(SeekFrom::Start(u64::from(u32::from_le_bytes(magic))))?;
            file.read_exact(&mut magic)?;
            Ok(magic == *b"PE\0\0")
        } else {
            Ok(matches!(
                u32::from_be_bytes(magic),
                0x7f45_4c46
                    | 0xfeed_face
                    | 0xcefa_edfe
                    | 0xfeed_facf
                    | 0xcffa_edfe
                    | 0xcafe_babe
                    | 0xbeba_feca
                    | 0xcafe_babf
                    | 0xbfba_feca
            ))
        }
    }
    is_executable(path) && header(path).unwrap_or(false)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn fixture(path: &Path, data: &[u8]) -> PathBuf {
        fs::create_dir_all(path.parent().expect("parent")).expect("directory");
        fs::write(path, data).expect("write");
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            fs::set_permissions(path, fs::Permissions::from_mode(0o755)).expect("chmod");
        }
        path.to_path_buf()
    }

    fn native(path: &Path, marker: u8) -> PathBuf {
        let mut data = [0; 69];
        if cfg!(windows) {
            data[..2].copy_from_slice(b"MZ");
            data[60] = 64;
            data[64..68].copy_from_slice(b"PE\0\0");
        } else {
            data[..4].copy_from_slice(b"\x7fELF");
        }
        data[68] = marker;
        fixture(path, &data)
    }

    #[test]
    fn path_scan_distinguishes_conflict_shim_and_opaque_wrapper() {
        let dir = tempfile::tempdir().expect("tempdir");
        let paths: Vec<_> = ["own", "old", "mise/bin", "mise/shims", "wrapper"]
            .map(|part| dir.path().join(part))
            .into();
        let own = native(&paths[0].join(ATC), 1);
        let old = native(&paths[1].join(ATC), 2);
        native(&paths[2].join(MISE), 3);
        let shim = native(&paths[3].join(ATC), 3);
        let wrapper = fixture(&paths[4].join(ATC), b"opaque");
        let scan = path_scan(&paths, &own);
        assert!(scan.own_at.is_some());
        assert_eq!(scan.conflicts, [old.display().to_string()]);
        assert_eq!(scan.shims, [shim.display().to_string()]);
        assert_eq!(scan.uncertain, [wrapper.display().to_string()]);
    }

    #[test]
    fn path_scan_does_not_assume_every_shim_dir_entry_is_mise() {
        let dir = tempfile::tempdir().expect("tempdir");
        let own = native(&dir.path().join("own").join(ATC), 1);
        let shims = dir.path().join("mise").join("shims");
        let unknown = native(&shims.join(ATC), 2);
        let scan = path_scan(&[shims], &own);
        assert!(scan.own_at.is_none());
        assert_eq!(scan.shims, Vec::<String>::new());
        assert_eq!(scan.conflicts, Vec::<String>::new());
        assert_eq!(scan.uncertain, [unknown.display().to_string()]);
    }

    #[cfg(windows)]
    #[test]
    fn path_scan_verifies_windows_exe_shim_but_not_cmd_wrapper() {
        let dir = tempfile::tempdir().expect("tempdir");
        let own = native(&dir.path().join("own").join(ATC), 1);
        let bin = dir.path().join("mise/bin");
        let shims = dir.path().join("mise/shims");
        native(&bin.join(MISE), 2);
        native(&bin.join("mise-shim.exe"), 3);
        let shim = native(&shims.join(ATC), 3);
        let wrapper = fixture(&shims.join("atc.cmd"), b"@echo off");
        let scan = path_scan(&[bin, shims], &own);
        assert!(scan.own_at.is_none());
        assert_eq!(scan.conflicts, Vec::<String>::new());
        assert_eq!(scan.shims, [shim.display().to_string()]);
        assert_eq!(scan.uncertain, [wrapper.display().to_string()]);
    }

    #[test]
    fn own_binary_must_precede_shims_to_shadow_them() {
        let dir = tempfile::tempdir().expect("tempdir");
        let own_dir = dir.path().join("own");
        let shim_dir = dir.path().join("mise").join("shims");
        let bin = dir.path().join("mise").join("bin");
        let own = native(&own_dir.join(ATC), 1);
        native(&bin.join(MISE), 2);
        let shim = native(&shim_dir.join(ATC), 2);

        // `bin` carries the `mise` binary the shims are compared
        // against; it holds no `atc` entry itself.
        let dirs = |first: &Path, second: &Path| {
            vec![first.to_path_buf(), second.to_path_buf(), bin.clone()]
        };

        // Shim dir first: `atc` resolves through mise, version
        // unverified — the running binary does not shadow it.
        let scan = path_scan(&dirs(&shim_dir, &own_dir), &own);
        assert!(scan.own_at.is_some());
        assert!(!scan.own_shadows_shims());
        assert_eq!(scan.shims, [shim.display().to_string()]);

        // Own dir first: the direct binary wins, shim is inert.
        let scan = path_scan(&dirs(&own_dir, &shim_dir), &own);
        assert!(scan.own_shadows_shims());
    }

    #[cfg(unix)]
    #[test]
    fn path_scan_follows_own_and_mise_symlinks() {
        let dir = tempfile::tempdir().expect("tempdir");
        let own = native(&dir.path().join("real").join(ATC), 1);
        let mise = native(&dir.path().join("real").join(MISE), 2);
        let alias = dir.path().join("alias");
        let shims = dir.path().join("mise/shims");
        fs::create_dir_all(&alias).expect("alias dir");
        fs::create_dir_all(&shims).expect("shim dir");
        std::os::unix::fs::symlink(&own, alias.join(ATC)).expect("own symlink");
        std::os::unix::fs::symlink(&mise, shims.join(ATC)).expect("shim symlink");
        let scan = path_scan(&[alias, shims.clone()], &own);
        assert!(scan.own_at.is_some());
        assert_eq!(scan.conflicts, Vec::<String>::new());
        assert_eq!(scan.shims, [shims.join(ATC).display().to_string()]);
        assert_eq!(scan.uncertain, Vec::<String>::new());
    }
}
