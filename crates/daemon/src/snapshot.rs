//! The last profiles read from a wheelbase, kept on disk so that games can be
//! set up while it is off. Only for display: a switch always reads the base.

use std::{fs, path::PathBuf};

use anyhow::{Context, Result};
use asetek_device::Profile;
use asetek_protocol::{Model, Settings};
use serde::{Deserialize, Serialize};

use crate::service::Stored;

pub struct Snapshot {
    pub model: Model,
    pub stored: Vec<Stored>,
}

#[derive(Serialize, Deserialize)]
struct File {
    model: String,
    profiles: Vec<Entry>,
}

#[derive(Serialize, Deserialize)]
struct Entry {
    index: u16,
    name: String,
    settings: Settings,
}

fn path() -> Option<PathBuf> {
    let dirs = directories::ProjectDirs::from("", "", "asetek-companion")?;
    Some(dirs.cache_dir().join("wheelbase.json"))
}

impl Snapshot {
    /// None if no wheelbase was ever read, or if the file is unusable.
    pub fn load() -> Option<Self> {
        Self::parse(&fs::read_to_string(path()?).ok()?)
    }

    pub fn save(&self) -> Result<()> {
        let path = path().context("no cache folder")?;
        fs::create_dir_all(path.parent().context("no cache folder")?)?;
        Ok(fs::write(path, self.to_json()?)?)
    }

    fn parse(text: &str) -> Option<Self> {
        let file: File = serde_json::from_str(text).ok()?;
        let model = Model::from_preset_key(&file.model)?;
        let stored = file
            .profiles
            .into_iter()
            .map(|e| Stored {
                profile: Profile {
                    index: e.index,
                    name: e.name,
                },
                settings: e.settings,
            })
            .collect();
        Some(Self { model, stored })
    }

    fn to_json(&self) -> Result<String> {
        let profiles = self
            .stored
            .iter()
            .map(|s| Entry {
                index: s.profile.index,
                name: s.profile.name.clone(),
                settings: s.settings.clone(),
            })
            .collect();
        Ok(serde_json::to_string(&File {
            model: self.model.preset_key().into(),
            profiles,
        })?)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn round_trips_and_ignores_unusable_files() {
        let snapshot = Snapshot {
            model: Model::LaPrima,
            stored: vec![Stored {
                profile: Profile {
                    index: 3,
                    name: "ACC \"Soft\"".into(),
                },
                settings: [(1, -5), (40, 900)].into(),
            }],
        };
        let read = Snapshot::parse(&snapshot.to_json().unwrap()).unwrap();
        assert_eq!(read.model, Model::LaPrima);
        assert_eq!(read.stored.len(), 1);
        assert_eq!(read.stored[0].profile, snapshot.stored[0].profile);
        assert_eq!(read.stored[0].settings, snapshot.stored[0].settings);

        assert!(Snapshot::parse("").is_none());
        assert!(Snapshot::parse(r#"{"model":"Other","profiles":[]}"#).is_none());
    }
}
