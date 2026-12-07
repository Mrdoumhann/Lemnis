#!/usr/bin/env bash
# Runs scenarios in a headless GNOME Shell with this copy of Lemnis, each in a
# Shell of its own, with settings, data and the session bus kept apart from the
# real ones (nothing here touches the desktop you are using).
#
#   tools/headless/run.sh [scenario ...] [-- WxH[@Hz]]
#
# With no scenario, every one in tools/headless/scenarios. ROOT=<folder> runs
# another copy of Lemnis. Pictures and logs go to .headless/<scenario>/ (or
# RESULTS=<folder>). LEMNIS_CONFIG=<folder> and LEMNIS_DATA=<folder> keep the
# settings and the data from one run to the next (folders of the test's own,
# never ~/.config or ~/.local/share).
# Exits non-zero if a check failed or a scenario did not finish.
set -uo pipefail
here=$(cd "$(dirname "$0")" && pwd)
root=$(realpath "${ROOT:-$here/../..}")
results=$(realpath -m "${RESULTS:-$here/../../.headless}")
size=1920x1080
scenarios=()
while (($#)); do
    case $1 in
        --) size=${2:-$size}; shift $(($# > 1 ? 2 : 1)) ;;
        *) scenarios+=("$1"); shift ;;
    esac
done
((${#scenarios[@]})) || scenarios=("$here"/scenarios/*.js)

glib-compile-schemas --strict "$root/schemas"
failed=0
for path in "${scenarios[@]}"; do
    [[ -f $path ]] || path=$here/scenarios/$path.js
    scenario=$(realpath "$path")
    name=$(basename "$scenario" .js)
    out=$results/$name
    rm -rf "$out"; mkdir -p "$out/out"
    work=$(mktemp -d -p "$results")
    runtime=$(mktemp -d "${XDG_RUNTIME_DIR:?}/lemnis-test-XXXXXX")
    data=${LEMNIS_DATA:-$work/data}
    mkdir -p "$work"/{config,cache,state,home/Downloads} "$data/gnome-shell/extensions"
    rm -rf "$data/gnome-shell/extensions/lemnis@mrdoumhann.github.io" \
        "$data/gnome-shell/extensions/lemnis-test@local"
    ln -s "$root" "$data/gnome-shell/extensions/lemnis@mrdoumhann.github.io"
    cp -r "$here/helper" "$data/gnome-shell/extensions/lemnis-test@local"
    env -u DISPLAY -u WAYLAND_DISPLAY HOME="$work/home" XDG_DOWNLOAD_DIR="$work/home/Downloads" \
        XDG_CONFIG_HOME="${LEMNIS_CONFIG:-$work/config}" \
        XDG_DATA_HOME="${LEMNIS_DATA:-$work/data}" XDG_CACHE_HOME="$work/cache" \
        XDG_STATE_HOME="$work/state" XDG_RUNTIME_DIR="$runtime" \
        LEMNIS_OUT="$out/out" LEMNIS_SCENARIO="$scenario" LEMNIS_ROOT="$root" \
        LEMNIS_WIN="$here/win.js" \
        timeout 300 dbus-run-session -- bash -c '
            gsettings set org.gnome.shell enabled-extensions \
                "[\"lemnis@mrdoumhann.github.io\",\"lemnis-test@local\"]"
            gsettings set org.gnome.shell disable-user-extensions false
            # Also on a GNOME metadata.json does not list yet (gnome.sh).
            gsettings set org.gnome.shell disable-extension-version-validation true
            gsettings set org.gnome.shell welcome-dialog-last-shown-version 999
            gsettings --schemadir "$1/schemas" set \
                org.gnome.shell.extensions.gnome-canvas welcome-screen false
            exec gnome-shell --headless --wayland --no-x11 \
                --wayland-display lemnis-test --virtual-monitor "$2"
        ' _ "$root" "$size" > "$out/shell.log" 2>&1
    rm -rf "$work" "$runtime" 2>/dev/null
    echo "== $name"
    grep -E "SAY:|PASS:|FAIL:|SCENARIO" "$out/shell.log" | sed 's/.*\(SAY:\|PASS:\|FAIL:\|SCENARIO\)/\1/'
    grep -E -A4 "JS ERROR|JS WARNING.*(gnome-canvas|lemnis)" "$out/shell.log" | head -30
    if grep -q "FAIL:\|SCENARIO FAILED" "$out/shell.log" || ! grep -q "SCENARIO DONE" "$out/shell.log"; then
        failed=1
    fi
done
exit $failed
