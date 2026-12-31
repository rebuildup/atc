//! Editor launch for the selected answer source (design doc §0.6).
//!
//! `$VISUAL` → `$EDITOR` → OS default opener (`open` on macOS,
//! `start` on Windows, `xdg-open` elsewhere). The child is spawned
//! detached and never waited on — the TUI keeps rendering and a
//! launch failure surfaces as a toast, never a crash. The alternate
//! screen is untouched: whatever the editor does to the terminal is
//! its own business.

use std::env;
use std::ffi::OsString;
use std::path::Path;
use std::process::Command;

use crate::error::{AppError, Result};

/// Opens `path` in the configured editor, detached.
///
/// # Errors
///
/// When the resolved program cannot be spawned.
pub fn open(path: &Path) -> Result<()> {
    let (program, args) = argv(env::var("VISUAL").ok(), env::var("EDITOR").ok(), path);
    Command::new(&program)
        .args(&args)
        .spawn()
        .map_err(|e| AppError::env(format!("cannot launch editor ({program}): {e}")))?;
    Ok(())
}

/// `(program, args)` for `path`: the first non-empty of `$VISUAL`,
/// `$EDITOR` (each may carry arguments, e.g. `code --wait`), else the
/// platform default opener. Split out so the selection logic is
/// unit-testable without touching the process table.
#[must_use]
pub fn argv(
    visual: Option<String>,
    editor: Option<String>,
    path: &Path,
) -> (String, Vec<OsString>) {
    for value in [visual, editor].into_iter().flatten() {
        let mut parts = value.split_whitespace();
        if let Some(program) = parts.next() {
            let mut args: Vec<OsString> = parts.map(OsString::from).collect();
            args.push(path.as_os_str().to_owned());
            return (program.to_owned(), args);
        }
    }
    platform_argv(path)
}

/// OS default opener when neither env var names an editor.
fn platform_argv(path: &Path) -> (String, Vec<OsString>) {
    if cfg!(target_os = "macos") {
        ("open".to_owned(), vec![path.as_os_str().to_owned()])
    } else if cfg!(windows) {
        // `start` treats its first quoted argument as a window title,
        // so the empty title must precede the path.
        (
            "cmd".to_owned(),
            vec![
                OsString::from("/C"),
                OsString::from("start"),
                OsString::from(""),
                path.as_os_str().to_owned(),
            ],
        )
    } else {
        ("xdg-open".to_owned(), vec![path.as_os_str().to_owned()])
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn visual_wins_over_editor_and_keeps_its_args() {
        let path = Path::new("/ws/abc351/src/a.py");
        let (program, args) = argv(Some("code --wait".to_owned()), Some("vim".to_owned()), path);
        assert_eq!(program, "code");
        assert_eq!(
            args,
            vec![
                OsString::from("--wait"),
                OsString::from("/ws/abc351/src/a.py")
            ]
        );
    }

    #[test]
    fn editor_used_when_visual_unset_or_blank() {
        let path = Path::new("a.rs");
        let (program, args) = argv(None, Some("nvim -u NONE".to_owned()), path);
        assert_eq!(program, "nvim");
        assert_eq!(args.last(), Some(&OsString::from("a.rs")));

        let (program, _) = argv(Some("   ".to_owned()), Some("vim".to_owned()), path);
        assert_eq!(program, "vim");
    }

    #[test]
    fn platform_fallback_names_the_os_opener() {
        let path = Path::new("/tmp/x.py");
        let (program, args) = argv(None, None, path);
        if cfg!(target_os = "macos") {
            assert_eq!(program, "open");
        } else if cfg!(windows) {
            assert_eq!(program, "cmd");
            assert!(args.iter().any(|a| a == "start"));
        } else {
            assert_eq!(program, "xdg-open");
        }
        assert_eq!(args.last(), Some(&path.as_os_str().to_owned()));
    }
}
