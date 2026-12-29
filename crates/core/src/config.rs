use std::{collections::BTreeMap, fs, io::ErrorKind, path::PathBuf};

use anyhow::{Context, Result, ensure};
use serde::{Deserialize, Serialize};

use crate::games;

/// Profiles are referenced by name: slot numbers move when one is deleted.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields, default)]
pub struct Config {
    /// Applied when the game exits. Unset: keep the game's profile.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub default_profile: Option<String>,
    /// Switch profiles as games start and stop.
    pub automatic: bool,
    /// For games without a profile below, use the one Asetek recommends.
    pub recommended: bool,
    /// Language of the interface. Unset: the system's.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub language: Option<String>,
    /// Extra folder of presets, used when Asetek's server has none or is
    /// unreachable. Unset: the usual RaceHub folder.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub presets_dir: Option<PathBuf>,
    /// Game id -> profile name.
    pub games: BTreeMap<String, String>,
}

impl Default for Config {
    fn default() -> Self {
        Self {
            default_profile: None,
            automatic: true,
            recommended: true,
            language: None,
            presets_dir: None,
            games: BTreeMap::new(),
        }
    }
}

pub fn path() -> Result<PathBuf> {
    Ok(directories::ProjectDirs::from("", "", "asetek-companion")
        .context("no home directory")?
        .config_dir()
        .join("config.toml"))
}

impl Config {
    pub fn load() -> Result<Self> {
        let path = path()?;
        match fs::read_to_string(&path) {
            Ok(text) => Self::parse(&text).with_context(|| format!("in {}", path.display())),
            Err(e) if e.kind() == ErrorKind::NotFound => Ok(Self::default()),
            Err(e) => Err(e).with_context(|| format!("reading {}", path.display())),
        }
    }

    fn parse(text: &str) -> Result<Self> {
        let config: Self = toml::from_str(text)?;
        for id in config.games.keys() {
            ensure!(games::by_id(id).is_some(), "unknown game \"{id}\"");
        }
        Ok(config)
    }

    pub fn presets_dir(&self) -> Option<PathBuf> {
        self.presets_dir.clone().or_else(|| {
            let dirs = directories::UserDirs::new()?;
            Some(
                dirs.document_dir()?
                    .join("RaceHub Profiles")
                    .join("Wheelbase"),
            )
        })
    }

    pub fn save(&self) -> Result<()> {
        let path = path()?;
        fs::create_dir_all(path.parent().context("no config directory")?)?;
        fs::write(&path, toml::to_string_pretty(self)?)
            .with_context(|| format!("writing {}", path.display()))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn round_trips_and_rejects_typos() {
        let config = Config {
            default_profile: Some("Soft".into()),
            games: [("acc".into(), "ACC Soft".into())].into(),
            ..Config::default()
        };
        let text = toml::to_string_pretty(&config).unwrap();
        assert_eq!(Config::parse(&text).unwrap(), config);
        assert!(Config::parse("[games]\nacx = \"ACC\"").is_err());
        assert_eq!(Config::parse("").unwrap(), Config::default());
    }
}
