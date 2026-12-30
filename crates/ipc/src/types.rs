use std::{collections::BTreeMap, fmt};

use asetek_protocol::Kind;
pub use companion_core::config::{Choice, Config, Theme};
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
    /// Without `choice`, the game goes back to automatic. A custom profile that
    /// does not exist yet starts as a copy of Asetek's.
    Assign {
        game: String,
        choice: Option<Choice>,
    },
    /// Edits the custom profile of a game, and chooses it. With `from`, it starts
    /// again from a copy of that profile.
    Customize {
        game: String,
        from: Option<Template>,
        settings: BTreeMap<String, i32>,
    },
    Set {
        option: Setting,
    },
    Quit,
}

/// What a custom profile is copied from.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Template {
    /// One of Asetek's presets, by name.
    Asetek(String),
    /// The custom profile of this game.
    Custom(String),
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "name", content = "value", rename_all = "snake_case")]
pub enum Setting {
    Automatic(bool),
    Recommended(bool),
    DefaultProfile(Option<String>),
    Language(Option<String>),
    Theme(Option<Theme>),
    /// Wheelbase the user has, until one is read.
    Model(Option<String>),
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
    #[error("the custom profile \"{name}\" is not in the wheelbase: import it from RaceHub")]
    CustomMissing { name: String },
    #[error("there is no custom profile for \"{name}\" yet")]
    NoCustom { name: String },
    #[error("choose what to copy the custom profile of \"{name}\" from")]
    NoTemplate { name: String },
    #[error("\"{name}\" already uses the profile of this game")]
    Circular { name: String },
    #[error("the value of \"{name}\" is not allowed")]
    BadValue { name: String },
    #[error("connect the wheelbase once, or tell which one you have")]
    NoModel,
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
    /// The user's own profile, edited since it was imported.
    CustomOutdated,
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
            Source::CustomOutdated => " (an older version: import it again from RaceHub)",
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
    /// See [`build_of`](crate::build_of).
    #[serde(default)]
    pub build: u64,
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
    /// Ids of the games found on this computer.
    #[serde(default)]
    pub installed: Vec<String>,
    /// Id of the running game.
    pub running: Option<String>,
    pub base: Option<Base>,
    /// The wheelbase read last, or the one the user told.
    pub model: Option<String>,
    /// What custom profiles can change: setting, minimum, maximum.
    pub limits: Vec<(String, i32, i32)>,
    /// Without a `base`, those read last. Empty if none was ever read.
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

impl From<(Kind, &str)> for Device {
    fn from((kind, name): (Kind, &str)) -> Self {
        let kind = match kind {
            Kind::Wheelbase => DeviceKind::Wheelbase,
            Kind::Wheel => DeviceKind::Wheel,
            Kind::Pedals => DeviceKind::Pedals,
            Kind::Handbrake => DeviceKind::Handbrake,
            Kind::Shifter => DeviceKind::Shifter,
        };
        Self {
            kind,
            name: name.into(),
        }
    }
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
    /// Asetek's.
    pub presets: Vec<PresetView>,
    pub custom: Option<PresetView>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct PresetView {
    pub name: String,
    pub state: PresetState,
    /// Name of the stored profile.
    pub slot: Option<String>,
    /// Differences if modified.
    pub detail: Option<String>,
    /// To be imported with RaceHub.
    pub file: Option<String>,
    pub settings: Vec<(String, i32)>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PresetState {
    Unavailable,
    Missing,
    Ready,
    Modified,
}
