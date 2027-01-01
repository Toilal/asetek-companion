# asetek-companion

Changes the force feedback profile of your Asetek SimSports wheelbase by itself when you
start a game, so that you no longer have to do it in RaceHub each time.

A small service runs in the background and detects the game. It activates the profile you
chose for that game or, if you chose none, the one Asetek recommends.

> **Early stage, unofficial, not affiliated with Asetek.** Reading the wheelbase is verified
> on a Forte. Switching profiles is written but not yet verified on hardware, and nothing has
> been run on Linux yet. Keep your hands off the wheel the first time.

## What it does

| | |
|---|---|
| Detect 20 games and switch profiles | yes |
| Find the installed games: Steam, Epic, Heroic, programs of Windows | yes |
| Show the wheelbase's state, profiles and settings | yes |
| Download Asetek's recommended presets | yes |
| A custom profile per game, from Asetek's or another game's | yes, imported with RaceHub |
| Write profiles into the wheelbase | not yet: use RaceHub |
| Test page: rotation, buttons, pedals, handbrake and shifter, live | yes, not yet tried on hardware |
| Drawing of the wheel on the Test page | Forte GT |
| Configure pedals, wheels, handbrake, shifter | not yet: use RaceHub |
| Firmware updates | never: use RaceHub ([safety rules](docs/SAFETY.md)) |

## Requirements

- An Asetek **Invicta, Forte, La Prima or Tony Kanaan** wheelbase, connected by USB.
- Profiles already stored in it: create them, or import Asetek's presets, with RaceHub
  (Windows only).
- **Windows** 10 or 11, or **Linux** 6.15 or later (its kernel provides the force feedback).
- To build it, as there is no installer yet: [Git](https://git-scm.com/), [Rust](https://rustup.rs/)
  1.101 or later (`rustup update stable`) and [Node.js](https://nodejs.org/) 26, the current LTS
  (with [fnm](https://github.com/Schniz/fnm): `fnm install` in the folder of the project), plus:
  - Windows: the "Desktop development with C++" workload of the
    [Visual Studio Build Tools](https://visualstudio.microsoft.com/visual-cpp-build-tools/).
    The interface also uses WebView2, already part of Windows 11.
  - Ubuntu, Debian: `sudo apt install build-essential libwebkit2gtk-4.1-dev librsvg2-dev`.
    Others: see [Tauri's list](https://v2.tauri.app/start/prerequisites/#linux).

## Install

```sh
git clone https://github.com/Toilal/asetek-companion.git
cd asetek-companion
cargo build --release
```

The programs are in `target/release`. You can move them, but keep the three together:

| Program | Role |
|---|---|
| `asetek-companion-ui` | The interface, in English, French and Spanish |
| `asetek-companion` | The command line: does everything the interface does |
| `asetek-companiond` | The background service: the only one that talks to the hardware |

On Windows, `packaging/windows/build.ps1` builds an installer instead (needs PowerShell 7),
into `target/release/bundle/nsis`. It installs the three
programs for the current user, without administrator rights. It is not signed: Windows
may warn about an unknown publisher.

On Linux, also allow your user to access the wheelbase, then plug it in again:

```sh
sudo cp packaging/linux/60-asetek.rules /etc/udev/rules.d/
sudo udevadm control --reload-rules && sudo udevadm trigger
```

To have it in the applications menu, with its icon:

```sh
packaging/linux/install-desktop.sh
```

## Run

Turn the wheelbase on, then start the interface:

```sh
target/release/asetek-companion-ui         # Windows: target\release\asetek-companion-ui.exe
```

It starts the service, which stays in the notification area when you close the window.

1. In **Games**, choose for each game "Asetek", its recommended preset, "Other game", which
   follows whatever that game uses, or "Custom", your own
   settings, which start as a copy of Asetek's or of another game's. Profiles that are not in the
   wheelbase yet have to be imported with RaceHub.
   Once the wheelbase has been read, this also works with it turned off.
2. In **Overview**, tick "Start with my session" to have the service always ready.
3. Start a game: its profile is activated.

To stop the service, right-click its icon and choose Quit. On Linux the icon shows on KDE
Plasma, Cinnamon, XFCE, LXQt, Budgie and Ubuntu; plain GNOME needs the AppIndicator extension.

### Command line

```sh
asetek-companion status                    # wheelbase, devices, running game
asetek-companion profiles                  # profiles stored in the wheelbase
asetek-companion games                     # games, their profile, Asetek's preset
asetek-companion assign acc "ACC Soft"     # use this profile for this game
asetek-companion assign ats --like ets2     # use the same profile as another game
asetek-companion customize acc --set main_gain=60   # use your own settings for this game
asetek-companion activate --slot 3         # switch now
asetek-companion set autostart on          # start the service with the session
asetek-companion set automatic off         # stop switching profiles by itself
asetek-companion stop                      # stop the service
asetek-companion --help
```

### Update, uninstall

Run `asetek-companion stop` first: Windows locks running programs. To update, `git pull` and
build again, or run the new installer. The interface and the command line replace a service
older than them when they start. To uninstall, use Windows' settings if you used the
installer. Otherwise run `asetek-companion set autostart off`, then `stop`, and delete
the folder, and on Linux `~/.local/share/applications/asetek-companion-ui.desktop`.

## Development

`cargo test`. Crates: `protocol` (frames, no I/O), `device` (HID), `core` (games, rules,
presets), `ipc` (requests to the service), `daemon`, `cli`, `ui` (Tauri).

The page is in `crates/ui/web`: Vue 3, Vuetify, Pinia and TypeScript 7. From the root of the project:

| | |
|---|---|
| `npm run dev` | everything, reloaded as you edit: the page, the interface and the service |
| `npm run check` | format (oxfmt), lint (oxlint), types and tests |
| `npm run format`, `npm run lint:fix` | fix what can be |

`cargo build` builds the page by itself, with npm.

`tsc` reads `.vue` files through `@vue/content-mapper`, still an alpha, so its version is pinned.

To add a language, translate `crates/ui/web/locales/en.json`, list it in `web/src/i18n.ts` and `vuetify.ts`, in the
command line's `language` option and in the daemon's `tray/mod.rs`.
See the [hardware specifications](docs/hardware/README.md) and the [roadmap](docs/ROADMAP.md).

MIT license.
