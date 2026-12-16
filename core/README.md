# Lemnis without GNOME

A Wayland compositor whose desktop is the endless canvas, on its own. Early:
it runs in a window of another desktop, or on the screen itself (tried on one
AMD card, with one monitor). The GNOME extension does not use it.

```
core/run.sh                    a terminal on the canvas
core/run.sh nautilus           or any other app
core/test.sh                   the tests (needs GNOME Shell, gjs and GTK 4)

make vm                        Lemnis alone on a virtual computer, in a window;
                               again, the new Lemnis in the same window
core/vm/build.sh               that computer's disk and Lemnis, without a window
core/vm/test.py                the tests there (needs podman, QEMU, Pillow)
```

The window key is Alt in a window and Super on the screen itself
(`LEMNIS_MOD=alt` or `super` changes it). With `make vm` it is Alt.

| | |
|---|---|
| Drag the empty canvas, or two fingers on it | move the view |
| Wheel on the empty canvas, Alt + wheel anywhere | zoom |
| Alt + drag, Alt + right drag | move, resize a window |
| Alt + click | go to the window, at 100% |
| Alt + Enter | terminal (`LEMNIS_TERMINAL`, else Alacritty) |
| Alt + 0, Alt + 1 | show all, the window in use at 100% |
| Alt + arrows, Alt + Tab | the next window that way, the one longest unused |
| Alt + F, Alt + Q | fill the screen and back, close |
| Alt + T | the next theme |
| Alt alone, or Alt + A | the shelf of all apps: type to search, Enter opens, Esc goes back |
| Ctrl + Alt + F1 to F12 | another terminal or session (on the screen itself) |
| Ctrl + Alt + Backspace | end Lemnis (on the screen itself) |

## The dock
A click opens an app or goes to its window, again to its next one; the middle
button opens another. The right button keeps an app in the dock or takes it out,
there and on the shelf. A window with the whole screen covers the dock.

## Settings
`~/.config/lemnis/settings`, read at the start, lines of `name = value`. So far
there are `dock`, the apps kept in it by the names of their desktop files, with
commas between, and `theme`: 16-bit, 16-bit night, 8-bit, Super, Handheld, Night, Paper or
Nineties.

## On the login screen
`core/install.sh`, on Arch or CachyOS: makes a package and installs it; Lemnis is
then beside GNOME under the wheel of the login screen. After a change, again.
`sudo pacman -R lemnis` takes it away. `core/vm/login.py` tries the same on a
virtual Arch with today's packages. The log: `journalctl --user -t lemnis`.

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
- `pixels/`: what the desktop is drawn with: a pixel font with Turkish and
  Western European letters, symbols, title bars and themes, as tables and rules,
  no picture files. One Lemnis pixel is 2×2 units of the canvas. Titles the font
  cannot write are in an ordinary one (`shell/src/words.rs`). `design/` is the
  draft it comes from: open `design/index.html`.
- `apps/`: the apps there are, from their desktop files: names, search, how they
  are started, and their own icons made into ones of 32 pixels in few colours.
- `shell/`: the compositor, on [Smithay](https://github.com/Smithay/smithay)
  (MIT). Windows and the pointer are in canvas coordinates throughout; only
  drawing knows the camera.
- `$XDG_RUNTIME_DIR/<wayland socket>.lemnis`: other programs of the user ask
  for `state`, `show-all`, `fly X Y ZOOM` or `theme [NAME]`, a line each,
  answered in JSON.

## Not there yet
Several monitors, X11 apps, sound and network in the dock, notifications, a lock screen, screen sharing, touch, input
methods, tabs pulled out of browsers, HDR.
