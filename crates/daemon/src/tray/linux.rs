//! StatusNotifierItem over D-Bus: native on KDE Plasma, Cinnamon, XFCE, LXQt,
//! Budgie, Ubuntu's GNOME and most Wayland bars. Plain GNOME needs the
//! AppIndicator extension.

use std::{
    sync::{Arc, mpsc},
    thread,
};

use anyhow::Result;
use ksni::{Icon, MenuItem, OfflineReason, blocking::TrayMethods, menu::StandardItem};

use super::{ICON, Labels, NAME, open_interface};
use crate::{
    app::{App, Notice},
    listen,
};

struct Tray {
    app: Arc<App>,
    labels: Labels,
}

impl ksni::Tray for Tray {
    fn id(&self) -> String {
        "asetek-companion".into()
    }

    fn title(&self) -> String {
        NAME.into()
    }

    fn icon_pixmap(&self) -> Vec<Icon> {
        let argb = |p: &[u8; 4]| [p[3], p[0], p[1], p[2]];
        let data = ICON.as_chunks::<4>().0.iter().flat_map(argb).collect();
        vec![Icon {
            width: 32,
            height: 32,
            data,
        }]
    }

    fn activate(&mut self, _x: i32, _y: i32) {
        open_interface();
    }

    fn menu(&self) -> Vec<MenuItem<Self>> {
        vec![
            StandardItem {
                label: self.labels.open.clone(),
                activate: Box::new(|_| open_interface()),
                ..Default::default()
            }
            .into(),
            StandardItem {
                label: self.labels.quit.clone(),
                activate: Box::new(|tray: &mut Self| {
                    let app = tray.app.clone();
                    thread::spawn(move || app.quit());
                }),
                ..Default::default()
            }
            .into(),
        ]
    }

    /// The panel may start after us, or restart: keep waiting for it.
    fn watcher_offline(&self, _reason: OfflineReason) -> bool {
        true
    }
}

/// Runs the daemon until it is told to quit.
pub fn run() -> Result<()> {
    let (sender, notices) = mpsc::channel();
    let app = App::new(Box::new(move |notice| {
        let _ = sender.send(notice);
    }));
    if !listen(&app)? {
        return Ok(());
    }
    let tray = Tray {
        app: app.clone(),
        labels: Labels::new(&app),
    };
    // Without D-Bus (no desktop) the daemon still works, and `stop` ends it.
    let tray = tray.assume_sni_available(true).spawn().ok();
    loop {
        match notices.recv()? {
            Notice::Language => {
                if let Some(tray) = &tray {
                    tray.update(|t| t.labels = Labels::new(&t.app));
                }
            }
            Notice::Quit => {
                if let Some(tray) = tray {
                    tray.shutdown().wait();
                }
                return Ok(());
            }
        }
    }
}
