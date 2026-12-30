//! Finds the installed games: in Steam's libraries, in what Epic and Heroic
//! installed, and in Windows' list of programs. Only reads their files.

use std::{
    collections::{BTreeMap, BTreeSet},
    fs,
    path::{Path, PathBuf},
};

use serde::Deserialize;

use crate::games::{GAMES, Game};

/// The ids of the games found.
pub fn installed() -> BTreeSet<&'static str> {
    let folders = steam_folders();
    let apps: BTreeSet<u32> = folders.iter().flat_map(|dir| steam_apps(dir)).collect();
    let steam = GAMES
        .iter()
        .filter(|g| g.steam.is_some_and(|app| apps.contains(&app)));
    let others = titles().into_iter().filter_map(|title| by_title(&title));
    steam.chain(others).map(|g| g.id).collect()
}

fn by_title(title: &str) -> Option<&'static Game> {
    // "F1® 24", "EA SPORTS™ WRC"
    let simple = |text: &str| -> String {
        text.chars()
            .filter(char::is_ascii_alphanumeric)
            .map(|c| c.to_ascii_lowercase())
            .collect()
    };
    let title = simple(title);
    GAMES.iter().find(|g| simple(g.name) == title)
}

/// The `"key" "value"` lines of a Steam file.
fn values<'a>(text: &'a str, key: &'a str) -> impl Iterator<Item = String> + 'a {
    text.lines().filter_map(move |line| {
        let rest = line.trim().strip_prefix('"')?.strip_prefix(key)?;
        let value = rest.strip_prefix('"')?.trim().strip_prefix('"')?;
        Some(value.strip_suffix('"')?.replace(r"\\", r"\"))
    })
}

/// The games fully installed in the libraries that Steam, in `root`, knows.
fn steam_apps(root: &Path) -> BTreeSet<u32> {
    let list = fs::read_to_string(root.join("steamapps/libraryfolders.vdf")).unwrap_or_default();
    let mut libraries: Vec<PathBuf> = values(&list, "path").map(PathBuf::from).collect();
    libraries.push(root.into());
    let entries = libraries
        .iter()
        .filter_map(|dir| fs::read_dir(dir.join("steamapps")).ok());
    entries
        .flatten()
        .flatten()
        .filter_map(|entry| {
            let name = entry.file_name();
            let name = name.to_str()?;
            let app = name.strip_prefix("appmanifest_")?.strip_suffix(".acf")?;
            let manifest = fs::read_to_string(entry.path()).ok()?;
            let state: u32 = values(&manifest, "StateFlags").next()?.parse().ok()?;
            // Not set during a first download.
            let complete = state & 4 != 0;
            complete.then(|| app.parse().ok())?
        })
        .collect()
}

#[cfg(target_os = "linux")]
fn steam_folders() -> Vec<PathBuf> {
    let Some(dirs) = directories::BaseDirs::new() else {
        return Vec::new();
    };
    [
        ".local/share/Steam",
        ".steam/steam",
        ".var/app/com.valvesoftware.Steam/.local/share/Steam",
        "snap/steam/common/.local/share/Steam",
    ]
    .map(|dir| dirs.home_dir().join(dir))
    .into()
}

#[cfg(windows)]
fn steam_folders() -> Vec<PathBuf> {
    let key = windows_registry::CURRENT_USER.open(r"Software\Valve\Steam");
    let path = key.and_then(|key| key.get_string("SteamPath"));
    path.map(PathBuf::from).into_iter().collect()
}

/// The games Heroic installed from Epic.
#[cfg(target_os = "linux")]
fn titles() -> Vec<String> {
    let Some(dirs) = directories::BaseDirs::new() else {
        return Vec::new();
    };
    [
        ".config/heroic/legendaryConfig/legendary/installed.json",
        ".var/app/com.heroicgameslauncher.hgl/config/heroic/legendaryConfig/legendary/installed.json",
        ".config/legendary/installed.json",
    ]
    .iter()
    .filter_map(|file| fs::read_to_string(dirs.home_dir().join(file)).ok())
    .flat_map(|text| heroic_titles(&text))
    .collect()
}

#[cfg_attr(windows, allow(dead_code))]
fn heroic_titles(json: &str) -> Vec<String> {
    #[derive(Deserialize)]
    struct Installed {
        title: String,
    }
    let games: BTreeMap<String, Installed> = serde_json::from_str(json).unwrap_or_default();
    games.into_values().map(|game| game.title).collect()
}

/// The games of the Epic launcher, and every program that can be uninstalled:
/// this covers the EA app and the installers of the games themselves.
#[cfg(windows)]
fn titles() -> Vec<String> {
    use windows_registry::{CURRENT_USER, LOCAL_MACHINE};

    let mut titles = Vec::new();
    for (root, path) in [
        (
            LOCAL_MACHINE,
            r"Software\Microsoft\Windows\CurrentVersion\Uninstall",
        ),
        (
            LOCAL_MACHINE,
            r"Software\WOW6432Node\Microsoft\Windows\CurrentVersion\Uninstall",
        ),
        (
            CURRENT_USER,
            r"Software\Microsoft\Windows\CurrentVersion\Uninstall",
        ),
    ] {
        let Ok(key) = root.open(path) else {
            continue;
        };
        let Ok(programs) = key.keys() else {
            continue;
        };
        titles.extend(
            programs
                .filter_map(|name| key.open(name).ok())
                .filter_map(|program| program.get_string("DisplayName").ok()),
        );
    }
    let data = std::env::var_os("ProgramData").map(PathBuf::from);
    let manifests =
        data.and_then(|dir| fs::read_dir(dir.join("Epic/EpicGamesLauncher/Data/Manifests")).ok());
    titles.extend(
        manifests
            .into_iter()
            .flatten()
            .flatten()
            .filter(|entry| entry.path().extension().is_some_and(|e| e == "item"))
            .filter_map(|entry| epic_title(&fs::read_to_string(entry.path()).ok()?)),
    );
    titles
}

#[cfg_attr(not(windows), allow(dead_code))]
fn epic_title(json: &str) -> Option<String> {
    #[derive(Deserialize)]
    #[serde(rename_all = "PascalCase")]
    struct Manifest {
        display_name: String,
    }
    let manifest: Manifest = serde_json::from_str(json).ok()?;
    Some(manifest.display_name)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn finds_games_in_every_steam_library() {
        let root = std::env::temp_dir().join(format!("asetek-steam-{}", std::process::id()));
        let other = root.join("other");
        for dir in [&root, &other] {
            fs::create_dir_all(dir.join("steamapps")).unwrap();
        }
        let path = other.display().to_string().replace('\\', r"\\");
        let write = |file: &str, text: String| fs::write(root.join(file), text).unwrap();
        write(
            "steamapps/libraryfolders.vdf",
            format!("\"libraryfolders\"\n{{\n\t\"1\"\n\t{{\n\t\t\"path\"\t\t\"{path}\"\n\t}}\n}}"),
        );
        let manifest = |state| format!("\"AppState\"\n{{\n\t\"StateFlags\"\t\t\"{state}\"\n}}");
        write("steamapps/appmanifest_244210.acf", manifest(4));
        write("steamapps/appmanifest_805550.acf", manifest(1026)); // first download
        write("other/steamapps/appmanifest_227300.acf", manifest(6)); // update waiting
        let found = steam_apps(&root);
        fs::remove_dir_all(&root).unwrap();
        assert_eq!(found, BTreeSet::from([244_210, 227_300]));
    }

    #[test]
    fn recognizes_titles() {
        let id = |title| by_title(title).map(|g| g.id);
        assert_eq!(id("F1® 24"), Some("f1-24"));
        assert_eq!(id("EA SPORTS™ WRC"), Some("wrc"));
        assert_eq!(id("Assetto Corsa"), Some("ac"));
        assert_eq!(id("Assetto Corsa Competizione - GT2 Pack"), None);
        let json = r#"{"a": {"title": "rFactor 2", "version": "1"}}"#;
        assert_eq!(heroic_titles(json), ["rFactor 2"]);
        let json = r#"{"DisplayName": "WRC", "AppName": "x"}"#;
        assert_eq!(epic_title(json).as_deref(), Some("WRC"));
    }
}
