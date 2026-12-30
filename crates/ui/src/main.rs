//! The graphical interface: a page that talks to the daemon. Only the test page
//! reads the devices by itself, and sends them nothing.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod inputs;

use anyhow::Result;
use companion_ipc::{Endpoint, Failure, Reply, Request};
use tauri::Manager;

#[tauri::command(async)]
fn request(request: Request) -> Reply {
    companion_ipc::request(&Endpoint::user().map_err(Failure::other)?, &request)
}

#[tauri::command(async)]
fn start_daemon() -> Result<(), Failure> {
    companion_ipc::start_daemon(&Endpoint::user().map_err(Failure::other)?)
}

fn main() -> Result<()> {
    tauri::Builder::default()
        .manage(inputs::Watch::default())
        .plugin(tauri_plugin_single_instance::init(|handle, _, _| {
            if let Some(window) = handle.get_webview_window("main") {
                let _ = window.unminimize();
                let _ = window.set_focus();
            }
        }))
        .plugin(tauri_plugin_opener::init())
        .invoke_handler(tauri::generate_handler![
            request,
            start_daemon,
            inputs::watch_inputs,
            inputs::unwatch_inputs
        ])
        .run(tauri::generate_context!())?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use std::collections::{BTreeMap, BTreeSet};

    type Locale = BTreeMap<String, String>;

    fn placeholders(text: &str) -> BTreeSet<&str> {
        text.split('{')
            .skip(1)
            .filter_map(|s| s.split_once('}'))
            .map(|s| s.0)
            .collect()
    }

    #[test]
    fn languages_are_complete() {
        let parse = |json| serde_json::from_str::<Locale>(json).unwrap();
        let en = parse(include_str!("../web/locales/en.json"));
        for (code, json) in [
            ("fr", include_str!("../web/locales/fr.json")),
            ("es", include_str!("../web/locales/es.json")),
        ] {
            let other = parse(json);
            assert!(en.keys().eq(other.keys()), "{code}: keys differ");
            for (key, text) in &en {
                assert_eq!(text.is_empty(), other[key].is_empty(), "{code}: {key}");
                assert_eq!(
                    placeholders(text),
                    placeholders(&other[key]),
                    "{code}: {key}"
                );
            }
        }
    }
}
