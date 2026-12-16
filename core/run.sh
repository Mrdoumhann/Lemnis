#!/usr/bin/env bash
# Lemnis without GNOME, in a window: core/run.sh [command [argument ...]]
# Apps get a session bus of their own, or those already open on the desktop
# would answer there instead.
set -euo pipefail
cd "$(dirname "$0")"
cargo build --release --quiet
. ./layout.sh
(($#)) || set -- "${LEMNIS_TERMINAL:-alacritty}"
exec dbus-run-session -- target/release/lemnis "$@"
