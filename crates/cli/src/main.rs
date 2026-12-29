use anyhow::{Context, Result, bail};
use clap::{Args, Parser, Subcommand};
use companion_ipc::{
    Endpoint, Failure, PresetState, ProfileView, Request, Setting, View, request, start_daemon,
};

/// Unofficial companion for Asetek SimSports wheelbases.
///
/// Everything goes through the background service, started when needed.
#[derive(Parser)]
#[command(version)]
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
    /// Use a profile whenever a game runs
    Assign { game: String, profile: String },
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
        match request(&endpoint, &Request::Quit) {
            Ok(_) => println!("Service stopped"),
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
        Cmd::Assign { game, profile } => (
            ask(&Request::Assign {
                game,
                profile: Some(profile),
            })?,
            print_games,
        ),
        Cmd::Unassign { game } => (
            ask(&Request::Assign {
                game,
                profile: None,
            })?,
            print_games,
        ),
        Cmd::Set { option } => {
            let option = match option {
                Opt::Automatic { value } => Setting::Automatic(value),
                Opt::Recommended { value } => Setting::Recommended(value),
                Opt::Autostart { value } => Setting::Autostart(value),
                Opt::AfterGame { profile } => Setting::DefaultProfile(profile),
                Opt::Language { code } => Setting::Language(code),
            };
            (set(option)?, print_options)
        }
        Cmd::Start => (state()?, |_| println!("Service running")),
        Cmd::Stop => unreachable!("handled above"),
    };
    if view.version != env!("CARGO_PKG_VERSION") {
        eprintln!(
            "The running service is version {}: restart it.",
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

fn print_games(view: &View) {
    if view.games.is_empty() {
        return print_status(view);
    }
    for g in &view.games {
        let running = view.running.as_ref() == Some(&g.id);
        let profile = match (view.config.games.get(&g.id), g.presets.as_slice()) {
            (Some(name), _) => format!("\"{name}\""),
            (None, [_]) if view.config.recommended => "automatic".into(),
            _ => "-".into(),
        };
        let preset = match g.presets.as_slice() {
            [] => "no Asetek preset".into(),
            [p] => match p.state {
                PresetState::Unavailable => "preset not available".into(),
                PresetState::Missing => "preset to import with RaceHub".into(),
                PresetState::Ready => "preset in the wheelbase".into(),
                PresetState::Modified => {
                    format!(
                        "preset modified: {}",
                        p.detail.as_deref().unwrap_or_default()
                    )
                }
            },
            several => format!("{} presets, depending on the car", several.len()),
        };
        let mark = if running { '*' } else { ' ' };
        println!("{mark} {:<13} {:<28} {profile:<20} {preset}", g.id, g.name);
    }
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
    }
}
