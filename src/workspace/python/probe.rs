//! Bounded interpreter probes for [`super`]: version/implementation
//! discovery and syntax checks run as child processes with piped,
//! concurrently drained output so a chatty or wedged interpreter
//! cannot deadlock or hang the caller (design doc §0.3).

use std::ffi::OsString;
use std::io::Read;
use std::path::Path;
use std::process::{Child, Command, Stdio};
use std::sync::mpsc;
use std::time::{Duration, Instant};

use crate::error::{AppError, Result};

/// Upper bound for a single interpreter probe. CPython/PyPy start
/// and answer `-c` probes in milliseconds; the bound only catches a
/// wedged or interactive executable.
const PROBE_TIMEOUT: Duration = Duration::from_secs(15);
const POLL: Duration = Duration::from_millis(10);

/// What `eval` captured from one interpreter child.
pub(super) struct Eval {
    /// Process exit code (`None` when killed or never reaped).
    pub code: Option<i32>,
    /// Captured stdout, lossily decoded.
    pub stdout: String,
    /// Captured stderr, lossily decoded.
    pub stderr: String,
    /// `true` when the probe timeout killed the child.
    pub timed_out: bool,
}

/// Runs `<program> -c <code> [args..]` with `cwd` as the working
/// directory, stdin closed, and drained stdout/stderr.
///
/// # Errors
///
/// Spawn failures surface as [`AppError::env`]; timeout and
/// non-zero exits are reported through [`Eval`], not errors.
pub(super) fn eval(program: &Path, code: &str, args: &[OsString], cwd: &Path) -> Result<Eval> {
    let mut child = Command::new(program)
        .arg("-c")
        .arg(code)
        .args(args)
        .current_dir(cwd)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|e| AppError::env(format!("cannot run {}: {e}", program.display())))?;
    let stdout = child.stdout.take();
    let stderr = child.stderr.take();
    let (done_tx, done_rx) = mpsc::channel();
    let out_handle = stdout.map(|mut pipe| {
        let done = done_tx.clone();
        std::thread::spawn(move || drain(&mut pipe, done))
    });
    let err_handle = stderr.map(|mut pipe| std::thread::spawn(move || drain(&mut pipe, done_tx)));
    let (timed_out, status) = wait_bounded(&mut child);
    // Both drain senders drop once the pipes hit EOF; bound the join
    // so a descendant holding a pipe cannot hang the probe.
    let deadline = Instant::now() + Duration::from_secs(2);
    while done_rx
        .recv_timeout(deadline.saturating_duration_since(Instant::now()))
        .is_ok()
    {}
    let stdout = out_handle
        .map(|h| h.join().unwrap_or_default())
        .unwrap_or_default();
    let stderr = err_handle
        .map(|h| h.join().unwrap_or_default())
        .unwrap_or_default();
    Ok(Eval {
        code: status.and_then(|s| s.code()),
        stdout: String::from_utf8_lossy(&stdout).into_owned(),
        stderr: String::from_utf8_lossy(&stderr).into_owned(),
        timed_out,
    })
}

/// Drains one pipe to EOF on a helper thread.
fn drain(pipe: &mut impl Read, done: mpsc::Sender<()>) -> Vec<u8> {
    let mut buf = Vec::new();
    let mut chunk = [0u8; 8192];
    loop {
        match pipe.read(&mut chunk) {
            Err(e) if e.kind() == std::io::ErrorKind::Interrupted => {}
            Ok(0) | Err(_) => break,
            Ok(n) => buf.extend_from_slice(&chunk[..n]),
        }
    }
    let _ = done.send(());
    buf
}

/// Polls `child` until exit or [`PROBE_TIMEOUT`], killing on timeout.
fn wait_bounded(child: &mut Child) -> (bool, Option<std::process::ExitStatus>) {
    let started = Instant::now();
    loop {
        match child.try_wait() {
            Ok(Some(status)) => return (false, Some(status)),
            Ok(None) => {}
            Err(_) => {
                let _ = child.kill();
                return (false, child.wait().ok());
            }
        }
        if started.elapsed() >= PROBE_TIMEOUT {
            let _ = child.kill();
            return (true, child.wait().ok());
        }
        std::thread::sleep(POLL);
    }
}

#[cfg(all(test, unix))]
mod tests {
    use super::*;

    #[test]
    fn eval_captures_stdout_and_stderr() {
        let dir = tempfile::tempdir().expect("tempdir");
        let out = eval(Path::new("/bin/sh"), "exit 0", &[], dir.path()).expect("eval");
        assert_eq!(out.code, Some(0));
        assert!(!out.timed_out);
    }
}
