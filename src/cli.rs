//! Command-line interface definition.
//!
//! Doc comments here double as `--help` text, so they stay free of Markdown.

#![expect(
    clippy::doc_markdown,
    reason = "doc comments are rendered as plain --help text"
)]

use std::path::PathBuf;
use std::str::FromStr;

use clap::{Args, Parser, Subcommand};

use crate::api::DEFAULT_BASE_URL;
use crate::artifact::ArtifactKind;
use crate::output::OutputFormat;
use crate::package::PackageName;

#[derive(Debug, Parser)]
#[command(
    name = "indus",
    version,
    about = "Fast, scriptable CLI for the PhonePe (Indus) Appstore developer API",
    long_about = "Fast, scriptable CLI for the PhonePe (Indus) Appstore developer API.\n\n\
        Enable the API and copy your key from Tools & Resources in the developer console \
        (developer.phonepeappstore.com/developer-tools), then run `indus auth login`. \
        In CI, set INDUS_API_KEY instead.",
    propagate_version = true
)]
pub struct Cli {
    #[command(flatten)]
    pub global: GlobalArgs,
    #[command(subcommand)]
    pub command: Command,
}

#[derive(Debug, Args)]
pub struct GlobalArgs {
    /// Output format [default: table on a terminal, json otherwise; env: INDUS_DEFAULT_OUTPUT]
    #[arg(long, short, global = true, value_enum)]
    pub output: Option<OutputFormat>,

    /// Pretty-print JSON output
    #[arg(long, global = true)]
    pub pretty: bool,

    /// Credential profile to use [default: the profile marked default]
    #[arg(long, global = true, env = "INDUS_PROFILE")]
    pub profile: Option<String>,

    /// API base URL (for testing against a mock server)
    #[arg(long, global = true, env = "INDUS_BASE_URL", default_value = DEFAULT_BASE_URL, hide = true)]
    pub base_url: String,
}

#[derive(Debug, Subcommand)]
pub enum Command {
    /// Manage API credentials
    #[command(subcommand)]
    Auth(AuthCommand),
    /// Inspect published apps
    #[command(subcommand)]
    Apps(AppsCommand),
    /// Upload a new build (APK, AAB or APKS) for an app that is already live
    Upload(UploadArgs),
    /// Edit an app's store listing
    #[command(subcommand)]
    Metadata(MetadataCommand),
    /// Manage app reviews
    #[command(subcommand)]
    Review(ReviewCommand),
    /// Print a shell completion script
    Completions {
        #[arg(value_enum)]
        shell: clap_complete::Shell,
    },
    /// Print the version
    Version,
}

#[derive(Debug, Subcommand)]
pub enum AuthCommand {
    /// Save an API key as a named profile (reads the key from a prompt or stdin)
    Login(LoginArgs),
    /// Remove a profile and its stored key
    Logout {
        /// Profile to remove [default: the active profile]
        #[arg(long)]
        name: Option<String>,
    },
    /// List saved profiles
    List,
    /// Make a profile the default
    Use {
        /// Profile name
        name: String,
    },
    /// Show which credentials are active
    Status {
        /// Also call the API to check that the key works
        #[arg(long)]
        validate: bool,
        #[command(flatten)]
        package: PackageArg,
    },
}

#[derive(Debug, Args)]
pub struct LoginArgs {
    /// Profile name
    #[arg(long, default_value = "default")]
    pub name: String,

    /// Package used when commands get no --package
    #[arg(long)]
    pub default_package: Option<PackageName>,

    /// Store the key in plain text in the config file instead of the OS keychain
    #[arg(long)]
    pub bypass_keychain: bool,

    /// Do not make this the default profile (the first profile is always the default)
    #[arg(long)]
    pub no_default: bool,
}

#[derive(Debug, Subcommand)]
pub enum AppsCommand {
    /// Show an app's details: listing texts, category, developer, status
    Details(PackageArg),
    /// Show installs, installs in the last 24 hours, update count and rating
    Stats(PackageArg),
    /// List every version of the app, with the ids `indus review cancel` needs
    Versions(PackageArg),
    /// List submitted APKs: version code, SDK levels, review state, rollout percentage
    Apks(PackageArg),
}

#[derive(Debug, Subcommand)]
pub enum MetadataCommand {
    /// Replace the title and/or description in one or more languages
    Update(MetadataUpdateArgs),
}

#[derive(Debug, Args)]
#[command(group(
    clap::ArgGroup::new("texts")
        .required(true)
        .multiple(true)
        .args(["title", "description", "description_file"])
))]
pub struct MetadataUpdateArgs {
    #[command(flatten)]
    pub package: PackageArg,

    /// Title in one language, as LANG=TEXT (e.g. en="My App"). Repeat for more languages
    #[arg(long, value_name = "LANG=TEXT")]
    pub title: Vec<LangValue>,

    /// Description in one language, as LANG=TEXT. Repeat for more languages
    #[arg(long, value_name = "LANG=TEXT")]
    pub description: Vec<LangValue>,

    /// Description read from a file, as LANG=PATH (e.g. hi=listing/hi.txt). Repeatable
    #[arg(long, value_name = "LANG=PATH")]
    pub description_file: Vec<LangValue>,

    /// Country code sent with every text
    #[arg(long, default_value = "IN")]
    pub country: String,

    /// Print the request body without sending it
    #[arg(long)]
    pub dry_run: bool,
}

/// A `LANG=VALUE` pair such as `en=My App`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LangValue {
    pub language: String,
    pub value: String,
}

impl FromStr for LangValue {
    type Err = String;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        let Some((language, value)) = s.split_once('=') else {
            return Err(format!("expected LANG=VALUE, got {s:?}"));
        };
        let language = language.trim();
        let valid_language = !language.is_empty()
            && language.len() <= 8
            && language
                .chars()
                .all(|c| c.is_ascii_alphabetic() || c == '-');
        if !valid_language {
            return Err(format!("{language:?} is not a language code like en or hi"));
        }
        if value.trim().is_empty() {
            return Err(format!("empty value for language {language:?}"));
        }
        Ok(Self {
            language: language.to_ascii_lowercase(),
            value: value.to_owned(),
        })
    }
}

#[derive(Debug, Subcommand)]
pub enum ReviewCommand {
    /// Cancel the review of a version that is in review
    Cancel {
        #[command(flatten)]
        package: PackageArg,
        /// Version id to cancel (the `_id` column of `indus apps versions`)
        #[arg(long)]
        id: String,
    },
}

#[derive(Debug, Args)]
pub struct PackageArg {
    /// Android package name, e.g. com.example.app [default: the profile's default package]
    #[arg(long, short, env = "INDUS_PACKAGE")]
    pub package: Option<PackageName>,
}

#[derive(Debug, Args)]
pub struct UploadArgs {
    /// Build file to upload (.apk, .aab or .apks)
    pub file: PathBuf,

    /// Build type [default: from the file extension]
    #[arg(long = "type", short = 't', value_enum)]
    pub kind: Option<ArtifactKind>,

    #[command(flatten)]
    pub package: PackageArg,

    /// Release notes for this version
    #[arg(long, short = 'n', conflicts_with_all = ["release_notes_file", "stream"])]
    pub release_notes: Option<String>,

    /// Read release notes from a file
    #[arg(long, conflicts_with = "stream")]
    pub release_notes_file: Option<PathBuf>,

    /// Stream the raw file with the V3 upload API (APK/APKS only; no release notes or keystore)
    #[arg(long)]
    pub stream: bool,

    #[command(flatten)]
    pub signing: SigningArgs,

    /// Validate inputs and print what would be uploaded, without uploading
    #[arg(long)]
    pub dry_run: bool,
}

/// Signing keystore for AAB/APKS uploads. Prefer the environment variables for secrets.
#[derive(Debug, Args)]
#[command(next_help_heading = "Signing (AAB/APKS)")]
pub struct SigningArgs {
    /// Keystore file (.jks / .keystore)
    #[arg(long, env = "INDUS_KEYSTORE", conflicts_with = "keystore_base64")]
    pub keystore: Option<PathBuf>,

    /// Base64-encoded keystore, convenient for CI secrets
    #[arg(long, env = "INDUS_KEYSTORE_BASE64", hide_env_values = true)]
    pub keystore_base64: Option<String>,

    /// Keystore password
    #[arg(long, env = "INDUS_KEYSTORE_PASSWORD", hide_env_values = true)]
    pub keystore_password: Option<String>,

    /// Key alias
    #[arg(long, env = "INDUS_KEY_ALIAS")]
    pub key_alias: Option<String>,

    /// Key password
    #[arg(long, env = "INDUS_KEY_PASSWORD", hide_env_values = true)]
    pub key_password: Option<String>,
}

#[cfg(test)]
mod tests {
    use clap::CommandFactory as _;

    use super::*;

    #[test]
    fn cli_definition_is_consistent() {
        Cli::command().debug_assert();
    }

    #[test]
    fn parses_lang_value_pairs() {
        assert_eq!(
            "EN=My App = Best".parse::<LangValue>(),
            Ok(LangValue {
                language: "en".to_owned(),
                value: "My App = Best".to_owned(),
            })
        );
        for bad in ["no-equals", "=text", "en=", "en us=x", "toolonglang=x"] {
            assert!(bad.parse::<LangValue>().is_err(), "should reject {bad:?}");
        }
    }
}
