//! `indus`: a fast, scriptable CLI for the Indus Appstore developer API.

mod api;
mod artifact;
mod cli;
mod commands;
mod config;
mod credentials;
mod output;
mod package;

use std::process::ExitCode;

use clap::Parser;

/// Exit code for any failure not covered below (bad input, I/O, config).
const EXIT_FAILURE: u8 = 1;
/// Exit code when the API rejects the credentials (HTTP 401/403).
const EXIT_AUTH: u8 = 3;
/// Exit code for any other non-2xx response or transport failure.
const EXIT_API: u8 = 4;

fn main() -> ExitCode {
    let cli = cli::Cli::parse();
    match commands::run(cli) {
        Ok(()) => ExitCode::SUCCESS,
        Err(err) => {
            eprintln!("error: {err:#}");
            ExitCode::from(exit_code_for(&err))
        }
    }
}

fn exit_code_for(err: &anyhow::Error) -> u8 {
    match err.downcast_ref::<api::ApiError>() {
        Some(api_err) if api_err.is_auth() => EXIT_AUTH,
        Some(_) => EXIT_API,
        None => EXIT_FAILURE,
    }
}
