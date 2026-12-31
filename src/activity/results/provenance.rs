//! Binds local test results to the solution and the ordered case inputs.

use std::fmt::Write;
use std::fs;
use std::path::Path;
use std::time::SystemTime;

use ring::digest::{Context, SHA256};
use serde::{Deserialize, Serialize};

use crate::commands::test::cases::{CasePair, collect_cases};
use crate::error::{AppError, Result, io};
use crate::state::WorkspaceRoot;
use crate::workspace::ProblemRef;
use crate::workspace::runtime::Runtime;
use crate::workspace::variant::VariantRequest;

use super::{TestResultFile, read_results};
use crate::commands::test::engine::CaseReport;

#[derive(PartialEq, Eq)]
struct Snapshot {
    fingerprint: String,
    case_bytes: Vec<([u8; 32], [u8; 32])>,
    modified: Vec<SystemTime>,
}

fn byte_digest(bytes: &[u8]) -> [u8; 32] {
    ring::digest::digest(&SHA256, bytes)
        .as_ref()
        .try_into()
        .expect("SHA256 digest")
}

fn hash_part(hash: &mut Context, bytes: &[u8]) {
    hash.update(&(bytes.len() as u64).to_le_bytes());
    hash.update(bytes);
}

fn hash_file(hash: &mut Context, path: &Path) -> Result<(Vec<u8>, SystemTime)> {
    let modified = || {
        fs::metadata(path)
            .and_then(|meta| meta.modified())
            .map_err(|e| io(path, e))
    };
    let before = modified()?;
    let bytes = fs::read(path).map_err(|e| io(path, e))?;
    let after = modified()?;
    if before != after {
        return Err(AppError::usage("test input changed while reading"));
    }
    if let Some(name) = path.file_name() {
        hash_part(hash, name.as_encoded_bytes());
    }
    hash_part(hash, &bytes);
    Ok((bytes, after))
}

fn snapshot_with_env(
    problem: &ProblemRef,
    runtime: Runtime,
    expected_source: Option<&str>,
    env: Option<&str>,
) -> Result<Snapshot> {
    problem.verify_files()?;
    let pairs = collect_cases(problem, None)?;
    snapshot_pairs(problem, runtime, expected_source, &pairs, env)
}

/// `env` is the Python interpreter identity (design doc §0.4); `None`
/// for Rust keeps the pre-v3.5.0 fingerprint format so existing
/// results stay valid. `runtime` selects which variant source is
/// hashed — the fingerprint binds the executed variant's
/// `src/<label>.<ext>`, never a sibling variant (design doc §0.1).
fn snapshot_pairs(
    problem: &ProblemRef,
    runtime: Runtime,
    expected_source: Option<&str>,
    pairs: &[CasePair],
    env: Option<&str>,
) -> Result<Snapshot> {
    let mut hash = Context::new(&SHA256);
    hash_part(&mut hash, b"atc test inputs v1");
    hash_part(&mut hash, problem.key().as_bytes());
    // The variant runtime needs no explicit hash part: the hashed
    // source filename (`a.rs`/`a.py`) and the interpreter identity
    // already differ per variant, keeping the v3.5.0 fingerprint
    // contract (design doc §0.5).
    if let Some(env) = env {
        hash_part(&mut hash, env.as_bytes());
    }
    let (source, modified) = hash_file(&mut hash, &problem.source_path_for(runtime))?;
    if expected_source.is_some_and(|expected| expected.as_bytes() != source) {
        return Err(AppError::usage(
            "solution changed while checking local tests",
        ));
    }
    let mut times = vec![modified];
    let mut case_bytes = Vec::with_capacity(pairs.len());
    for (input, expected) in pairs {
        let (data, modified) = hash_file(&mut hash, input)?;
        times.push(modified);
        let (answer, modified) = hash_file(&mut hash, expected)?;
        times.push(modified);
        case_bytes.push((byte_digest(&data), byte_digest(&answer)));
    }
    let mut fingerprint = String::with_capacity(64);
    for byte in hash.finish().as_ref() {
        let _ = write!(fingerprint, "{byte:02x}");
    }
    Ok(Snapshot {
        fingerprint,
        case_bytes,
        modified: times,
    })
}

pub(crate) struct TestAttempt {
    pub(super) problem: ProblemRef,
    /// The variant runtime the cases ran under (design doc §0.1) —
    /// bound into the source hash and the interpreter identity.
    pub(super) runtime: Runtime,
    before: Option<Snapshot>,
    started_at_ms: u64,
    only_case: Option<usize>,
    pub(super) env: Option<String>,
}

impl TestAttempt {
    #[cfg(test)]
    pub(crate) fn begin(problem: &ProblemRef, only_case: Option<usize>) -> Self {
        let runtime = crate::workspace::variant::selected(problem).unwrap_or(Runtime::Rust);
        let pairs = collect_cases(problem, only_case).unwrap_or_default();
        Self::begin_cases(problem, runtime, only_case, &pairs, None)
    }

    pub(crate) fn begin_cases(
        problem: &ProblemRef,
        runtime: Runtime,
        only_case: Option<usize>,
        pairs: &[CasePair],
        env: Option<String>,
    ) -> Self {
        let started_at_ms = crate::activity::now_ms();
        Self {
            problem: problem.clone(),
            runtime,
            before: if only_case.is_none() {
                problem
                    .verify_files()
                    .and_then(|()| snapshot_pairs(problem, runtime, None, pairs, env.as_deref()))
                    .ok()
            } else {
                snapshot_with_env(problem, runtime, None, env.as_deref()).ok()
            },
            started_at_ms,
            only_case,
            env,
        }
    }

    /// `env_now` is the interpreter identity re-resolved *after* the
    /// run: a mid-run interpreter/config change makes the after
    /// snapshot diverge from `before`, which fails closed to
    /// `Stale` instead of recording a PASS bound to an environment
    /// that no longer exists (#957).
    pub(super) fn finish(
        &self,
        cases: &[&CaseReport],
        previous: Option<&TestResultFile>,
        env_now: Option<String>,
    ) -> Option<TestProvenance> {
        let previous = previous.and_then(|test| test.provenance.as_ref());
        if previous.is_some_and(|prior| prior.started_at_ms > self.started_at_ms) {
            return None;
        }
        // An interpreter identity change between begin and finish is
        // an environment change even when every case file is
        // untouched (#957).
        let env_changed = self.env != env_now;
        let after = snapshot_with_env(&self.problem, self.runtime, None, env_now.as_deref()).ok();
        let changed = env_changed || (self.before.is_some() && self.before != after);
        let stable = after.filter(|after| {
            self.before.as_ref() == Some(after)
                && cases.iter().all(|row| {
                    !row.pass
                        || row
                            .case
                            .checked_sub(1)
                            .and_then(|index| after.case_bytes.get(index))
                            .is_some_and(|(data, answer)| {
                                row.input_digest
                                    .is_some_and(|digest| digest.as_ref() == data)
                                    && byte_digest(row.expected.as_bytes()) == *answer
                            })
                })
        });
        let failed = cases.is_empty() || cases.iter().any(|case| !case.pass);
        let (status, fingerprint, full_pass_at_ms) = match (stable, failed) {
            (None, _) if changed => (Coverage::Stale, None, None),
            (None, false) => (Coverage::Stale, None, None),
            (None, true) => (Coverage::Failed, None, None),
            (Some(input), true) => (Coverage::Failed, Some(input.fingerprint), None),
            (Some(input), false) => {
                let full = self.only_case.is_none()
                    && cases.len() == input.case_bytes.len()
                    && cases
                        .iter()
                        .enumerate()
                        .all(|(index, row)| row.case == index + 1);
                let full_pass_at_ms = if full {
                    Some(crate::activity::now_ms())
                } else {
                    previous
                        .filter(|prior| prior.fingerprint.as_ref() == Some(&input.fingerprint))
                        .and_then(|prior| prior.full_pass_at_ms)
                };
                let coverage = if full {
                    Coverage::Full
                } else {
                    Coverage::Partial
                };
                (coverage, Some(input.fingerprint), full_pass_at_ms)
            }
        };
        Some(TestProvenance {
            status,
            fingerprint,
            full_pass_at_ms,
            started_at_ms: self.started_at_ms,
        })
    }
}

#[derive(Clone, Debug, Deserialize, Serialize)]
pub(crate) struct TestProvenance {
    status: Coverage,
    fingerprint: Option<String>,
    full_pass_at_ms: Option<u64>,
    started_at_ms: u64,
}

impl TestProvenance {
    pub(super) fn complete_pass(&self) -> bool {
        self.status == Coverage::Full
    }
}

#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
enum Coverage {
    Full,
    Partial,
    Failed,
    Stale,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum TestStatus {
    Full,
    FullWithPartialRerun,
    Partial,
    Failed(String),
    Stale,
    Unverified,
}

impl TestStatus {
    pub(crate) fn passed(&self) -> bool {
        matches!(self, Self::Full | Self::FullWithPartialRerun)
    }

    pub(crate) fn text(&self) -> String {
        match self {
            Self::Full => "all cases passed for this source and case set".to_owned(),
            Self::FullWithPartialRerun => {
                "all cases passed for this source and case set (latest rerun was partial)"
                    .to_owned()
            }
            Self::Partial => "partial test pass only".to_owned(),
            Self::Failed(verdict) => format!("latest test failed ({verdict})"),
            Self::Stale => "saved tests are stale (source or cases changed)".to_owned(),
            Self::Unverified => "no verified local test result".to_owned(),
        }
    }
}

/// The variant runtime `variant::resolve` picks for `problem` under
/// the default request (selections.json → single-family default),
/// or `None` when the variant is ambiguous or has no source — such
/// a problem can never verify a recorded result.
fn variant_runtime(project: &WorkspaceRoot, problem: &ProblemRef) -> Option<Runtime> {
    crate::workspace::variant::resolve(project, problem, VariantRequest::default()).ok()
}

/// Interpreter identity bound into Python test fingerprints
/// (design doc §0.4) for one explicit variant `runtime`; `None` for
/// the Rust family.
pub(crate) fn env_identity_for(project: &WorkspaceRoot, runtime: Runtime) -> Option<String> {
    if runtime.family() != crate::workspace::runtime::Family::Python {
        return None;
    }
    crate::workspace::python::fingerprint(project, runtime)
}

/// Attributes a legacy single-slot record to the variant runtime
/// whose current input snapshot reproduces the stored fingerprint
/// (design doc §0.5). Returns the runtime only on a *unique* match:
/// zero matches mean the source, cases, or interpreter changed since
/// the run, and multiple matches mean the record cannot be told
/// apart — in both cases the caller keeps the legacy slot
/// unattributed instead of guessing. Never fabricates provenance.
pub(super) fn legacy_runtime(
    project: &WorkspaceRoot,
    problem: &ProblemRef,
    legacy: &TestResultFile,
) -> Option<Runtime> {
    let fingerprint = legacy.provenance.as_ref()?.fingerprint.as_ref()?;
    let mut matched = None;
    for runtime in [Runtime::Rust, Runtime::Python, Runtime::Pypy] {
        let env = env_identity_for(project, runtime);
        let Ok(snapshot) = snapshot_with_env(problem, runtime, None, env.as_deref()) else {
            continue;
        };
        if &snapshot.fingerprint == fingerprint {
            if matched.is_some() {
                return None;
            }
            matched = Some(runtime);
        }
    }
    matched
}

/// Interpreter identity bound into Python test fingerprints
/// (design doc §0.4) under the problem's *resolved* variant;
/// `None` for Rust-family variants and unresolvable variants.
#[cfg(all(test, unix))]
pub(crate) fn env_identity(project: &WorkspaceRoot, problem: &ProblemRef) -> Option<String> {
    let runtime = variant_runtime(project, problem)?;
    env_identity_for(project, runtime)
}

/// Result status for an explicitly pinned variant `runtime` — the
/// submit plan's runtime, never a re-resolution that could disagree
/// with the plan (design doc §0.4).
pub(crate) fn submission_test_status_for(
    project: &WorkspaceRoot,
    problem: &ProblemRef,
    source: &str,
    runtime: Runtime,
) -> TestStatus {
    let Some(result) = read_results(project, problem.contest(), problem.task())
        .filter(|result| result.problem == problem.key())
    else {
        return TestStatus::Unverified;
    };
    // The plan's runtime reads only its own `tests` entry — a sibling
    // variant's PASS is never evidence here (design doc §0.5). A
    // legacy single-slot file still resolves through `test_for` and
    // fails freshness when the runtime does not match.
    let Some(test) = result.test_for(runtime) else {
        return TestStatus::Unverified;
    };
    test.status_with_runtime(project, problem, Some(source), runtime)
}

#[cfg(test)]
pub(crate) fn submission_test_status(
    project: &WorkspaceRoot,
    problem: &ProblemRef,
    source: &str,
) -> TestStatus {
    let Some(runtime) = variant_runtime(project, problem) else {
        return TestStatus::Unverified;
    };
    submission_test_status_for(project, problem, source, runtime)
}

impl TestResultFile {
    pub(crate) fn status(
        &self,
        project: &WorkspaceRoot,
        problem: &ProblemRef,
        source: Option<&str>,
    ) -> TestStatus {
        self.status_inner(project, problem, source, variant_runtime(project, problem))
    }

    /// Status under an explicit variant runtime (submit plan path);
    /// a stored result from another variant fails the fingerprint
    /// check and reports `Stale`, never `Full`.
    pub(crate) fn status_with_runtime(
        &self,
        project: &WorkspaceRoot,
        problem: &ProblemRef,
        source: Option<&str>,
        runtime: Runtime,
    ) -> TestStatus {
        self.status_inner(project, problem, source, Some(runtime))
    }

    fn status_inner(
        &self,
        project: &WorkspaceRoot,
        problem: &ProblemRef,
        source: Option<&str>,
        runtime: Option<Runtime>,
    ) -> TestStatus {
        let Some(provenance) = &self.provenance else {
            return TestStatus::Unverified;
        };
        let env = runtime.and_then(|runtime| env_identity_for(project, runtime));
        if let (Some(runtime), Some(fingerprint)) = (runtime, &provenance.fingerprint)
            && !snapshot_with_env(problem, runtime, source, env.as_deref())
                .is_ok_and(|input| &input.fingerprint == fingerprint)
        {
            return TestStatus::Stale;
        }
        match provenance.status {
            Coverage::Failed => {
                TestStatus::Failed(self.cases.iter().find(|case| !case.pass).map_or_else(
                    || "run did not complete".to_owned(),
                    |case| case.verdict.clone(),
                ))
            }
            Coverage::Stale => TestStatus::Stale,
            Coverage::Full if provenance.fingerprint.is_some() && self.all_pass => TestStatus::Full,
            Coverage::Partial
                if provenance.full_pass_at_ms.is_some() && provenance.fingerprint.is_some() =>
            {
                TestStatus::FullWithPartialRerun
            }
            Coverage::Partial => TestStatus::Partial,
            Coverage::Full => TestStatus::Unverified,
        }
    }
}
