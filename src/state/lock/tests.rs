use std::time::SystemTime;

use super::*;
use crate::state::WorkspaceRoot;

fn temp_root() -> (tempfile::TempDir, WorkspaceRoot) {
    let dir = tempfile::tempdir().expect("tempdir");
    let root = dir.path().to_path_buf();
    let atc_dir = root.join(".atc");
    fs::create_dir_all(&atc_dir).expect("mkdir .atc");
    (dir, WorkspaceRoot { root, atc_dir })
}

#[test]
fn lock_released_on_drop() {
    let (_dir, root) = temp_root();
    let lock = lock_state_within(&root, WAIT_LIMIT).expect("acquire");
    let path = root.atc_dir.join("workspace.lock");
    assert!(path.exists());
    drop(lock);
    // The lockfile persists by design; the OS lock is what was
    // released, so a fresh acquire succeeds immediately.
    lock_state_within(&root, Duration::from_millis(500)).expect("reacquire");
}

#[test]
fn stale_lockfile_without_holder_is_reacquirable() {
    let (_dir, root) = temp_root();
    let path = root.atc_dir.join("workspace.lock");
    // A leftover lockfile from a dead process holds no OS lock.
    fs::write(&path, "old").expect("write lock");
    let old = SystemTime::now() - Duration::from_secs(3600);
    fs::File::options()
        .write(true)
        .open(&path)
        .expect("open")
        .set_modified(old)
        .expect("set mtime");
    lock_state_within(&root, Duration::from_millis(500)).expect("reclaim");
}

#[test]
fn contended_lock_times_out_while_holder_lives() {
    // A live holder — including one merely paused — keeps
    // exclusivity; waiters fail after the bound instead of
    // stealing the lock.
    let (_dir, root) = temp_root();
    let _held = lock_state_within(&root, WAIT_LIMIT).expect("acquire");
    let err =
        lock_state_within(&root, Duration::from_millis(200)).expect_err("contended lock must fail");
    assert!(err.to_string().contains("workspace state"));
}

#[test]
fn multiple_waiters_serialize() {
    let (_dir, root) = temp_root();
    let root = std::sync::Arc::new(root);
    let held = lock_state_within(&root, WAIT_LIMIT).expect("acquire");
    let mut handles = Vec::new();
    for _ in 0..2 {
        let root = std::sync::Arc::clone(&root);
        handles.push(std::thread::spawn(move || {
            lock_state_within(&root, Duration::from_secs(10)).is_ok()
        }));
    }
    // Let the waiters park, then release: both must acquire in
    // turn rather than failing or sharing the lock.
    std::thread::sleep(Duration::from_millis(200));
    drop(held);
    for handle in handles {
        assert!(handle.join().expect("join"), "waiter must acquire");
    }
}

#[test]
fn submit_lock_serializes_same_variant_only() {
    // The (contest, task, runtime) triple is the exclusion unit
    // (design doc §0.4): a second submit for the SAME variant
    // waits, while a different task, contest, or variant of the
    // same task proceeds independently (#768).
    use crate::workspace::runtime::Runtime;
    let (_dir, root) = temp_root();
    let held = lock_submit_within(&root, "abc351", "abc351_a", Runtime::Rust, WAIT_LIMIT)
        .expect("acquire same-variant lock");
    assert!(
        lock_submit_within(
            &root,
            "abc351",
            "abc351_a",
            Runtime::Rust,
            Duration::from_millis(200)
        )
        .is_err(),
        "same-variant submit must contend"
    );
    lock_submit_within(&root, "abc351", "abc351_a", Runtime::Python, WAIT_LIMIT)
        .expect("different variant must not contend");
    lock_submit_within(&root, "abc351", "abc351_b", Runtime::Rust, WAIT_LIMIT)
        .expect("different task must not contend");
    lock_submit_within(&root, "abc352", "abc351_a", Runtime::Rust, WAIT_LIMIT)
        .expect("different contest must not contend");
    drop(held);
    lock_submit_within(&root, "abc351", "abc351_a", Runtime::Rust, WAIT_LIMIT)
        .expect("reacquire after release");
}

#[test]
fn submit_lock_name_sanitizes_unsafe_characters() {
    use crate::workspace::runtime::Runtime;
    assert_eq!(
        submit_lock_name("abc351", "abc351_a", Runtime::Rust),
        "abc351-abc351_a-rust.lock"
    );
    assert_eq!(
        submit_lock_name("a/b", "../x", Runtime::Pypy),
        "a_b-___x-pypy.lock"
    );
}

/// Upgrade fixture (#768): a workspace initialized before
/// `submit/` entered the `.atc/.gitignore` template. The submit
/// lock must append the missing entry without disturbing
/// existing or custom lines, and the runtime lockfile must be
/// ignored by git.
#[test]
fn submit_lock_covers_pre_rc2_workspace_gitignore() {
    let dir = tempfile::tempdir().expect("tempdir");
    let root = dir.path().to_path_buf();
    let atc_dir = root.join(".atc");
    fs::create_dir_all(&atc_dir).expect("mkdir .atc");
    let legacy =
        "credentials/\nbridge.json\nactivities/\nresults/\ncache/\nworkspace.lock\ncustom.ignore\n";
    fs::write(atc_dir.join(".gitignore"), legacy).expect("write gitignore");
    let project = WorkspaceRoot {
        root: root.clone(),
        atc_dir,
    };
    let _lock = lock_submit_within(
        &project,
        "abc351",
        "abc351_a",
        crate::workspace::runtime::Runtime::Rust,
        WAIT_LIMIT,
    )
    .expect("acquire");
    let updated = fs::read_to_string(project.atc_dir.join(".gitignore")).expect("read");
    assert!(updated.starts_with(legacy), "existing entries preserved");
    assert!(updated.lines().any(|l| l.trim() == "submit/"));
    git_check_ignore(&root, ".atc/submit/abc351-abc351_a-rust.lock");
}

#[test]
fn submit_lock_restores_missing_gitignore() {
    let (_dir, root) = temp_root();
    let _lock = lock_submit_within(
        &root,
        "abc351",
        "abc351_a",
        crate::workspace::runtime::Runtime::Rust,
        WAIT_LIMIT,
    )
    .expect("acquire");
    let text = fs::read_to_string(root.atc_dir.join(".gitignore")).expect("read");
    assert_eq!(text, crate::workspace::ATC_GITIGNORE);
}

#[test]
fn submit_lock_leaves_covered_gitignore_untouched() {
    let (_dir, root) = temp_root();
    let custom = "# my notes\nsubmit\ncustom.ignore\n";
    fs::write(root.atc_dir.join(".gitignore"), custom).expect("write");
    let _lock = lock_submit_within(
        &root,
        "abc351",
        "abc351_a",
        crate::workspace::runtime::Runtime::Rust,
        WAIT_LIMIT,
    )
    .expect("acquire");
    let text = fs::read_to_string(root.atc_dir.join(".gitignore")).expect("read");
    assert_eq!(text, custom);
}

#[test]
fn gitignore_coverage_recognizes_common_spellings() {
    for covered in [
        "submit/\n",
        "submit\n",
        "/submit/\n",
        "submit/*\n",
        "submit*\n",
    ] {
        assert!(gitignore_covers_submit(covered), "{covered:?}");
    }
    for uncovered in [
        "",
        "credentials/\n",
        "# submit/\n",
        "!submit/\n",
        "submission/\n",
        "submissions/\n",
    ] {
        assert!(!gitignore_covers_submit(uncovered), "{uncovered:?}");
    }
}

/// Asserts git ignores `path` inside `root` (a fresh repo).
fn git_check_ignore(root: &Path, path: &str) {
    let status = std::process::Command::new("git")
        .args(["init", "-q"])
        .current_dir(root)
        .status()
        .expect("git init");
    assert!(status.success());
    let out = std::process::Command::new("git")
        .args(["check-ignore", path])
        .current_dir(root)
        .output()
        .expect("git check-ignore");
    assert!(
        out.status.success(),
        "git check-ignore {path} failed: {}",
        String::from_utf8_lossy(&out.stderr)
    );
}

/// Child-process half of [`lock_survives_abnormal_holder_exit`]:
/// acquire the lock named by `ATC_LOCK_CHILD_PATH`, signal
/// readiness, then sleep until killed.
#[test]
fn lock_child_holder() {
    let Ok(path) = std::env::var("ATC_LOCK_CHILD_PATH") else {
        return;
    };
    let file = OpenOptions::new()
        .read(true)
        .write(true)
        .create(true)
        .truncate(false)
        .open(&path)
        .expect("open lock");
    fs4::FileExt::lock(&file).expect("lock");
    std::fs::write(format!("{path}.ready"), "").expect("ready");
    std::thread::sleep(Duration::from_secs(300));
}

#[test]
fn lock_survives_abnormal_holder_exit() {
    let exe = std::env::current_exe().expect("test exe");
    let (_dir, root) = temp_root();
    let lock_path = root.atc_dir.join("workspace.lock");
    let mut child = std::process::Command::new(exe)
        .args([
            "state::lock::tests::lock_child_holder",
            "--exact",
            "--nocapture",
        ])
        .env("ATC_LOCK_CHILD_PATH", &lock_path)
        .spawn()
        .expect("spawn child");
    // Wait for the child to report it holds the lock.
    let ready = std::path::PathBuf::from(format!("{}.ready", lock_path.display()));
    let deadline = Instant::now() + Duration::from_secs(15);
    while !ready.exists() {
        assert!(Instant::now() < deadline, "child never locked");
        std::thread::sleep(Duration::from_millis(20));
    }
    child.kill().expect("kill child");
    child.wait().expect("reap child");
    // The kernel released the dead holder's lock: acquire must
    // succeed promptly even though the lockfile still exists.
    lock_state_within(&root, Duration::from_secs(5)).expect("acquire after death");
    let _ = std::fs::remove_file(&ready);
}
