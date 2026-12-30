//! Streams the axes and the buttons of the devices to the test page.

use std::{
    sync::{
        Arc,
        atomic::{AtomicU64, Ordering},
    },
    thread,
    time::Duration,
};

use asetek_device::inputs::{self, Monitor};
use companion_ipc::Device;
use serde::Serialize;
use tauri::{State, ipc::Channel};

const FRAME: Duration = Duration::from_millis(16);

/// Number of the last watch: a new one ends the one before.
#[derive(Default)]
pub struct Watch(Arc<AtomicU64>);

#[derive(Clone, Serialize)]
struct Controller {
    #[serde(flatten)]
    device: Device,
    received: bool,
    axes: Vec<(&'static str, f32)>,
    buttons: Vec<bool>,
    hats: Vec<Option<f32>>,
}

#[derive(Clone, Serialize)]
struct Failed {
    #[serde(flatten)]
    device: Device,
    detail: String,
}

#[derive(Clone, Default, Serialize)]
pub struct Inputs {
    controllers: Vec<Controller>,
    failed: Vec<Failed>,
    /// The devices cannot even be listed.
    error: Option<String>,
}

impl From<inputs::Inputs> for Inputs {
    fn from(inputs: inputs::Inputs) -> Self {
        let controllers = inputs.controllers.into_iter().map(|c| Controller {
            device: (c.kind, c.name).into(),
            received: c.received,
            axes: c.axes.iter().map(|a| (a.name, a.value)).collect(),
            buttons: c.buttons,
            hats: c.hats,
        });
        let failed = inputs
            .failed
            .into_iter()
            .map(|(kind, name, detail)| Failed {
                device: (kind, name).into(),
                detail,
            });
        Self {
            controllers: controllers.collect(),
            failed: failed.collect(),
            error: None,
        }
    }
}

/// Sends the state of the devices each time it changes, until [`unwatch_inputs`].
#[tauri::command]
pub fn watch_inputs(watch: State<Watch>, channel: Channel<Inputs>) {
    let last = watch.0.clone();
    let id = last.fetch_add(1, Ordering::Relaxed) + 1;
    thread::spawn(move || {
        let mut monitor = Monitor::default();
        let mut sent = None;
        while last.load(Ordering::Relaxed) == id {
            let state = monitor.poll().map_err(|e| e.to_string());
            if sent.as_ref() != Some(&state) {
                let inputs = state.clone().map_or_else(
                    |error| Inputs {
                        error: Some(error),
                        ..Inputs::default()
                    },
                    Inputs::from,
                );
                if channel.send(inputs).is_err() {
                    break;
                }
                sent = Some(state);
            }
            thread::sleep(FRAME);
        }
    });
}

#[tauri::command]
pub fn unwatch_inputs(watch: State<Watch>) {
    watch.0.fetch_add(1, Ordering::Relaxed);
}
