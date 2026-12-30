use std::{
    collections::BTreeMap,
    sync::{Arc, Mutex, MutexGuard, PoisonError},
    thread,
    time::{Duration, Instant},
};

use asetek_device::Wheelbase;
use asetek_protocol::{Model, SETTINGS, Settings};
use companion_core::{
    config::{Choice, Config},
    custom, games,
    installed::installed,
    presets,
};
use companion_ipc::{
    Device, Failure, Message, PresetsState, Reply, Request, Setting, Template, VERSION, View,
    build_of,
};

use crate::{
    autostart,
    service::{self, Automation, Event, failure},
    snapshot::Snapshot,
    view,
};

const TICK: Duration = Duration::from_secs(2);
/// Between two searches of the installed games.
const SEARCH: Duration = Duration::from_secs(30);
const FRESH: Duration = Duration::from_millis(1500);

/// What the tray icon has to know.
pub enum Notice {
    Language,
    Quit,
}

pub struct App {
    config: Mutex<Config>,
    /// The configuration file is invalid: it must not be overwritten.
    config_error: Option<Failure>,
    view: Mutex<View>,
    /// One conversation with the wheelbase at a time.
    device: Mutex<()>,
    /// The last wheelbase seen.
    model: Mutex<Option<Model>>,
    /// The last profiles read, maybe by a previous run.
    snapshot: Mutex<Option<Snapshot>>,
    refreshed: Mutex<Option<Instant>>,
    notify: Box<dyn Fn(Notice) + Send + Sync>,
}

fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

fn game(id: &str) -> Result<&'static games::Game, Failure> {
    games::by_id(id).ok_or_else(|| Failure::UnknownGame { name: id.into() })
}

impl App {
    pub fn new(notify: Box<dyn Fn(Notice) + Send + Sync>) -> Arc<Self> {
        let (config, config_error) = match Config::load() {
            Ok(config) => (config, None),
            Err(e) => {
                let off = Config {
                    automatic: false,
                    ..Config::default()
                };
                (off, Some(Failure::other(e)))
            }
        };
        let view = View {
            version: VERSION.into(),
            build: std::env::current_exe().map_or(0, |exe| build_of(&exe)),
            limits: view::limits(),
            message: config_error.clone().map(Message::Failed),
            ..View::default()
        };
        let app = Arc::new(Self {
            config: Mutex::new(config),
            config_error,
            view: Mutex::new(view),
            device: Mutex::default(),
            model: Mutex::default(),
            snapshot: Mutex::new(Snapshot::load()),
            refreshed: Mutex::default(),
            notify,
        });
        app.find_games();
        app.show_snapshot();
        app
    }

    pub fn start(self: &Arc<Self>) {
        let app = self.clone();
        thread::spawn(move || app.watch_games());
        let app = self.clone();
        thread::spawn(move || app.update_presets());
    }

    pub fn language(&self) -> Option<String> {
        lock(&self.config).language.clone()
    }

    pub fn handle(self: &Arc<Self>, request: Request) -> Reply {
        match request {
            Request::State => {
                // Nobody asking: the wheelbase is left alone.
                if lock(&self.refreshed).is_none_or(|at| at.elapsed() > FRESH) {
                    self.refresh(false);
                }
            }
            Request::Refresh => {
                self.find_games();
                self.refresh(true);
            }
            Request::Activate { name, slot } => {
                let done = {
                    let _device = lock(&self.device);
                    match slot {
                        Some(slot) => service::activate_slot(slot, &name),
                        None => {
                            let config = lock(&self.config).clone();
                            service::activate(&companion_core::Target::Named(name), &config)
                        }
                    }
                }?;
                lock(&self.view).message = Some(Message::Switched(done));
                self.refresh(false);
            }
            Request::Assign { game: id, choice } => {
                let game = game(&id)?;
                match &choice {
                    Some(Choice::Asetek { asetek }) if game.preset(asetek).is_none() => {
                        return Err(Failure::PresetUnavailable {
                            name: asetek.clone(),
                        });
                    }
                    Some(Choice::Game { game: other }) => {
                        let other = self::game(other)?;
                        let mut config = lock(&self.config).clone();
                        config.games.extend(choice.clone().map(|c| (id, c)));
                        if config.resolve(game).is_none() {
                            return Err(Failure::Circular {
                                name: other.name.into(),
                            });
                        }
                        self.edit(|current| *current = config)?;
                    }
                    Some(Choice::Custom { .. }) => {
                        self.customize(game, None, &BTreeMap::new())?;
                    }
                    _ => {
                        self.edit(|config| {
                            match choice {
                                Some(choice) => config.games.insert(id, choice),
                                None => config.games.remove(&id),
                            };
                        })?;
                    }
                }
            }
            Request::Customize {
                game: id,
                from,
                settings,
            } => self.customize(game(&id)?, from, &settings)?,
            Request::Set {
                option: Setting::Model(key),
            } => {
                if key
                    .as_deref()
                    .is_some_and(|k| Model::from_preset_key(k).is_none())
                {
                    return Err(Failure::NoModel);
                }
                self.edit(|config| config.model = key)?;
                self.show_snapshot();
            }
            Request::Set {
                option: Setting::Autostart(on),
            } => {
                autostart::set(on).map_err(Failure::other)?;
            }
            Request::Set { option } => {
                self.edit(|config| match option {
                    Setting::Automatic(on) => config.automatic = on,
                    Setting::Recommended(on) => config.recommended = on,
                    Setting::DefaultProfile(name) => config.default_profile = name,
                    Setting::Language(code) => config.language = code,
                    Setting::Theme(theme) => config.theme = theme,
                    Setting::Autostart(_) | Setting::Model(_) => {}
                })?;
                (self.notify)(Notice::Language);
            }
            Request::Quit => {
                let app = self.clone();
                thread::spawn(move || {
                    thread::sleep(Duration::from_millis(200)); // let the reply go
                    app.quit();
                });
            }
        }
        Ok(self.view())
    }

    /// Stops the daemon, but never in the middle of a conversation with the base.
    pub fn quit(&self) {
        let _device = lock(&self.device);
        (self.notify)(Notice::Quit);
        thread::sleep(Duration::from_secs(1));
    }

    fn view(&self) -> View {
        let config = lock(&self.config).clone();
        let mut view = lock(&self.view).clone();
        // However it was installed.
        view.installed.extend(view.running.clone());
        view.installed.sort();
        view.installed.dedup();
        View {
            config,
            autostart: autostart::is_enabled(),
            ..view
        }
    }

    fn find_games(&self) {
        let found = installed().into_iter().map(Into::into).collect();
        lock(&self.view).installed = found;
    }

    fn edit(&self, change: impl FnOnce(&mut Config)) -> Result<(), Failure> {
        if let Some(e) = &self.config_error {
            return Err(e.clone());
        }
        let mut config = lock(&self.config);
        let mut edited = config.clone();
        change(&mut edited);
        edited.save().map_err(Failure::other)?;
        *config = edited;
        Ok(())
    }

    /// Updates the state of the wheelbase. Profiles are read again if asked to,
    /// or if the base was just connected or their number changed.
    fn refresh(&self, full: bool) {
        let devices = asetek_device::connected().unwrap_or_default();
        lock(&self.view).devices = devices.into_iter().map(Device::from).collect();
        if let Err(e) = self.try_refresh(full) {
            if full {
                self.show_snapshot();
            }
            let mut view = lock(&self.view);
            view.base = None;
            view.error = Some(e);
        }
        *lock(&self.refreshed) = Some(Instant::now());
    }

    fn try_refresh(&self, full: bool) -> Result<(), Failure> {
        let known = {
            let view = lock(&self.view);
            view.base.as_ref().map(|_| view.profiles.len())
        };
        let (model, status, stored) = {
            let _device = lock(&self.device);
            let mut base = Wheelbase::open().map_err(failure)?;
            let status = base.status().map_err(failure)?;
            let stale = full || known != Some(status.profile_count.into());
            let stored = stale.then(|| service::read_all(&mut base)).transpose();
            (base.model(), status, stored.map_err(failure)?)
        };
        *lock(&self.model) = Some(model);
        if let Some(stored) = stored {
            let snapshot = Snapshot { model, stored };
            // Without the file, only the next start with the base off shows less.
            let _ = snapshot.save();
            *lock(&self.snapshot) = Some(snapshot);
            self.show_snapshot();
        }
        let mut view = lock(&self.view);
        view.base = Some(view::base(model, &status));
        view.error = None;
        Ok(())
    }

    /// The wheelbase read last, or the one the user told.
    fn known_model(&self) -> Option<Model> {
        let read = lock(&self.snapshot).as_ref().map(|s| s.model);
        read.or_else(|| lock(&self.config).model())
    }

    fn customize(
        &self,
        game: &'static games::Game,
        from: Option<Template>,
        settings: &BTreeMap<String, i32>,
    ) -> Result<(), Failure> {
        if let Some(e) = &self.config_error {
            return Err(e.clone());
        }
        let model = self.known_model().ok_or(Failure::NoModel)?;
        let config = lock(&self.config).clone();
        let asetek = |name: &str| {
            let mut presets = service::load_presets(&config, model).into_iter();
            presets
                .find(|p| p.name == name)
                .ok_or_else(|| Failure::PresetUnavailable { name: name.into() })
        };
        let template = match from {
            Some(Template::Asetek(name)) => asetek(&name)?,
            Some(Template::Custom(id)) => {
                let from = self::game(&id)?;
                custom::load(model, from).ok_or_else(|| Failure::NoCustom {
                    name: from.name.into(),
                })?
            }
            None => match (custom::load(model, game), config.games.get(game.id)) {
                (Some(current), _) => current,
                (None, Some(Choice::Asetek { asetek: name })) => asetek(name)?,
                (None, _) => match game.presets {
                    [(name, _)] => asetek(name)?,
                    _ => {
                        return Err(Failure::NoTemplate {
                            name: game.name.into(),
                        });
                    }
                },
            },
        };
        let mut changes = Settings::new();
        for (name, &value) in settings {
            let id = SETTINGS.iter().find(|s| view::setting(s.1) == name);
            match id {
                Some(&(id, _)) if custom::is_allowed(id, value) => changes.insert(id, value),
                _ => return Err(Failure::BadValue { name: name.clone() }),
            };
        }
        custom::save(model, game, &template, &changes).map_err(Failure::other)?;
        self.edit(|config| {
            config.games.insert(game.id.into(), Choice::CUSTOM);
        })?;
        self.show_snapshot();
        Ok(())
    }

    /// Fills the profiles and the games, which need no connected wheelbase.
    fn show_snapshot(&self) {
        let config = lock(&self.config).clone();
        let model = self.known_model();
        let presets = model.map(|m| service::load_presets(&config, m));
        let customs = model.map(custom::all).unwrap_or_default();
        let (profiles, games) = {
            let snapshot = lock(&self.snapshot);
            let stored = snapshot.as_ref().map_or(&[][..], |s| &s.stored);
            (
                stored.iter().map(view::profile).collect(),
                view::games(&presets.unwrap_or_default(), &customs, stored),
            )
        };
        let mut view = lock(&self.view);
        view.model = model.map(|m| m.preset_key().into());
        view.profiles = profiles;
        view.games = games;
    }

    fn watch_games(&self) {
        let mut automation = Automation::default();
        let mut searched = Instant::now();
        loop {
            if searched.elapsed() > SEARCH {
                self.find_games();
                searched = Instant::now();
            }
            let mut config = lock(&self.config).clone();
            if !config.automatic {
                config.games.clear();
                config.recommended = false;
                config.default_profile = None;
            }
            let events = {
                let _device = lock(&self.device);
                automation.tick(&config)
            };
            for event in events {
                let mut view = lock(&self.view);
                match event {
                    Event::Game(game) => {
                        view.running = game.map(|g| g.id.into());
                        view.message = None;
                    }
                    Event::Switched(s) => view.message = Some(Message::Switched(s)),
                    Event::Failed(e) => view.message = Some(Message::Failed(e)),
                }
            }
            thread::sleep(TICK);
        }
    }

    /// Downloads Asetek's presets at startup, then once a day. Has its own
    /// thread: a slow network must not delay a profile switch.
    fn update_presets(&self) {
        // At startup the base may be off: update what was used before.
        let mut next: Vec<_> = Model::ALL
            .into_iter()
            .filter(|m| presets::is_cached(*m))
            .map(|m| (m, Instant::now()))
            .collect();
        loop {
            if lock(&self.model).is_none() {
                self.refresh(false);
            }
            if let Some(model) = self.known_model()
                && next.iter().all(|(m, _)| *m != model)
            {
                next.push((model, Instant::now()));
            }
            for (model, due) in &mut next {
                if Instant::now() < *due {
                    continue;
                }
                lock(&self.view).presets = PresetsState::Updating;
                let (state, wait) = match presets::update(*model) {
                    Ok(()) => (PresetsState::UpToDate, presets::REFRESH_AFTER),
                    Err(_) => (PresetsState::Offline, Duration::from_secs(300)),
                };
                *due = Instant::now() + wait;
                self.refresh(true);
                lock(&self.view).presets = state;
            }
            thread::sleep(TICK);
        }
    }
}
