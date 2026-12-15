#!/usr/bin/env bash
# Lemnis without GNOME, in a window: core/run.sh [command [argument ...]]
# Apps get a session bus of their own, or those already open on the desktop
# would answer there instead.
set -euo pipefail
cd "$(dirname "$0")"
cargo build --release --quiet
if [[ -z ${XKB_DEFAULT_LAYOUT:-} ]]; then
    # The first layout GNOME has, such as "tr" or "us+dvorak".
    source=$(gsettings get org.gnome.desktop.input-sources sources 2>/dev/null |
        sed -n "s/^[^(]*('xkb', '\([^']*\)').*/\1/p" || true)
    export XKB_DEFAULT_LAYOUT=${source%%+*}
    [[ $source == *+* ]] && export XKB_DEFAULT_VARIANT=${source#*+}
fi
(($#)) || set -- "${LEMNIS_TERMINAL:-alacritty}"
exec dbus-run-session -- target/release/lemnis "$@"
