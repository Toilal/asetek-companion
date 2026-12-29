use std::fmt;

use companion_core::config::Config;
use serde::{Deserialize, Serialize};
use thiserror::Error;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "request", rename_all = "snake_case")]
pub enum Request {
    State,
    /// Reads the profiles of the wheelbase again.
    Refresh,
    /// With `slot`, the slot must still hold a profile of this name.
    Activate {
        name: String,
        slot: Option<u16>,
    },
    /// Without `profile`, the game goes back to automatic.
    Assign {
        game: String,
        profile: Option<String>,
    },
    Set {
        option: Setting,
    },
    Quit,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "name", content = "value", rename_all = "snake_case")]
pub enum Setting {
    Automatic(bool),
    Recommended(bool),
    DefaultProfile(Option<String>),
    Language(Option<String>),
    /// Start the daemon with the session.
    Autostart(bool),
}

/// Messages carry a code, so that the interface can translate them.
/// `Display` is the English text of the command line.
#[derive(Debug, Clone, PartialEq, Error, Serialize, Deserialize)]
#[serde(tag = "code", rename_all = "snake_case")]
pub enum Failure {
    #[error("the companion service is not running")]
    NoDaemon,
    #[error("no Asetek wheelbase found (is it powered on?)")]
    NoBase,
    #[error("the wheelbase did not answer")]
    NoReply,
    #[error("the wheelbase is not ready")]
    NotReady,
    #[error("no profile named \"{name}\" in the wheelbase")]
    NoProfile { name: String },
    #[error("several profiles are named \"{name}\": rename one in RaceHub")]
    Ambiguous { name: String },
    #[error("unknown game \"{name}\"")]
    UnknownGame { name: String },
    #[error("Asetek preset \"{name}\" is not available")]
    PresetUnavailable { name: String },
    #[error("Asetek preset \"{name}\" is not in the wheelbase: import it from RaceHub")]
    PresetMissing { name: String },
    #[error("the profiles changed in the wheelbase: refresh and try again")]
    ProfilesChanged,
    #[error("{detail}")]
    Other { detail: String },
}

impl Failure {
    pub fn other(e: impl fmt::Display) -> Self {
        Self::Other {
            detail: format!("{e:#}"),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Source {
    Chosen,
    /// Asetek's preset.
    Recommended,
    /// Asetek's preset, with other settings.
    Modified,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "code", rename = "switched")]
pub struct Switched {
    pub profile: String,
    /// False if the profile was already active.
    pub changed: bool,
    pub source: Source,
}

impl fmt::Display for Switched {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        let state = if self.changed {
            "activated"
        } else {
            "was already active"
        };
        write!(f, "Profile \"{}\" {state}", self.profile)?;
        f.write_str(match self.source {
            Source::Chosen => "",
            Source::Recommended => " (recommended by Asetek)",
            Source::Modified => " (modified since Asetek's preset)",
        })
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(untagged)]
pub enum Message {
    Switched(Switched),
    Failed(Failure),
}

impl fmt::Display for Message {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        match self {
            Self::Switched(s) => s.fmt(f),
            Self::Failed(e) => e.fmt(f),
        }
    }
}

#[derive(Debug, Default, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PresetsState {
    #[default]
    Unknown,
    Updating,
    UpToDate,
    Offline,
}

/// Everything the daemon knows.
#[derive(Debug, Default, Clone, PartialEq, Serialize, Deserialize)]
pub struct View {
    /// Version of the daemon.
    pub version: String,
    pub config: Config,
    pub presets: PresetsState,
    /// The daemon starts with the session.
    pub autostart: bool,
    /// Everything from Asetek that is plugged in.
    pub devices: Vec<Device>,
    /// The last thing the automation did.
    pub message: Option<Message>,
    /// Why there is no `base`.
    pub error: Option<Failure>,
    /// Id of the running game.
    pub running: Option<String>,
    pub base: Option<Base>,
    pub profiles: Vec<ProfileView>,
    pub games: Vec<GameView>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Device {
    pub kind: DeviceKind,
    pub name: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum DeviceKind {
    Wheelbase,
    Wheel,
    Pedals,
    Handbrake,
    Shifter,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Base {
    pub model: String,
    pub max_torque_nm: Option<u16>,
    pub active: u16,
    pub operational: bool,
    pub forces_enabled: bool,
    pub high_torque: bool,
    pub motor_faults: u32,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ProfileView {
    pub index: u16,
    pub name: String,
    pub settings: Vec<(String, i32)>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct GameView {
    pub id: String,
    pub name: String,
    pub presets: Vec<PresetView>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct PresetView {
    pub name: String,
    pub state: PresetState,
    /// Name of the stored profile.
    pub slot: Option<String>,
    /// File to import if missing, differences if modified.
    pub detail: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PresetState {
    Unavailable,
    Missing,
    Ready,
    Modified,
}
