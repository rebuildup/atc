//! Verifies what a CLI or TUI submit would send before the POST path.

use std::fmt;
use std::fs;

use crate::activity::results::{TestStatus, submission_test_status_for};
use crate::error::{AppError, Result, io};
use crate::http::Client;
use crate::parse::submit::{LanguageOption, SubmitForm};
use crate::state::WorkspaceRoot;
use crate::workspace::scope::select_problem;
use crate::workspace::{ProblemRef, Scope, read_problem};

use super::{manual_recovery, not_sent};

#[derive(Clone, PartialEq, Eq)]
pub(crate) struct SubmitPlan {
    pub problem: ProblemRef,
    pub language: LanguageOption,
    pub requested_language: String,
    /// Variant runtime that produced this plan (design doc §0.1,
    /// §0.4): `rust`, `python`, or `pypy` — never the workspace
    /// default when the selected variant differs.
    pub runtime: crate::workspace::runtime::Runtime,
    pub test: TestStatus,
    pub warn_on_test: bool,
    /// The official form requires browser authentication, so the
    /// submit core takes the handoff path — prepare in the browser,
    /// never POST (#874).
    pub requires_browser: bool,
    source: String,
}

impl fmt::Debug for SubmitPlan {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("SubmitPlan")
            .field("problem", &self.problem.key())
            .field("language", &self.language)
            .finish_non_exhaustive()
    }
}

pub(crate) const TOOLCHAIN_STATUS: &str = "Local compiler parity with AtCoder is unverified";
pub(crate) const TOOLCHAIN_STATUS_PYTHON: &str =
    "Local interpreter parity with AtCoder is unverified";

impl SubmitPlan {
    pub(crate) fn confirmation_changed(&self, root: &WorkspaceRoot) -> bool {
        self.verify_source().is_err() || self.current_test_status(root) != self.test
    }

    /// Parity disclaimer matching the plan's runtime family.
    pub(crate) fn parity_status(&self) -> &'static str {
        if self.runtime.family() == crate::workspace::runtime::Family::Python {
            TOOLCHAIN_STATUS_PYTHON
        } else {
            TOOLCHAIN_STATUS
        }
    }

    pub(super) fn description(&self) -> String {
        let mut text = format!(
            "submit target: {} · {} · {} (ID {}). {}",
            self.problem.key(),
            self.problem.source_path_for(self.runtime).display(),
            self.language.name,
            self.language.id,
            self.parity_status(),
        );
        if self.requires_browser {
            text.push_str(
                " · official form requires browser authentication: the browser will be \
                 prepared but nothing is sent",
            );
        }
        text
    }

    pub(super) fn check_source(&self, problem: &ProblemRef, source: &str) -> Result<()> {
        if self.problem != *problem || self.source != source {
            return Err(not_sent(AppError::usage(
                "target or source changed; reopen submit and review it again",
            )));
        }
        Ok(())
    }

    pub(super) fn verify_source(&self) -> Result<()> {
        let source = read_source(&self.problem, self.runtime)?;
        self.check_source(&self.problem, &source)
    }

    pub(super) fn check_language(&self, actual: &LanguageOption) -> Result<()> {
        if self.language != *actual {
            return Err(not_sent(AppError::usage(format!(
                "official language option changed from {} (ID {}) to {} (ID {}); reopen submit to review it",
                self.language.name, self.language.id, actual.name, actual.id
            ))));
        }
        Ok(())
    }

    pub(super) fn fields(&self, csrf: String) -> [(String, String); 4] {
        [
            ("csrf_token".to_owned(), csrf),
            (
                "data.TaskScreenName".to_owned(),
                self.problem.task().to_owned(),
            ),
            ("data.LanguageId".to_owned(), self.language.id.clone()),
            ("sourceCode".to_owned(), self.source.clone()),
        ]
    }

    pub(super) fn source_len(&self) -> usize {
        self.source.len()
    }

    /// Verified local source text (read once at plan time; every
    /// use re-checks it via [`Self::verify_source`]).
    pub(super) fn source_text(&self) -> &str {
        &self.source
    }

    pub(super) fn current_test_status(&self, root: &WorkspaceRoot) -> TestStatus {
        submission_test_status_for(root, &self.problem, &self.source, self.runtime)
    }
}

/// Reads the selected variant's source for submission: the runtime
/// decides both the `.rs`/`.py` path and whether the Cargo override
/// check applies (design doc §0.1, §0.4).
pub(super) fn read_source(
    problem: &ProblemRef,
    runtime: crate::workspace::runtime::Runtime,
) -> Result<String> {
    problem.verify_files().map_err(not_sent)?;
    if runtime.family() == crate::workspace::runtime::Family::Rust {
        crate::commands::doctor::check_rust_override(&problem.package).map_err(not_sent)?;
    }
    if read_problem(&problem.cases_dir()).map_err(not_sent)? != *problem {
        return Err(not_sent(AppError::usage(
            "local problem metadata changed; select the problem again",
        )));
    }
    let path = problem.source_path_for(runtime);
    fs::read_to_string(&path).map_err(|err| not_sent(io(&path, err)))
}

pub(super) fn fetch_form(
    client: &Client,
    problem: &ProblemRef,
    runtime: crate::workspace::runtime::Runtime,
) -> Result<SubmitForm> {
    client
        .ensure_authenticated()
        .map_err(|err| manual_recovery(problem, err, None, runtime))?;
    crate::atcoder::submit_form(client, problem.contest(), problem.task())
        .map_err(|err| manual_recovery(problem, err, None, runtime))
}

/// `runtime` is the resolved answer variant (design doc §0.1): the
/// official language option resolves *within* that runtime's family
/// — `--language` overrides the form choice, never the variant.
pub(super) fn plan_for_form(
    root: &WorkspaceRoot,
    problem: ProblemRef,
    runtime: crate::workspace::runtime::Runtime,
    source: String,
    requested_language: &str,
    form: &SubmitForm,
    warn_on_test: bool,
) -> Result<SubmitPlan> {
    crate::atcoder::verify_form_target(form, problem.contest(), problem.task())
        .map_err(not_sent)?;
    let language = crate::atcoder::resolve_language_for(form, requested_language, runtime)
        .map_err(not_sent)?
        .clone();
    let test = submission_test_status_for(root, &problem, &source, runtime);
    Ok(SubmitPlan {
        problem,
        source,
        language,
        runtime,
        requested_language: requested_language.to_owned(),
        test,
        warn_on_test,
        requires_browser: form.requires_browser,
    })
}

pub(crate) fn prepare_confirmation(
    root: &WorkspaceRoot,
    scope: &Scope,
    target: &ProblemRef,
    requested_language: &str,
) -> Result<SubmitPlan> {
    let selected = select_problem(scope, Some(&target.key())).map_err(not_sent)?;
    if &selected.problem != target {
        return Err(not_sent(AppError::usage(
            "selected problem changed; select it again",
        )));
    }
    // The TUI-pinned target carries no selector request: the variant
    // resolves through `.atc/selections.json` and the single-family
    // default — the same path a bare `atc submit` takes.
    let runtime = selected
        .request
        .resolve(root, &selected.problem)
        .map_err(not_sent)?;
    crate::atcoder::validate_request(requested_language, runtime).map_err(not_sent)?;
    let problem = selected.problem;
    let source = read_source(&problem, runtime)?;
    let client = Client::new(root.clone());
    let form = fetch_form(&client, &problem, runtime)?;
    let config = crate::config::load_config(root);
    let plan = plan_for_form(
        root,
        problem,
        runtime,
        source,
        requested_language,
        &form,
        config.submit_require_pass,
    )?;
    // A Turnstile-required form is not a pre-check failure: the
    // submit core takes the browser-handoff path for it, so the TUI
    // confirmation must let the plan through (#874).
    plan.verify_source()?;
    Ok(plan)
}

#[cfg(test)]
pub(crate) fn plan_for_fixture(problem: ProblemRef, test: TestStatus) -> SubmitPlan {
    SubmitPlan {
        problem,
        language: LanguageOption {
            name: "Rust (1.89.0)".to_owned(),
            id: "6900".to_owned(),
        },
        runtime: crate::workspace::runtime::Runtime::Rust,
        requested_language: "rust".to_owned(),
        test,
        warn_on_test: true,
        requires_browser: false,
        source: "fn main() {}".to_owned(),
    }
}
