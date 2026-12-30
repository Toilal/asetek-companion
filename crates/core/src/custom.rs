//! The user's own profile for a game: a RaceHub preset file, copied from
//! another preset and edited. RaceHub can import it into the wheelbase.

use std::{
    fs,
    hash::{BuildHasher, RandomState},
    path::PathBuf,
};

use anyhow::{Context, Result, ensure};
use asetek_protocol::{Model, SETTINGS, Settings};

use crate::{
    config,
    games::{GAMES, Game},
    presets::{self, Preset},
};

/// What can be edited, and the values accepted: setting, minimum, maximum.
/// The wheelbase's own limits are not known: these stay close to the values
/// found in Asetek's presets.
pub const LIMITS: &[(u16, i32, i32)] = &[
    (3, 0, 100),
    (18, 180, 1800),
    (11, 0, 60),
    (12, 0, 40),
    (13, 0, 30),
    (8, -5, 90),
    (29, 0, 1),
];

/// Name of the profile once in the wheelbase.
pub fn name(game: &Game) -> String {
    format!("Custom {}", game.id)
}

fn path(model: Model, game: &Game) -> Result<PathBuf> {
    let config = config::path()?;
    let dir = config.parent().context("no configuration folder")?;
    Ok(dir
        .join("custom")
        .join(model.preset_key())
        .join(format!("{}.xml", name(game))))
}

pub fn load(model: Model, game: &Game) -> Option<Preset> {
    presets::read(&path(model, game).ok()?)
}

pub fn all(model: Model) -> Vec<(&'static Game, Preset)> {
    GAMES
        .iter()
        .filter_map(|game| Some((game, load(model, game)?)))
        .collect()
}

pub fn is_allowed(setting: u16, value: i32) -> bool {
    LIMITS
        .iter()
        .any(|&(id, min, max)| id == setting && (min..=max).contains(&value))
}

/// Saves the profile of `game`: a copy of `template` with other settings.
pub fn save(model: Model, game: &Game, template: &Preset, changes: &Settings) -> Result<()> {
    let text = fs::read_to_string(&template.path)
        .with_context(|| format!("reading {}", template.path.display()))?;
    let path = path(model, game)?;
    // Same identity as the file it was copied from: RaceHub could mix them up.
    let guid = (path != template.path).then(new_guid);
    let text = rewrite(&text, &name(game), model, guid.as_deref(), changes)?;
    fs::create_dir_all(path.parent().context("no custom folder")?)?;
    fs::write(&path, text).with_context(|| format!("writing {}", path.display()))
}

/// Changes only what is asked: the rest of the file belongs to RaceHub.
fn rewrite(
    text: &str,
    name: &str,
    model: Model,
    guid: Option<&str>,
    changes: &Settings,
) -> Result<String> {
    let text = text.trim_start_matches('\u{feff}');
    let doc = roxmltree::Document::parse(text)?;
    let mut edits = Vec::new();
    let mut replace = |parent: roxmltree::Node, tag: &str, value: String| {
        let node = parent.children().find(|n| n.has_tag_name(tag));
        let content = node.and_then(|n| n.first_child());
        let range = content.with_context(|| format!("no {tag}"))?.range();
        edits.push((range, value));
        anyhow::Ok(())
    };
    let root = doc.root_element();
    replace(root, "Name", name.into())?;
    replace(root, "DeviceClass", model.preset_key().into())?;
    if let Some(guid) = guid {
        // Some presets may have none.
        let _ = replace(root, "guid", guid.into());
    }
    let mut found = 0;
    for node in root.descendants().filter(|n| n.has_tag_name("Setting")) {
        let key = node.children().find(|n| n.has_tag_name("Key"));
        let key = key.and_then(|n| n.text()).unwrap_or_default().trim();
        let id = SETTINGS.iter().find(|s| s.1 == key).map(|s| s.0);
        if let Some(value) = id.and_then(|id| changes.get(&id)) {
            replace(node, "Value", value.to_string())?;
            found += 1;
        }
    }
    ensure!(found == changes.len(), "the preset lacks a setting");

    edits.sort_by_key(|(range, _)| range.start);
    let mut result = text.to_owned();
    for (range, value) in edits.into_iter().rev() {
        result.replace_range(range, &value);
    }
    Ok(result)
}

fn new_guid() -> String {
    let random = || RandomState::new().hash_one(0);
    let (a, b) = (random(), random());
    format!(
        "{:08x}-{:04x}-4{:03x}-{:04x}-{:012x}",
        a >> 32,
        (a >> 16) & 0xffff,
        a & 0xfff,
        0x8000 | (b >> 48) & 0x3fff,
        b & 0xffff_ffff_ffff
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    const XML: &str = "\u{feff}<?xml version=\"1.0\"?>\r\n<RaceHubWheelbasePreset><Name>AC EVO</Name><ProfileSettings>
<Setting><Key>addr_main_gain</Key><Value>75</Value></Setting>
<Setting><Key>addr_max_angle</Key><Value>900</Value></Setting>
<Setting><Key>future</Key><Value>7</Value></Setting>
</ProfileSettings><ExtraData><Data>1</Data></ExtraData><DeviceClass>Invicta</DeviceClass><guid>x</guid></RaceHubWheelbasePreset>";

    #[test]
    fn rewrites_only_what_is_asked() {
        let changes = Settings::from([(3, 60)]);
        let text = rewrite(XML, "Custom acc", Model::Forte, Some("new"), &changes).unwrap();
        let expected = XML
            .trim_start_matches('\u{feff}')
            .replace("AC EVO", "Custom acc")
            .replace("75", "60")
            .replace("Invicta", "Forte")
            .replace("<guid>x", "<guid>new");
        assert_eq!(text, expected);
        let missing = Settings::from([(11, 5)]);
        assert!(rewrite(XML, "Custom acc", Model::Forte, None, &missing).is_err());
    }

    #[test]
    fn checks_values() {
        assert!(is_allowed(3, 100) && !is_allowed(3, 101) && !is_allowed(3, -1));
        assert!(!is_allowed(24, 3000)); // not editable
        assert_eq!(new_guid().len(), 36);
        assert_ne!(new_guid(), new_guid());
        // The wheelbase stores 32 bytes, NUL included.
        assert!(GAMES.iter().all(|g| name(g).len() < 32));
    }
}
