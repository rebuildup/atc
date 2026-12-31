//! Job execution helpers for the TUI worker: the per-job command
//! runs (`run_job` dispatch plus the test/login/handle helpers) kept
//! apart from the channel/spawn plumbing in [`super`].

use std::sync::Arc;
use std::sync::mpsc::Sender;
use std::time::Duration;

use crate::commands;
use crate::commands::test::prepare::prepare;
use crate::state::WorkspaceRoot;
use crate::tui::state::ToastKind;
use crate::tui::worker::{Job, UiMsg, forward_note, send, submit};

fn run_test(
    scope: &crate::workspace::Scope,
    problem: Option<&str>,
    runtime: Option<crate::workspace::runtime::Runtime>,
    tx: &Sender<UiMsg>,
) -> crate::error::Result<()> {
    let report = commands::test::run_tests(
        &scope.root,
        scope,
        &commands::test::TestRequest {
            problem,
            timeout: Duration::from_secs(30),
            runtime,
            // A job-carried runtime only comes from save-triggered
            // auto-tests: it pins the saved source's variant without
            // rewriting `selections.json` (design doc §0.6).
            ephemeral_selection: runtime.is_some(),
            ..commands::test::TestRequest::default()
        },
        &commands::test::TestEvents {
            phase: &|_| {},
            note: &|note| forward_note(tx, note),
            finished_target: &|_| {},
        },
    )?;
    let (kind, outcome) = if report.all_pass {
        (ToastKind::Success, "all cases passed")
    } else {
        (ToastKind::Error, "some cases failed")
    };
    send(
        tx,
        UiMsg::Toast {
            kind,
            text: format!("{outcome} · {}", report.timing),
        },
    );
    Ok(())
}

fn run_login(project: &WorkspaceRoot, tx: &Sender<UiMsg>) -> crate::error::Result<()> {
    let noop = &|_: &str| {};
    let account = commands::login::login_flow(
        project,
        false,
        &|_url, _port, _dir| {
            send(
                tx,
                UiMsg::Toast {
                    kind: ToastKind::Info,
                    text: "No browser? Run atc login --show-pairing-url".to_owned(),
                },
            );
        },
        noop,
    )?;
    if let Some(handle) = account {
        send(
            tx,
            UiMsg::Toast {
                kind: ToastKind::Success,
                text: format!("logged in as {handle}"),
            },
        );
    }
    Ok(())
}

/// Executes one job through the shared command core. Jobs always
/// resolve against the whole workspace (collection scope): the
/// dashboard shows every joined problem regardless of the directory
/// `atc` was launched from.
pub(super) fn run_job(
    project: &WorkspaceRoot,
    job: &Job,
    tx: &Sender<UiMsg>,
) -> crate::error::Result<()> {
    let noop = &|_: &str| {};
    let scope = crate::workspace::Scope {
        root: project.clone(),
        kind: crate::workspace::ScopeKind::Collection,
    };
    match job {
        Job::Test { problem, runtime } => run_test(&scope, problem.as_deref(), *runtime, tx)?,
        Job::Prepare {
            problem,
            dependencies_only,
            quiet,
            runtime,
        } => {
            let scope = if *dependencies_only && problem.is_none() {
                crate::workspace::scope::resolve_scope(&scope.root, &scope.root.root)?
            } else {
                scope
            };
            let result = prepare(
                &scope,
                problem.as_deref(),
                *dependencies_only,
                *runtime,
                // Save-triggered variant pins stay ephemeral; every
                // other prepare persists like the CLI (design §0.6).
                runtime.is_none(),
                |_, _| {},
            )?;
            if !quiet {
                send(
                    tx,
                    UiMsg::Toast {
                        kind: ToastKind::Success,
                        text: result.to_string(),
                    },
                );
            }
        }
        Job::PrepareSubmit {
            problem,
            language,
            request,
        } => {
            let outcome =
                commands::submit::prepare_confirmation(project, &scope, problem, language)
                    .map(Arc::new);
            send(
                tx,
                UiMsg::SubmitPrepared {
                    request: *request,
                    outcome,
                },
            );
        }
        Job::Submit(plan) => {
            submit::run_submit(project, &scope, plan, &job.label(), tx)?;
        }
        Job::Join { target, language } => {
            commands::join::join_target(project, target, *language, noop, &|note| {
                forward_note(tx, note);
            })?;
        }
        Job::Get { problem } => {
            commands::get::refresh_targets(project, &scope, problem.as_deref(), noop)?;
        }
        Job::Login => run_login(project, tx)?,
        Job::Logout => commands::logout::logout_session(project)?,
        Job::Doctor => {
            let checks = commands::doctor::diagnose();
            send(tx, UiMsg::DoctorDone(checks));
        }
        Job::SyncRust => forward_note(tx, &crate::rust_env::sync_from_tui(project)?),
        Job::RustUpdate {
            request,
            contest,
            plan,
        } => send(
            tx,
            UiMsg::RustUpdateDone {
                request: *request,
                contest: contest.clone(),
                result: crate::rust_env::update::run_for_contest(project, contest, plan.as_deref())
                    .map_err(|error| error.to_string()),
            },
        ),
        Job::FetchContests => {
            let _ = crate::cache::refresh_contests(project);
        }
        Job::FetchDiffs => {
            let _ = crate::cache::refresh_diffs(project);
        }
        Job::FetchHistory { handle } => {
            let _ = crate::cache::refresh_history(project, handle);
        }
        Job::FetchSubmissions { handle } => {
            let _ = crate::cache::refresh_submissions(project, handle);
        }
        Job::ResolveHandle => {
            resolve_handle(project);
        }
    }
    Ok(())
}

/// Fills in `session.json`'s `handle` when a session credential
/// exists but the account name was never recorded (e.g. `/settings`
/// parse miss during `atc login`). The dashboard re-reads the file
/// every tick, so persisting is enough — no message needed.
fn resolve_handle(project: &WorkspaceRoot) {
    let Some(info) = crate::state::load_session_info(project) else {
        return;
    };
    if info.handle.is_some() {
        return;
    }
    let generation = info.generation.clone();
    let client = crate::http::Client::new(project.clone());
    let outcome = crate::atcoder::check_session(&client);
    // A definitive rejection — `/settings` redirected to `/login`
    // (`Anonymous`, or the request-layer "session expired" usage
    // error) — means the credential is dead: drop it so the UI stops
    // claiming "signed in". Both the handle write and the delete are
    // generation-conditional under the credentials lock: a session
    // imported by a concurrent `atc login`, a logout, or a cookie
    // rotation mid-request can never be clobbered. The generation —
    // not the cookie — is the staleness key because AtCoder rotates
    // `REVEL_SESSION` within one login.
    let dead = match &outcome {
        Ok((crate::http::AuthState::Anonymous, _)) => true,
        Err(err) => err.code() == 1,
        _ => false,
    };
    match outcome {
        Ok((crate::http::AuthState::Authenticated, Some(handle))) => {
            let _ = crate::state::save_session_handle_for_generation(
                project,
                &handle,
                generation.as_deref(),
            );
        }
        _ if dead => {
            let _ = crate::state::clear_session_for_generation(project, generation.as_deref());
        }
        _ => {}
    }
}
