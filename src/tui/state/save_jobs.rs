//! Schedule Cargo work only after an explicit opt-in in this TUI session.
//!
//! Due entries are keyed `"contest/task@<runtime>"` — one per variant
//! source file — so a `.py` save builds/tests the Python variant and
//! a `.rs` save the Rust one (design doc §0.6). The pinned runtime
//! travels on the job and stays ephemeral: it never rewrites
//! `selections.json`.

use std::collections::BTreeMap;
use std::time::{Duration, Instant, SystemTime};

use crate::activity::{activity_live, now_ms};
use crate::tui::worker::Job;
use crate::workspace::ProblemRef;
use crate::workspace::runtime::Runtime;

use super::AppState;

const DEBOUNCE: Duration = Duration::from_millis(400);

#[derive(Default)]
pub(crate) struct SaveJobs {
    allowed: bool,
    due: BTreeMap<String, Instant>,
    running: usize,
}

impl SaveJobs {
    pub(crate) fn allowed(&self) -> bool {
        self.allowed
    }

    pub(crate) fn toggle(&mut self) {
        self.allowed = !self.allowed;
        self.due.clear();
    }

    pub(super) fn observe(
        &mut self,
        previous: &BTreeMap<String, SystemTime>,
        current: &BTreeMap<String, SystemTime>,
    ) {
        if !self.allowed {
            return;
        }
        let due = Instant::now() + DEBOUNCE;
        for (key, mtime) in current {
            if previous.get(key).is_some_and(|old| old != mtime) {
                self.due.insert(key.clone(), due);
            }
        }
    }

    pub(crate) fn started(&mut self) {
        self.running += 1;
    }

    pub(crate) fn finished(&mut self) {
        self.running -= 1;
    }
}

/// Splits a `"contest/task@<runtime>"` due key into its problem key
/// and variant runtime; `None` for malformed keys.
fn split_variant_key(key: &str) -> Option<(&str, Runtime)> {
    let (problem, runtime) = key.rsplit_once('@')?;
    Runtime::parse(runtime).ok().map(|r| (problem, r))
}

impl AppState {
    /// Runs after processing input so manual tests can take a saved
    /// revision's place before any automatic job starts.
    pub(crate) fn queue_saved_source(&mut self) {
        let selected = self.selected_entry().map(ProblemRef::key);
        // Dues of other problems wait for selection (or are
        // superseded by a newer save of the same file); only the
        // selected problem's variants can fire below.
        let Some(key) = selected else { return };
        // Pending manual jobs and live tests suppress the matching
        // variant dues exactly like the pre-variant single-slot
        // logic did for the whole problem.
        let mut covered: Vec<Option<Runtime>> = Vec::new();
        let mut queued = false;
        for job in &self.pending_jobs {
            match job {
                Job::Test { problem, runtime } => {
                    queued = true;
                    if problem.as_ref().is_none_or(|p| p == &key) {
                        covered.push(*runtime);
                    }
                }
                Job::Prepare {
                    problem,
                    dependencies_only,
                    runtime,
                    ..
                } => {
                    queued = true;
                    if !self.config.auto_test_on_save
                        && !dependencies_only
                        && problem.as_ref() == Some(&key)
                    {
                        covered.push(*runtime);
                    }
                }
                _ => {}
            }
        }
        // A pending job with no runtime pin covers every variant; a
        // pinned one covers only its own.
        self.save_jobs.due.retain(|due_key, _| {
            let Some((problem, runtime)) = split_variant_key(due_key) else {
                return false;
            };
            // Coverage only suppresses the selected problem's own
            // variant dues; other problems' dues keep waiting.
            if problem != key {
                return true;
            }
            !covered.iter().any(|pin| pin.is_none_or(|p| p == runtime))
        });
        if queued || self.save_jobs.running != 0 {
            return;
        }
        let now = now_ms();
        if self
            .activities
            .iter()
            .any(|r| r.activity.kind == "test" && activity_live(&r.activity, now))
        {
            return;
        }
        // Fire the newest due variant of the selected problem;
        // dues of other problems keep waiting for selection.
        let mut best: Option<(String, Runtime, SystemTime)> = None;
        for due_key in self.save_jobs.due.keys() {
            let Some((problem, runtime)) = split_variant_key(due_key) else {
                continue;
            };
            if problem != key {
                continue;
            }
            let mtime = self
                .variant_mtimes
                .get(due_key)
                .copied()
                .unwrap_or(SystemTime::UNIX_EPOCH);
            if best
                .as_ref()
                .is_none_or(|(_, _, best_mtime)| mtime > *best_mtime)
            {
                best = Some((due_key.clone(), runtime, mtime));
            }
        }
        let Some((due_key, runtime, _)) = best else {
            return;
        };
        if self
            .save_jobs
            .due
            .get(&due_key)
            .is_none_or(|due| *due > Instant::now())
        {
            return;
        }
        self.save_jobs.due.remove(&due_key);
        self.pending_jobs.push(if self.config.auto_test_on_save {
            Job::Test {
                problem: Some(key),
                runtime: Some(runtime),
            }
        } else {
            Job::Prepare {
                problem: Some(key),
                dependencies_only: false,
                quiet: true,
                runtime: Some(runtime),
            }
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tui::state::fixture_state;

    fn selected(state: &AppState) -> String {
        state.selected_entry().expect("selected problem").key()
    }

    fn make_due(state: &mut AppState, variant_key: &str) {
        state
            .save_jobs
            .due
            .insert(variant_key.to_owned(), Instant::now());
    }

    #[test]
    fn rapid_saves_coalesce_and_an_active_build_defers_the_next_revision() {
        let mut state = fixture_state(&["a"]);
        let key = selected(&state);
        let rust_key = format!("{key}@rust");
        state.save_jobs.toggle();
        make_due(&mut state, &rust_key);
        let previous = SystemTime::UNIX_EPOCH;
        state.save_jobs.observe(
            &BTreeMap::from([(rust_key.clone(), previous)]),
            &BTreeMap::from([(rust_key.clone(), previous + Duration::from_secs(1))]),
        );
        state.queue_saved_source();
        assert!(state.pending_jobs.is_empty());

        make_due(&mut state, &rust_key);
        state.queue_saved_source();
        assert!(matches!(
            state.pending_jobs.pop(),
            Some(Job::Prepare { problem: Some(problem), dependencies_only: false, quiet: true, runtime: Some(Runtime::Rust) })
                if problem == key
        ));
        state.save_jobs.started();
        make_due(&mut state, &rust_key);
        state.queue_saved_source();
        assert!(state.pending_jobs.is_empty());
        state.save_jobs.finished();

        state.config.auto_test_on_save = true;
        state.queue_saved_source();
        assert!(matches!(
            state.pending_jobs.as_slice(),
            [Job::Test { problem: Some(problem), runtime: Some(Runtime::Rust) }] if problem == &key
        ));
    }

    #[test]
    fn manual_test_consumes_the_pending_save_for_its_target() {
        let mut state = fixture_state(&["a"]);
        let key = selected(&state);
        let rust_key = format!("{key}@rust");
        state.save_jobs.toggle();
        make_due(&mut state, &rust_key);
        state.pending_jobs.push(Job::Test {
            problem: Some(key.clone()),
            runtime: None,
        });
        state.queue_saved_source();
        assert!(matches!(state.pending_jobs.as_slice(), [Job::Test { .. }]));
        state.pending_jobs.clear();
        state.queue_saved_source();
        assert!(state.pending_jobs.is_empty());
    }

    #[test]
    fn variant_due_picks_the_saved_source_runtime() {
        let mut state = fixture_state(&["a"]);
        let key = selected(&state);
        let py_key = format!("{key}@python");
        state.save_jobs.toggle();
        // Only the .py variant is due: the job must pin python, not
        // the problem's recorded selection.
        make_due(&mut state, &py_key);
        state.config.auto_test_on_save = true;
        state.queue_saved_source();
        assert!(matches!(
            state.pending_jobs.as_slice(),
            [Job::Test { problem: Some(problem), runtime: Some(Runtime::Python) }]
                if problem == &key
        ));
    }

    #[test]
    fn dues_of_other_problems_wait_for_selection() {
        let mut state = fixture_state(&["a", "b"]);
        let key_a = state.problems[0].key();
        let key_b = state.problems[1].key();
        state.save_jobs.toggle();
        make_due(&mut state, &format!("{key_b}@rust"));
        state.queue_saved_source();
        assert!(state.pending_jobs.is_empty(), "b is not selected");
        // Select b: its due fires.
        state.select(1);
        state.queue_saved_source();
        assert!(matches!(
            state.pending_jobs.as_slice(),
            [Job::Prepare { problem: Some(problem), .. }] if problem == &key_b
        ));
        let _ = key_a;
    }

    #[test]
    fn pinned_pending_job_covers_only_its_variant() {
        let mut state = fixture_state(&["a"]);
        let key = selected(&state);
        let rust_key = format!("{key}@rust");
        let py_key = format!("{key}@python");
        state.save_jobs.toggle();
        make_due(&mut state, &rust_key);
        make_due(&mut state, &py_key);
        state.config.auto_test_on_save = true;
        // A pending rust-pinned test covers only the rust due; the
        // python due still fires once the slot frees — but `queued`
        // defers it this tick.
        state.pending_jobs.push(Job::Test {
            problem: Some(key.clone()),
            runtime: Some(Runtime::Rust),
        });
        state.queue_saved_source();
        assert_eq!(state.pending_jobs.len(), 1);
        assert!(state.save_jobs.due.contains_key(&py_key));
        assert!(!state.save_jobs.due.contains_key(&rust_key));
    }
}
