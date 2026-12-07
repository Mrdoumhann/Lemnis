<p align="center">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="assets/logo.png">
    <img src="assets/logo-light.png" alt="Lemnis: endless desktop for GNOME" width="520">
  </picture>
</p>

<p align="center">
  <img src="screenshots/zoomed-out.webp" alt="Zoomed out: widgets, settings, files and two 3D apps side by side on the canvas, the dock on the left" width="100%">
</p>
<table>
  <tr>
    <td><img src="screenshots/canvas-dock-top.webp" alt="Windows and widgets on the canvas, the dock along the top"></td>
    <td><img src="screenshots/canvas-apps.webp" alt="Blender, Settings and Files on the canvas in the theme's colours"></td>
  </tr>
  <tr>
    <td><img src="screenshots/widgets.webp" alt="Widgets: what is playing, clipboard, images, clock, system monitor and notes"></td>
    <td><img src="screenshots/digital-rain.webp" alt="The Digital rain background with Files and Settings"></td>
  </tr>
</table>

Lemnis turns the GNOME desktop into an **endless, zoomable canvas** for your
windows. Put a window anywhere, pan to it, zoom out to see everything at once,
zoom back in and keep working. The windows are the real ones, so they stay live
and usable at any zoom, and your GNOME apps, settings and menus stay as you know
them.

It is a GNOME Shell extension for **GNOME 49, 50 and 51 on Wayland**. *Vibe coded with
Claude.*

> **Experimental.** Used daily with one monitor; several have only been tried in
> a test with virtual ones. It leans on the insides of
> GNOME Shell and Mutter, so test it again after every major GNOME release.

## Features
- **Endless canvas:** pan with momentum, zoom at the pointer, show all windows
  and go back, jump to the window in a direction, save views as bookmarks.
- **A dock in place of the top bar, if you want it:** system menu, clock and calendar, disks,
  app and folder shortcuts, running apps, performance graphs and a minimap. Any
  screen edge, wide, narrow or hidden, with cards you can drag into your own
  order.
- **Several monitors:** one canvas across all of them, arranged as in GNOME's
  settings, with a dock on the primary one or on each.
- **Window sizes that make sense:** presets per app, a largest size that keeps
  windows on screen, and "Reset size" in the window menu.
- **Sizing on the move:** drag to an edge to size a window, or turn the wheel
  while moving it to change its width and height.
- **Screen corners:** each of the four can do one thing: see every window and
  pick one, go back to the previous view, go home, lock the screen and more.
- **Widgets:** notes, a clock, a system monitor, what is playing, images
  from a folder, YouTube and what was copied, on the canvas or pinned to the screen, below the
  windows or in front of them.
- **Welcome screen:** after logging in, one button takes you to the canvas.
- **Layout tools:** named, coloured groups; tidy and undo; grid snapping; new
  windows and widgets keep together; apps reopen at their old size.
- **App menu on Super, with the dock:** type to search, with GNOME's own app folders.
- **Hand-picked themes** that colour the whole extension, a custom theme with
  every colour open, and, if you like, GNOME apps in the same colours.
- **Backgrounds:** a plain colour or your wallpaper, dot or line grid, and eight
  animated ones, drawn with original shaders.

## Install
You need `make`, `gjs`, `python3` and `glslangValidator` (the package is only built if the
tests pass).

    git clone https://github.com/Mrdoumhann/Lemnis
    cd Lemnis
    make pack
    gnome-extensions install --force dist/lemnis@mrdoumhann.github.io.shell-extension.zip

Log out and back in, then:

    gnome-extensions enable lemnis@mrdoumhann.github.io

(The extension's id is `lemnis@mrdoumhann.github.io`; before v47 it was
`gnome-canvas@local`: disable and uninstall that one. The settings and
everything kept stay, as they are not tied to the id.)

There are two builds. `make pack` is this one, from GitHub, with the YouTube
widget. `make pack-ego` makes the one for extensions.gnome.org in `dist/ego/`,
the same without the YouTube widget (its window, its sign-in, and the
sign-in taken from a browser). Settings: right click the empty
canvas, "Lemnis settings".

**After logging in** GNOME starts in its overview. Lemnis lays a black screen
with its icon over it: "Enter the desktop", or any key, takes you to the canvas,
flying into the icon. GNOME's own start-up is not changed, and its dialogs, such as the one for the
keyring's password, come above the screen. If the screen was still up when a
session ended, it is left out at the next login. "Welcome screen after logging
in" on the "Canvas" page turns it off.

## Controls
| Input | Action |
|---|---|
| drag the empty canvas with the left button | draw a rectangle to select windows; a menu of their own opens: group, focus, pin, tidy, line up, reset size, height or width 50% / 100%, undo |
| drag with the middle button, or Shift+left button | pan, with momentum |
| wheel on the empty canvas, or Super+wheel anywhere | zoom at the pointer |
| Shift+wheel on the empty canvas | pan sideways |
| two-finger scroll on the empty canvas | pan |
| pinch on the empty canvas, or with Super | zoom |
| right click on the empty canvas | GNOME desktop menu |
| Super+Ctrl+arrows | pan |
| Super+Ctrl+Page Up / Page Down | zoom in / out |
| Super+Ctrl+Space | show all windows / go back |
| Super+0 | zoom to 100% |
| Super+C | centre the focused window at 100% |
| Alt+left click on a window or a widget | the same for the clicked window or widget |
| Super+drag on a window | move it; a Super+click without moving centres it too |
| wheel while moving a window | [make it wider or narrower](#the-wheel-while-moving) |
| Alt+wheel while moving a window | make it taller or shorter |
| Super+Ctrl+Home | back to the start |
| Super+Ctrl+E | debugging: redraw fallback on/off (default off) |

All shortcuts can be changed in the preferences, and so can whether the left
drag selects or pans, and the "window key" (Super, or Alt instead).

Apart from the wheel while a window is being moved, Alt is left to the apps:
holding it or dragging with it does nothing in Lemnis. Only a quick click, let go
without moving, centres the window. The app gets that click too (in VS Code, for one, Alt+click also adds a cursor); the switch "Alt +
left click centres a window" turns this off.

### More shortcuts
| Shortcut | Action |
|---|---|
| Super+Ctrl+T | Clean up windows |
| Super+Ctrl+M | Minimap on/off |
| Super+Ctrl+Shift+arrows | Go to the window in that direction |
| Super+Alt+Shift+1…4 | Save the view as a bookmark |
| Super+Alt+1…4 | Go to a bookmark |

All shortcuts are listed and can be recorded again on the "Shortcuts" page.

## Several monitors
One canvas and one camera lie across all the monitors, which are arranged as
GNOME has them: which is primary and where each one is comes from GNOME
Settings, and changes there are followed. Together the monitors are one view:
panning or zooming on one moves what all of them show, and a window can be
dragged, or left lying, from one to the next.

- What concerns one window goes by the monitor it is seen on: centring,
  maximising, its largest size and presets, sizing at the edges (those of the
  monitor the pointer is on, an edge between two monitors included) and the
  wheel while moving. Moving a window to a smaller monitor leaves its size;
  resizing it by hand there keeps to that monitor's limit.
- A new window opens on the monitor GNOME chooses; one asked for from a dock,
  on the monitor the pointer is on.
- Keys that zoom, pan or centre go by the pointer's monitor. "Show all" uses
  monitors side by side or one above the other together, across the height or
  width they share. A dock between them lies over that view.
- Each screen corner follows GNOME's rule: the primary monitor has it, and so
  does any other with nothing beyond that corner.
- The app menu, the welcome screen and short messages are on the primary one.
- **Docks:** one on the primary monitor, or with "Show the dock on all
  monitors" on the "Dock" page one on each. They share their settings, so all
  stand at the same edge; at the edge two monitors share, a dock takes its room
  from its own monitor. GNOME has only one of each of its buttons, so the system
  menu and the other top bar buttons are in the primary's dock. A clock on
  another dock opens the same calendar beside itself. Super+S, Super+V and a
  peek at a hidden dock concern the primary one.
- Moved or unplugged monitors take their windows with them as GNOME does.
- The animated background is one picture across them all. A monitor that a
  window fills is not drawn; the others go on. More screen costs more.

## Themes
The "Theme" page of the preferences gives everything Lemnis draws one set of
colours: canvas and grid, dock and its boxes, the app menu and Lemnis's own
menus, focus ring, selection, edge preview, groups, minimap, performance graphs
and the moving backgrounds. GNOME's orange and red sharing and recording
warnings keep their colours.

**GNOME's menus** take the theme too: system menu, calendar and notifications,
the indicators' menus, window menu and the desktop's right-click menu. Lemnis
recolours every colour rule of GNOME's own stylesheet (the dark one for a dark
theme, the light one for a light custom theme, whichever style GNOME is set to),
for what is inside those menus only, so dialogs, notification pop-ups and the overview stay
GNOME's. They are left alone on the lock screen and with high contrast. It
follows GNOME's class names, so a new GNOME version may leave a part in its own
colours. "Theme GNOME's menus too" on the "Theme" page turns it off.

**To choose from:** themes picked by eye in the theme editor (see Development),
each with its colours beside its name in a list you can search, and **Custom**.
Lemnis is the default. If the chosen theme is no longer among them, Lemnis is
used (the first in the list if there is no Lemnis). A check marks the theme in
use in the list.

A theme's **background base** (under the grid and the moving backgrounds, and
what the abstract ones blend with) is its own colour, apart from the **base** of
app windows; older themes take their base for it.

A theme can also pick its **background and its settings**: the moving
background, the grid's style, opacity and weight, and the background's
opacity, speed, density and digital rain shade. In the theme editor
they are in the "Background" section. On the Background page these show the
theme's values; one changed there is yours and stays with any theme, and its
arrow gives it back to the theme. Grid spacing, frame rate and the performance
switches are not part of a theme. "Follow the theme" on the Theme page gives
back all of them, colours too.

**Your own themes:** "Open the theme editor" at the bottom of the Theme page
opens the same editor in a window of its own (WebKitGTK 6.0, which GNOME Shell
needs anyway; no server, no network). It starts from Lemnis's themes; one saved
there is yours, kept in the setting `user-themes`, and offered in the list after
Lemnis's, before Custom. "Use this theme" puts it on. A name of Lemnis's, or
Custom, cannot be used; deleting the theme in use brings back the default.

In Custom every colour can be set: base, dock, menus, text, secondary text,
accent, text on the accent, the six hues that tell groups and graphs apart, and
the good, warning and alert colours. One you leave alone is worked out from
base, text and accent, or is Lemnis's. `lib/themes.js` works the colours out;
the rules it gives the Shell are in `lib/themeCss.js`, and `stylesheet.css` has
shapes only.

A colour you pick anywhere in the preferences is yours: it stays whatever the
theme. This includes colours picked before there were themes. The arrow beside
it goes back to the theme, and "Use theme colours" on the Theme page does that
for all of them. A group takes one of the theme's six hues and follows it; the
dropper in its title moves it on to the next, as a note's does. The
dock takes its colour as before when "its own colour" is on; with it off, the
dock is the theme's.

The digital rain background darkens the base behind it, whatever the theme.

**GNOME apps** (off by default). "Colour GNOME apps with the theme" gives apps
the theme's window, header bar, sidebar, menu and accent colours. Your own
colours for parts of Lemnis do not count here, only the theme. In
`~/.config/gtk-3.0` and `gtk-4.0` it writes `lemnis.css`, and adds one
`@import` line at the top of `gtk.css`; your own rules stay and win. A `gtk.css`
you already had is copied to `gtk.css.before-lemnis` first. Switching it off
removes the line and `lemnis.css` (and a `gtk.css` it made, if nothing else is
in it); the copy stays. A `gtk.css` that is a link is left alone. While the
preferences are open, changing the theme writes the new colours.
**These files are not part of the extension: disabling or removing Lemnis leaves
them, so switch this off first.** Reopen apps to see a change. Tried with Files
and Text Editor (their folder icons and the editor's text area keep their own
colours) and a GTK 3 window with the adw-gtk3 theme; GTK 3 apps with other
themes may not change. Not expected to change Qt apps, browsers or terminals
with colour schemes of their own (not tried).

**Folder icons** (off by default). "Colour folder icons" gives GNOME's folders
the theme's folder colour, or one you pick under it. Adwaita's folder pictures
are recoloured: each shade keeps how much lighter or darker it was, and other
colours, such as a network folder's grey, stay. They go into a small icon
theme in `~/.local/share/icons/Lemnis-Folders-…`, which takes every other icon
from the icon theme you had, and GNOME's icon theme is set to it. Switching it
off sets yours again and removes it. Choosing another icon theme elsewhere
switches it off. Disabling Lemnis leaves it, and it works without Lemnis; if
you remove Lemnis, switch it off first to have your own back. Seen in Files,
file choosers and the dock's places; apps that draw their own icons do not
change. In the theme editor, "Folders" is a theme colour like the others.

## Dock
The dock is an extra, as the moving backgrounds are: "Use Lemnis dock", first
on the "Dock" page, switches it on or off. Off, GNOME's top bar and any dock
you use (Dash to Dock and the like) stay as they are, and Lemnis leaves them
alone; the minimap, which is in the dock, goes with it. On, the dock takes the
place of GNOME's top bar. It sits at any edge of the screen
(right by default), and GNOME keeps its room out of the work area, so centring,
new windows, the largest window size and "show all" use only the rest of the
screen. It is not a desktop: nothing appears there by itself, apart from disk
cards.

**In place of the top bar.** The system menu and the bar's other buttons
(keyboard layout, accessibility, screen recording and sharing, other
extensions' indicators at the right end) are moved, not copied, into a card of
the dock (above the clock to begin with);
their menus are GNOME's own and open beside the dock. The buttons that come
and go (screen sharing and recording, keyboard layout, accessibility, other
extensions') share one card with the system menu, in a row of the open dock if
both fit and in two rows if not, at the same size, with GNOME's orange and red
warnings kept. A click on the clock opens
GNOME's calendar and notifications, and the clock shows its dot for unread ones.
Super+S and Super+V still open both, showing a hidden dock, button or clock for
as long as the menu is open. The lock
screen has GNOME's bar as usual. The dock stays in GNOME's overview, except at
the bottom, where it would cover the overview's own apps. With the bar go its Activities button and anything
other extensions put at its left or middle; switching the dock off brings the
bar back.

**Sides and states.** At the left or right it can be open; narrow, with icons
only (no minimap); or hidden, leaving a handle at the edge. Along the top or
bottom it is a thin strip of icons, or hidden; the system buttons are at its
right-hand end to begin with, and the order of the cards runs from right to
left. Use the
buttons on the dock, Super+Ctrl+D, a right click on the dock's own surface
("Move to the top", …) or the preferences. When the state or edge changes,
windows keep their places on the canvas, windows of full width or height take
the new full size, and what was in the middle of the view stays there.

**Three sections.** The dock has a start (the top, or the right-hand end of
the strip), a middle and an end. The start and end keep to the dock's two ends;
the middle is centred on the screen's edge, however much is at the ends (until
they need its room). To begin with the system buttons, clock and disks are at
the start, the shortcuts in the middle and performance at the end. A saved order
from before there was a middle gets the shortcuts moved to it.

**Arranging.** Drag a card to any place in any section; a line in the accent colour shows where
it will go, and Escape leaves it where it was. A shortcut tile drags the whole
shortcuts card (the tiles themselves are ordered from their right-click menu).
The system buttons' card is dragged by its empty surface, not by a button; with
no empty surface (padding 0) use its right-click menu. While the system menu is
the only button in it, the whole card lights up and a click anywhere on it
opens the menu; with other buttons beside it, each lights up by itself. The minimap stays at the
end.

**Switching off.** Every card, the minimap and each of GNOME's buttons (system
menu, screen sharing, screen recording, keyboard layout, accessibility, dwell
click, and other extensions' together) has a switch on the "Dock" page.
Hiding the sharing or recording button also hides GNOME's warning that the
screen is being watched. Without the clock there is no dot for unread
notifications, and the calendar opens with Super+V only. A right click on the
dock's surface offers what has been hidden.

- Shortcuts: the first tile opens every app (a start menu, as the Super key
  does). It shows the system's logo, found as GNOME's About page finds it (`LOGO`
  in `/etc/os-release`); Lemnis's mark or a picture of your own can be chosen
  instead on the Dock page. The + tile adds an app (searched among the installed ones), the
  trash, the desktop, home, downloads or any folder. A dot marks a running app.
  A click opens it or goes to its window, further clicks go through its
  windows, a middle click opens a new one. Right click to move or remove a tile.
  The + stands where there is room: before the shortcuts when they are in the end section (above them,
  or to their left in the strip), after them otherwise.
- Running apps: those that are running and have no shortcut (with the
  shortcuts card off, all of them), so that every open app is in the dock. Tiles
  look and click like shortcuts, keep their order while the apps run, and the
  one in use has a longer dot, as it has on a shortcut. Right click: open, new window, "Add to
  shortcuts", quit. With none to show there is no card. It comes after the
  shortcuts to begin with and can be dragged or switched off like any card.
- Disks: every disk, partition and plugged-in device has a card of its own. A
  click opens it, mounting it first if needed; right click it to eject, move or
  remove it. Removed ones come back from the + tile, the dock's menu or the
  preferences. A newly plugged-in disk gets a card until it is removed.
- Performance: processor, memory, graphics cards (NVIDIA through `nvidia-smi`,
  others that report load in sysfs) and the network. It only reads while the
  dock can be seen. A click opens graphs of the last two minutes (less if the
  dock has not been in view that long).
- Right click a card to move or hide it. Right-click menus open at the
  pointer. The "Dock" page also sets the dock's
  width, colour and transparency; one look for all its boxes (system buttons,
  widgets, shortcuts and minimap: colour, opacity, corner rounding and the
  space inside); and its sizes: the widgets (70–160%), the
  shortcut icons and the system button icons. A
  shortcut's box fits its icon, with as many in a row as there is room for; the
  narrow dock and the strip grow or shrink with the icons. With large widgets,
  long disk and graphics card names are cut off unless the dock is wider.
- Fullscreen windows cover the dock. Tiled windows stay beside it.

## Windows

### Sizes
- No window gets bigger than the work area (the screen beside the dock) less a
  margin (32 px by default). A window resized past that shrinks when the mouse lets go.
- Presets are shares of that largest size, 100, 75, 50 or 25% of the width and
  of the height. Sizes saved by earlier versions are read as these: a width of
  1/3 or 1/5 as 25%, a height of 1/3 as 50%.
- The preferences' "Window sizes" page gives apps their own preset, picked from
  the installed apps, and one for all the others.
- A new window takes the first of: its app's preset, the size remembered for the
  app, the default preset, the size the app asks for. Pop-ups only keep to the
  largest size. Resizing by hand stays free up to it.
- "Reset size" in a window's menu (right click on its title bar, or Alt+Space)
  gives it back the first of: its app's preset, the default preset, the size it
  first opened with. Remembered sizes do not count. Pop-ups and dialogs go back
  to their own size. It keeps its middle. Apps that draw their own title bar
  menu do not show it there.
- Maximising makes a window the largest size on the canvas and shows it at 100%;
  maximising again gives back the size it had. Real fullscreen still covers the
  screen, and a window tiled to a side takes half of the area beside the dock.

### Dragging to the edges
Drag a window by its title bar (or with the window key) to an edge, and a box
shows where it will go. At the left or right it takes its set size (its app's
preset, the default preset, or the size it first opened with) against that
side: with the default "50% × 100%", two windows share the screen. At the top
it takes the largest size. Dragged off again, it gets back the size it had,
unless you resized it meanwhile. The size is the window's on the canvas, the
same at any zoom; the box shows it as seen from where you are, so zoomed out it
is smaller, still against that side (at the top, in the middle), and the view
stays as it is. Over the dock counts as at that edge. Pop-ups, dialogs and windows that cannot be resized only move. "Size
windows at the screen's edges" on the "Canvas" page turns it off.

### The wheel while moving
Turn the wheel while you hold a window you are moving, by its title bar or with
the window key:

- **The wheel** changes the width: up is wider, down narrower, in steps of 25,
  50, 75 and 100%.
- **Alt and the wheel** change the height: up is taller, down shorter, in steps
  of 50, 75 and 100%. If you have made Alt the window key, the wheel changes the
  width only.

Both stop at their ends. The side you do not turn keeps its size: without Alt
the height never changes. A small box by the pointer shows the size. Held at a
side of the screen, that is the size it gets there; the top still gives the
largest. Letting go brings a window that would stick out above or below into
view. Escape puts it back where it was, at its old size. While you hold a window,
the wheel does not zoom. Pop-ups, dialogs and windows that cannot be resized are
left alone. "Resize with the wheel while moving" on the "Canvas" page turns it
off.

### Screen corners
Push the pointer into a corner, or let it rest there for a moment (0.4 s).
Resting is for where a push cannot be felt, such as the nested shell of
`make dev`. On the "Canvas" page each corner gets one of:

| Action | What it does |
|---|---|
| Show every window | zooms out until every window shows; click one to go to it at 100%. Esc, a click beside the windows or any corner goes back. While it is open, clicks do not reach the apps |
| Reveal windows: spread out to pick one | windows over each other move apart, sizes kept, so that none covers another, and the view takes them all in; click one to go to it, and they all go back where they were. Esc, a click beside them or any corner puts them back too. Also in the canvas menu |
| Previous view | back to where the view last rested; again goes forth |
| Go home | the canvas's middle at 100% |
| Centre the focused window | at 100% |
| Next group | the groups one after the other |
| Hide or show widgets and pinned windows | pinned windows are minimised; only those come back |
| Clean up windows, Undo arrange | as in the canvas menu |
| Arrange windows in a row | one row, left to right in the order they are in, tops in line |
| Arrange windows in a column | one column, top to bottom in the order they are in, left edges in line |
| Every window at 50% height / width | that share of the largest size; the other side stays |
| Minimap on or off, Lock the screen | as they say |

By default only the top left corner does anything: it shows every window. The
sensitivity says how hard to push. Over a fullscreen window (a game, a video)
the corners do nothing unless "Also over fullscreen windows" is on. The corners
take the place of GNOME's hot corner; with all four on "Nothing" GNOME gets its
own back.

### Pop-ups and new windows
Dialogs, including "Open", "Save" and export file choosers, open in the middle
of the window they belong to, and are not remembered. A folder or disk opened
from the dock always gets a new Files window, in the middle of the view.

## Layout and focus
- **Groups:** select windows with a rectangle and press Group on top of their
  menu. A frame's title bar moves the frame and the windows whose
  middle is inside it. Each has a name and a colour.
- **Selection menu:** windows chosen with a rectangle get a menu of their own,
  and everything in it acts on them alone. On top are three square buttons:
  Focus (fly so they fill the view), Pin and Group. Below them: Clean up,
  Arrange in a row, Arrange in a column, Reset size (the size
  set for each app in the settings), Height 50%, Width 50% and Undo arrange.
  Once they all have half the height, the entry offers Height 100% instead;
  the same for the width. GNOME's Settings (where the background and the
  displays are), the canvas settings, widgets and the minimap stay in the
  right-click menu of the empty canvas; "Add widget" there opens its own
  menu to the side.
- **Pin to canvas:** select windows and press Pin on top of their menu. They
  stay where they are on the screen, at their own size, while the canvas moves
  and zooms under them, and are used, moved and resized as usual. A pin on the
  corner shows it; clicking the pin, or Unpin on a selection's menu, puts
  the window back on the canvas where it is seen. Pinned windows reopen pinned,
  and Tidy, Show all and groups leave them alone.
- **Widgets:** right click the empty canvas, "Add widget": Notes, a clock with
  the month, a system monitor (processor, memory, graphics cards and network
  over the last two minutes), what is playing, Images, YouTube or Clipboard. All look
  alike: as see-through, with the same thin line round them and the same bar
  (a note takes one of the theme's hues). Like windows they lie on the canvas, or are pinned to the screen with the pin in their bar,
  which shows when the pointer is over them. They are moved by that bar (a
  clock, monitor or player anywhere), or from anywhere on them with Super held,
  like windows. They lie below the windows; the button next to the pin puts
  one in front of every window, and back. A click on one gives it the
  focus, as a window has it: the focus ring goes round it, the window that
  had the focus lets it go, and it comes in front of the windows (so Super
  moves it from anywhere on it) until a window has the focus again. Alt and
  a click bring the camera to it, as to a window.
  - **Notes** lists every note, latest changed first, each a card of its
    colour with its date and first lines; the search field finds them by
    their words. A card brings its note onto the canvas beside the list, as big
    as it was, or to it when it is there already; the + in the bar makes a new one. Each
    note is kept in a file of its own (`~/.local/share/gnome-canvas/notes`,
    readable only by you) a moment after it changes. The × on a note only
    closes it, and closing the list closes no note: a note goes only with the
    bin on its card, pressed twice. Notes made before this list are moved
    into it as they are.
  - A note is written on in place: click anywhere on it (below the text, the
    cursor goes to its end), type, then Esc or click anywhere else. That
    click also does what it was for: on the note's bar it moves the note at
    once, on a button it presses it, on another note it writes there, and on
    a window it brings the window forward. Its bar stays in sight while
    writing. Enter and Shift+Enter start a new line. While writing, a bar at its
    bottom makes what is chosen bold, italic, struck out or a heading (the
    whole line), and the note's text smaller or larger; with nothing chosen,
    it is for what is typed next. Only how it looks shows: no marks are put in
    the text, and it is copied as plain text. Ctrl+B, Ctrl+I and
    Ctrl+Shift+X do the same; Ctrl+plus, Ctrl+minus, or Ctrl and the wheel,
    size the text, and Ctrl+0 sets it back.
    - A right click gives Undo, Redo, Cut, Copy, Paste, Select All, and
      "Convert to bulleted list", "numbered list" or "checklist" for the lines
      chosen (or back to text). Their keys work while writing: Ctrl+Z,
      Ctrl+Shift+Z or Ctrl+Y, Ctrl+X, C, V, A.
    - In a list Enter makes the next item, and Enter on an empty item ends
      the list. Tab and Shift+Tab move the chosen lines in and out.
    - A click on a box ticks it, written in or not; Ctrl+Enter ticks the box
      on the cursor's line, or gives it one. A ticked line is struck out.
    - Web addresses are underlined; Ctrl+click opens one.

    A long text stays inside and scrolls, with the wheel too. Its colours come from the theme: its cards' colour tinted with one of
    the theme's six hues, and the theme's text, so it reads well in every theme.
    The colour button in its bar goes to the next hue; its corner sizes it.
    The + next to it makes a new note beside it, as big, of its colour and
    text size, ready to be written in.
  - What is playing comes from any app that tells GNOME (MPRIS): browsers and
    music or video players. It plays nothing itself and needs nothing installed.
    Clicking the title brings the app forward. The bars under the title move
    while something plays; they are drawn, not taken from the sound, so nothing
    listens to it. The slider and the speaker set how loud that app is (or the
    speakers, when its sound cannot be told apart). The list button opens links
    kept for later: "Paste link" keeps the link that was copied (a YouTube link
    gets its video's name, asked of YouTube), "Add what
    plays" the playing track, if the app says where it is. A click opens a link
    in the app that opens such links.
  - Images shows the pictures in a folder (not in the folders inside it),
    chosen with the folder button (one chooser at a time, opened over the
    widget), and follows what is added to it or taken
    away. Three ways, from its bar: one at a time (the arrows, the wheel or a
    double click for the whole screen, where the arrow keys and the wheel go
    on and Esc or a click closes it); a board, where the pictures lie side by
    side as on the canvas: drag one to move it, its corner to size it, the
    empty board to look around, the wheel to zoom, "Show all" to see them all,
    and they stay where they were put; and a slideshow, a picture every so many
    seconds, set with − and + or the wheel over the seconds.
  - YouTube is a bar with a search field and, under it, the videos found; the
    one chosen plays in all the room under the bar, and the widget takes the
    video's shape and keeps it when sized. The bar never covers the player's
    own buttons: a click on the video shows them, and the gear has the quality,
    the captions and the speed. Videos start at 1080p; another quality chosen
    there is kept. Its speaker sets how loud the video is; the back button goes
    back to the list, at the list's size. The person button signs in, once:
    with YouTube Premium there are no adverts. It lists the browsers here
    (Brave, Chrome, Chromium, Firefox): "Use Brave's sign-in" copies only
    Brave's YouTube and Google cookies into the widget's own (Chromium's kind
    keep them locked with a password in the keyring, which it asks for; this
    needs Python 3 and OpenSSL's libcrypto). Google changes those cookies now and then: if
    the widget is signed out, use it again. "Sign in with Google" signs in in
    the widget itself. It is YouTube's own pages, in a small window of
    its own, with all else hidden, and plays with YouTube's player, captions
    and quality settings included. The
    sign-in and the answer about cookies are kept apart from any browser, in
    ~/.local/share/gnome-canvas/youtube. Links away from YouTube open in the
    browser. It reopens on the last search or video.
  - Clipboard keeps what is copied, texts and pictures, newest first: a click
    copies one again, the star keeps it at the top and through the clear
    button, and the search field finds texts by their words (Enter copies the
    first). The pause button in its bar stops it keeping anything. What a
    password manager marks as a password (KeePassXC does) is never kept;
    others mark nothing, so pause it before copying from them. Texts over
    100,000 characters and pictures over 16 MB are not kept, nor read. It
    keeps the last 60 for a day after each was last copied, and the starred
    ones until unstarred, in ~/.local/share/gnome-canvas/clipboard, readable by
    you only; removing the widget erases them. There is one.
  - Closing the YouTube widget (its × in the bar, Alt+F4) removes it; its
    sign-in stays for the next one until "Sign out" in the person button of
    its bar, which erases all it kept. Its
    window stays on YouTube's and Google's own pages: one sending it anywhere
    else by itself is opened in the browser instead. Off YouTube's pages
    (signing in, Google's question about cookies) a strip under its bar says
    which site it is and whether the connection is safe, as a browser's
    address bar does. It asks for no camera, microphone or place, downloads
    nothing, and keeps its sign-in in folders only you can read.
  - The clock and the monitor rest while the screen is locked or the widgets are
    hidden. There is one list of notes, one system monitor and one player. All but notes are as
    wide as each other.
- **Clean up** arranges the windows; **Arrange in a row** puts them in one row
  from left to right, **Arrange in a column** in one column from top to
  bottom. "Undo arrange" takes back the last of these:
  windows go back where they were, at the size they had. They ignore groups,
  widgets and pinned windows.
- **Snapping to the grid** happens when the mouse lets go, for windows,
  widgets and groups alike. Those pinned to the screen snap too, to the grid
  as it is seen with the camera where it is (not maximised or fullscreen
  windows).
- **Alignment guides:** while a window, a widget or a group is moved, faint
  lines in the theme's accent show where it will line up with the edges of
  any other window, widget or group seen, pinned to the screen or not (a
  group not with the windows in it), once it is let go and has slid onto the
  grid. They only
  show; nothing is pulled into line. "Alignment guides" in the settings turns
  them off.
- Windows and widgets keep together ("Keep together" in the settings, on by
  default). The first window on an empty canvas opens in the middle of the
  view, and that place is home from then on. New windows go beside what is
  there, to its sides first, then above or below, as near home and the
  window last used as they can be; the camera follows one out of sight. A
  widget goes under the pointer, or beside what is in the way; new notes, and
  notes opened again, go beside their list (a note keeps its size, not its
  place). Once every window and widget on the canvas is gone,
  home is forgotten, and the next window opens in the middle of the view
  again. A reopened app's window comes at the size it had, beside the
  rest, not where it was (only the app id and rectangles are stored, no
  titles); one pinned to the screen reopens pinned where it was.
- **Focus ring:** a line round the focused window, with colour, width, corners
  and opacity of your choice; not round the YouTube widget, which looks as
  every widget does. Super+C centres that window, Super+0 returns to
  100%.
- **One workspace** (switchable): GNOME keeps exactly one and the workspace
  button is hidden. Your workspace settings are restored when Lemnis is
  disabled.
- Every one of these has a switch in the preferences.

## App menu
Super opens a small app menu: type to search, arrows, Enter, Esc. It is a
part of Lemnis's dock (the dock's Applications tile opens it too): with the
dock off, or the menu turned off on the "Dock" page, Super is GNOME's again.

**Folders** in the app menu are GNOME's own: what you change here changes in
GNOME's app grid too, and the other way round. Drag an app onto another to make
a folder, or onto a folder to add it. A click opens a folder, where you can
rename it; drag an app onto "All apps" to take it out. Right click an app or a
folder for the same things, and "Ungroup". Searching looks through all apps.

## Backgrounds
A plain colour or the fixed wallpaper, with dots, lines or no grid. In the
settings the animated backgrounds are picked from small pictures, with what
belongs to the picked one below. They are off by default: contour lines, digital rain,
and six abstract ones (silk folds, glass waves, colour clouds, dot ripple, line
rings, light ridges) with ready palettes, the theme's, or four colours of your
own. Dot ripple is still water made of glowing dots, where drops fall and the
dots rise and sink with their rings; line
rings are many thin closed lines around one slowly twisting shape; light ridges
are rows of hills drawn as lines of light, rolling towards you.
They are original shaders; the abstract ones are in the spirit of recent macOS
wallpapers, not copies of Apple's images. They are fixed to the screen, redraw
at a capped frame rate, and rest while locked, in GNOME's overview, or while a
window fills the screen (fullscreen, or maximised at 100% zoom).

<details>
<summary><b>What the animated backgrounds cost</b></summary>

Nothing here lowers the resolution, blends frames or changes a pattern.

- The shader draws into a picture of its own, one pixel for each screen pixel
  (`lib/frameCache.js`), and the screen shows that. It runs only for parts that
  are needed and out of date.
- There are two such pictures. While one is shown, the next moment is drawn
  into the other in thin bands from all over the screen, a few with each frame
  of the screen, and shown once it is whole. A big screen on a small GPU then
  never stops for a whole moment at once: at 120 Hz and 20 fps the work is
  spread over six frames. The pixels come out the same.
- While the view, a window or GNOME's move/resize is under way, the animation
  glides to a stop, so panning costs about as much as with no animation. It
  glides back afterwards ("Wait while things move").
- What windows hide is neither drawn nor redrawn ("Do not draw behind windows").
  GNOME does not tell extensions which windows are see-through inside. Behind a
  see-through terminal the background can look stuck; turn the switch off then.
  Windows that are see-through as a whole count as hiding nothing.
- Digital rain works out each cell once, in a small table, instead of
  again for every pixel of it. Light ridges do the same for each screen
  column: the table holds where every row's ridge is, so a pixel only looks
  rows up, and only the few that can reach it.
  Dot ripple keeps each dot's height in such a table too, so a pixel only
  reads the heights of the few dots that can stand in front of it, and a
  second table with each dot's light (its colour, how far and how raised it
  is). Rings keep, for each 16-pixel square of the screen, which lines can
  reach it; the others are left out, and could add nothing there.
- The frame rate setting is what to turn down: the cost goes with it. Speed
  changes how far each frame moves, not the cost (0 stops the animation).

Measured on a Radeon 610M in a separate headless GNOME Shell at 5120x1440,
60 Hz, 30 fps animation: the Shell's share of GPU time, which also depends on
the GPU's clock at the time. "Windows" is three plain windows covering 70% of
the screen; "moving" is the camera panning. "Before" is version 15. Where it was
near 100%, it also missed frames.

| | empty, before → now | empty moving, before → now | windows, before → now | windows moving, before → now |
|---|---|---|---|---|
| no animation | 0 → 0 | 34 → 34 | 0 → 0 | 25 → 25 |
| silk | 53 → 55 | 97 → 38 | 49 → 25 | 91 → 30 |
| waves | 46 → 47 | 86 → 38 | 40 → 22 | 78 → 30 |
| clouds | 45 → 47 | 86 → 39 | 41 → 23 | 80 → 30 |
| contours | 93 → 94 | 100 → 38 | 90 → 40 | 100 → 32 |
| Digital rain | 38 → 25 | 74 → 39 | 33 → 15 | 65 → 30 |

Time the GPU takes for a whole moment, same machine and screen (version 41 →
now): dot ripple 21 → 15 ms, rings 8.5 → 4.1 ms, light ridges 15 ms (no
change: a pixel there already looks at about four rows). Spread over six frames
of the screen, that is at most 2.5 ms in each.

Frame rate, empty screen, no windows:

| fps | 10 | 20 | 30 | 60 |
|---|---|---|---|---|
| silk | 18 | 36 | 54 | 98 |
| contours | 32 | 66 | 95 | 100 (draws 32 fps) |

</details>

## How it works
Real windows stay where GNOME has them. The camera and each window's canvas
position are a scale and translation on the window's actor, so windows stay live
and usable at any zoom (`lib/canvas.js`).

## Development
    make dev
Runs this working copy in a nested GNOME Shell window (`tools/dev.sh`, needs
Mutter's devkit viewer). It keeps its settings and runtime files apart from the
real session; its state is in `.dev/`. GNOME's settings services do not run for
it and it cannot reach the sound server, so its system menu is shorter than the
real one. After changing code, close the nested
shell and run it again, with no logout. It is not a sandbox, and not a measure
of performance. It uses the same window key as the real desktop, which keeps
Super+drag over the nested window for itself: move windows in there by their
title bars.

`make themes` opens the theme editor (`editor/`, served by
`tools/theme-editor/server.py`) in the browser: a
likeness of the desktop to choose a theme's colours on, saved to
`themes/curated.json`. Behind it the grid or any moving background is drawn, as
a still picture, by the extension's own shaders.

The saved themes are the ones Lemnis offers, in the order the editor lists them.
`make test`, `make pack` and `make dev` write them to `lib/savedThemes.js`
(`make saved-themes` does only that); do not edit that file. The same step
writes `themes/ermedu-palettes.json`, the palettes with what each colour is
for, to use in other apps. This editor's
starting points (Lemnis and Purple as first made, and a set of dark terminal
palettes) stay in `tools/theme-editor/`,
are not part of the package, and can be saved as themes at any time.

`make thumbnails` makes the settings' small pictures again, in a headless Shell
of its own (`tools/thumbnails/`); run it after changing how a background looks.

What a theme is (its colours, and the backgrounds and settings it may name) is
in `themes/rules.json`: the editor's server reads it, and the same step writes
it to `lib/themeRules.js` for Lemnis. Ripple, rings and ridges are drawn from
tables of tables, which the editor's preview does not do: there it shows the
grid, and the desktop shows them.

`make test` runs the unit tests, compiles the shaders and checks the editor's
store against a theme made for the test; `make pack` runs it and builds the
package in `dist/`.

`make headless` runs each scenario in `tools/headless/scenarios/` in a headless
GNOME Shell of its own, with this copy of Lemnis and settings, data and session
bus apart from the real ones; `make headless S=shutdown` runs one. Each says
PASS or FAIL for what it checks; pictures and logs are in `.headless/`. They
turn Lemnis off and on (with a part made to fail on the way), remove the
YouTube and clipboard widgets, read a board of big pictures, count writes and
layouts, and try the corners, menus and the dock's system buttons.
`tools/headless/gnome.sh 49|50 [scenario ...]` runs them on an older GNOME, in a
Fedora container made with podman (`Containerfile`); the logs are in
`.headless/gnome-<version>/`.
`images-memory` and the slideshow part of `writes` need `LEMNIS_PICS`, a folder
of pictures made for the test; `images-many` needs `LEMNIS_MANY`. `HOME` is a
folder of the run's own too, so no real browser profile or Downloads is
reached. `youtube-guard`, `youtube-loop`, `youtube-play` and `youtube-signin` need
the network: they open
YouTube and Google's sign-in page, and sign nobody in; a page the widget would
send to the browser is only written to the log.

## Limits
- Seen in a test with Alacritty: after snapping it to an edge, the first drag by
  its title bar did nothing and the second moved it. A GTK window and Brave did
  not do this.
- For a window open before Lemnis was switched on, "the size it first opened
  with" is the size it had then.
- The animated background's picture is not tried with HDR or fractional or 200%
  screen scaling, nor with windows that play video.
- Pictures over 100 million pixels are not shown: each is opened whole, for a
  moment, before it is made smaller, two at a time. For kinds other than PNG,
  JPEG, GIF, WebP and BMP the size is asked of
  GdkPixbuf, which opens the picture whole; one of those far too big for memory
  could still end the Shell.
- If the YouTube widget's window stops by itself it is started again three
  times; after that it says so and is removed (its sign-in stays).
- Several monitors are tried only with virtual ones in a headless Shell, all
  at 100% scale; real screens, different scales or refresh rates and HDR are not
  tried.
- Monitors cannot look at different parts of the canvas: there is one camera.
- A file chooser that does not say which window opened it is shown over the
  window in use. An app's own chooser that says nothing at all, and is not the
  desktop's, is treated like any new window.
- While enabled, GNOME's window-move key is the window key above. If it is set
  to Alt, apps do not get Alt+click, Alt+drag or Alt+wheel on their windows.
- Alt+click is known from the window's user time. X11 apps set that themselves,
  and it is untested with them.
- A group moves the windows whose middle is inside it, selected or not.
- Tiled and fullscreen windows are fixed to the screen, as are windows that were
  already maximised when the canvas was switched on.
- An app that cannot be as small as a preset keeps its own smallest size.
- While enabled, Mutter's `edge-tiling` and `auto-maximize` are switched off,
  and with "one workspace" the workspace settings are changed; your own values
  are restored on disable.
- Resizing while zoomed out: the edge moves slower than the pointer.
- GNOME's overview shows windows at their real positions. Behind them it shows
  a still of Lemnis's background, taken as it opens, in place of the wallpaper
  (only while Lemnis runs; the wallpaper setting is not touched).
- Remembered window places are kept per app, not per document.
- With Lemnis's dock on, extensions that change the top bar (such as Dash to
  Panel) may clash with it; switch the dock off to use them. Extensions that
  draw desktop icons (such as Desktop Icons NG) may clash with the canvas.

## Credits
Developed by **Erme Duman**, vibe coded with Claude.
[Instagram: @ermedmn](https://www.instagram.com/ermedmn/)

## License
GPL-3.0-or-later (see `LICENSE`), icons included.
