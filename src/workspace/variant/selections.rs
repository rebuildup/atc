//! `.atc/selections.json`: the per-problem selected answer variant
//! (design doc §0.1, §5.4).
//!
//! The file maps `"contest/task"` identity keys to a runtime string
//! (`rust` / `python` / `pypy`). It is *local* state — never shared
//! through `config.json` — and it is only a preference: variant
//! resolution re-validates every entry against the sources actually
//! on disk, so an uninterpretable value or a key naming a problem
//! that no longer exists is simply treated as unset. Reads are
//! therefore tolerant by contract; writes are atomic, preserve
//! every entry they cannot interpret, and run under the workspace
//! lock so concurrent CLI/TUI selections for *different* problems
//! cannot lose each other's updates.

use std::collections::BTreeMap;
use std::fs;

use serde_json::{Map, Value};

use crate::error::{AppError, Result};
use crate::state::{WorkspaceRoot, atomic_write};
use crate::workspace::is_safe_component;
use crate::workspace::runtime::Runtime;

/// Loads every interpretable `"contest/task" -> runtime` entry.
///
/// A missing file, malformed JSON, a non-object document, non-string
/// values, and unknown runtime spellings all degrade to "unset" —
/// selections are never a safety boundary (the submit plan's own
/// verification guards the real path, design doc §0.1).
#[must_use]
pub fn load(root: &WorkspaceRoot) -> BTreeMap<String, Runtime> {
    let Ok(text) = fs::read_to_string(root.selections_file()) else {
        return BTreeMap::new();
    };
    let Ok(Value::Object(map)) = serde_json::from_str::<Value>(&text) else {
        return BTreeMap::new();
    };
    map.iter()
        .filter_map(|(key, value)| {
            let runtime = value.as_str().and_then(|s| Runtime::parse(s).ok())?;
            Some((key.clone(), runtime))
        })
        .collect()
}

/// The recorded runtime for `key` (`contest/task`), when present and
/// interpretable.
#[must_use]
pub fn get(root: &WorkspaceRoot, key: &str) -> Option<Runtime> {
    load(root).remove(key)
}

/// Records `runtime` as the selected variant of `key`, preserving
/// every other entry — including ones this build cannot interpret —
/// and writing atomically. The read-modify-write runs under the
/// workspace lock ([`crate::state::lock_state`]) so concurrent
/// CLI/TUI selections serialize instead of lost-updating. Also
/// keeps `.atc/.gitignore` covering the file for workspaces
/// initialized before the entry existed.
///
/// # Errors
///
/// Lock, unsafe `key` component, I/O or serialization failures.
pub fn set(root: &WorkspaceRoot, key: &str, runtime: Runtime) -> Result<()> {
    let _lock = crate::state::lock_state(root)?;
    set_locked(root, key, runtime)
}

/// [`set`] for callers already holding the workspace lock — the
/// join commit persists a fetched variant inside its own locked
/// section (design doc §0.1, §0.2).
///
/// # Errors
///
/// Unsafe `key` components, I/O or serialization failures.
pub(crate) fn set_locked(root: &WorkspaceRoot, key: &str, runtime: Runtime) -> Result<()> {
    let (contest, task) = key
        .split_once('/')
        .ok_or_else(|| AppError::usage(format!("selection key `{key}` is not `contest/task`")))?;
    if !is_safe_component(contest) || !is_safe_component(task) {
        return Err(AppError::usage(format!(
            "selection key `{key}` is not `contest/task` with safe components"
        )));
    }
    let path = root.selections_file();
    root.check_state_path(&path)?;
    // Tolerant load of the raw document: uninterpretable entries are
    // carried through verbatim rather than dropped.
    let mut map = match fs::read_to_string(&path) {
        Ok(text) => match serde_json::from_str::<Value>(&text) {
            Ok(Value::Object(map)) => map,
            _ => Map::new(),
        },
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Map::new(),
        Err(e) => return Err(crate::error::io(&path, e)),
    };
    map.insert(key.to_owned(), Value::String(runtime.as_str().to_owned()));
    // Deterministic key order keeps the file diff-friendly.
    let sorted: Map<String, Value> = map
        .into_iter()
        .collect::<BTreeMap<_, _>>()
        .into_iter()
        .collect();
    let bytes = serde_json::to_vec_pretty(&Value::Object(sorted))
        .map_err(|e| AppError::env(format!("cannot serialize {}: {e}", path.display())))?;
    atomic_write(&path, &bytes, false)?;
    ensure_gitignored(root)?;
    Ok(())
}

/// Appends `selections.json` to `.atc/.gitignore` when the file
/// exists but does not cover it yet (roots initialized before the
/// entry was added); a missing `.gitignore` is restored to the
/// canonical runtime set. Mirrors the `submit/` upgrade path.
fn ensure_gitignored(root: &WorkspaceRoot) -> Result<()> {
    let path = root.atc_dir().join(".gitignore");
    root.check_state_path(&path)?;
    let existing = match fs::read_to_string(&path) {
        Ok(text) => text,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => String::new(),
        Err(e) => return Err(crate::error::io(&path, e)),
    };
    if gitignore_covers(&existing, "selections.json") {
        return Ok(());
    }
    let mut text = existing;
    if text.is_empty() {
        text.push_str(crate::workspace::ATC_GITIGNORE);
    } else {
        if !text.ends_with('\n') {
            text.push('\n');
        }
        text.push_str("selections.json\n");
    }
    fs::write(&path, text).map_err(|e| crate::error::io(&path, e))
}

/// Whether `.atc/.gitignore` already ignores `name`.
fn gitignore_covers(text: &str, name: &str) -> bool {
    text.lines().any(|line| {
        let line = line.trim();
        if line.is_empty() || line.starts_with('#') || line.starts_with('!') {
            return false;
        }
        let pattern = line.trim_start_matches('/');
        pattern
            .strip_prefix(name)
            .is_some_and(|rest| rest.is_empty() || rest.starts_with('/') || rest.starts_with('*'))
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::state::WorkspaceRoot;

    fn temp_root() -> (tempfile::TempDir, WorkspaceRoot) {
        let dir = tempfile::tempdir().expect("tempdir");
        let atc_dir = dir.path().join(".atc");
        fs::create_dir_all(&atc_dir).expect("mkdir .atc");
        let root = WorkspaceRoot {
            root: dir.path().to_path_buf(),
            atc_dir,
        };
        (dir, root)
    }

    #[test]
    fn roundtrip_and_preserve() {
        let (_dir, root) = temp_root();
        assert_eq!(get(&root, "abc351/a"), None);
        set(&root, "abc351/a", Runtime::Pypy).expect("set pypy");
        set(&root, "abc350/a", Runtime::Rust).expect("set rust");
        // A hand-edited uninterpretable entry survives a later write.
        let path = root.selections_file();
        let mut doc: serde_json::Value =
            serde_json::from_str(&fs::read_to_string(&path).expect("read")).expect("json");
        doc["abc349/a"] = Value::String("fortran".to_owned());
        doc["abc348/a"] = Value::from(42);
        fs::write(&path, serde_json::to_string_pretty(&doc).expect("json")).expect("write");

        set(&root, "abc351/a", Runtime::Python).expect("update");
        assert_eq!(get(&root, "abc351/a"), Some(Runtime::Python));
        assert_eq!(get(&root, "abc350/a"), Some(Runtime::Rust));
        assert_eq!(get(&root, "abc349/a"), None, "unparseable value is unset");
        assert_eq!(get(&root, "abc348/a"), None, "non-string value is unset");
        let text = fs::read_to_string(&path).expect("read");
        assert!(text.contains("fortran"), "raw entry preserved: {text}");
        assert!(text.contains("42"), "raw entry preserved: {text}");
    }

    #[test]
    fn tolerant_reads() {
        let (_dir, root) = temp_root();
        for text in [
            "{not json",
            "[1,2]",
            r#"{"abc351/a":"java"}"#,
            r#"{"abc351/a":3}"#,
        ] {
            fs::write(root.selections_file(), text).expect("write");
            assert!(load(&root).is_empty(), "{text} must read as empty");
        }
    }

    #[test]
    fn unsafe_keys_and_missing_separator_are_refused() {
        let (_dir, root) = temp_root();
        for key in ["a", "a/b/c", "../x", "a b/c", ""] {
            assert!(set(&root, key, Runtime::Rust).is_err(), "{key}");
        }
        assert!(!root.selections_file().exists());
    }

    /// Concurrent `set` calls for *different* problems (CLI test /
    /// TUI picker interleavings) serialize on the workspace lock:
    /// every entry survives, none is lost-updated away.
    #[test]
    fn concurrent_sets_preserve_every_problem() {
        let (_dir, root) = temp_root();
        let writers = 6;
        let per_writer = 15;
        let mut handles = Vec::new();
        for w in 0..writers {
            let root = WorkspaceRoot {
                root: root.root.clone(),
                atc_dir: root.atc_dir.clone(),
            };
            handles.push(std::thread::spawn(move || {
                for j in 0..per_writer {
                    let key = format!("abc{w:03}/task_{j}");
                    set(&root, &key, Runtime::Python).expect("set");
                }
            }));
        }
        for handle in handles {
            handle.join().expect("writer thread");
        }
        let loaded = load(&root);
        assert_eq!(loaded.len(), writers * per_writer);
        for w in 0..writers {
            for j in 0..per_writer {
                let key = format!("abc{w:03}/task_{j}");
                assert_eq!(loaded.get(&key), Some(&Runtime::Python), "{key}");
            }
        }
    }

    #[test]
    fn gitignore_covers_selections() {
        let (_dir, root) = temp_root();
        fs::write(
            root.atc_dir().join(".gitignore"),
            "credentials/\ncustom.ignore\n",
        )
        .expect("gitignore");
        set(&root, "abc351/a", Runtime::Rust).expect("set");
        let text = fs::read_to_string(root.atc_dir().join(".gitignore")).expect("read");
        assert!(text.contains("selections.json"), "{text}");
        assert!(text.contains("custom.ignore"), "{text}");
        // Second write is a no-op for the ignore file.
        let before = fs::read_to_string(root.atc_dir().join(".gitignore")).expect("read");
        set(&root, "abc351/a", Runtime::Python).expect("set again");
        assert_eq!(
            fs::read_to_string(root.atc_dir().join(".gitignore")).expect("read"),
            before
        );
    }
}
