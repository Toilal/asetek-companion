use std::{collections::BTreeMap, fs, io::ErrorKind, path::PathBuf};

use anyhow::{Context, Result, ensure};
use asetek_protocol::Model;
use serde::{Deserialize, Serialize};

use crate::games::{self, Game};

/// The profile of a game. In the file: `{ custom = true }`,
/// `{ asetek = "iRacing - GT" }`, `{ game = "acc" }`, or the name of a profile of the wheelbase.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(untagged)]
pub enum Choice {
    /// A profile stored in the wheelbase.
    Stored(String),
    /// One of Asetek's presets for this game.
    Asetek { asetek: String },
    /// Whatever another game uses, by id.
    Game { game: String },
    /// The user's own profile for this game.
    Custom { custom: bool },
}

impl Choice {
    pub const CUSTOM: Self = Self::Custom { custom: true };
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Theme {
    Light,
    Dark,
}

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
    /// Colors of the interface. Unset: the system's.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub theme: Option<Theme>,
    /// Extra folder of presets, used when Asetek's server has none or is
    /// unreachable. Unset: the usual RaceHub folder.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub presets_dir: Option<PathBuf>,
    /// Wheelbase the user has, until one is read: see [`Model::preset_key`].
    #[serde(skip_serializing_if = "Option::is_none")]
    pub model: Option<String>,
    /// By game id.
    pub games: BTreeMap<String, Choice>,
}

impl Default for Config {
    fn default() -> Self {
        Self {
            default_profile: None,
            automatic: true,
            recommended: true,
            language: None,
            theme: None,
            presets_dir: None,
            model: None,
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
        for (id, choice) in &config.games {
            let game = games::by_id(id).with_context(|| format!("unknown game \"{id}\""))?;
            match choice {
                Choice::Asetek { asetek } => ensure!(
                    game.preset(asetek).is_some(),
                    "unknown preset \"{asetek}\" for \"{id}\""
                ),
                Choice::Game { game } => {
                    ensure!(games::by_id(game).is_some(), "unknown game \"{game}\"");
                }
                Choice::Stored(_) | Choice::Custom { .. } => {}
            }
        }
        Ok(config)
    }

    /// The game whose profile `game` uses, itself most of the time, and the
    /// choice made for it. None if games follow each other in circles.
    pub fn resolve(&self, game: &'static Game) -> Option<(&'static Game, Option<&Choice>)> {
        let mut current = game;
        for _ in games::GAMES {
            match self.games.get(current.id) {
                Some(Choice::Game { game }) => current = games::by_id(game)?,
                choice => return Some((current, choice)),
            }
        }
        None
    }

    pub fn model(&self) -> Option<Model> {
        Model::from_preset_key(self.model.as_deref()?)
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
            games: [
                ("acc".into(), Choice::Stored("ACC Soft".into())),
                ("lmu".into(), Choice::CUSTOM),
                (
                    "iracing".into(),
                    Choice::Asetek {
                        asetek: "iRacing - GT".into(),
                    },
                ),
            ]
            .into(),
            ..Config::default()
        };
        let text = toml::to_string_pretty(&config).unwrap();
        assert_eq!(Config::parse(&text).unwrap(), config);
        assert!(Config::parse("[games]\nacx = \"ACC\"").is_err());
        assert!(Config::parse("[games]\nacc = { asetek = \"WRC\" }").is_err());
        assert_eq!(Config::parse("").unwrap(), Config::default());
    }

    #[test]
    fn follows_other_games() {
        let text =
            "[games]\nats = { game = \"ets2\" }\nets2 = { game = \"lmu\" }\nlmu = { custom = true }
ac = { game = \"acc\" }\nacc = { game = \"ac\" }";
        let config = Config::parse(text).unwrap();
        let resolve = |id| config.resolve(games::by_id(id).unwrap());
        let (game, choice) = resolve("ats").unwrap();
        assert_eq!((game.id, choice), ("lmu", Some(&Choice::CUSTOM)));
        assert_eq!(resolve("wrc").unwrap().0.id, "wrc");
        assert!(resolve("ac").is_none());
    }
}
