#!/usr/bin/env bash
# Runs this working copy of Lemnis in a nested GNOME Shell (devkit window).
# Settings, data, cache, the D-Bus session and the runtime directory are its
# own, so the real desktop is left alone. Close the window to stop it; run
# again to load changed code. This is not a sandbox: apps started inside can
# still reach your files.
set -euo pipefail

root=$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")/.." && pwd)
dev=$root/.dev
uuid=lemnis@mrdoumhann.github.io
host_runtime=${XDG_RUNTIME_DIR:?not in a desktop session}
host_wayland=${WAYLAND_DISPLAY:?needs a Wayland session}
[[ $host_wayland == /* ]] || host_wayland=$host_runtime/$host_wayland

# Short, because socket paths have a length limit. A separate runtime directory
# keeps the nested session's portal and gvfs mounts away from the real ones.
runtime=$host_runtime/lemnis-dev
exec 9>"$host_runtime/lemnis-dev.lock"
flock -n 9 || { echo 'The nested shell is already running.' >&2; exit 1; }
mkdir -p -m 700 "$runtime"

# Read from the real session before the environment changes.
background=$(gsettings get org.gnome.desktop.background picture-uri)
background_dark=$(gsettings get org.gnome.desktop.background picture-uri-dark)
sources=$(gsettings get org.gnome.desktop.input-sources sources)
scheme=$(gsettings get org.gnome.desktop.interface color-scheme)
glib-compile-schemas --strict "$root/schemas"
mkdir -p "$dev"/{config,data/gnome-shell/extensions,cache,state}
ln -sfn "$root" "$dev/data/gnome-shell/extensions/$uuid"

# Must be set before dbus-run-session: its dconf service inherits them.
export XDG_CONFIG_HOME=$dev/config XDG_DATA_HOME=$dev/data
export XDG_CACHE_HOME=$dev/cache XDG_STATE_HOME=$dev/state
export XDG_RUNTIME_DIR=$runtime
# The viewer window is shown on the real desktop and gets its picture over the
# real PipeWire. Sound goes there too, so that the media widget's loudness
# works as it does in the real session.
export WAYLAND_DISPLAY=$host_wayland PIPEWIRE_RUNTIME_DIR=$host_runtime
export PULSE_SERVER=unix:$host_runtime/pulse/native
unset DISPLAY

dbus-run-session -- bash -c '
    # Earlier versions of this script set the other key.
    gsettings --schemadir "$7/schemas" reset org.gnome.shell.extensions.gnome-canvas window-modifier
    gsettings set org.gnome.shell enabled-extensions "[\"$1\"]"
    gsettings set org.gnome.shell disable-user-extensions false
    gsettings set org.gnome.shell welcome-dialog-last-shown-version 999
    gsettings set org.gnome.desktop.background picture-uri "$3"
    gsettings set org.gnome.desktop.background picture-uri-dark "$4"
    gsettings set org.gnome.desktop.input-sources sources "$5"
    gsettings set org.gnome.desktop.interface color-scheme "$6"
    (sleep 8; echo "--- extension state"; gnome-extensions info "$1") &
    gnome-shell --devkit 2>&1 | tee "$2/shell.log"
' lemnis-dev "$uuid" "$dev" "$background" "$background_dark" "$sources" "$scheme" "$root" 2>&1 |
    tee "$dev/session.log"
