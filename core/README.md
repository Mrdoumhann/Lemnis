# Lemnis without GNOME

A Wayland compositor whose desktop is the endless canvas, on its own. Early:
it runs in a window of another desktop, and on the screen itself so far only
in a virtual computer. The GNOME extension does not use it.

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
| Ctrl + Alt + F1 to F12 | another terminal or session (on the screen itself) |
| Ctrl + Alt + Backspace | end Lemnis (on the screen itself) |

## On the screen itself
Built with `--features lemnis-shell/screen` (needs libseat, libinput, libgbm)
and started where there is no desktop. `LEMNIS_CARD`, `LEMNIS_OUTPUT` and
`LEMNIS_SCALE` choose the card, the monitor and the size: see
`shell/src/screen.rs`. All the virtual computer needs is in `target/vm`; its
card has one monitor and no 3D, so real drivers are not tried there.

## Parts
- `canvas/`: camera, placement and motion as plain numbers. Same answers as the
  extension's `lib/`: `tests/golden.js` asks that code, `tests/golden.rs`
  compares. After changing `lib/geometry.js` or `lib/cluster.js`:
  `gjs -m core/canvas/tests/golden.js > core/canvas/tests/golden.json`.
- `shell/`: the compositor, on [Smithay](https://github.com/Smithay/smithay)
  (MIT). Windows and the pointer are in canvas coordinates throughout; only
  drawing knows the camera.
- `$XDG_RUNTIME_DIR/<wayland socket>.lemnis`: other programs of the user ask
  for `state`, `show-all` or `fly X Y ZOOM`, a line each, answered in JSON.

## Not there yet
Real graphics cards, an entry on the login screen, several monitors, X11 apps, panels, notifications, a lock screen, screen sharing, touch, input
methods, tabs pulled out of browsers, HDR.
