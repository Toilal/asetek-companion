#!/bin/sh
# Adds the interface to the applications menu of the current user. Desktops take
# the icon of the window from there. Run it again if the programs move.
# Usage: install-desktop.sh [folder of the programs]
set -eu

root=$(cd "$(dirname "$0")/../.." && pwd)
programs=$(cd "${1:-$root/target/release}" && pwd)
name=asetek-companion-ui
data=${XDG_DATA_HOME:-$HOME/.local/share}

test -x "$programs/$name" || { echo "$programs/$name does not exist: build it first" >&2; exit 1; }

install -Dm644 "$root/crates/ui/web/src/assets/icon.svg" "$data/icons/hicolor/scalable/apps/$name.svg"
install -Dm644 "$root/crates/ui/icons/icon.png" "$data/icons/hicolor/256x256/apps/$name.png"
# An icon cache older than its folder is ignored.
touch "$data/icons/hicolor"
mkdir -p "$data/applications"
# The file is named after the application id of the window.
cat > "$data/applications/$name.desktop" <<EOF
[Desktop Entry]
Type=Application
Name=Asetek Companion
Comment=Force feedback profiles for Asetek SimSports wheelbases
Comment[fr]=Profils de retour de force pour les bases Asetek SimSports
Comment[es]=Perfiles de force feedback para las bases Asetek SimSports
Exec="$programs/$name"
Icon=$name
Categories=Game;
StartupWMClass=$name
EOF
echo "Installed $data/applications/$name.desktop"
