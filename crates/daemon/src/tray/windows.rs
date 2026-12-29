use std::{sync::Arc, thread};

use anyhow::Result;
use tao::{
    event::{Event, StartCause},
    event_loop::{ControlFlow, EventLoopBuilder},
};
use tray_icon::{
    Icon, MouseButton, MouseButtonState, TrayIcon, TrayIconBuilder, TrayIconEvent,
    menu::{Menu, MenuEvent, MenuItem},
};

use super::{ICON, Labels, NAME, open_interface};
use crate::{
    app::{App, Notice},
    listen,
};

enum UserEvent {
    Notice(Notice),
    Menu(MenuEvent),
    Tray(TrayIconEvent),
}

struct Tray {
    _icon: TrayIcon,
    open: MenuItem,
    quit: MenuItem,
}

impl Tray {
    fn new(app: &App) -> Result<Self> {
        let labels = Labels::new(app);
        let open = MenuItem::new(labels.open, true, None);
        let quit = MenuItem::new(labels.quit, true, None);
        let icon = TrayIconBuilder::new()
            .with_tooltip(NAME)
            .with_icon(Icon::from_rgba(ICON.to_vec(), 32, 32)?)
            .with_menu(Box::new(Menu::with_items(&[&open, &quit])?))
            .with_menu_on_left_click(false)
            .build()?;
        Ok(Self {
            _icon: icon,
            open,
            quit,
        })
    }
}

/// Runs the daemon until it is told to quit.
pub fn run() -> Result<()> {
    let event_loop = EventLoopBuilder::<UserEvent>::with_user_event().build();
    let proxy = event_loop.create_proxy();
    let app = App::new(Box::new(move |notice| {
        let _ = proxy.send_event(UserEvent::Notice(notice));
    }));
    if !listen(&app)? {
        return Ok(());
    }
    let proxy = event_loop.create_proxy();
    MenuEvent::set_event_handler(Some(Arc::new(move |e| {
        let _ = proxy.send_event(UserEvent::Menu(e));
    })));
    let proxy = event_loop.create_proxy();
    TrayIconEvent::set_event_handler(Some(move |e| {
        let _ = proxy.send_event(UserEvent::Tray(e));
    }));

    let mut tray = None;
    event_loop.run(move |event, _, flow| {
        *flow = ControlFlow::Wait;
        match event {
            // Without an icon the daemon still works, and `stop` ends it.
            Event::NewEvents(StartCause::Init) => tray = Tray::new(&app).ok(),
            Event::UserEvent(UserEvent::Notice(Notice::Quit)) => {
                tray = None; // removes the icon
                *flow = ControlFlow::Exit;
            }
            Event::UserEvent(UserEvent::Notice(Notice::Language)) => {
                if let Some(tray) = &tray {
                    let labels = Labels::new(&app);
                    tray.open.set_text(labels.open);
                    tray.quit.set_text(labels.quit);
                }
            }
            Event::UserEvent(UserEvent::Menu(e)) => {
                if tray.as_ref().is_some_and(|t| e.id == *t.quit.id()) {
                    let app = app.clone();
                    thread::spawn(move || app.quit());
                } else {
                    open_interface();
                }
            }
            Event::UserEvent(UserEvent::Tray(TrayIconEvent::Click {
                button: MouseButton::Left,
                button_state: MouseButtonState::Up,
                ..
            })) => open_interface(),
            _ => {}
        }
    })
}
