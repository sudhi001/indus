//! The on-disk config file (`~/.indus/config.toml`) holding named credential profiles.

use std::collections::BTreeMap;
use std::fmt;
use std::fs;
use std::io::Write as _;
use std::path::{Path, PathBuf};

use anyhow::{Context as _, bail};
use serde::{Deserialize, Serialize};

/// Overrides the config file location (useful for CI and tests).
pub const CONFIG_ENV: &str = "INDUS_CONFIG";

#[derive(Debug, Default, Serialize, Deserialize)]
pub struct Config {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub default_profile: Option<String>,
    #[serde(default)]
    pub profiles: BTreeMap<String, Profile>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Profile {
    pub storage: Storage,
    /// Package used when a command gets no `--package`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub default_package: Option<String>,
}

/// Where a profile's API key lives.
#[derive(Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(tag = "type", rename_all = "lowercase")]
pub enum Storage {
    /// In the OS keychain, keyed by profile name.
    Keychain,
    /// In plain text in the config file (for CI and headless machines).
    Config { api_key: String },
}

impl Storage {
    pub fn label(&self) -> &'static str {
        match self {
            Self::Keychain => "keychain",
            Self::Config { .. } => "config",
        }
    }
}

impl fmt::Debug for Storage {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Keychain => f.write_str("Keychain"),
            Self::Config { .. } => f.write_str("Config { api_key: <redacted> }"),
        }
    }
}

impl Config {
    /// `$INDUS_CONFIG`, or `~/.indus/config.toml`.
    pub fn path() -> anyhow::Result<PathBuf> {
        if let Some(path) = std::env::var_os(CONFIG_ENV).filter(|p| !p.is_empty()) {
            return Ok(PathBuf::from(path));
        }
        let Some(home) = dirs::home_dir() else {
            bail!("cannot find the home directory; set {CONFIG_ENV} to a config file path");
        };
        Ok(home.join(".indus").join("config.toml"))
    }

    /// Loads the config, treating a missing file as empty.
    pub fn load(path: &Path) -> anyhow::Result<Self> {
        match fs::read_to_string(path) {
            Ok(text) => {
                toml::from_str(&text).with_context(|| format!("parsing {}", path.display()))
            }
            Err(err) if err.kind() == std::io::ErrorKind::NotFound => Ok(Self::default()),
            Err(err) => Err(err).with_context(|| format!("reading {}", path.display())),
        }
    }

    /// Writes the config atomically, readable only by the current user.
    pub fn save(&self, path: &Path) -> anyhow::Result<()> {
        let dir = path.parent().unwrap_or_else(|| Path::new("."));
        fs::create_dir_all(dir).with_context(|| format!("creating {}", dir.display()))?;
        let text = toml::to_string_pretty(self).context("serializing config")?;

        let mut tmp = tempfile::NamedTempFile::new_in(dir)
            .with_context(|| format!("creating temp file in {}", dir.display()))?;
        tmp.write_all(text.as_bytes()).context("writing config")?;
        // NamedTempFile is created with 0600 on Unix, so the API key never hits disk world-readable.
        tmp.persist(path)
            .with_context(|| format!("saving {}", path.display()))?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn round_trips_through_toml() {
        let dir = tempfile::tempdir().expect("temp dir");
        let path = dir.path().join("nested").join("config.toml");

        let mut config = Config {
            default_profile: Some("ci".to_owned()),
            ..Config::default()
        };
        config.profiles.insert(
            "ci".to_owned(),
            Profile {
                storage: Storage::Config {
                    api_key: "k".to_owned(),
                },
                default_package: Some("com.example.app".to_owned()),
            },
        );
        config.save(&path).expect("save");

        let loaded = Config::load(&path).expect("load");
        assert_eq!(loaded.default_profile.as_deref(), Some("ci"));
        let profile = &loaded.profiles["ci"];
        assert_eq!(
            profile.storage,
            Storage::Config {
                api_key: "k".to_owned()
            }
        );
        assert_eq!(profile.default_package.as_deref(), Some("com.example.app"));
    }

    #[test]
    fn missing_file_is_empty_config() {
        let dir = tempfile::tempdir().expect("temp dir");
        let config = Config::load(&dir.path().join("absent.toml")).expect("load");
        assert!(config.profiles.is_empty());
    }

    #[test]
    fn storage_debug_redacts_key() {
        let storage = Storage::Config {
            api_key: "secret".to_owned(),
        };
        assert!(!format!("{storage:?}").contains("secret"));
    }
}
