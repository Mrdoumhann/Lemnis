# Files: all that GNOME Files does, and where ours is

Taken from GNOME Files 51 itself (its menus, dialogs and preferences), to make
Lemnis's Files enough by itself. ✓ there, ◐ in part, ✗ not yet.

## Places and moving about
| | What | Ours |
|---|---|---|
| ✓ | Home, Desktop, Documents, Downloads, Music, Pictures, Videos; Trash | |
| ✓ | Disks plugged in, with Eject | |
| ◐ | Mount / Unmount, Detect media, Open in Disks, Format | mount and unmount by udisks, disks seen as they come; not: format |
| ✓ | Bookmarks: add (Ctrl+D), remove, rename, move up/down; GTK's bookmarks read too | the same file, so other apps see them |
| ✓ | Starred files and folders | ~/.local/share/lemnis/starred |
| ✓ | Recent files (recently-used.xbel), Remove from recent | |
| ✗ | Other locations: all disks and their free space, other users | |
| ✗ | Connect to server: smb://, sftp://, ftp://, dav:// | needs its own way: no gvfs |
| ✓ | Back, forward, up | |
| ✓ | Back and forward with the list of where one was; mouse buttons 8/9 | right-click on the arrows |
| ✓ | Path bar of folders to press | |
| ✓ | Address to write in (Ctrl+L): cursor, choosing, copy, cut, paste, undo, menu | |
| ✓ | Copy address; ~ and relative paths; completing names with Tab; a file's path opens its folder | |
| ◐ | Tabs: new, close, close others, restore closed, move left/right, to a new window, all tabs | new, close, close the others, open again, move, Alt+number; not: dragged out, a list of all |
| ✓ | New window (Ctrl+N) | |
| ✓ | Show/hide the sidebar (F9) | |

## Views
| | What | Ours |
|---|---|---|
| ✓ | List: name, size, changed; sorted by any, either way | |
| ✓ | Grid of icons with thumbnails; zoom in/out/reset (Ctrl +/-/0, Ctrl+wheel); list/grid Ctrl+1/2, remembered | |
| ✓ | Thumbnails of pictures, videos, documents (freedesktop thumbnailers and their cache) | videos and documents when their thumbnailers are there |
| ✓ | More columns: type, accessed, created, owner, group, permissions, location, starred; which are shown | right-click on the titles; kept |
| ✗ | Folders opened in place in the list (tree) | |
| ✓ | Hidden files (Ctrl+H) | |
| ✓ | Count of items in folders, as the size | |
| ✓ | Reload (F5); changes seen as they happen | |

## Choosing
| | What | Ours |
|---|---|---|
| ✓ | Click, Ctrl and Shift click, all (Ctrl+A) | |
| ✓ | Rubber band with the mouse | from where there is nothing; Ctrl keeps those chosen |
| ✓ | Invert (Ctrl+Shift+I), Select items matching (Ctrl+S, `*.jpg`) | |
| ✓ | Type the start of a name to jump to it | ours searches, as GNOME's does unless told otherwise |

## Doing
| | What | Ours |
|---|---|---|
| ✓ | Open, with the app chosen for the kind; Open with… the others of the kind | |
| ✓ | Open with: any app, "always for this kind" | |
| ✓ | Open in new tab / window; Open item location (in search, recent) | middle-click too |
| ✓ | Cut, copy, paste; copy path; to other apps as files | |
| ✓ | Paste into folder; Paste as link; Create link (Ctrl+M) | |
| ✓ | Move to…, Copy to… | our own window to choose the folder |
| ✓ | Rename (F2) | |
| ✓ | Rename many: template with numbers 1 / 01 / 001, or find and replace | `{name} {001}`; names may change places; undone at once |
| ✓ | To the trash (Delete), put back, empty, erase for good | |
| ✓ | Delete for good outside the trash (Shift+Delete) | |
| ✓ | New folder (Ctrl+Shift+N) | |
| ✓ | New folder with the chosen in it; New document from ~/Templates | templates and an empty file |
| ✓ | Compress (.zip, .tar.xz, .7z; zip with a password); Extract here / to | by bsdtar (libarchive); passwords given on its input, not its words |
| ✓ | Undo / redo (Ctrl+Z, Ctrl+Shift+Z) of moving, copying, renaming, trashing | and new folders, links, replacing |
| ✓ | Same name there: Replace / Skip / Keep both with a new name / Merge folders; for all | what is replaced goes to the trash; in merged folders, files of the same name are kept both |
| ✓ | Work going on with progress and Stop | |
| ◐ | All works in a list with speed and time left | one at a time, with speed and time left |
| ✓ | Drag into folders | |
| ◐ | Drag with Ctrl copy, Shift move, Alt link; drag out to other apps; drop from them | out and in; not: the keys |
| ✓ | Terminal here | |
| ◐ | Run as a program; Set as background; Star; Scripts | run, background, star; not: scripts |

## Search
| | What | Ours |
|---|---|---|
| ✓ | In the folder, by name | |
| ✓ | In folders inside it too; everywhere | from the folder it is in down, in the background; from Computer, everywhere |
| ✓ | Filters: when (changed, used), kind (pictures, documents…) | by when changed |
| ✓ | Words inside files | text files up to 8 MB, read as it looks; no index |

## Properties
| | What | Ours |
|---|---|---|
| ✓ | Name, kind, size and contents, where, free space, dates | Ctrl+I, Alt+Enter |
| ✓ | Permissions: owner, group, others; runs as program; for what is inside too | |
| ✓ | Opens with; set the app for the kind | |
| ◐ | Pictures, sound, video: size, length, camera, artist… | the size of pictures |
| ✗ | Own icon of a folder | |

## Others use it
| | What | Ours |
|---|---|---|
| ✓ | Open / Save dialogs of all apps (portal FileChooser): filters, many, folders, replace asked | GTK 4 by itself; GTK 3 and Firefox by GTK_USE_PORTAL |
| ✓ | "Show in folder" of browsers (org.freedesktop.FileManager1) | |
| ✓ | Default for folders (inode/directory) | |

## Preferences
| | What | Ours |
|---|---|---|
| ✗ | Folders first, one or two clicks to open, search in subfolders, thumbnails (always / local / never, up to a size), count items, date format, the address always written | |

## Order of the work
1. A text field of its own for all apps: cursor, choosing with mouse and keys, copy, cut, paste, undo, word by word, menu. Then the address bar: Copy address, `~`, Tab completion.
2. Open / Save dialogs for all apps (portal), Show in folder (FileManager1), default for folders.
3. Grid, thumbnails, zoom; more columns; reload and changes seen.
4. Tabs, bookmarks, starred, recent, history of back and forward, sidebar on/off.
5. Same name: Replace / Skip / Keep both / Merge; undo and redo; Move to, Copy to; Shift+Delete; links.
6. Search inside folders and everywhere, with filters.
7. Properties and permissions; Open with any app.
8. Compress and extract; rename many; new document; select matching; rubber band.
9. Mounting, other locations; servers and phones last.
