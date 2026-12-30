//! Fills the [`View`] sent to clients.

use asetek_protocol::{Kind, Model, SETTINGS, Settings, Status, is_ui_state};
use companion_core::{
    custom::LIMITS,
    games::{GAMES, Game},
    presets::Preset,
};
use companion_ipc::{Base, Device, DeviceKind, GameView, PresetState, PresetView, ProfileView};

use crate::service::{Advice, Stored, advise};

pub fn device((kind, name): (Kind, &str)) -> Device {
    let kind = match kind {
        Kind::Wheelbase => DeviceKind::Wheelbase,
        Kind::Wheel => DeviceKind::Wheel,
        Kind::Pedals => DeviceKind::Pedals,
        Kind::Handbrake => DeviceKind::Handbrake,
        Kind::Shifter => DeviceKind::Shifter,
    };
    Device {
        kind,
        name: name.into(),
    }
}

pub fn base(model: Model, status: &Status) -> Base {
    Base {
        model: model.name().into(),
        max_torque_nm: model.max_torque_nm(),
        active: status.active_profile,
        operational: status.operational(),
        forces_enabled: status.forces_enabled(),
        high_torque: status.high_torque(),
        motor_faults: status.motor_faults,
    }
}

/// Name of a setting outside of the protocol.
pub fn setting(name: &str) -> &str {
    name.trim_start_matches("addr_")
}

fn settings(settings: &Settings) -> Vec<(String, i32)> {
    SETTINGS
        .iter()
        .filter(|(id, _)| !is_ui_state(*id))
        .filter_map(|(id, name)| Some((setting(name).into(), *settings.get(id)?)))
        .collect()
}

pub fn profile(stored: &Stored) -> ProfileView {
    ProfileView {
        index: stored.profile.index,
        name: stored.profile.name.clone(),
        settings: settings(&stored.settings),
    }
}

pub fn limits() -> Vec<(String, i32, i32)> {
    let name = |id| SETTINGS.iter().find(|s| s.0 == id).map(|s| setting(s.1));
    LIMITS
        .iter()
        .filter_map(|&(id, min, max)| Some((name(id)?.into(), min, max)))
        .collect()
}

fn preset(name: &str, preset: Option<&Preset>, stored: &[Stored]) -> PresetView {
    let (state, slot, detail) = match preset.map(|p| advise(p, stored)) {
        None => (PresetState::Unavailable, None, None),
        Some(Advice::Missing) => (PresetState::Missing, None, None),
        Some(Advice::Ready { slot }) => (PresetState::Ready, Some(slot.name), None),
        Some(Advice::Modified { slot, differences }) => {
            (PresetState::Modified, Some(slot.name), Some(differences))
        }
    };
    PresetView {
        name: name.into(),
        state,
        slot,
        detail,
        file: preset.map(|p| p.path.display().to_string()),
        settings: preset.map(|p| settings(&p.settings)).unwrap_or_default(),
    }
}

pub fn games(
    presets: &[Preset],
    customs: &[(&'static Game, Preset)],
    stored: &[Stored],
) -> Vec<GameView> {
    let asetek = |name: &str| preset(name, presets.iter().find(|p| p.name == name), stored);
    GAMES
        .iter()
        .map(|g| GameView {
            id: g.id.into(),
            name: g.name.into(),
            presets: g.presets.iter().map(|(name, _)| asetek(name)).collect(),
            custom: customs
                .iter()
                .find(|(game, _)| game.id == g.id)
                .map(|(_, p)| preset(&p.name, Some(p), stored)),
        })
        .collect()
}
