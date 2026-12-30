//! The background service: owns the wheelbase, detects games, switches profiles.
//! The command line and the interface send nothing to a device by themselves.
#![cfg_attr(windows, windows_subsystem = "windows")]

mod app;
mod autostart;
mod service;
mod snapshot;
mod tray;
mod view;

use std::{io::ErrorKind, sync::Arc};

use anyhow::Result;
use app::App;
use companion_ipc::{Endpoint, serve};

fn main() -> Result<()> {
    tray::run()
}

/// Starts the daemon's work. Returns false if another daemon is running.
fn listen(app: &Arc<App>) -> Result<bool> {
    let handler = app.clone();
    match serve(&Endpoint::user()?, move |request| handler.handle(request)) {
        Ok(()) => {
            app.start();
            Ok(true)
        }
        Err(e) if e.kind() == ErrorKind::AddrInUse => Ok(false),
        Err(e) => Err(e.into()),
    }
}
