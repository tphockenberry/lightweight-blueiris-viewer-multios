#!/bin/sh
set -eu
here=$(CDPATH= cd -- "$(dirname -- "$0")" && pwd)
data=${XDG_DATA_HOME:-$HOME/.local/share}
mkdir -p "$data/applications" "$data/icons/hicolor/256x256/apps"
cp "$here/blueirisviewer.png" "$data/icons/hicolor/256x256/apps/blueirisviewer.png"
# Reject unusual characters rather than emit an unsafe Desktop Entry Exec line.
case "$here" in *[!a-zA-Z0-9_./\ -]*) echo 'Move the extracted folder to a simple path before installing the launcher.' >&2; exit 1;; esac
printf '[Desktop Entry]\nType=Application\nName=Lightweight Blue Iris Viewer\nExec="%s/BlueIrisViewer"\nIcon=blueirisviewer\nTerminal=false\nCategories=Utility;\n' "$here" > "$data/applications/blueirisviewer.desktop"
printf 'Installed per-user Blue Iris Viewer launcher.\n'
