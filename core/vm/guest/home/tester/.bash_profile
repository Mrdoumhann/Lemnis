# Lemnis on the first terminal, as a login screen would start it.
if [[ $(tty) == /dev/tty1 ]]; then
    export XDG_SESSION_TYPE=wayland XDG_CURRENT_DESKTOP=Lemnis LEMNIS_TERMINAL=foot
    export XKB_DEFAULT_LAYOUT=tr RUST_BACKTRACE=1
    [[ $(</proc/cmdline) =~ lemnis.mod=([a-z]+) ]] && export LEMNIS_MOD=${BASH_REMATCH[1]}
    # From the disk: the folder shared with the host does not survive a sleep.
    mkdir -p ~/own ~/.local/share/applications
    cp /opt/lemnis/lemnis ~/lemnis
    cp /opt/lemnis/lemnis-own ~/own/
    cp /opt/lemnis/*.{desktop,list} ~/.local/share/applications/
    export PATH=$HOME/own:$PATH
    ~/lemnis &> /tmp/lemnis.log
    echo "lemnis ended: $?" >> /tmp/lemnis.log
fi
