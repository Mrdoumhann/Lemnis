# Settings: all that GNOME Settings does, and where ours is

✓ there, – not needed (with the reason), ✗ not yet. Backends are programs and
services of the system, never parts of GNOME.

| | Panel | Backend | Ours |
|---|---|---|---|
| ✓ | Look: theme, clock | own settings file | Look, Theme |
| ✓ | Sound: devices, volume, mute | wpctl | Sound |
| ✓ | Network: cable, Wi-Fi, passwords | nmcli | Network |
| ✓ | Bluetooth: on/off, join, pair, forget | bluetoothctl | Bluetooth; looking for devices is "Look again" |
| ✓ | Power: battery, time left, charger, power mode | sysfs, powerprofilesctl | Power; sleep and lid timing: not needed, no idle lock by design |
| ✓ | Mouse and touchpad | own settings | Mouse |
| ✓ | Keyboard: layout, repeat | own settings | Keyboard, Keys |
| ✓ | Default apps | mimeapps.list | Apps |
| ✓ | About: system, kernel, processor, memory, disk | os-release, /proc | About |
| ✓ | Windows, corners, Files | own settings | Canvas, Files |
| ✓ | Displays: size, refresh rate | own compositor | Screen: scale, and the sizes with their rates from the monitor; asks to keep a new size and goes back after 15 s. Several screens and night light: not needed yet, Lemnis drives one monitor |
| ✓ | Date and time, time zone | timedatectl (polkit asks by our agent) | Date and time: network time, time zone with search |
| ✓ | Region and language | localectl | Language: with search; formats follow it |
| ✓ | Notifications: do not disturb | own notices | Notifications: only urgent ones shown, the rest waits in the bell. Per app: not needed |
| ✓ | Users: name, password | passwd | User: login, name, home; the password is changed in a terminal by passwd (no accountsservice) |
| ✓ | Accessibility: text size, contrast, pointer | own settings | Accessibility: size, pointer size, a high-contrast theme |
| ✓ | Privacy: recent files, clipboard | own settings | Privacy: clear recent files; the clipboard is only in memory, never kept |
| – | Online accounts, Search, Sharing, Multitasking, Mobile network | | GNOME's own services; not in Lemnis |
| – | Printers | CUPS | only if a printer is there; the service is off here |
| – | Wacom, colour profiles, thunderbolt | | no such hardware here |
