//! Command dispatch and helpers shared by the subcommands.

mod apps;
mod auth;
mod metadata;
mod review;
mod upload;

use std::io;

use anyhow::Context as _;
use clap::CommandFactory as _;
use serde_json::Value;

use crate::api::Client;
use crate::cli::{Cli, Command, GlobalArgs};
use crate::config::Config;
use crate::credentials::{self, Credentials};
use crate::output::{self, JsonStyle, OutputFormat};
use crate::package::PackageName;

pub fn run(cli: Cli) -> anyhow::Result<()> {
    let Cli { global, command } = cli;
    match command {
        Command::Auth(cmd) => auth::run(cmd, &global),
        Command::Apps(cmd) => apps::run(cmd, &global),
        Command::Upload(args) => upload::run(args, &global),
        Command::Metadata(cmd) => metadata::run(cmd, &global),
        Command::Review(cmd) => review::run(cmd, &global),
        Command::Completions { shell } => {
            clap_complete::generate(shell, &mut Cli::command(), "indus", &mut io::stdout());
            Ok(())
        }
        Command::Version => {
            println!("indus {}", env!("CARGO_PKG_VERSION"));
            Ok(())
        }
    }
}

/// Loads config and credentials and builds an API client.
fn connect(global: &GlobalArgs) -> anyhow::Result<(Client, Credentials)> {
    let config = Config::load(&Config::path()?)?;
    let creds = credentials::resolve(global.profile.as_deref(), &config)?;
    let client = Client::new(&global.base_url, creds.api_key.clone())?;
    Ok((client, creds))
}

/// `--package`, else the profile's default package.
fn require_package(flag: Option<PackageName>, creds: &Credentials) -> anyhow::Result<PackageName> {
    flag.or_else(|| creds.default_package.clone()).context(
        "no package: pass --package, set INDUS_PACKAGE, \
         or save one with `indus auth login --default-package`",
    )
}

/// Prints a result to stdout in the selected format.
fn print(value: &Value, global: &GlobalArgs) {
    let format = OutputFormat::resolve(global.output);
    let style = if global.pretty {
        JsonStyle::Pretty
    } else {
        JsonStyle::Compact
    };
    println!("{}", output::render(value, format, style));
}
