//! The notification area icon, and the main loop that goes with it.

use std::{collections::BTreeMap, env, process::Command, thread};

use crate::app::App;

#[cfg(windows)]
mod windows;
#[cfg(windows)]
pub use windows::run;

#[cfg(target_os = "linux")]
mod linux;
#[cfg(target_os = "linux")]
pub use linux::run;

/// 32 x 32.
const ICON: &[u8] = include_bytes!("../icon-32.rgba");
const NAME: &str = "Asetek Companion";

struct Labels {
    open: String,
    quit: String,
}

impl Labels {
    fn new(app: &App) -> Self {
        let language = app
            .language()
            .or_else(sys_locale::get_locale)
            .unwrap_or_default();
        let json = match language.split(['-', '_']).next() {
            Some("fr") => include_str!("../../../ui/web/locales/fr.json"),
            Some("es") => include_str!("../../../ui/web/locales/es.json"),
            _ => include_str!("../../../ui/web/locales/en.json"),
        };
        let mut texts: BTreeMap<String, String> = serde_json::from_str(json).unwrap_or_default();
        let mut text = |key: &str| texts.remove(key).unwrap_or_else(|| key.into());
        Self {
            open: text("open"),
            quit: text("quit"),
        }
    }
}

fn open_interface() {
    let name = format!("asetek-companion-ui{}", env::consts::EXE_SUFFIX);
    if let Ok(me) = env::current_exe()
        && let Ok(mut child) = Command::new(me.with_file_name(name)).spawn()
    {
        thread::spawn(move || child.wait());
    }
}
