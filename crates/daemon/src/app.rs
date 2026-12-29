use std::{
    sync::{Arc, Mutex, MutexGuard, PoisonError},
    thread,
    time::{Duration, Instant},
};

use asetek_device::Wheelbase;
use asetek_protocol::Model;
use companion_core::{config::Config, games, presets};
use companion_ipc::{Failure, Message, PresetsState, Reply, Request, Setting, View};

use crate::{
    autostart,
    service::{self, Automation, Event, failure},
    view,
};

const TICK: Duration = Duration::from_secs(2);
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
    refreshed: Mutex<Option<Instant>>,
    notify: Box<dyn Fn(Notice) + Send + Sync>,
}

fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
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
            version: env!("CARGO_PKG_VERSION").into(),
            message: config_error.clone().map(Message::Failed),
            ..View::default()
        };
        Arc::new(Self {
            config: Mutex::new(config),
            config_error,
            view: Mutex::new(view),
            device: Mutex::default(),
            model: Mutex::default(),
            refreshed: Mutex::default(),
            notify,
        })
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
            Request::Refresh => self.refresh(true),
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
            Request::Assign { game, profile } => {
                if games::by_id(&game).is_none() {
                    return Err(Failure::UnknownGame { name: game });
                }
                self.edit(|config| {
                    match profile {
                        Some(profile) => config.games.insert(game, profile),
                        None => config.games.remove(&game),
                    };
                })?;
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
                    Setting::Autostart(_) => {}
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
        View {
            config,
            autostart: autostart::is_enabled(),
            ..lock(&self.view).clone()
        }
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
        lock(&self.view).devices = devices.into_iter().map(view::device).collect();
        if let Err(e) = self.try_refresh(full) {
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
        let read = stored.map(|stored| {
            let presets = service::load_presets(&lock(&self.config).clone(), model);
            (
                stored.iter().map(view::profile).collect(),
                view::games(&presets, &stored),
            )
        });
        let mut view = lock(&self.view);
        if let Some((profiles, games)) = read {
            view.profiles = profiles;
            view.games = games;
        }
        view.base = Some(view::base(model, &status));
        view.error = None;
        Ok(())
    }

    fn watch_games(&self) {
        let mut automation = Automation::default();
        loop {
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
            let model = *lock(&self.model);
            match model {
                None => self.refresh(false),
                Some(model) if next.iter().all(|(m, _)| *m != model) => {
                    next.push((model, Instant::now()));
                }
                Some(_) => {}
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
