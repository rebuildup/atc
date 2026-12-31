//! Process entry point: parse args, dispatch, map errors to exit
//! codes. All behavior lives in `commands::*`.

mod activity;
mod atcoder;
mod bridge;
mod browser;
mod cache;
mod cli;
mod commands;
mod config;
mod error;
mod http;
mod json;
mod parse;
mod rating;
mod rust_env;
mod state;
mod tui;
mod ui;
mod workspace;

use clap::{CommandFactory, Parser};
use cli::{Cli, Command};
use error::Result;

fn main() {
    let cli = Cli::parse();
    let json = cli.json;
    let Some(command) = cli.command else {
        // Bare `atc`: the minimal TUI on a TTY, help otherwise.
        if tui::launchable(json) {
            exit_on(tui::run());
            return;
        }
        let mut cmd = Cli::command();
        let _ = cmd.print_help();
        return;
    };
    let result = match command {
        Command::Init { dir, language } => commands::init::run(dir, language, json),
        Command::Doctor {
            sync_rust,
            rust_language_list,
            rust_contest,
            inspect_rust,
            apply_rust,
        } => {
            if sync_rust {
                if let Err(err) = rust_only("--sync-rust") {
                    exit_on(Err(err));
                }
                rust_env::run_sync(rust_language_list.as_deref(), rust_contest.as_deref(), json)
            } else if inspect_rust || apply_rust.is_some() {
                if let Err(err) = rust_only("--inspect-rust/--apply-rust") {
                    exit_on(Err(err));
                }
                rust_env::update::run_cli(rust_contest.as_deref(), apply_rust.as_deref(), json)
            } else {
                commands::doctor::run(json)
            }
        }
        Command::Login { show_pairing_url } => commands::login::run(show_pairing_url, json),
        Command::Extension => commands::extension::run(json),
        Command::Logout => commands::logout::run(json),
        Command::Join { target, language } => {
            commands::join::run(&target, language.as_deref(), json)
        }
        Command::Get { problem } => commands::get::run(problem.as_deref(), json),
        Command::Test {
            problem,
            prepare,
            dependencies_only,
            case,
            timeout,
            verbose,
            list,
            runtime,
        } => parse_runtime(runtime.as_deref()).and_then(|runtime| {
            if prepare {
                commands::test::prepare::run(problem.as_deref(), dependencies_only, runtime, json)
            } else if list {
                commands::test::list(problem.as_deref(), case, json, runtime)
            } else {
                commands::test::run(problem.as_deref(), case, timeout, verbose, json, runtime)
            }
        }),
        Command::Submit {
            problem,
            language,
            runtime,
        } => parse_runtime(runtime.as_deref()).and_then(|runtime| {
            commands::submit::run(problem.as_deref(), language.as_deref(), runtime, json)
        }),
    };
    exit_on(result);
}

/// Parses a `--runtime`/`--language` variant flag; clap's value
/// parser already restricts the spelling, so this only maps the
/// accepted strings onto [`Runtime`].
fn parse_runtime(value: Option<&str>) -> Result<Option<workspace::runtime::Runtime>> {
    value
        .map(|value| {
            workspace::runtime::Runtime::parse(value).map_err(|_| {
                error::AppError::usage(format!(
                    "unknown runtime `{value}`; use `rust`, `python`, or `pypy`"
                ))
            })
        })
        .transpose()
}

fn exit_on(result: Result<()>) {
    if let Err(err) = result {
        eprintln!("error: {err}");
        std::process::exit(err.code());
    }
}

/// Shared result alias used across command modules.
pub type CmdResult<T = ()> = Result<T>;

/// Refuses Rust-only doctor actions when no Rust answer variant is
/// in use (design doc §0.3): the workspace `runtime` is only the
/// default for new answers, so a Python root that still holds `.rs`
/// variants keeps these commands meaningful. Outside a workspace
/// the commands keep their existing behavior.
fn rust_only(flag: &str) -> crate::error::Result<()> {
    let rust_used = std::env::current_dir()
        .ok()
        .and_then(|cwd| workspace::find_root(&cwd))
        .is_none_or(|root| {
            workspace::variant::used_runtimes(&root).contains(&workspace::runtime::Runtime::Rust)
        });
    if !rust_used {
        return Err(crate::error::AppError::usage(format!(
            "`{flag}` does not apply: no Rust answer variant is in use in this workspace"
        )));
    }
    Ok(())
}
