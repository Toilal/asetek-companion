use crate::{
    config::{Choice, Config},
    games::{self, Game},
};

#[derive(Clone)]
pub enum Target {
    /// Chosen by the user.
    Named(String),
    /// Asetek's preset of this name.
    Recommended(&'static str),
    /// The user's own profile for this game.
    Custom(&'static Game),
}

fn target(game: &str, config: &Config) -> Option<Target> {
    let (game, choice) = config.resolve(games::by_id(game)?)?;
    match choice {
        Some(Choice::Stored(name)) => return Some(Target::Named(name.clone())),
        Some(Choice::Asetek { asetek }) => return game.preset(asetek).map(Target::Recommended),
        Some(Choice::Custom { custom: true }) => return Some(Target::Custom(game)),
        Some(Choice::Custom { custom: false } | Choice::Game { .. }) | None => {}
    }
    match game.presets {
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
            games: [
                ("acc".into(), Choice::Stored("ACC Soft".into())),
                ("wrc".into(), Choice::CUSTOM),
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
        let show = |s: &Switcher| match s.pending() {
            None => String::new(),
            Some(Target::Named(name)) => name.clone(),
            Some(Target::Recommended(name)) => format!("asetek {name}"),
            Some(Target::Custom(game)) => format!("custom {}", game.id),
        };
        let mut s = Switcher::default();
        assert!(!s.observe(None, &config)); // starting up changes nothing
        assert_eq!(show(&s), "");

        assert!(s.observe(Some("acc"), &config));
        assert_eq!(show(&s), "ACC Soft");
        assert!(!s.observe(Some("acc"), &config));
        assert_eq!(show(&s), "ACC Soft"); // failed: retried
        s.done();
        s.observe(Some("acc"), &config);
        assert_eq!(show(&s), "");

        s.observe(Some("lmu"), &config); // no rule: Asetek's preset
        assert_eq!(show(&s), "asetek Le Mans Ultimate");
        s.observe(Some("iracing"), &config);
        assert_eq!(show(&s), "asetek iRacing - GT");
        s.observe(None, &config);
        s.observe(Some("iracing"), &Config::default()); // several presets: not ours to choose
        assert_eq!(show(&s), "");
        s.observe(Some("wrc"), &config);
        assert_eq!(show(&s), "custom wrc");
        s.observe(Some("ets2"), &config); // no preset
        assert_eq!(show(&s), "");
        s.observe(None, &config);
        assert_eq!(show(&s), "Desk");
    }
}
