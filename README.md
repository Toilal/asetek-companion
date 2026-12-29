# asetek-companion

Unofficial open source companion for Asetek SimSports hardware, on Windows and Linux.
It activates the right force feedback profile when a game starts, and uses the
profiles Asetek recommends unless you choose others.

> **Early stage.** Only reading is verified on real hardware (Forte). Not affiliated with Asetek.
> Firmware updates stay with the official RaceHub: see [the safety rules](docs/SAFETY.md).

## Usage

Three programs, built side by side by `cargo build`:

| Program | Role |
|---|---|
| `asetek-companiond` | Background service, with an icon in the notification area. The only one that talks to the hardware: detects games, switches profiles, downloads presets. |
| `asetek-companion-ui` | Graphical interface (English, French, Spanish). |
| `asetek-companion` | Command line. Does everything the interface does. |

The interface and the command line start the service when it is not running. To stop it,
right-click its icon, or run `asetek-companion stop`.

```sh
asetek-companion status                    # wheelbase, devices, running game
asetek-companion games                     # games, their profile, Asetek's preset
asetek-companion assign acc "ACC Soft"     # game -> profile
asetek-companion activate --slot 3         # switch now
asetek-companion set autostart on          # start the service with the session
asetek-companion --help
```

Games you did not assign use the preset Asetek recommends. Presets are downloaded from
Asetek's public server when the service starts, then once a day. Installing one into the
base still goes through RaceHub for now. `set recommended off` turns recommendations off.

## Linux

Force feedback comes from the kernel (`hid-universal-pidff`, Linux 6.15 or later).
To let this tool access the base, install the udev rule:

```sh
sudo cp packaging/linux/60-asetek.rules /etc/udev/rules.d/
sudo udevadm control --reload-rules && sudo udevadm trigger
```

The icon uses StatusNotifierItem: KDE Plasma, Cinnamon, XFCE, LXQt, Budgie and Ubuntu show
it as is, plain GNOME needs the AppIndicator extension. Without it, use the command line.

## Development

`cargo test`. Crates: `protocol` (frames, no I/O), `device` (HID), `core` (games, rules,
presets), `ipc` (requests to the service), `daemon`, `cli`, `ui` (Tauri, plain HTML and JavaScript).
To add a language, translate `crates/ui/web/locales/en.json`, list it in `app.js`, in the
command line's `language` option and in the daemon's `tray/mod.rs`.
On Linux the interface needs [Tauri's system packages](https://v2.tauri.app/start/prerequisites/#linux).
See the [protocol](docs/PROTOCOL.md) and the [roadmap](docs/ROADMAP.md).

MIT license.
