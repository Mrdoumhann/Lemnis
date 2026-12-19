# Plan: Lemnis as a desktop for every day

Goal of the first stage: the computer can be used for a working day on Lemnis
alone, with GNOME still installed as a way back. Not the goal: more features
than that, other themes, games, screen sharing.

## What was found (facts, not guesses)

- Text is real: `cosmic-text` is in `words`, and "Sans" is already the ordinary
  font. The 5×7 pixel font is only the retro choice. No new dependency.
- Icons: `apps/src/icons.rs` looks only in `hicolor` and `Adwaita`, with no
  `index.theme` or `Inherits`. `resvg` is already there for SVG. Papirus needs a
  real freedesktop lookup (theme name, Inherits, size folders, symlinks,
  `-symbolic` icons coloured with the theme's text colour).
- Retro surface in code: about 76 places on `smooth`, 18 on `Style::`, 17 on
  `Mark::`, 26 on the pixel font, and the pixel icon and symbol drawers.
- Papirus is not installed here (GPL-3, `extra`, 21 MB download). It becomes a
  package dependency. The user installs it; the VM guest needs it too.
- Files already covers most of GNOME Files (`files.md`). Its real gaps are few.
- Settings has 10 tabs and no gap list yet.
- Nothing of this has yet run on the real computer. That is the largest risk.

## Phase 0: what "daily usable" means (a list the user can tick)

1. Log in, and Lemnis starts; log out, lock, sleep, power off.
2. Browser, terminal, editor, mail open, are found by name, and stay in order.
3. Files: browse, open, copy, move, rename, trash, USB disks, archives, search.
4. Settings: sound, Wi-Fi, Bluetooth, screen (size, scale), power, date and
   time, keyboard layout, default apps, theme, about.
5. Sound, network, battery/power, clock and notifications are seen and used
   from the dock.
6. Screenshots, clipboard, file dialogs of other apps (portal) work.
7. No crash in one whole day; if there is one, the session comes back.

Anything not on this list waits.

## Phase 1: the look (first, because it changes every pixel and every test)

1. One modern default, light and dark: smooth, round, quiet, one accent, system
   font. Built on the existing knobs, no new theme engine.
2. Remove the retro: styles cartridge/console/classic, marks "handles", pixel
   fonts, pixel icon and symbol art, the 16-bit/8-bit/Super/Handheld/Nineties
   themes. Keep what is the user's own: Digital rain stays as a background.
3. A theme of the user's that names a removed value still loads (the value falls
   back to the nearest kept one). The theme editor shows only what is left.
4. Icon finder: chosen theme (default Papirus), Inherits, size folders,
   symlinks, symbolic icons recoloured. Order: the user's `~/.local/share/icons`
   first, so single icons can be replaced by hand. Mime and place icons from the
   same theme.
5. UI symbols (close, arrows, search, menu) from Papirus symbolic icons instead
   of the pixel symbols.
6. Redo the VM checks that depend on pixels (colours, spots) once, here.

Done when: the VM suite passes with the new look, screenshots are checked by
eye, and no pixel-font or pixel-icon code remains.
Time: 1 to 2 working days. The unknown is how deep the pixel assumption goes in
`pixels`; a half-day spike on the icon finder and one window decides it.

## Phase 2: Files, to full replacement

From the ✗/◐ rows of `files.md`, in the order of daily use:

1. Tabs dragged out and a list of all tabs; Ctrl, Shift and Alt while dragging.
2. Other locations: all disks with free space; format.
3. Several works at once in one list.
4. Scripts folder; tree view in place (only if wanted).
5. Network shares (sftp/smb) without gvfs: a decision, see below.

Done when: every row of `files.md` is ✓, or marked "not needed" with a reason.
Time: 1 day without network shares; 2 to 3 days with.

Status: done, and then redone against GNOME Files 51 itself (names, header,
menus, keys, tree, Other Locations, servers by rclone): the first table of
`files.md`. Its few rows that are `~` or `✗` are kept there with the reason.

## Phase 3: Settings, to full replacement

First write `design/settings.md` like `files.md`, from GNOME Settings' panels,
each with the backend used without GNOME parts:

| Panel | Backend |
|---|---|
| Bluetooth | BlueZ over D-Bus |
| Power, battery | UPower and logind |
| Displays (size, scale, refresh, night) | our own compositor |
| Date and time, time zone | timedated |
| Region and language | localed |
| Default apps | mimeapps.list |
| Notifications | our own |
| Users | accountsservice (password by polkit) |
| Printers | CUPS, only if a printer is there |
| Accessibility | text size, cursor size, contrast |
| Privacy | our own (clipboard, history) |
| About | os-release, kernel, memory, disk |

Only panels this computer needs are built; the others are marked as such. Probing
for devices reports presence only.
Done when: every item in Phase 0, point 4 works from Settings alone.
Time: 2 to 3 days.

Status: done (`settings.md`: every panel ✓ or – with the reason). Tested with
fake system tools in the VM; not yet with the real ones.

## Phase 4: package, the user's install, the daily loop

Package with Papirus as a dependency, one install by the user, one week of use.
What annoys is written down and fixed, nothing else is added. GNOME stays.
Time: the user's pace.

## Total

About 5 to 8 working days of mine, in the order above. Not faster honestly: each
phase needs the VM tests to pass again.

## Rules while doing it

- No new features outside the list. New ideas go to the end of this file.
- Commit and push only when asked; install only by the user.
- Never touch the running session; tests in the VM only.
