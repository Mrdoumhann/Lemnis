# Lemnis without GNOME

A Wayland compositor whose desktop is the endless canvas, on its own. Early:
it runs in a window of another desktop, or on the screen itself (tried on one
AMD card, with one monitor). The GNOME extension does not use it.

```
core/run.sh                    a terminal on the canvas
core/run.sh nautilus           or any other app
core/test.sh                   the tests (needs GNOME Shell, gjs and GTK 4)
core/session/import-gnome.sh   once: what was chosen in the GNOME extension for
                               corners, window sizes, the dock and app folders

make vm                        Lemnis alone on a virtual computer, in a window;
                               again, the new Lemnis in the same window
core/vm/build.sh               that computer's disk and Lemnis, without a window
core/vm/test.py                the tests there (needs podman, QEMU, Pillow)
```

The window key is Alt in a window and Super on the screen itself
(`LEMNIS_MOD=alt` or `super` changes it). With `make vm` it is Alt.

| | |
|---|---|
| Drag on the empty canvas | a box round windows: tidy them, in a row or column, half as wide or high, undo |
| Shift or middle drag on the empty canvas, or two fingers on it | move the view |
| A window moved to the left, right or top edge | it takes that half, or the whole |
| The wheel while a window is being moved | wider and narrower; with Alt, taller and lower |
| The pointer in a corner of the screen | what was chosen for it: at first the top left one shows all windows |
| Wheel on the empty canvas, Alt + wheel anywhere | zoom |
| Alt + drag, Alt + right drag | move, resize a window |
| Alt + click | go to the window, at 100% |
| Alt + Enter | terminal (the one chosen in the settings, or `LEMNIS_TERMINAL`) |
| Alt + 0, Alt + 1 | show all, the window in use at 100% |
| Alt + arrows, Alt + Tab | the next window that way, the one longest unused |
| Alt + F, Alt + Q | fill the screen and back, close |
| Alt + T | the next theme |
| Alt + V | what was copied: a press puts it back in the clipboard |
| Alt + Esc | the computer: lock, sleep, log out, restart, shut down (not in a window) |
| Super + L | lock the screen (not in a window) |
| the keys for the sound | louder, quieter, silent, and the microphone off and on |
| the keys for what is playing | play and pause, next, previous, stop, told to the player |
| Print | a picture of the screen; with Alt, of the window in use; with Shift, of what you draw around or the window you click |
| Alt alone, or Alt + A | the shelf of all apps: type to search, Enter opens, Esc goes back |
| Ctrl + Alt + F1 to F12 | another terminal or session (on the screen itself) |
| Ctrl + Alt + Backspace | end Lemnis (on the screen itself) |

## The dock
A click opens an app or goes to its window, again to its next one; the middle
button opens another. The right button keeps an app in the dock or takes it out,
there and on the shelf. A window with the whole screen covers the dock.

Beside the clock are the sound (a press silences it, the wheel turns it up and
down, the right button opens the mixer if there is one), the network (a press
opens the settings there), the computer (lock, sleep, log out, restart, shut
down) and, when notifications were missed, a bell: a press shows them, the right
button forgets them.

With `dock-perf = yes` (Settings, Canvas) two small measures show how busy
the processor is and how full the memory. Apps in folders (the `app-folders`
line of the settings, `name: app, app | name: app`) are behind a box of their
own among all apps.

Apps that stay on without a window show their signs there too: a press opens
them, the right button has their list.

## Its own apps
One small program, `lemnis-own`, drawn like the rest of Lemnis and in its theme:

- **Settings**: the theme and the clock, the size of everything, the mouse, the
  keyboard, the sound, the network, which app opens what, the keys, and how
  windows go along with the mouse on the canvas and at the screen's corners.
- **Files**: made to be GNOME Files 51 in its names, places, menus and keys
  (`design/files.md` says where it is the same and where not): folders open in
  place, tabs, the trash, disks, servers (sftp, smb, ftp, dav) as folders, search,
  Open With, Compress, Properties, Preferences. Typing searches the folder, the
  right button has the rest. Files are copied, cut and dragged to and from other
  apps; nothing is ever written over. Servers need `rclone` and `fuse3`.
- **Notes**: a list, and each note in a window of its own. They are the files
  the GNOME extension keeps, in `~/.local/share/gnome-canvas/notes`, so both
  see the same notes. Bold and headings are kept but not yet shown.
- **Pictures**: a press on one in Files, the arrows for the others, the wheel to
  come nearer.

They are on the shelf in Lemnis only. Which app opens what is kept in
`~/.config/lemnis-mimeapps.list`, so that other desktops keep theirs.

## Apps that speak X11
Steam, many games and older apps do. They open like any other where
`xwayland-satellite` is installed, which is started by the first of them. A game
may hold the mouse; Super, which opens the shelf, gets it back.

## The lock
Super + L, `loginctl lock-session` and the computer's going to sleep lock the
screen. Nothing of the canvas is drawn then, no app hears of the mouse or the
keyboard, and only the sound's keys still work. The password is checked by PAM
with the rules in `/etc/pam.d/lemnis`, or those of `login`. Should Lemnis itself
fail while it is locked, the session ends with it. From another terminal,
`loginctl unlock-session` opens it.

## What apps say
Notifications come up at the top right, the newest above. A press on one goes to
its app, the right button or × puts it away; while the pointer is on it, it
stays. Over a window with the whole screen only urgent ones are shown, and the
others wait. This is on the screen itself only: in a window, the desktop around
has them.

Pictures of the screen go to the folder for pictures, under Screenshots, and to
the clipboard. The sound is PipeWire's, through `wpctl`.

What was copied stays when its app is closed, and the last 40 of it are in a
list, until Lemnis ends. What a password manager copies is not kept.

When a program needs the system's password (polkit), Lemnis asks for it; nothing
else hears the keys then.

## Settings
All in one file, `~/.config/lemnis/settings`, lines of `name = value`. A change
is seen as soon as it is written, by the Settings or by hand.

| | |
|---|---|
| `theme` | Lemnis, Lemnis dark, or one of your own from `~/.config/lemnis/themes` |
| `icons` | the icon theme by its folder's name: Papirus (the usual), or any in `~/.local/share/icons` or `/usr/share/icons`; single icons of one's own go in `~/.local/share/icons/hicolor` |
| `dock` | the apps kept in it, by the names of their desktop files, with commas between |
| `scale` | how large everything is: 1, 1.5, 2 |
| `clock` | 24 or 12 |
| `window-key` | super or alt |
| `terminal` | the name of its desktop file |
| `keyboard`, `keyboard-options` | as `tr`, `us+intl`, or `tr,us`; options as XKB calls them |
| `repeat-delay`, `repeat-rate` | milliseconds, and letters a second |
| `pointer-theme`, `pointer-size` | |
| `pointer-speed`, `pointer-even` | -1 to 1; `yes`: the same however fast the hand |
| `left-handed`, `natural-wheel`, `natural-touchpad`, `tap` | yes or no |
| `monitor` | which one, as `DP-1` |

On the login screen's Lemnis, the first time, the mouse, the pointer, the clock
and the dock begin as they are on GNOME. GNOME's settings are only read.

## On the login screen
`core/install.sh`, on Arch or CachyOS: makes a package and installs it; Lemnis is
then beside GNOME under the wheel of the login screen. After a change, again.
`sudo pacman -R lemnis` takes it away. `core/vm/login.py` tries the same on a
virtual Arch with today's packages. The log: `journalctl --user -t lemnis`.

What the user has start at login starts here too.

When it ends, the apps are asked to close first. One that stays open, with a
question perhaps, keeps Lemnis open; the keys pressed twice end it all the same.

## On the screen itself
`core/screen.sh build` on the desktop (needs libseat, libinput, libgbm), then
`core/screen.sh` from a text terminal (Ctrl+Alt+F3). It ends by itself after
three minutes; `LEMNIS_MINUTES=0` for no limit. `LEMNIS_CARD`, `LEMNIS_OUTPUT`
and `LEMNIS_SCALE` choose the card, the monitor and the size: see
`shell/src/screen.rs`. All the virtual computer needs is in `target/vm`; its
card has one monitor and no 3D, so real drivers are not tried there.

## Parts
- `canvas/`: camera, placement and motion as plain numbers. Same answers as the
  extension's `lib/`: `tests/golden.js` asks that code, `tests/golden.rs`
  compares. After changing `lib/geometry.js` or `lib/cluster.js`:
  `gjs -m core/canvas/tests/golden.js > core/canvas/tests/golden.json`.
- `pixels/`: what the desktop is drawn with: title bars, the dock, menus and
  themes, as tables and rules, and the finder of icons in the icon theme chosen
  (Papirus to begin with). Text is in ordinary fonts (`words/`); a small pixel
  font is left for what cannot wait for them. `design/` is the draft it comes
  from: open `design/index.html`.
- `apps/`: the apps there are, from their desktop files: names, search, how they
  are started, and their icons.
- `settings/`: the one file of settings, for all that read or change it.
- `own/`: its own apps, ordinary Wayland programs.
- `shell/`: the compositor, on [Smithay](https://github.com/Smithay/smithay)
  (MIT). Windows and the pointer are in canvas coordinates throughout; only
  drawing knows the camera.
- `$XDG_RUNTIME_DIR/<wayland socket>.lemnis`: other programs of the user ask
  for `state`, `show-all`, `fly X Y ZOOM` or `theme [NAME]`, a line each,
  answered in JSON.

## Not there yet
Several monitors, the keys for the brightness, notes, screen sharing, signs of
apps that stay open without a window, touch, input methods, tabs pulled out of browsers, HDR.
