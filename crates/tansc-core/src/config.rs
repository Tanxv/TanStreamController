//! Reading and saving `~/.config/tansc/config.toml`.

use std::collections::{BTreeMap, HashSet};
use std::io::ErrorKind;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::error::{Error, Result};

/// Returns the configuration path (`$XDG_CONFIG_HOME/tansc/config.toml`).
pub fn config_path() -> Result<PathBuf> {
    let base =
        if let Some(dir) = std::env::var_os("XDG_CONFIG_HOME").filter(|value| !value.is_empty()) {
            PathBuf::from(dir)
        } else if let Some(home) = std::env::var_os("HOME").filter(|value| !value.is_empty()) {
            PathBuf::from(home).join(".config")
        } else {
            return Err(Error::NoConfigDir);
        };

    Ok(base.join("tansc").join("config.toml"))
}

/// What to run when one key is pressed.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct KeyAction {
    /// Zero-based key index on the deck.
    pub index: u8,
    /// Shell command executed on press.
    pub command: String,
    /// Optional label drawn on the key.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub title: Option<String>,
    /// Optional icon image file.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub icon: Option<PathBuf>,
}

/// A named set of key bindings.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Profile {
    pub keys: Vec<KeyAction>,
}

/// TanSC configuration file contents.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Config {
    pub brightness: u8,
    /// Name of the profile in use.
    pub profile: String,
    pub profiles: BTreeMap<String, Profile>,
}

impl Default for Config {
    fn default() -> Self {
        Self {
            brightness: 100,
            profile: "default".to_string(),
            profiles: BTreeMap::from([("default".to_string(), Profile::default())]),
        }
    }
}

impl Config {
    /// Loads the user configuration, returning defaults when the file is absent.
    pub fn load() -> Result<Self> {
        Self::load_from(config_path()?)
    }

    pub fn load_from(path: impl AsRef<Path>) -> Result<Self> {
        let text = match std::fs::read_to_string(path) {
            Ok(text) => text,
            Err(error) if error.kind() == ErrorKind::NotFound => return Ok(Self::default()),
            Err(error) => return Err(error.into()),
        };

        let mut config: Config = toml::from_str(&text)?;
        config.brightness = config.brightness.min(100);
        config.validate()?;

        Ok(config)
    }

    /// Saves atomically to the user configuration path.
    pub fn save(&self) -> Result<()> {
        self.save_to(config_path()?)
    }

    pub fn save_to(&self, path: impl AsRef<Path>) -> Result<()> {
        self.validate()?;

        let path = path.as_ref();
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent)?;
        }

        // Write then rename so a crash can never leave a truncated config.
        let temporary = path.with_extension("toml.tmp");
        std::fs::write(&temporary, toml::to_string_pretty(self)?)?;
        std::fs::rename(&temporary, path)?;

        Ok(())
    }

    /// Profile selected by [`Config::profile`], if it exists.
    pub fn active_profile(&self) -> Option<&Profile> {
        self.profiles.get(&self.profile)
    }

    fn validate(&self) -> Result<()> {
        if self.brightness > 100 {
            return Err(Error::Config(format!(
                "brightness {} is outside 0-100",
                self.brightness
            )));
        }

        for (name, profile) in &self.profiles {
            let mut seen = HashSet::new();
            for action in &profile.keys {
                if !seen.insert(action.index) {
                    return Err(Error::Config(format!(
                        "profile `{name}` has duplicate key index {}",
                        action.index
                    )));
                }
            }
        }

        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicU32, Ordering};

    static COUNTER: AtomicU32 = AtomicU32::new(0);

    fn temp_file() -> PathBuf {
        let unique = COUNTER.fetch_add(1, Ordering::Relaxed);
        std::env::temp_dir()
            .join(format!("tansc-core-test-{}-{unique}", std::process::id()))
            .join("config.toml")
    }

    fn cleanup(path: &Path) {
        if let Some(parent) = path.parent() {
            let _ = std::fs::remove_dir_all(parent);
        }
    }

    #[test]
    fn missing_file_returns_defaults() {
        let path = temp_file();
        assert_eq!(Config::load_from(&path).unwrap(), Config::default());
    }

    #[test]
    fn round_trips_through_disk() {
        let path = temp_file();
        let mut config = Config {
            brightness: 70,
            profile: "gaming".to_string(),
            ..Config::default()
        };
        config.profiles.insert(
            "gaming".to_string(),
            Profile {
                keys: vec![KeyAction {
                    index: 0,
                    command: "playerctl play-pause".to_string(),
                    title: Some("Play".to_string()),
                    icon: Some(PathBuf::from("icons/play.png")),
                }],
            },
        );

        config.save_to(&path).unwrap();
        let loaded = Config::load_from(&path).unwrap();

        assert_eq!(loaded, config);
        cleanup(&path);
    }

    #[test]
    fn rejects_duplicate_key_indices() {
        let path = temp_file();
        let config = Config {
            profiles: BTreeMap::from([(
                "default".to_string(),
                Profile {
                    keys: vec![
                        KeyAction {
                            index: 0,
                            command: "first".to_string(),
                            title: None,
                            icon: None,
                        },
                        KeyAction {
                            index: 0,
                            command: "second".to_string(),
                            title: None,
                            icon: None,
                        },
                    ],
                },
            )]),
            ..Config::default()
        };

        assert!(matches!(config.save_to(&path), Err(Error::Config(_))));
        cleanup(&path);
    }

    #[test]
    fn rejects_unknown_fields() {
        let path = temp_file();
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(&path, "brightness = 50\nsurprise = true\n").unwrap();

        assert!(matches!(
            Config::load_from(&path),
            Err(Error::TomlDeserialize(_))
        ));
        cleanup(&path);
    }

    #[test]
    fn clamps_loaded_brightness() {
        let path = temp_file();
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(&path, "brightness = 200\n").unwrap();

        assert_eq!(Config::load_from(&path).unwrap().brightness, 100);
        cleanup(&path);
    }
}
