# Lemnis without GNOME

A Wayland compositor whose desktop is the endless canvas, on its own. Early:
it runs in a window of another desktop and is not one to log into yet. The
GNOME extension does not use it.

```
core/run.sh                    a terminal on the canvas
core/run.sh nautilus           or any other app
core/test.sh                   the tests (needs GNOME Shell, gjs and GTK 4)
```

The window key is Alt (`LEMNIS_MOD=super` changes it).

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
Running on the screen itself (DRM, libinput, logind), several monitors, X11
apps, panels, notifications, a lock screen, screen sharing, touch, input
methods, tabs pulled out of browsers, HDR.
