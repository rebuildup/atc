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
        Command::Join { target } => commands::join::run(&target, json),
        Command::Get { problem } => commands::get::run(problem.as_deref(), json),
        Command::Test {
            problem,
            prepare: true,
            dependencies_only,
            ..
        } => commands::test::prepare::run(problem.as_deref(), dependencies_only, json),
        Command::Test {
            problem,
            case,
            timeout,
            verbose,
            list,
            ..
        } => {
            if list {
                commands::test::list(problem.as_deref(), case, json)
            } else {
                commands::test::run(problem.as_deref(), case, timeout, verbose, json)
            }
        }
        Command::Submit { problem, language } => {
            commands::submit::run(problem.as_deref(), language.as_deref(), json)
        }
    };
    exit_on(result);
}

fn exit_on(result: Result<()>) {
    if let Err(err) = result {
        eprintln!("error: {err}");
        std::process::exit(err.code());
    }
}

/// Shared result alias used across command modules.
pub type CmdResult<T = ()> = Result<T>;

/// Refuses Rust-only doctor actions inside a Python/PyPy workspace:
/// they are out of scope for that runtime (design doc §0.3). Outside
/// a workspace the commands keep their existing behavior.
fn rust_only(flag: &str) -> crate::error::Result<()> {
    let python = std::env::current_dir()
        .ok()
        .and_then(|cwd| crate::workspace::find_root(&cwd))
        .and_then(|root| crate::workspace::runtime::resolve(&root).ok())
        .is_some_and(|r| r.family() == crate::workspace::runtime::Family::Python);
    if python {
        return Err(crate::error::AppError::usage(format!(
            "`{flag}` does not apply to the `python` runtime"
        )));
    }
    Ok(())
}
