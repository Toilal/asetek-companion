//! Starts the daemon with the user's session. No administrator rights needed.

use std::{env, path::Path};

use anyhow::Result;

pub fn is_enabled() -> bool {
    env::current_exe().is_ok_and(|exe| system::is_enabled(&exe))
}

pub fn set(on: bool) -> Result<()> {
    if on {
        system::enable(&env::current_exe()?)
    } else {
        system::disable()
    }
}

#[cfg(windows)]
mod system {
    use windows_registry::CURRENT_USER;

    use super::{Path, Result};

    const KEY: &str = r"Software\Microsoft\Windows\CurrentVersion\Run";
    const NAME: &str = "AsetekCompanion";

    fn command(exe: &Path) -> String {
        format!("\"{}\"", exe.display())
    }

    pub fn is_enabled(exe: &Path) -> bool {
        let value = CURRENT_USER.open(KEY).and_then(|key| key.get_string(NAME));
        value.is_ok_and(|value| value == command(exe))
    }

    pub fn enable(exe: &Path) -> Result<()> {
        Ok(CURRENT_USER.create(KEY)?.set_string(NAME, command(exe))?)
    }

    pub fn disable() -> Result<()> {
        let key = CURRENT_USER.create(KEY)?;
        if key.get_string(NAME).is_ok() {
            key.remove_value(NAME)?;
        }
        Ok(())
    }
}

/// The XDG autostart folder, followed by GNOME, KDE, XFCE, Cinnamon, MATE, LXQt...
#[cfg(target_os = "linux")]
mod system {
    use std::{fs, io::ErrorKind, path::PathBuf};

    use anyhow::Context;

    use super::{Path, Result};

    fn file() -> Result<PathBuf> {
        let dirs = directories::BaseDirs::new().context("no home directory")?;
        Ok(dirs.config_dir().join("autostart/asetek-companion.desktop"))
    }

    fn entry(exe: &Path) -> String {
        // Quoted as the Desktop Entry specification asks: twice for backslashes.
        let mut path = String::new();
        for c in exe.to_string_lossy().chars() {
            match c {
                '\\' => path.push_str(r"\\\\"),
                '"' | '`' | '$' => path.extend(['\\', '\\', c]),
                '%' => path.push_str("%%"),
                _ => path.push(c),
            }
        }
        format!(
            "[Desktop Entry]\nType=Application\nName=Asetek Companion\n\
             Exec=\"{path}\"\nTerminal=false\nNoDisplay=true\n"
        )
    }

    pub fn is_enabled(exe: &Path) -> bool {
        file().is_ok_and(|f| fs::read_to_string(f).is_ok_and(|text| text == entry(exe)))
    }

    pub fn enable(exe: &Path) -> Result<()> {
        let file = file()?;
        fs::create_dir_all(file.parent().context("no autostart folder")?)?;
        Ok(fs::write(file, entry(exe))?)
    }

    pub fn disable() -> Result<()> {
        match fs::remove_file(file()?) {
            Err(e) if e.kind() != ErrorKind::NotFound => Err(e.into()),
            _ => Ok(()),
        }
    }
}
