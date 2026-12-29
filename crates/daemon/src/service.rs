//! What the daemon does with a wheelbase.

use asetek_device::{Error as DeviceError, Profile, Wheelbase};
use asetek_protocol::{Model, Settings};
use companion_core::{
    Switcher, Target,
    config::Config,
    games::{Detector, Game},
    presets::{self, Match, Preset},
};
use companion_ipc::{Failure, Source, Switched};

pub fn failure(e: DeviceError) -> Failure {
    match e {
        DeviceError::NotFound => Failure::NoBase,
        DeviceError::NoReply => Failure::NoReply,
        DeviceError::NotReady(_) => Failure::NotReady,
        other => Failure::other(other),
    }
}

pub struct Stored {
    pub profile: Profile,
    pub settings: Settings,
}

pub fn read_all(base: &mut Wheelbase) -> Result<Vec<Stored>, DeviceError> {
    let profiles = base.profiles()?;
    profiles
        .into_iter()
        .map(|profile| {
            let settings = base.settings(&profile)?;
            Ok(Stored { profile, settings })
        })
        .collect()
}

pub fn load_presets(config: &Config, model: Model) -> Vec<Preset> {
    presets::all(model, config.presets_dir().as_deref())
}

fn find<'a>(profiles: &'a [Profile], name: &str) -> Result<&'a Profile, Failure> {
    let mut matches = profiles
        .iter()
        .filter(|p| p.name.eq_ignore_ascii_case(name));
    let found = matches
        .next()
        .ok_or_else(|| Failure::NoProfile { name: name.into() })?;
    if matches.next().is_some() {
        return Err(Failure::Ambiguous { name: name.into() });
    }
    Ok(found)
}

fn find_preset<'a>(preset: &Preset, stored: &'a [Stored]) -> Option<(&'a Stored, Match)> {
    let list = stored
        .iter()
        .map(|s| (s.profile.name.as_str(), &s.settings));
    let (i, kind) = presets::find(preset, list)?;
    Some((&stored[i], kind))
}

fn switch(base: &mut Wheelbase, profile: &Profile, source: Source) -> Result<Switched, Failure> {
    let changed = base.activate(profile.index).map_err(failure)?;
    Ok(Switched {
        profile: profile.name.clone(),
        changed,
        source,
    })
}

/// Activates a slot, provided it still holds the profile the user saw.
pub fn activate_slot(index: u16, name: &str) -> Result<Switched, Failure> {
    let mut base = Wheelbase::open().map_err(failure)?;
    let profiles = base.profiles().map_err(failure)?;
    match profiles.iter().find(|p| p.index == index) {
        Some(profile) if profile.name == name => switch(&mut base, profile, Source::Chosen),
        _ => Err(Failure::ProfilesChanged),
    }
}

pub fn activate(target: &Target, config: &Config) -> Result<Switched, Failure> {
    let mut base = Wheelbase::open().map_err(failure)?;
    match target {
        Target::Named(name) => {
            let profiles = base.profiles().map_err(failure)?;
            switch(&mut base, find(&profiles, name)?, Source::Chosen)
        }
        Target::Recommended(name) => {
            let presets = load_presets(config, base.model());
            let preset = presets.iter().find(|p| p.name == *name).ok_or_else(|| {
                Failure::PresetUnavailable {
                    name: (*name).into(),
                }
            })?;
            let stored = read_all(&mut base).map_err(failure)?;
            let (found, kind) =
                find_preset(preset, &stored).ok_or_else(|| Failure::PresetMissing {
                    name: (*name).into(),
                })?;
            let source = match kind {
                Match::Exact => Source::Recommended,
                Match::NameOnly => Source::Modified,
            };
            switch(&mut base, &found.profile, source)
        }
    }
}

pub enum Advice {
    /// Neither on Asetek's server nor in the extra folder.
    Unavailable,
    /// To be imported into the base.
    Missing {
        file: String,
    },
    Ready {
        slot: Profile,
    },
    Modified {
        slot: Profile,
        differences: String,
    },
}

/// Compares each preset recommended for `game` with the base.
pub fn advise(game: &Game, presets: &[Preset], stored: &[Stored]) -> Vec<(&'static str, Advice)> {
    let advice = |name| {
        let Some(preset) = presets.iter().find(|p| p.name == name) else {
            return Advice::Unavailable;
        };
        match find_preset(preset, stored) {
            None => Advice::Missing {
                file: preset.path.display().to_string(),
            },
            Some((s, Match::Exact)) => Advice::Ready {
                slot: s.profile.clone(),
            },
            Some((s, Match::NameOnly)) => Advice::Modified {
                slot: s.profile.clone(),
                differences: presets::differences(preset, &s.settings),
            },
        }
    };
    game.presets
        .iter()
        .map(|&(name, _)| (name, advice(name)))
        .collect()
}

pub enum Event {
    Game(Option<&'static Game>),
    Switched(Switched),
    /// Reported once; the switch is retried on each tick.
    Failed(Failure),
}

#[derive(Default)]
pub struct Automation {
    detector: Detector,
    switcher: Switcher,
    last_error: Option<Failure>,
}

impl Automation {
    /// To be called every couple of seconds.
    pub fn tick(&mut self, config: &Config) -> Vec<Event> {
        let mut events = Vec::new();
        let game = self.detector.running();
        if self.switcher.observe(game.map(|g| g.id), config) {
            self.last_error = None;
            events.push(Event::Game(game));
        }
        let Some(target) = self.switcher.pending() else {
            return events;
        };
        match activate(target, config) {
            Ok(message) => {
                self.switcher.done();
                events.push(Event::Switched(message));
            }
            Err(e) => {
                if self.last_error.as_ref() != Some(&e) {
                    events.push(Event::Failed(e.clone()));
                    self.last_error = Some(e);
                }
            }
        }
        events
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn finds_by_name_and_refuses_ambiguity() {
        let p = |index, name: &str| Profile {
            index,
            name: name.into(),
        };
        let list = [p(0, "ACC"), p(1, "Soft"), p(2, "soft")];
        assert_eq!(find(&list, "acc").unwrap().index, 0);
        assert!(find(&list, "Soft").is_err());
        assert!(find(&list, "LMU").is_err());
    }
}
