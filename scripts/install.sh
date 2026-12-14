#!/bin/sh
# installs strata for the current user so it shows in the app grid and dock
set -eu
root=$(cd "$(dirname "$0")/.." && pwd)
bin="$root/target/release/strata"
[ -x "$bin" ] || { echo "build first with cargo build --release"; exit 1; }

data="${XDG_DATA_HOME:-$HOME/.local/share}"
mkdir -p "$HOME/.local/bin" "$data/applications"
install -m 755 "$bin" "$HOME/.local/bin/strata"
cp -r "$root/data/icons/hicolor" "$data/icons/"
sed "s|^Exec=.*|Exec=$HOME/.local/bin/strata|" "$root/data/io.github.strata.Strata.desktop" \
  > "$data/applications/io.github.strata.Strata.desktop"

gtk-update-icon-cache -q -t "$data/icons/hicolor" 2>/dev/null || true
update-desktop-database -q "$data/applications" 2>/dev/null || true
echo "installed, find Strata in your apps"
