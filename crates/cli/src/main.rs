use anyhow::{Context, Result, bail};
use clap::{Args, Parser, Subcommand};
use companion_ipc::{
    Choice, Endpoint, Failure, PresetState, PresetView, ProfileView, Request, Setting, Template,
    Theme, VERSION, View, request, start_daemon, stop_daemon,
};

/// Unofficial companion for Asetek SimSports wheelbases.
///
/// Everything goes through the background service, started when needed.
#[derive(Parser)]
#[command(version = VERSION)]
struct Cli {
    /// Print the whole state as JSON
    #[arg(long, global = true)]
    json: bool,
    #[command(subcommand)]
    command: Cmd,
}

#[derive(Subcommand)]
enum Cmd {
    /// Show the wheelbase, the running game and the last switch
    Status,
    /// List the profiles stored in the wheelbase
    Profiles,
    /// Show the settings of a profile (the active one by default)
    Show(Which),
    /// Activate a stored profile
    #[command(arg_required_else_help = true)]
    Activate(Which),
    /// List the games, with their profile and Asetek's preset
    Games,
    /// Choose the profile of a game: Asetek's preset, your custom one, or any
    /// profile of the wheelbase
    #[command(group = clap::ArgGroup::new("choice").required(true))]
    Assign {
        game: String,
        /// Name of a profile of the wheelbase
        #[arg(group = "choice")]
        profile: Option<String>,
        /// Asetek's preset of this name, for games that have several
        #[arg(long, group = "choice", value_name = "PRESET")]
        asetek: Option<String>,
        /// Whatever this other game uses
        #[arg(long, group = "choice", value_name = "GAME")]
        like: Option<String>,
        /// Your custom profile. Starts as a copy of Asetek's
        #[arg(long, group = "choice")]
        custom: bool,
    },
    /// Edit the custom profile of a game, and use it
    Customize {
        game: String,
        /// Start again from Asetek's preset of this name
        #[arg(long, value_name = "PRESET", conflicts_with = "from_game")]
        from_asetek: Option<String>,
        /// Start again from the custom profile of this game
        #[arg(long, value_name = "GAME")]
        from_game: Option<String>,
        /// Change a setting, such as main_gain=60. Can be repeated
        #[arg(long = "set", value_name = "SETTING=VALUE", value_parser = assignment)]
        settings: Vec<(String, i32)>,
    },
    /// Go back to automatic for a game
    Unassign { game: String },
    /// Show the options
    Options,
    /// Change an option
    Set {
        #[command(subcommand)]
        option: Opt,
    },
    /// Read the profiles of the wheelbase again
    Refresh,
    /// Start the background service
    Start,
    /// Stop the background service
    Stop,
}

#[derive(Args)]
struct Which {
    /// Name of the profile
    #[arg(conflicts_with = "slot")]
    name: Option<String>,
    /// Slot number, for profiles with the same name
    #[arg(long)]
    slot: Option<u16>,
}

#[derive(Subcommand)]
enum Opt {
    /// Switch profiles when a game starts
    Automatic {
        #[arg(action = clap::ArgAction::Set, value_parser = on_off)]
        value: bool,
    },
    /// Use Asetek's preset for games without a profile
    Recommended {
        #[arg(action = clap::ArgAction::Set, value_parser = on_off)]
        value: bool,
    },
    /// Start the background service with the session
    Autostart {
        #[arg(action = clap::ArgAction::Set, value_parser = on_off)]
        value: bool,
    },
    /// Profile to activate when the game exits (none: keep the game's)
    AfterGame { profile: Option<String> },
    /// Language of the interface: en, fr, es (none: the system's)
    Language {
        #[arg(value_parser = ["en", "fr", "es"])]
        code: Option<String>,
    },
    /// Colors of the interface: light, dark (none: the system's)
    Theme {
        #[arg(value_parser = ["light", "dark"])]
        theme: Option<String>,
    },
    /// Wheelbase you have, as long as it was never connected
    Model {
        #[arg(value_parser = ["Invicta", "Forte", "LaPrima", "TonyKanaan"])]
        model: Option<String>,
    },
}

fn assignment(text: &str) -> Result<(String, i32), String> {
    let (name, value) = text.split_once('=').ok_or("expected setting=value")?;
    let value = value.parse().map_err(|_| "expected a whole number")?;
    Ok((name.into(), value))
}

fn on_off(value: &str) -> Result<bool, String> {
    match value {
        "on" => Ok(true),
        "off" => Ok(false),
        _ => Err("expected on or off".into()),
    }
}

fn main() -> Result<()> {
    let cli = Cli::parse();
    let endpoint = Endpoint::user()?;
    if matches!(cli.command, Cmd::Stop) {
        match stop_daemon(&endpoint) {
            Ok(()) => println!("Service stopped"),
            Err(Failure::NoDaemon) => println!("The service was not running"),
            Err(e) => return Err(e.into()),
        }
        return Ok(());
    }
    start_daemon(&endpoint)?;
    let ask = |r: &Request| request(&endpoint, r);
    let state = || ask(&Request::State);
    let set = |option| ask(&Request::Set { option });

    let (view, print): (View, fn(&View)) = match cli.command {
        Cmd::Status => (state()?, print_status),
        Cmd::Profiles => (state()?, print_profiles),
        Cmd::Refresh => (ask(&Request::Refresh)?, print_profiles),
        Cmd::Games => (state()?, print_games),
        Cmd::Options => (state()?, print_options),
        Cmd::Show(which) => {
            let view = connected(state()?)?;
            if !cli.json {
                print_settings(&view, find(&view, &which)?);
                return Ok(());
            }
            (view, |_| {})
        }
        Cmd::Activate(which) => {
            let (name, slot) = match which {
                Which { slot: Some(_), .. } => {
                    let view = connected(state()?)?;
                    let profile = find(&view, &which)?;
                    (profile.name.clone(), Some(profile.index))
                }
                Which { name, .. } => (name.context("which profile?")?, None),
            };
            let view = ask(&Request::Activate { name, slot })?;
            (view, |v| {
                println!(
                    "{}",
                    v.message
                        .as_ref()
                        .map(ToString::to_string)
                        .unwrap_or_default()
                )
            })
        }
        Cmd::Assign {
            game,
            profile,
            asetek,
            like,
            custom: _,
        } => {
            let choice = match (profile, asetek, like) {
                (Some(name), ..) => Choice::Stored(name),
                (_, Some(asetek), _) => Choice::Asetek { asetek },
                (.., Some(game)) => Choice::Game { game },
                _ => Choice::CUSTOM,
            };
            let choice = Some(choice);
            (ask(&Request::Assign { game, choice })?, print_games)
        }
        Cmd::Customize {
            game,
            from_asetek,
            from_game,
            settings,
        } => {
            let from = from_asetek
                .map(Template::Asetek)
                .or(from_game.map(Template::Custom));
            let view = ask(&Request::Customize {
                game: game.clone(),
                from,
                settings: settings.into_iter().collect(),
            })?;
            if !cli.json {
                print_custom(&view, &game);
                return Ok(());
            }
            (view, |_| {})
        }
        Cmd::Unassign { game } => (ask(&Request::Assign { game, choice: None })?, print_games),
        Cmd::Set { option } => {
            let option = match option {
                Opt::Automatic { value } => Setting::Automatic(value),
                Opt::Recommended { value } => Setting::Recommended(value),
                Opt::Autostart { value } => Setting::Autostart(value),
                Opt::AfterGame { profile } => Setting::DefaultProfile(profile),
                Opt::Language { code } => Setting::Language(code),
                Opt::Theme { theme } => Setting::Theme(theme.map(|name| match name.as_str() {
                    "light" => Theme::Light,
                    _ => Theme::Dark,
                })),
                Opt::Model { model } => Setting::Model(model),
            };
            (set(option)?, print_options)
        }
        Cmd::Start => (state()?, |_| println!("Service running")),
        Cmd::Stop => unreachable!("handled above"),
    };
    if view.version != VERSION {
        eprintln!(
            "The running service is version {}, this program is {VERSION}.",
            view.version
        );
    }
    if cli.json {
        println!("{}", serde_json::to_string_pretty(&view)?);
    } else {
        print(&view);
    }
    Ok(())
}

fn connected(view: View) -> Result<View> {
    match (&view.base, &view.error) {
        (Some(_), _) => Ok(view),
        (None, error) => Err(error.clone().unwrap_or(Failure::NoBase).into()),
    }
}

fn find<'a>(view: &'a View, which: &Which) -> Result<&'a ProfileView> {
    let slot = match (which.slot, &which.name) {
        (Some(slot), _) => slot,
        (None, None) => view.base.as_ref().context("no wheelbase")?.active,
        (None, Some(name)) => {
            let mut same = view
                .profiles
                .iter()
                .filter(|p| p.name.eq_ignore_ascii_case(name));
            let first = same
                .next()
                .with_context(|| format!("no profile named \"{name}\""))?;
            if same.next().is_some() {
                bail!("several profiles are named \"{name}\": use --slot");
            }
            first.index
        }
    };
    view.profiles
        .iter()
        .find(|p| p.index == slot)
        .with_context(|| format!("no slot {slot}"))
}

fn on(value: bool) -> &'static str {
    if value { "on" } else { "off" }
}

fn print_status(view: &View) {
    match &view.base {
        Some(b) => {
            let active = view.profiles.iter().find(|p| p.index == b.active);
            println!("Wheelbase       {}", b.model);
            println!(
                "Active profile  {}",
                active.map_or("?", |p| p.name.as_str())
            );
            println!(
                "Ready           {}",
                if b.operational { "yes" } else { "no" }
            );
            println!("Force feedback  {}", on(b.forces_enabled));
            println!("High torque     {}", on(b.high_torque));
            if let Some(nm) = b.max_torque_nm {
                println!("Maximum torque  {nm} Nm");
            }
            if b.motor_faults != 0 {
                println!("Motor fault     {:#x}", b.motor_faults);
            }
        }
        None => println!(
            "Wheelbase       {}",
            view.error
                .as_ref()
                .map_or("not read yet".into(), ToString::to_string)
        ),
    }
    println!(
        "Running game    {}",
        view.running.as_deref().unwrap_or("none")
    );
    for d in &view.devices {
        println!("Plugged in      {} ({:?})", d.name, d.kind);
    }
    if let Some(message) = &view.message {
        println!("Last event      {message}");
    }
}

fn print_profiles(view: &View) {
    if view.base.is_none() {
        return print_status(view);
    }
    for p in &view.profiles {
        let active = view.base.as_ref().is_some_and(|b| b.active == p.index);
        println!(
            "{} {:>2}  {}",
            if active { '*' } else { ' ' },
            p.index,
            p.name
        );
    }
}

fn print_settings(view: &View, profile: &ProfileView) {
    println!("{} (slot {})", profile.name, profile.index);
    let torque = view.base.as_ref().and_then(|b| b.max_torque_nm);
    for (name, value) in &profile.settings {
        let unit = match (name.as_str(), torque) {
            ("main_gain", Some(nm)) => {
                format!(" % ({:.1} Nm)", f64::from(*value) * f64::from(nm) / 100.0)
            }
            ("max_angle", _) => "°".into(),
            (n, _) if n.ends_with("_gain") => " %".into(),
            _ => String::new(),
        };
        println!("  {name:<24} {value}{unit}");
    }
}

fn print_custom(view: &View, game: &str) {
    let game = view.games.iter().find(|g| g.id == game);
    let Some(custom) = game.and_then(|g| g.custom.as_ref()) else {
        return;
    };
    println!("{}", custom.name);
    for (name, min, max) in &view.limits {
        if let Some((_, value)) = custom.settings.iter().find(|s| s.0 == *name) {
            println!("  {name:<24} {value:<6} ({min} to {max})");
        }
    }
    if let Some(file) = &custom.file {
        println!("To import with RaceHub: {file}");
    }
}

fn preset_state(kind: &str, p: &PresetView) -> String {
    match p.state {
        PresetState::Unavailable => format!("{kind} not available"),
        PresetState::Missing => format!("{kind} to import with RaceHub"),
        PresetState::Ready => format!("{kind} in the wheelbase"),
        PresetState::Modified => format!(
            "{kind} modified: {}",
            p.detail.as_deref().unwrap_or_default()
        ),
    }
}

fn print_games(view: &View) {
    let known = view.base.is_some() || !view.profiles.is_empty();
    if view.base.is_none() {
        println!(
            "Wheelbase not connected: {}\n",
            if known {
                "presets compared with the profiles read last time"
            } else {
                "connect it once to compare its profiles with the presets"
            }
        );
    }
    for g in &view.games {
        let running = view.running.as_ref() == Some(&g.id);
        let choice = view.config.games.get(&g.id);
        let profile = match (choice, g.presets.as_slice()) {
            (Some(Choice::Stored(name)), _) => format!("\"{name}\""),
            (Some(Choice::Asetek { asetek }), _) => format!("Asetek: {asetek}"),
            (Some(Choice::Game { game }), _) => format!("like {game}"),
            (Some(Choice::Custom { .. }), _) => "custom".into(),
            (None, [_]) if view.config.recommended => "Asetek".into(),
            _ => "-".into(),
        };
        let chosen = match choice {
            Some(Choice::Asetek { asetek }) => g.presets.iter().find(|p| p.name == *asetek),
            _ => None,
        };
        let preset = match (choice, chosen.map_or(&*g.presets, std::slice::from_ref)) {
            (Some(Choice::Custom { .. }), _) => match &g.custom {
                Some(_) if !known => String::new(),
                Some(p) => preset_state("custom profile", p),
                None => "no custom profile for this wheelbase".into(),
            },
            (Some(Choice::Game { .. } | Choice::Stored(_)), _) => String::new(),
            (_, []) => "no Asetek preset".into(),
            (_, [_]) if !known => String::new(),
            (_, [p]) => preset_state("preset", p),
            (_, several) => format!("{} presets, depending on the car", several.len()),
        };
        let mark = if running {
            '*'
        } else if view.installed.contains(&g.id) {
            '+'
        } else {
            ' '
        };
        println!("{mark} {:<13} {:<28} {profile:<26} {preset}", g.id, g.name);
    }
    println!("\n* running, + installed");
}

fn print_options(view: &View) {
    let c = &view.config;
    println!("automatic    {}", on(c.automatic));
    println!("autostart    {}", on(view.autostart));
    println!("recommended  {}", on(c.recommended));
    println!(
        "after-game   {}",
        c.default_profile.as_deref().unwrap_or("(keep the profile)")
    );
    println!(
        "language     {}",
        c.language.as_deref().unwrap_or("(system)")
    );
    println!(
        "theme        {}",
        match c.theme {
            Some(Theme::Light) => "light",
            Some(Theme::Dark) => "dark",
            None => "(system)",
        }
    );
    println!(
        "model        {}",
        view.model.as_deref().unwrap_or("(unknown)")
    );
}

#[cfg(test)]
mod tests {
    use super::*;
    use clap::CommandFactory;

    #[test]
    fn arguments_are_consistent() {
        Cli::command().debug_assert();
        assert!(Cli::try_parse_from(["x", "set", "automatic", "off"]).is_ok());
        assert!(Cli::try_parse_from(["x", "set", "automatic", "maybe"]).is_err());
        assert!(Cli::try_parse_from(["x", "activate", "ACC", "--slot", "1"]).is_err());
        assert!(Cli::try_parse_from(["x", "assign", "acc"]).is_err());
        assert!(Cli::try_parse_from(["x", "assign", "acc", "Soft", "--custom"]).is_err());
        assert!(Cli::try_parse_from(["x", "assign", "acc", "--custom"]).is_ok());
        assert!(Cli::try_parse_from(["x", "customize", "acc", "--set", "a=b"]).is_err());
        assert!(
            Cli::try_parse_from(["x", "customize", "acc", "--set", "endstop_offset=-5"]).is_ok()
        );
    }
}
