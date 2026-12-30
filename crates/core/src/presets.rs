//! Asetek's recommended presets, downloaded from its public server.
//! They belong to Asetek and are not distributed with this project.

use std::{
    fs,
    path::{Path, PathBuf},
    time::Duration,
};

use anyhow::{Context, Result};
use asetek_protocol::{Model, SETTINGS, Settings, is_ui_state};

use crate::games::GAMES;

const SERVER: &str = "https://download.aseteksimsports.com/racehub/AsetekWheelbasePresets";
const MARKER: &str = "last-sync";
pub const REFRESH_AFTER: Duration = Duration::from_secs(24 * 3600);
const MAX_FILE: u64 = 64 * 1024;

pub struct Preset {
    pub name: String,
    pub settings: Settings,
    pub path: PathBuf,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Match {
    /// Same force feedback settings.
    Exact,
    /// Edited since, or from another version of the preset.
    NameOnly,
}

fn cache_dir(model: Model) -> Option<PathBuf> {
    let dirs = directories::ProjectDirs::from("", "", "asetek-companion")?;
    Some(dirs.cache_dir().join("presets").join(model.preset_key()))
}

/// Whether presets were downloaded for `model` before.
pub fn is_cached(model: Model) -> bool {
    cache_dir(model).is_some_and(|dir| dir.join(MARKER).exists())
}

/// Every preset for `model`: those downloaded by [`update`], then `extra_dir`.
/// Does not use the network.
pub fn all(model: Model, extra_dir: Option<&Path>) -> Vec<Preset> {
    let key = model.preset_key();
    let read = |dir: &Path| load(dir, key).unwrap_or_default();
    let mut presets = cache_dir(model).as_deref().map(read).unwrap_or_default();
    for preset in extra_dir.map(read).unwrap_or_default() {
        if presets.iter().all(|p| p.name != preset.name) {
            presets.push(preset);
        }
    }
    presets
}

/// [`update`], unless it was done in the last 24 hours.
pub fn update_if_old(model: Model) -> Result<()> {
    let modified = |dir: PathBuf| fs::metadata(dir.join(MARKER))?.modified();
    let age = cache_dir(model).and_then(|dir| modified(dir).ok()?.elapsed().ok());
    if age.is_some_and(|age| age < REFRESH_AFTER) {
        return Ok(());
    }
    update(model)
}

/// Asetek uses two spellings.
fn file_names(model: &str, key: &str) -> [String; 2] {
    [
        format!("Wheelbase Preset - {model}_{key}.xml"),
        format!("Wheelbase-Preset-{model}_{key}.xml"),
    ]
}

/// Downloads the presets. The server allows anonymous access: never use the
/// access key found in RaceHub.
pub fn update(model: Model) -> Result<()> {
    let dir = &cache_dir(model).context("no cache folder")?;
    let model = model.preset_key();
    fs::create_dir_all(dir)?;
    let agent: ureq::Agent = ureq::Agent::config_builder()
        .timeout_global(Some(Duration::from_secs(10)))
        .build()
        .into();
    for (_, key) in GAMES.iter().flat_map(|g| g.presets) {
        for file in file_names(model, key) {
            let url = format!(
                "{SERVER}/SimSportsWheelbase{model}/{}",
                file.replace(' ', "%20")
            );
            let mut response = match agent.get(&url).call() {
                Ok(response) => response,
                Err(ureq::Error::StatusCode(404)) => continue,
                Err(e) => return Err(e.into()),
            };
            let text = response
                .body_mut()
                .with_config()
                .limit(MAX_FILE)
                .read_to_string()?;
            if parse(&text).is_some() {
                fs::write(dir.join(file), text)?;
                break;
            }
        }
    }
    // Not empty: Windows does not change the date of an empty file emptied again.
    fs::write(
        dir.join(MARKER),
        "Date of the last download of these presets.\n",
    )?;
    Ok(())
}

/// Loads the presets made for `model`. Subfolders hold the user's own exports.
fn load(dir: &Path, model: &str) -> Result<Vec<Preset>> {
    let mut presets = Vec::new();
    let entries =
        fs::read_dir(dir).with_context(|| format!("no presets folder {}", dir.display()))?;
    for entry in entries {
        let path = entry?.path();
        if path
            .extension()
            .is_none_or(|e| !e.eq_ignore_ascii_case("xml"))
        {
            continue;
        }
        let text =
            fs::read_to_string(&path).with_context(|| format!("reading {}", path.display()))?;
        // Other XML files may live there: skip what is not a preset.
        let Some((name, class, settings)) = parse(&text) else {
            continue;
        };
        // One official Forte file declares another model: its file name is right.
        let file = path.file_name().unwrap_or_default().to_string_lossy();
        if class == model || file.contains(&format!("{model}_")) {
            presets.push(Preset {
                name,
                settings,
                path,
            });
        }
    }
    Ok(presets)
}

/// Reads one preset, whatever the model it is for.
pub fn read(path: &Path) -> Option<Preset> {
    let (name, _, settings) = parse(&fs::read_to_string(path).ok()?)?;
    Some(Preset {
        name,
        settings,
        path: path.into(),
    })
}

fn parse(text: &str) -> Option<(String, String, Settings)> {
    let doc = roxmltree::Document::parse(text.trim_start_matches('\u{feff}')).ok()?;
    let root = doc.root_element();
    if !root.has_tag_name("RaceHubWheelbasePreset") {
        return None;
    }
    let child = |node: roxmltree::Node, tag: &str| {
        let found = node.children().find(|n| n.has_tag_name(tag))?;
        Some(found.text()?.trim().to_owned())
    };
    let mut settings = Settings::new();
    for node in root.descendants().filter(|n| n.has_tag_name("Setting")) {
        let key = child(node, "Key")?;
        let value = child(node, "Value")?.parse().ok()?;
        if let Some((id, _)) = SETTINGS.iter().find(|(_, name)| *name == key) {
            settings.insert(*id, value);
        }
    }
    (!settings.is_empty()).then_some((child(root, "Name")?, child(root, "DeviceClass")?, settings))
}

fn differing<'a>(
    preset: &'a Preset,
    stored: &'a Settings,
) -> impl Iterator<Item = (u16, i32)> + 'a {
    preset
        .settings
        .iter()
        .map(|(&id, &value)| (id, value))
        .filter(|&(id, value)| !is_ui_state(id) && stored.get(&id) != Some(&value))
}

/// Finds the stored profile that is this preset, and its position.
/// Same settings win over same name; two edited homonyms are ambiguous.
pub fn find<'a>(
    preset: &Preset,
    stored: impl Iterator<Item = (&'a str, &'a Settings)>,
) -> Option<(usize, Match)> {
    let mut exact = None;
    let mut homonyms = Vec::new();
    for (i, (name, settings)) in stored.enumerate() {
        let same_name = name.trim().eq_ignore_ascii_case(&preset.name);
        if differing(preset, settings).next().is_none() {
            if same_name {
                return Some((i, Match::Exact));
            }
            exact.get_or_insert(i);
        } else if same_name {
            homonyms.push(i);
        }
    }
    match (exact, homonyms.as_slice()) {
        (Some(i), _) => Some((i, Match::Exact)),
        (None, [i]) => Some((*i, Match::NameOnly)),
        _ => None,
    }
}

/// `setting stored/recommended, ...`
pub fn differences(preset: &Preset, stored: &Settings) -> String {
    let parts: Vec<_> = differing(preset, stored)
        .map(|(id, wanted)| {
            let name = SETTINGS.iter().find(|s| s.0 == id).map_or("?", |s| s.1);
            let current = stored.get(&id).map_or("-".into(), i32::to_string);
            format!("{} {current}/{wanted}", name.trim_start_matches("addr_"))
        })
        .collect();
    parts.join(", ")
}

#[cfg(test)]
mod tests {
    use super::*;

    const XML: &str = r#"<?xml version="1.0" encoding="utf-8"?>
<RaceHubWheelbasePreset><Name>AC EVO</Name><ProfileSettings>
<Setting><Key>addr_main_gain</Key><Value>75</Value></Setting>
<Setting><Key>addr_endstop_offset</Key><Value>-5</Value></Setting>
<Setting><Key>addr_profile_settings_bits_1</Key><Value>2</Value></Setting>
</ProfileSettings><DeviceClass>Forte</DeviceClass></RaceHubWheelbasePreset>"#;

    fn preset() -> Preset {
        let (name, class, settings) = parse(XML).unwrap();
        assert_eq!(class, "Forte");
        Preset {
            name,
            settings,
            path: PathBuf::new(),
        }
    }

    #[test]
    fn parses() {
        assert_eq!(preset().name, "AC EVO");
        assert_eq!(
            preset().settings,
            Settings::from([(3, 75), (8, -5), (28, 2)])
        );
        assert!(parse("<Other/>").is_none());
        assert!(parse("junk").is_none());
    }

    #[test]
    fn finds_the_official_profile() {
        let official = Settings::from([(3, 75), (8, -5), (28, 0)]); // interface bits differ
        let edited = Settings::from([(3, 40), (8, -5), (28, 2)]);
        let find = |list: &[(&str, &Settings)]| super::find(&preset(), list.iter().copied());

        assert_eq!(
            find(&[("AC EVO", &edited), ("AC EVO", &official)]),
            Some((1, Match::Exact))
        );
        assert_eq!(find(&[("Mine", &official)]), Some((0, Match::Exact)));
        assert_eq!(
            find(&[("x", &edited), ("ac evo", &edited)]),
            Some((1, Match::NameOnly))
        );
        assert_eq!(find(&[("AC EVO", &edited), ("AC EVO", &edited)]), None);
        assert_eq!(find(&[("x", &edited)]), None);
        assert_eq!(differences(&preset(), &edited), "main_gain 40/75");
    }
}
