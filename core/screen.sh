#!/usr/bin/env bash
# Lemnis on the screen itself, without a desktop around it:
#
#   core/screen.sh build              compile it; from the desktop, beforehand
#   core/screen.sh [command ...]      start it; from a text terminal, Ctrl+Alt+F3
#
# It ends by itself after LEMNIS_MINUTES (3; 0 for never), should the screen
# stay dark. What it says goes to ~/.local/state/lemnis/screen.log.
set -euo pipefail
cd "$(dirname "$0")"
program=target/lemnis-screen

if [[ ${1:-} == build ]]; then
    if ! pkg-config --exists libseat; then
        echo "libseat is missing. On Arch and CachyOS: sudo pacman -S seatd" >&2
        exit 1
    fi
    # A folder of its own, or core/run.sh would put its Lemnis in this one's place.
    cargo build --release --features lemnis-shell/screen --target-dir target/screen
    [[ ! -f $program ]] || cp "$program" "$program.old"
    cp target/screen/release/lemnis "$program.new"
    mv "$program.new" "$program"
    echo "Ready. Now Ctrl+Alt+F3, log in, and: $PWD/screen.sh"
    exit
fi

if [[ -n ${WAYLAND_DISPLAY:-}${DISPLAY:-} ]]; then
    echo "This is for a text terminal (Ctrl+Alt+F3). In a window: core/run.sh" >&2
    exit 1
fi
if [[ ! -x $program ]]; then
    echo "First, on the desktop: core/screen.sh build" >&2
    exit 1
fi
. ./layout.sh
(($#)) || set -- "${LEMNIS_TERMINAL:-alacritty}"
log=${XDG_STATE_HOME:-$HOME/.local/state}/lemnis/screen.log
mkdir -p "$(dirname "$log")"
export XDG_SESSION_TYPE=wayland XDG_CURRENT_DESKTOP=Lemnis RUST_BACKTRACE=1
code=0
dbus-run-session -- timeout --foreground --kill-after=10 "${LEMNIS_MINUTES:-3}m" \
    "$program" "$@" &> "$log" || code=$?
case $code in
    0) echo "Lemnis ended." ;;
    124) echo "Lemnis ended: its time was up (LEMNIS_MINUTES=0 for no limit)." ;;
    *) echo "Lemnis ended with an error ($code):"; tail -15 "$log" ;;
esac
