#!/usr/bin/env bash
# Makes the small pictures of the moving backgrounds shown in the settings
# (assets/backgrounds/), with the Lemnis theme, in a headless GNOME Shell with
# settings of its own. Run it again after changing how a background looks.
set -euo pipefail

here=$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")" && pwd)
root=$(cd -- "$here/../.." && pwd)
work=$(mktemp -d)
runtime=$(mktemp -d "${XDG_RUNTIME_DIR:?}/lemnis-thumbs-XXXXXX")
trap 'rm -rf "$work" "$runtime" 2>/dev/null || true' EXIT
mkdir -p "$work"/{config,data/gnome-shell/extensions,cache,state}
ln -s "$root" "$work/data/gnome-shell/extensions/lemnis@mrdoumhann.github.io"
cp -r "$here/helper" "$work/data/gnome-shell/extensions/lemnis-thumbnails@local"
glib-compile-schemas --strict "$root/schemas"

env -u DISPLAY -u WAYLAND_DISPLAY XDG_CONFIG_HOME="$work/config" \
    XDG_DATA_HOME="$work/data" XDG_CACHE_HOME="$work/cache" \
    XDG_STATE_HOME="$work/state" XDG_RUNTIME_DIR="$runtime" \
    LEMNIS_THUMBNAILS="$root/assets/backgrounds" \
    timeout 170 dbus-run-session -- bash -c '
        gsettings set org.gnome.shell enabled-extensions \
            "[\"lemnis@mrdoumhann.github.io\",\"lemnis-thumbnails@local\"]"
        gsettings set org.gnome.shell disable-user-extensions false
        gsettings set org.gnome.shell welcome-dialog-last-shown-version 999
        gsettings --schemadir "$1/schemas" set \
            org.gnome.shell.extensions.gnome-canvas welcome-screen false
        exec gnome-shell --headless --wayland --no-x11 \
            --wayland-display lemnis-thumbnails --virtual-monitor 640x360
    ' _ "$root" > "$work/shell.log" 2>&1 || true

if ! grep -q 'thumbnails: done' "$work/shell.log"; then
    grep -E -A3 'thumbnails:|JS ERROR' "$work/shell.log" >&2 || tail -20 "$work/shell.log" >&2
    exit 1
fi
ls -l "$root/assets/backgrounds"
