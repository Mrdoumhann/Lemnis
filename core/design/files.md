# Files: the same as GNOME Files 51

The aim: someone who knows GNOME Files finds the same names, places, menus,
keys and ways. Read from GNOME Files 51.2 itself (its UI files, its strings, its
shortcuts dialog), not from memory, except where a row says so. ✓ the same,
~ the same in what it does, otherwise in its own way, ✗ not yet, – not applicable
(with the reason). The second half, "What it does", is the earlier list of what
is there at all.

## A. Names (menus, labels, titles)
| | What | Ours |
|---|---|---|
| ✓ | Entry menu: Open · Open in New Tab · Open in New Window · Open With… · Open Item Location · Run as a Program · Extract · Extract to… · Scripts › · Cut · Copy · Paste Into Folder · Move to… · Copy to… · Rename… · Create Link · Compress… · New Folder with Selection · Set as Background… · Star · Remove From Recent · Move to Trash · Properties | Email…: not needed, no mail program is assumed |
| ✓ | Trash entries: Restore From Trash · Delete Permanently…; the page: Empty Trash… | |
| ✓ | Background menu: New Folder… · New Document › · Paste · Paste as Link · Select All · Open in Console · Properties | |
| ✓ | Path bar: right-click Open in New Window · Open in New Tab · Properties; the folder's own menu from its name: New Folder… · New Document · Open in Console · Reload · Add to / Remove from Bookmarks · Star / Unstar Folder · Copy Location · Paste · Paste as Link · Select All · Properties | |
| ~ | Sidebar menu: Open in New Tab · Open in New Window · Rename… · Remove | Move up / Move down are ours: bookmarks cannot be dragged into order |
| ✓ | Sidebar: Recent · Starred · Home · Documents · Downloads · Music · Pictures · Videos · Trash · bookmarks · disks and servers · Other Locations, each with its icon | Desktop is not in it, as in GNOME Files |
| ✓ | Columns: Name · Size · Type · Modified · Accessed · Created · Owner · Group · Permissions · Location · Star; Trashed On in the trash | |
| ✓ | Sort: A-Z · Z-A · Last Modified · First Modified · Size · Type; Zoom In/Out/Reset; Show Hidden Files; Visible Columns… | Last Trashed, Recency, Relevance: the trash and the recent are sorted by their columns |
| ~ | Sizes as GLib says them (4 bytes, 3.0 kB, 12.3 MB); “3 items”; ““x” selected (4 bytes)”, “3 Selected Items (12 kB)” | |
| ✓ | Empty pages: Folder is Empty · No Recent Files · No Starred Files · Trash is Empty · No Results Found | |
| ~ | Dates in the list: the time of today, Yesterday, the day of the week, “Dec 4”, “Dec 4 2025” | from memory of how GNOME Files says them, not from its files |
| ✓ | Dialog titles: New Folder · Rename File / Folder · New Folder with Selection · Select Items Matching · Compress Files and Folders · Open With · Properties · Preferences · Keyboard Shortcuts · About Files · Connect to Server · Replace file “x”? / Merge folder “x”? · Permanently Delete “x”? · Empty Trash? | |
| ✓ | Properties: Type · Size · Contents · Parent Folder · Free Space · Modified · Accessed · Created; Read and Write / Read-Only / None, Create and Delete Files / Access Files / List Files Only; Execute; Open With | |

## B. Layout
| | What | Ours |
|---|---|---|
| ✓ | Header: sidebar button · back, forward (no Up) · path bar · search · view (list/grid and its menu) · main menu | |
| ✓ | Search is a button (Ctrl+F); its field takes the place of the path bar | the filters (when, kind, inside folders, in files) are a row under it, not a popover |
| ✓ | Main menu: New Window · New Tab · Show All Tabs · Undo · Redo · Preferences · Keyboard Shortcuts · About Files | Help: no manual to show |
| ~ | What is chosen is said at the bottom | a line, not a floating pill |
| ✓ | Trash: Empty Trash… at the bottom | |
| ✓ | Other Locations: this computer, disks with what is free, servers; Connect to Server… | the servers of the local network are not found by themselves (no Avahi) |
| ✓ | Preferences: Sort Folders Before Files · Expandable Folders in List View · Action to Open Items · Show Thumbnails · Count Number of Files in Folders | the same keys as Settings → Files |
| ✓ | Keyboard Shortcuts: every one of GNOME Files's, listed | |
| ~ | Rename and New Folder ask in a small window over the list; Properties is one sheet | GNOME Files has pages (Basic, Permissions) in a window of its own |

## C. Behaviour
| | What | Ours |
|---|---|---|
| ✓ | Folders open in place in the list: the arrow, and the Right and Left keys | |
| ~ | A toast with Undo after Move to Trash | only for the trash: the others are undone with Ctrl+Z |
| ✓ | Connect to Server: sftp:// smb:// ftp:// dav:// davs://, user and password asked, the server a folder like any other, let go of from the side, recent servers kept | by rclone and fuse3; nfs://: not possible without root |
| ✓ | Keys: all of the shortcuts window, `/` and `~` open the location bar | |
| ✗ | Grid captions; the icon size as a slider | zoom with Ctrl +/-/0 and the wheel |

## D. How it looks (the style sheet, `style.html`)
Every one is a knob of the theme (Settings → Theme → Apps), so it is set at run time and saved with the theme:

| | What | Knob |
|---|---|---|
| ✓ | Stripes in the list | Row stripes |
| ✓ | The chosen row: soft, strong, outline, filled | Chosen row |
| ✓ | Icons at the side, and their size | Icons at the side, Icon size |
| ✓ | Row height and the space between rows | Row height, Row space |
| ✓ | Width of the side (Files, Settings) | Files side, Settings side |
| ✓ | Cards of Settings, and their corners | Card corners |
| ✓ | Settings tabs in groups (Desktop, Devices, System) | not a knob |
| ✓ | Thin round scroll bars | not a knob (the faint text colour) |
| ✗ | Title and tools in one strip | the title bar is the compositor's, not the app's |
| ✗ | Coloured tiles for the icons | Papirus's own colours instead |
| ✗ | Row height in the lists of Settings | those pages are laid out by fixed places |


# What it does (the earlier list)

## Places and moving about
| | What | Ours |
|---|---|---|
| ✓ | Home, Desktop, Documents, Downloads, Music, Pictures, Videos; Trash | |
| ✓ | Disks plugged in, with Eject | |
| ✓ | Mount / Unmount, Detect media, Open in Disks, Format | mount and unmount by udisks, disks seen as they come; Format: not needed, a disk tool of its own does it |
| ✓ | Bookmarks: add (Ctrl+D), remove, rename, move up/down; GTK's bookmarks read too | the same file, so other apps see them |
| ✓ | Starred files and folders | ~/.local/share/lemnis/starred |
| ✓ | Recent files (recently-used.xbel), Remove from recent | |
| ✓ | Other locations: all disks and their free space | disks in the sidebar, free space in the status bar and Properties; other users: not needed |
| ✓ | Connect to server: smb://, sftp://, ftp://, dav:// | rclone mounts them in the user's run folder; nfs and servers found by themselves: see above |
| ✓ | Back, forward, up | |
| ✓ | Back and forward with the list of where one was; mouse buttons 8/9 | right-click on the arrows |
| ✓ | Path bar of folders to press | |
| ✓ | Address to write in (Ctrl+L): cursor, choosing, copy, cut, paste, undo, menu | |
| ✓ | Copy address; ~ and relative paths; completing names with Tab; a file's path opens its folder | |
| ✓ | Tabs: new, close, close others, restore closed, move left/right, to a new window, all tabs | new, close, close the others, open again, move, Alt+number, Move to a new window, a list of all at the right end |
| ✓ | New window (Ctrl+N) | |
| ✓ | Show/hide the sidebar (F9) | |

## Views
| | What | Ours |
|---|---|---|
| ✓ | List: name, size, changed; sorted by any, either way | |
| ✓ | Grid of icons with thumbnails; zoom in/out/reset (Ctrl +/-/0, Ctrl+wheel); list/grid Ctrl+1/2, remembered | |
| ✓ | Thumbnails of pictures, videos, documents (freedesktop thumbnailers and their cache) | videos and documents when their thumbnailers are there |
| ✓ | More columns: type, accessed, created, owner, group, permissions, location, starred; which are shown | right-click on the titles; kept |
| ✓ | Folders opened in place in the list (tree) | the arrow, Right and Left |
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
| ✓ | All works in a list with speed and time left | one runs, the rest wait ("+2 waiting"), speed and time left for the one running |
| ✓ | Drag into folders | |
| ✓ | Drag with Ctrl copy, Shift move, Alt link; drag out to other apps; drop from them | |
| ✓ | Terminal here | |
| ✓ | Run as a program; Set as background; Star; Scripts | scripts: programs in ~/.local/share/lemnis/scripts (and nautilus/scripts), run on the chosen in the folder |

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
| ✓ | Pictures, sound, video: size, length, camera, artist… | size of pictures; length, size, title, artist, album by ffprobe when it is there; camera: not needed |
| – | Own icon of a folder | not needed: the theme's icons are changed by the user in the icon theme |

## Others use it
| | What | Ours |
|---|---|---|
| ✓ | Open / Save dialogs of all apps (portal FileChooser): filters, many, folders, replace asked | GTK 4 by itself; GTK 3 and Firefox by GTK_USE_PORTAL |
| ✓ | "Show in folder" of browsers (org.freedesktop.FileManager1) | |
| ✓ | Default for folders (inode/directory) | |

## Preferences
| | What | Ours |
|---|---|---|
| ✓ | Folders first, one or two clicks to open, search in subfolders, thumbnails, count items | folders first, search in subfolders and counts always; one click and thumbnails on/off in Settings → Files; date format and the address always written: not needed |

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
