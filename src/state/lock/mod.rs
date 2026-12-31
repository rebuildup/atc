//! Inter-process lock for contest-project mutations / `credentials/session.json`
//! read-modify-write sections.
//!
//! `atc join`/`atc get` rewrite contest packages (manifests, problem
//! directories) — a sequence another `atc` process can interleave
//! with. The same applies to every `session.json` mutation.
//!
//! The lock is an OS-level advisory lock (`flock(2)` on Unix,
//! `LockFileEx` on Windows via `fs4`) on a persistent lockfile
//! (`.atc/workspace.lock`, `.atc/credentials/session.lock`). The kernel
//! holds it for the owning file descriptor: it survives holder
//! pauses and elapsed time, is released automatically on process
//! death (even `SIGKILL`), and cannot be stolen by stale-file
//! reclamation. The lockfile itself is never deleted — removing it
//! would let a second acquirer lock a different inode.
//!
//! Holders keep the lock only for fast file sections (no network
//! I/O), so the wait bound is generous; contention fails after
//! [`WAIT_LIMIT`] instead of queueing forever.

use std::fs::{self, OpenOptions};
use std::path::Path;
use std::thread::sleep;
use std::time::{Duration, Instant};

use crate::error::{AppError, Result, io};
use crate::state::WorkspaceRoot;

/// Total time to wait for a contended lock before failing.
const WAIT_LIMIT: Duration = Duration::from_secs(60);
/// Pause between acquire attempts.
const RETRY: Duration = Duration::from_millis(50);
/// Total time to wait for a contended submit lock. Unlike the
/// state/credential locks, the guarded section spans network I/O
/// (baseline fetch, POST, id discovery), so the bound is larger.
const SUBMIT_WAIT_LIMIT: Duration = Duration::from_secs(180);

/// Held OS lock; closing the file on drop releases it for other
/// threads and processes.
#[derive(Debug)]
pub(crate) struct FileLock {
    // Held only for its lock: dropping the file closes the
    // descriptor and releases the OS lock.
    #[allow(dead_code)]
    file: fs::File,
}

/// Lock guarding `workspace state` read-modify-write sections.
pub(crate) type StateLock = FileLock;

/// Lock guarding `credentials/session.json` read-modify-write
/// sections.
pub(crate) type CredentialsLock = FileLock;

/// Acquires the workspace lock, waiting up to [`WAIT_LIMIT`] for
/// a live holder.
///
/// # Errors
///
/// I/O failures, or [`AppError::env`] when the lock stays contended.
pub(crate) fn lock_state(root: &WorkspaceRoot) -> Result<StateLock> {
    let path = root.atc_dir.join("workspace.lock");
    root.check_state_path(&path)?;
    acquire_file_lock(
        &path,
        WAIT_LIMIT,
        "another atc command is updating workspace state; retry shortly",
    )
}

/// Acquires the credentials lock (`credentials/session.lock`),
/// serializing every `session.json` mutation across threads and
/// processes. Hold it only for file operations — never across network
/// I/O.
///
/// # Errors
///
/// I/O failures, or [`AppError::env`] when the lock stays contended.
pub(crate) fn lock_credentials(root: &WorkspaceRoot) -> Result<CredentialsLock> {
    let dir = root.credentials_dir();
    root.check_state_path(&dir.join("session.lock"))?;
    fs::create_dir_all(&dir).map_err(|e| io(&dir, e))?;
    acquire_file_lock(
        &dir.join("session.lock"),
        WAIT_LIMIT,
        "another atc command is updating credentials; retry shortly",
    )
}

/// Lock serializing the `submissions/me` baseline → POST →
/// submission-id discovery section for one `(contest, task, runtime)`
/// variant across CLI/TUI processes and threads (#768, design doc
/// §0.4). Without it a second same-variant submit can interleave
/// between the baseline snapshot and the POST, making the new row
/// unprovable; different variants of the same task never block each
/// other.
///
/// Unlike [`lock_state`]/[`lock_credentials`] this lock
/// intentionally spans network I/O — that span IS the critical
/// section. It is per variant, so submits for other tasks/variants
/// and all non-submit operations proceed normally. Browser submits on
/// the same account/task are outside its reach.
///
/// # Errors
///
/// I/O failures, or [`AppError::env`] when the lock stays contended.
pub(crate) fn lock_submit(
    root: &WorkspaceRoot,
    contest: &str,
    task: &str,
    runtime: crate::workspace::runtime::Runtime,
) -> Result<FileLock> {
    submit_lock(root, contest, task, runtime, SUBMIT_WAIT_LIMIT)
}

/// [`lock_submit`] with an explicit wait bound (tests use short
/// ones).
#[cfg(test)]
fn lock_submit_within(
    root: &WorkspaceRoot,
    contest: &str,
    task: &str,
    runtime: crate::workspace::runtime::Runtime,
    wait_limit: Duration,
) -> Result<FileLock> {
    submit_lock(root, contest, task, runtime, wait_limit)
}

fn submit_lock(
    root: &WorkspaceRoot,
    contest: &str,
    task: &str,
    runtime: crate::workspace::runtime::Runtime,
    wait_limit: Duration,
) -> Result<FileLock> {
    let dir = root.atc_dir.join("submit");
    let lock_path = dir.join(submit_lock_name(contest, task, runtime));
    root.check_state_path(&lock_path)?;
    fs::create_dir_all(&dir).map_err(|e| io(&dir, e))?;
    ensure_submit_ignored(root)?;
    acquire_file_lock(
        &lock_path,
        wait_limit,
        &format!(
            "another atc submit for {contest}/{task}@{} is in progress; retry shortly",
            runtime.as_str()
        ),
    )
}

/// Keeps `.atc/submit/` out of `git status` for workspaces created
/// before `submit/` entered the init template (#768). Existing
/// `.atc/.gitignore` lines — including custom entries — are
/// preserved; only a missing `submit/` pattern is appended. When
/// the file itself is absent the canonical runtime ignore set is
/// restored. Already-covered files are left untouched.
fn ensure_submit_ignored(root: &WorkspaceRoot) -> Result<()> {
    let atc_dir = &root.atc_dir;
    let path = atc_dir.join(".gitignore");
    root.check_state_path(&path)?;
    let existing = match fs::read_to_string(&path) {
        Ok(text) => text,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => String::new(),
        Err(e) => return Err(io(&path, e)),
    };
    if gitignore_covers_submit(&existing) {
        return Ok(());
    }
    let mut text = existing;
    if text.is_empty() {
        // Canonical set already includes `submit/`.
        text.push_str(crate::workspace::ATC_GITIGNORE);
    } else {
        if !text.ends_with('\n') {
            text.push('\n');
        }
        text.push_str("submit/\n");
    }
    fs::write(&path, text).map_err(|e| io(&path, e))
}

/// Whether `.atc/.gitignore` already ignores the `submit/` runtime
/// directory. Recognizes the common pattern spellings (`submit`,
/// `submit/`, `/submit/`, `submit/*`, `submit*`); anything else is
/// treated as uncovered and gets the explicit entry appended.
fn gitignore_covers_submit(text: &str) -> bool {
    text.lines().any(|line| {
        let line = line.trim();
        if line.is_empty() || line.starts_with('#') || line.starts_with('!') {
            return false;
        }
        let pattern = line.trim_start_matches('/');
        pattern
            .strip_prefix("submit")
            .is_some_and(|rest| rest.is_empty() || rest.starts_with('/') || rest.starts_with('*'))
    })
}

/// Lockfile name for a `(contest, task)` pair; non-filename-safe
/// characters are folded so a tampered `problem.json` cannot escape
/// `.atc/submit/`.
fn submit_lock_name(
    contest: &str,
    task: &str,
    runtime: crate::workspace::runtime::Runtime,
) -> String {
    let clean = |value: &str| {
        value
            .chars()
            .map(|c| {
                if c.is_ascii_alphanumeric() || c == '_' || c == '-' {
                    c
                } else {
                    '_'
                }
            })
            .collect::<String>()
    };
    format!(
        "{}-{}-{}.lock",
        clean(contest),
        clean(task),
        runtime.as_str()
    )
}

/// [`lock_state`] with an explicit wait bound (tests use short ones).
#[cfg(test)]
fn lock_state_within(root: &WorkspaceRoot, wait_limit: Duration) -> Result<StateLock> {
    acquire_file_lock(
        &root.atc_dir.join("workspace.lock"),
        wait_limit,
        "another atc command is updating workspace state; retry shortly",
    )
}

/// Opens `path` (creating it when missing) and takes its exclusive
/// OS lock, retrying until `wait_limit` of contention elapses.
/// Shared primitive for callers outside this module (e.g. the
/// bridge-start election lock in `bridge::ensure`).
pub(crate) fn acquire_file_lock(path: &Path, wait_limit: Duration, busy: &str) -> Result<FileLock> {
    let deadline = Instant::now() + wait_limit;
    loop {
        let file = OpenOptions::new()
            .read(true)
            .write(true)
            .create(true)
            .truncate(false)
            .open(path)
            .map_err(|e| io(path, e))?;
        // `fs4` explicitly: `std::fs::File::try_lock` exists on newer
        // toolchains but the package MSRV is older.
        match fs4::FileExt::try_lock(&file) {
            Ok(()) => return Ok(FileLock { file }),
            Err(fs4::TryLockError::WouldBlock) => {}
            Err(fs4::TryLockError::Error(e)) => return Err(io(path, e)),
        }
        if Instant::now() >= deadline {
            return Err(AppError::env(busy.to_owned()));
        }
        sleep(RETRY);
    }
}

#[cfg(test)]
mod tests;
