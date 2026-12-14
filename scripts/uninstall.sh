#!/bin/sh
set -eu
data="${XDG_DATA_HOME:-$HOME/.local/share}"
rm -f "$HOME/.local/bin/strata" \
  "$data/applications/io.github.strata.Strata.desktop" \
  "$data/icons/hicolor/scalable/apps/io.github.strata.Strata.svg" \
  "$data/icons/hicolor/symbolic/apps/io.github.strata.Strata-symbolic.svg"
echo "removed"
