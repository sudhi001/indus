//! `indus auth …`

use std::io::{self, IsTerminal as _, Read as _};

use anyhow::{Context as _, bail};
use serde_json::{Value, json};

use crate::api::{ApiKey, AppResource, Client};
use crate::cli::{AuthCommand, GlobalArgs, LoginArgs, PackageArg};
use crate::config::{Config, Profile, Storage};
use crate::credentials::{self, Source, keychain};

pub fn run(cmd: AuthCommand, global: &GlobalArgs) -> anyhow::Result<()> {
    match cmd {
        AuthCommand::Login(args) => login(args),
        AuthCommand::Logout { name } => logout(name.or_else(|| global.profile.clone())),
        AuthCommand::List => list(global),
        AuthCommand::Use { name } => use_profile(&name),
        AuthCommand::Status { validate, package } => status(validate, package, global),
    }
}

fn login(args: LoginArgs) -> anyhow::Result<()> {
    let path = Config::path()?;
    let mut config = Config::load(&path)?;
    let api_key = read_api_key()?;

    let previous = config.profiles.get(&args.name).map(|p| p.storage.clone());
    let storage = if args.bypass_keychain {
        if previous == Some(Storage::Keychain) {
            keychain::delete(&args.name)?;
        }
        Storage::Config {
            api_key: api_key.expose().to_owned(),
        }
    } else {
        keychain::store(&args.name, &api_key)?;
        Storage::Keychain
    };
    let storage_label = storage.label();

    let make_default = !args.no_default || config.default_profile.is_none();
    config.profiles.insert(
        args.name.clone(),
        Profile {
            storage,
            default_package: args.default_package.map(|p| p.to_string()),
        },
    );
    if make_default {
        config.default_profile = Some(args.name.clone());
    }
    config.save(&path)?;

    eprintln!(
        "Saved profile {:?} ({storage_label}) in {}{}",
        args.name,
        path.display(),
        if make_default { " as the default" } else { "" }
    );
    eprintln!("Check it with: indus auth status --validate --package <your.package>");
    Ok(())
}

/// Prompts on a terminal; otherwise reads the whole of stdin (`echo $KEY | indus auth login`).
fn read_api_key() -> anyhow::Result<ApiKey> {
    let raw = if io::stdin().is_terminal() {
        rpassword::prompt_password("Indus API key (from the Developer Tools page): ")
            .context("reading API key")?
    } else {
        let mut buf = String::new();
        io::stdin()
            .read_to_string(&mut buf)
            .context("reading API key from stdin")?;
        buf
    };
    ApiKey::new(&raw).context("API key is empty")
}

fn logout(name: Option<String>) -> anyhow::Result<()> {
    let path = Config::path()?;
    let mut config = Config::load(&path)?;
    let Some(name) = name.or_else(|| config.default_profile.clone()) else {
        bail!("no profile to log out of; pass --name");
    };
    let Some(profile) = config.profiles.remove(&name) else {
        bail!("profile {name:?} not found");
    };
    if profile.storage == Storage::Keychain {
        keychain::delete(&name)?;
    }
    if config.default_profile.as_deref() == Some(name.as_str()) {
        config.default_profile = None;
    }
    config.save(&path)?;
    eprintln!("Removed profile {name:?}");
    Ok(())
}

fn list(global: &GlobalArgs) -> anyhow::Result<()> {
    let config = Config::load(&Config::path()?)?;
    let rows: Vec<Value> = config
        .profiles
        .iter()
        .map(|(name, profile)| {
            json!({
                "name": name,
                "default": config.default_profile.as_deref() == Some(name.as_str()),
                "storage": profile.storage.label(),
                "default_package": profile.default_package,
            })
        })
        .collect();
    if rows.is_empty() {
        eprintln!("No profiles yet. Run `indus auth login`.");
    }
    super::print(&Value::Array(rows), global);
    Ok(())
}

fn use_profile(name: &str) -> anyhow::Result<()> {
    let path = Config::path()?;
    let mut config = Config::load(&path)?;
    if !config.profiles.contains_key(name) {
        bail!("profile {name:?} not found; run `indus auth list` to see profiles");
    }
    config.default_profile = Some(name.to_owned());
    config.save(&path)?;
    eprintln!("Default profile is now {name:?}");
    Ok(())
}

fn status(validate: bool, package: PackageArg, global: &GlobalArgs) -> anyhow::Result<()> {
    let config_path = Config::path()?;
    let config = Config::load(&config_path)?;
    let creds = credentials::resolve(global.profile.as_deref(), &config)?;

    let (profile, storage) = match &creds.source {
        Source::Env => (Value::Null, credentials::API_KEY_ENV.to_owned()),
        Source::Profile { name, storage } => (json!(name), (*storage).to_owned()),
    };
    let mut report = json!({
        "profile": profile,
        "key_source": storage,
        "default_package": creds.default_package.as_ref().map(ToString::to_string),
        "config": config_path.display().to_string(),
        "base_url": global.base_url,
    });

    if validate {
        let package = super::require_package(package.package, &creds)?;
        let client = Client::new(&global.base_url, creds.api_key.clone())?;
        let published = match client.app(AppResource::Details, &package) {
            Ok(_) => true,
            // The server recognised the key and the app; it just isn't live yet.
            Err(err) if err.is_app_not_published() => false,
            Err(err) => {
                return Err(anyhow::Error::new(err)
                    .context(format!("validating the key against {package}")));
            }
        };
        report["validated_with"] = json!(package.to_string());
        report["valid"] = json!(true);
        report["app_published"] = json!(published);
    }
    super::print(&report, global);
    Ok(())
}
