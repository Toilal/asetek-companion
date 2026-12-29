//! Fills the [`View`] sent to clients.

use asetek_protocol::{Kind, Model, SETTINGS, Status, is_ui_state};
use companion_core::{games::GAMES, presets::Preset};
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

pub fn profile(stored: &Stored) -> ProfileView {
    let settings = SETTINGS
        .iter()
        .filter(|(id, _)| !is_ui_state(*id))
        .filter_map(|(id, name)| {
            Some((
                name.trim_start_matches("addr_").into(),
                *stored.settings.get(id)?,
            ))
        })
        .collect();
    ProfileView {
        index: stored.profile.index,
        name: stored.profile.name.clone(),
        settings,
    }
}

pub fn games(presets: &[Preset], stored: &[Stored]) -> Vec<GameView> {
    let preset = |(name, advice): (&str, Advice)| {
        let (state, slot, detail) = match advice {
            Advice::Unavailable => (PresetState::Unavailable, None, None),
            Advice::Missing { file } => (PresetState::Missing, None, Some(file)),
            Advice::Ready { slot } => (PresetState::Ready, Some(slot.name), None),
            Advice::Modified { slot, differences } => {
                (PresetState::Modified, Some(slot.name), Some(differences))
            }
        };
        PresetView {
            name: name.into(),
            state,
            slot,
            detail,
        }
    };
    GAMES
        .iter()
        .map(|g| GameView {
            id: g.id.into(),
            name: g.name.into(),
            presets: advise(g, presets, stored).into_iter().map(preset).collect(),
        })
        .collect()
}
