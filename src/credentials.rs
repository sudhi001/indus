//! Resolving which API key to use, and storing keys in the OS keychain.

use anyhow::{Context as _, bail};

use crate::api::ApiKey;
use crate::config::{Config, Storage};
use crate::package::PackageName;

/// An API key in this variable wins over any profile (handy in CI).
pub const API_KEY_ENV: &str = "INDUS_API_KEY";

/// Where the active key came from.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Source {
    Env,
    Profile { name: String, storage: &'static str },
}

/// The key a command will use, plus the selected profile's default package, if any.
#[derive(Debug)]
pub struct Credentials {
    pub api_key: ApiKey,
    pub source: Source,
    pub default_package: Option<PackageName>,
}

/// Picks credentials: `$INDUS_API_KEY`, then the named profile, then the default profile.
pub fn resolve(profile: Option<&str>, config: &Config) -> anyhow::Result<Credentials> {
    let selected = profile.or(config.default_profile.as_deref());
    let profile_entry = selected.and_then(|name| config.profiles.get(name).map(|p| (name, p)));

    let default_package = match profile_entry.and_then(|(_, p)| p.default_package.as_deref()) {
        Some(raw) => Some(
            raw.parse::<PackageName>()
                .context("profile default_package")?,
        ),
        None => None,
    };

    if let Some(api_key) = std::env::var(API_KEY_ENV)
        .ok()
        .as_deref()
        .and_then(ApiKey::new)
    {
        return Ok(Credentials {
            api_key,
            source: Source::Env,
            default_package,
        });
    }

    let Some(name) = selected else {
        bail!("no credentials: run `indus auth login` or set {API_KEY_ENV}");
    };
    let Some((name, entry)) = profile_entry else {
        bail!("profile {name:?} not found; run `indus auth list` to see profiles");
    };

    let api_key = match &entry.storage {
        Storage::Keychain => keychain::load(name)?,
        Storage::Config { api_key } => ApiKey::new(api_key)
            .with_context(|| format!("profile {name:?} has an empty api_key"))?,
    };
    Ok(Credentials {
        api_key,
        source: Source::Profile {
            name: name.to_owned(),
            storage: entry.storage.label(),
        },
        default_package,
    })
}

#[cfg(feature = "keychain")]
pub mod keychain {
    //! OS keychain access via the `keyring` crate.

    use anyhow::Context as _;

    use crate::api::ApiKey;

    /// Keychain service name; the profile name is the account.
    const SERVICE: &str = "indus-cli";

    fn entry(profile: &str) -> anyhow::Result<keyring::Entry> {
        keyring::Entry::new(SERVICE, profile).context("opening OS keychain")
    }

    pub fn store(profile: &str, key: &ApiKey) -> anyhow::Result<()> {
        entry(profile)?
            .set_password(key.expose())
            .context("saving to OS keychain (use --bypass-keychain on machines without a keychain)")
    }

    pub fn load(profile: &str) -> anyhow::Result<ApiKey> {
        let secret = entry(profile)?
            .get_password()
            .with_context(|| format!("reading profile {profile:?} from OS keychain"))?;
        ApiKey::new(&secret)
            .with_context(|| format!("keychain entry for profile {profile:?} is empty"))
    }

    /// Deletes the entry; a missing entry is not an error.
    pub fn delete(profile: &str) -> anyhow::Result<()> {
        match entry(profile)?.delete_credential() {
            Ok(()) | Err(keyring::Error::NoEntry) => Ok(()),
            Err(err) => Err(err).context("deleting from OS keychain"),
        }
    }
}

#[cfg(not(feature = "keychain"))]
pub mod keychain {
    //! Stand-ins used when built without the `keychain` feature.

    use anyhow::bail;

    use crate::api::ApiKey;

    const UNSUPPORTED: &str =
        "this build has no OS keychain support; use `indus auth login --bypass-keychain`";

    pub fn store(_profile: &str, _key: &ApiKey) -> anyhow::Result<()> {
        bail!(UNSUPPORTED)
    }

    pub fn load(_profile: &str) -> anyhow::Result<ApiKey> {
        bail!(UNSUPPORTED)
    }

    #[expect(
        clippy::unnecessary_wraps,
        reason = "must match the signature of the keychain-enabled version"
    )]
    pub fn delete(_profile: &str) -> anyhow::Result<()> {
        Ok(())
    }
}
