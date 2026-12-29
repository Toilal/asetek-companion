use crate::{config::Config, games};

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Target {
    /// Chosen by the user.
    Named(String),
    /// Asetek's preset of this name.
    Recommended(&'static str),
}

fn target(game: &str, config: &Config) -> Option<Target> {
    if let Some(name) = config.games.get(game) {
        return Some(Target::Named(name.clone()));
    }
    match games::by_id(game)?.presets {
        [(preset, _)] if config.recommended => Some(Target::Recommended(preset)),
        _ => None,
    }
}

/// Decides when to switch. Acts only when the game changes, so a profile
/// picked by hand during a session is left alone.
#[derive(Default)]
pub struct Switcher {
    game: Option<&'static str>,
    pending: Option<Target>,
}

impl Switcher {
    /// Records the running game. Returns whether it changed.
    pub fn observe(&mut self, game: Option<&'static str>, config: &Config) -> bool {
        if game == self.game {
            return false;
        }
        self.game = game;
        self.pending = match game {
            Some(id) => target(id, config),
            None => config.default_profile.clone().map(Target::Named),
        };
        true
    }

    /// The profile still to apply. Stays set until [`Self::done`], so that a
    /// base that is off or busy is retried.
    pub fn pending(&self) -> Option<&Target> {
        self.pending.as_ref()
    }

    pub fn done(&mut self) {
        self.pending = None;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn switches_once_per_game_change() {
        let config = Config {
            default_profile: Some("Desk".into()),
            games: [("acc".into(), "ACC Soft".into())].into(),
            ..Config::default()
        };
        let named = |name: &str| Target::Named(name.into());
        let mut s = Switcher::default();
        assert!(!s.observe(None, &config)); // starting up changes nothing
        assert_eq!(s.pending(), None);

        assert!(s.observe(Some("acc"), &config));
        assert_eq!(s.pending(), Some(&named("ACC Soft")));
        assert!(!s.observe(Some("acc"), &config));
        assert_eq!(s.pending(), Some(&named("ACC Soft"))); // failed: retried
        s.done();
        s.observe(Some("acc"), &config);
        assert_eq!(s.pending(), None);

        s.observe(Some("lmu"), &config); // no rule: Asetek's preset
        assert_eq!(s.pending(), Some(&Target::Recommended("Le Mans Ultimate")));
        s.observe(Some("iracing"), &config); // several presets: not ours to choose
        assert_eq!(s.pending(), None);
        s.observe(Some("ets2"), &config); // no preset
        assert_eq!(s.pending(), None);
        s.observe(None, &config);
        assert_eq!(s.pending(), Some(&named("Desk")));
    }
}
