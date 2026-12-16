#!/usr/bin/env bash
# The first time, what was chosen on GNOME is how Lemnis begins too: the mouse,
# the pointer and the apps in the dock. GNOME's own settings are only read.
set -uo pipefail
settings=${XDG_CONFIG_HOME:-$HOME/.config}/lemnis/settings
[[ ! -e $settings ]] && command -v gsettings > /dev/null || exit 0

get() {
    gsettings get "org.gnome.$1" "$2" 2> /dev/null | sed "s/^uint32 //; s/^'\(.*\)'$/\1/"
}
choose() {
    [[ -z $2 ]] || echo "$1 = $2"
}
yes() {
    case $(get "$1" "$2") in true) echo yes ;; false) echo no ;; esac
}
mouse=desktop.peripherals.mouse
text=$(
    choose pointer-theme "$(get desktop.interface cursor-theme)"
    choose pointer-size "$(get desktop.interface cursor-size)"
    choose pointer-speed "$(get $mouse speed)"
    [[ $(get $mouse accel-profile) != flat ]] || echo "pointer-even = yes"
    choose left-handed "$(yes $mouse left-handed)"
    choose natural-wheel "$(yes $mouse natural-scroll)"
    choose natural-touchpad "$(yes desktop.peripherals.touchpad natural-scroll)"
    choose tap "$(yes desktop.peripherals.touchpad tap-to-click)"
    choose repeat-delay "$(get desktop.peripherals.keyboard delay)"
    [[ $(get desktop.interface clock-format) != 12h ]] || echo "clock = 12"
    choose dock "$(gsettings get org.gnome.shell favorite-apps 2> /dev/null |
        grep -o "'[^']*\.desktop'" | sed "s/^'//; s/\.desktop'$//; s/^org.gnome.Nautilus$/lemnis-files/; s/^org.gnome.Settings$/lemnis-settings/" | paste -sd, | sed 's/,/, /g')"
)
if [[ -n $text ]]; then
    mkdir -p "$(dirname "$settings")"
    echo "$text" > "$settings"
fi
