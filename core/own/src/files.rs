//! The files: what is in a folder, one line each, and what one does with it.

use std::os::unix::fs::PermissionsExt;
use crate::net;
use std::{
    time::Instant,
    collections::{HashMap, HashSet},
    ffi::OsString,
    fs,
    os::unix::fs::MetadataExt,
    path::{Path, PathBuf},
    process::{Command, Stdio},
    sync::{atomic::Ordering::Relaxed, mpsc::{self, Receiver, Sender}, Arc},
    time::Duration,
};

use lemnis_apps::App;
use lemnis_pixels::{font, symbol, theme::{Num, Tone}, Image};

use crate::{
    field::{self, Field},
    page::{follow, scrolled, Area, Page, Spot},
    places::{self, Goal, Place},
    window::{self, Button, Given, Held, Key, Press, Wake, Want},
    work::{self, Done, Progress, Same, Step, Task, Thrown},
};

const TOP: i32 = 26;
const HEAD: i32 = 14;
const FOOT: i32 = 18;
/// Of a window to choose with, for another app.
const CHOOSER_FOOT: i32 = 24;

// What can be pressed.
const PLACE: u16 = 0;
const ENTRY: u16 = 1;
const EMPTY: u16 = 2;
const BACK: u16 = 3;
const AHEAD: u16 = 4;
const UP: u16 = 5;
const PATH: u16 = 6;
const FIELD: u16 = 7;
const SORT: u16 = 8;
const MENU: u16 = 9;
const YES: u16 = 10;
const NO: u16 = 11;
const EJECT: u16 = 12;
const STOP: u16 = 13;
const CRUMB: u16 = 14;
const ELSEWHERE: u16 = 15;
const ACCEPT: u16 = 16;
const CANCEL: u16 = 17;
const FILTER: u16 = 18;
const NAME: u16 = 19;
const REPLACE: u16 = 20;
const VIEW: u16 = 21;
const TAB: u16 = 22;
const TAB_CLOSE: u16 = 23;
const TAB_LIST: u16 = 39;
const SAME: u16 = 24;
const SAME_ALL: u16 = 25;
const SEARCH_HOW: u16 = 26;
const PANEL_CLOSE: u16 = 27;
const PERMISSION: u16 = 28;
const RUNS: u16 = 29;
const OPENS: u16 = 30;
const PICK: u16 = 31;
const PICK_ALWAYS: u16 = 32;
const PICK_FIELD: u16 = 33;
const RENAMING: u16 = 34;
const RENAMING_FIELD: u16 = 35;
const ARCHIVE_KIND: u16 = 36;
const ARCHIVE_LOCK: u16 = 37;
const PERMIT_INSIDE: u16 = 38;
const SIDE_BTN: u16 = 40;
const SEARCH_BTN: u16 = 41;
const VIEW_MENU: u16 = 42;
const MAIN_MENU: u16 = 43;
const EXPAND: u16 = 44;
const PREF: u16 = 45;
const CONNECT: u16 = 46;
const TOAST_UNDO: u16 = 47;
const TRASH_EMPTY: u16 = 48;

const ARCHIVE_KINDS: [&str; 3] = [".zip", ".tar.xz", ".7z"];

/// Of the row of search choices.
const HOW: i32 = 18;
const WHEN: [(&str, i64); 5] = [("Any time", 0), ("Last day", 86400), ("Last week", 7 * 86400), ("Last month", 31 * 86400), ("Last year", 366 * 86400)];
const KINDS: [&str; 8] = ["Any kind", "Folders", "Documents", "Pictures", "Music", "Videos", "Text", "Archives"];
/// So many found are enough.
const MOST_FOUND: usize = 3000;

/// Of the row of tabs, when there are more than one.
const TABS: i32 = 18;

/// Sizes of the pictures in the grid, in Lemnis pixels.
const ZOOMS: [i32; 5] = [24, 32, 48, 64, 96];

#[derive(Debug, Clone, PartialEq)]
enum Where {
    Folder(PathBuf),
    Recent,
    Starred,
    Trash,
    /// The disks and the servers.
    Other,
}

impl Where {
    /// Of files from many folders.
    fn gathered(&self) -> bool {
        matches!(self, Where::Recent | Where::Starred)
    }
}

/// Asked about those of the same name where they go, one after the other.
struct Conflict {
    moves: bool,
    to: PathBuf,
    what: Vec<(PathBuf, Same)>,
    /// Of `what`, those still to ask about.
    queue: Vec<usize>,
    /// The answer is for all that are left.
    all: bool,
}

enum PasteAs {
    Link,
    Into(PathBuf),
}

/// A tab not looked at: where it is and what it remembers.
struct Tab {
    here: Where,
    before: Vec<Where>,
    after: Vec<Where>,
    chosen: HashSet<PathBuf>,
    at: usize,
    first: usize,
}

#[derive(Debug, Clone, Copy, PartialEq)]
enum Sort {
    Name,
    Size,
    /// As the place says: changed, thrown away, or used.
    Time,
    Kind,
    Owner,
    Group,
    Starred,
    Rights,
    Where,
    Used,
    Made,
}

/// What the list can show beside the names: by what it sorts, its name in
/// the settings, its title, and how wide it is.
const COLUMNS: [(Sort, &str, &str, i32); 10] = [
    (Sort::Size, "size", "Size", 52),
    (Sort::Kind, "kind", "Type", 64),
    (Sort::Owner, "owner", "Owner", 56),
    (Sort::Group, "group", "Group", 56),
    (Sort::Starred, "starred", "Star", 36),
    (Sort::Rights, "rights", "Permissions", 78),
    (Sort::Where, "where", "Location", 110),
    (Sort::Time, "changed", "Modified", 96),
    (Sort::Used, "used", "Accessed", 96),
    (Sort::Made, "made", "Created", 96),
];

struct Entry {
    path: PathBuf,
    name: String,
    folder: bool,
    link: bool,
    size: u64,
    /// When it was last changed, or thrown away.
    time: String,
    stamp: i64,
    /// When it was changed, for its small picture.
    mtime: i64,
    /// Found deeper by the search, which it matched already.
    deep: bool,
    /// Of a folder, how many are in it.
    items: Option<usize>,
    mode: u32,
    owner: u32,
    group: u32,
    used: i64,
    made: i64,
    thrown: Option<Thrown>,
    /// Of a place on the Other Locations page: what it says of itself.
    note: String,
    /// Of a disk there that is not mounted yet.
    device: Option<String>,
    /// How deep in opened folders it is shown, and the one it is in.
    depth: usize,
    parent: Option<PathBuf>,
}

#[derive(Debug, Clone, Copy, PartialEq)]
enum Act {
    Open,
    Cut,
    Copy,
    Paste,
    Rename,
    NewFolder,
    Trash,
    Erase,
    Restore,
    EmptyTrash,
    OpenWith,
    Terminal,
    /// Of the field written in.
    FieldCut,
    FieldCopy,
    FieldPaste,
    FieldAll,
    CopyAddress,
    WriteAddress,
    Hidden,
    All,
    NewTab,
    NewWindow,
    /// The folder it is in, with it chosen.
    Location,
    Star,
    /// From the recent ones.
    Forget,
    Bookmark,
    PlaceTab,
    PlaceWindow,
    PlaceRename,
    PlaceUp,
    PlaceDown,
    PlaceRemove,
    /// So many steps.
    Back(usize),
    /// To the tab of this number.
    TabTo(usize),
    /// The tab in use, in a window of its own.
    TabOut,
    /// A program from the scripts folder, run on what is chosen.
    Script(usize),
    /// The list of them.
    ScriptsMenu,
    /// A disk on the Other Locations page.
    Unmount,
    ForgetServer,
    /// Asks for the address of a server.
    Server,
    NewAppWindow,
    /// Of a folder in the path bar.
    CrumbTab,
    CrumbWindow,
    CrumbProps,
    Reload,
    StarHere,
    UnbookmarkHere,
    CopyLocation,
    TabsMenu,
    Preferences,
    Shortcuts,
    About,
    ZoomIn,
    ZoomOut,
    ZoomReset,
    SortBy(Sort, bool),
    Columns,
    ScriptsFolder,
    Ahead(usize),
    Undo,
    Redo,
    Properties,
    Matching,
    Invert,
    NewDocument,
    /// Of the templates; past them, an empty file.
    Template(usize),
    Compress,
    ExtractHere,
    ExtractTo,
    FolderFor,
    Run,
    Background,
    /// Of COLUMNS, shown or not.
    Column(usize),
    CloseOthers,
    /// Another of where one is.
    SameTab,
    TabLeft,
    TabRight,
    MoveTo,
    CopyTo,
    Link,
    PasteLink,
    PasteInto,
}

#[derive(Debug, Clone, Copy, PartialEq)]
enum Panel {
    Preferences,
    Shortcuts,
    About,
}

/// What GNOME Files lists as its keys.
const KEYS: &[(&str, &str)] = &[
    ("Actions", ""),
    ("Open", "Return  Ctrl+O"), ("Open in New Tab", "Ctrl+Return"), ("Open in New Window", "Shift+Return"),
    ("Open Item Location (Search and Recent Only)", "Alt+Ctrl+O"), ("Open Context Menu", "Shift+F10"),
    ("Open Current Directory in Console", "Ctrl+."), ("Create Folder", "Ctrl+Shift+N"),
    ("Cut", "Ctrl+X"), ("Copy", "Ctrl+C"), ("Paste", "Ctrl+V"), ("Rename", "F2"), ("Undo", "Ctrl+Z"), ("Redo", "Ctrl+Shift+Z"),
    ("Move to Trash", "Delete"), ("Delete Permanently", "Shift+Delete"),
    ("Create Link to Copied Item", "Ctrl+M"), ("Create Link to Selected Item", "Ctrl+Shift+M"),
    ("Show Item Properties", "Ctrl+I  Alt+Return"), ("Bookmark Current Location", "Ctrl+D"),
    ("View", ""),
    ("Zoom In", "Ctrl++"), ("Zoom Out", "Ctrl+-"), ("Reset Zoom", "Ctrl+0"), ("List View", "Ctrl+1"), ("Grid View", "Ctrl+2"),
    ("Refresh View", "F5  Ctrl+R"), ("Expand Folder", "Right"), ("Collapse Folder", "Left"),
    ("Show/Hide Hidden Files", "Ctrl+H"), ("Show/Hide Sidebar", "F9"),
    ("Select", ""),
    ("Select All", "Ctrl+A"), ("Invert Selection", "Ctrl+Shift+I"), ("Select Items Matching", "Ctrl+S"),
    ("Navigation", ""),
    ("Go Back", "Alt+Left"), ("Go Forward", "Alt+Right"), ("Go Up", "Alt+Up"), ("Go Down", "Alt+Down"),
    ("Go to Home Folder", "Alt+Home"), ("Enter Location", "Ctrl+L"),
    ("Location Bar With Root Location", "/"), ("Location Bar With Home Location", "~"),
    ("Search", ""),
    ("Search Everywhere", "Ctrl+Shift+F"), ("Search Current Folder", "Ctrl+F"),
    ("Windows & Tabs", ""),
    ("New Window", "Ctrl+N"), ("New Tab", "Ctrl+T"), ("Close Window or Tab", "Ctrl+W"), ("Restore Closed Tab", "Ctrl+Shift+T"),
    ("Go to Previous Tab", "Ctrl+Page Up"), ("Go to Next Tab", "Ctrl+Page Down"), ("Open Tab", "Alt+1…9"),
    ("App", ""),
    ("Show Preferences", "Ctrl+,"), ("Shortcuts", "Ctrl+?"), ("Quit", "Ctrl+Q"),
];

/// What Preferences holds: the setting, its name there, and its two words when
/// it is not a switch.
const PREFERENCES: [(&str, &str, Option<(&str, &str)>); 5] = [
    ("files-folders-first", "Sort Folders Before Files", None),
    ("files-expand", "Expandable Folders in List View", None),
    ("files-click", "Action to Open Items", Some(("single", "Single-Click"))),
    ("files-thumbs", "Show Thumbnails", None),
    ("files-count", "Count Number of Files in Folders", None),
];

enum Writing {
    Rename(PathBuf),
    /// A pattern, as *.jpg: those that match are chosen.
    Matching,
    /// The name of an archive for them.
    Compress(Vec<PathBuf>),
    /// A new folder, for them to go in.
    FolderFor(Vec<PathBuf>),
    /// For an archive that is locked, or to be.
    Password(Task),
    /// Of the bookmarks, which.
    Bookmark(usize),
    NewFolder,
    Path,
    /// An address of a server, to connect to.
    Server,
    /// Who to connect as, to the server written.
    NetUser(String),
    /// And the password, for that user.
    NetPassword(String, String),
}

enum Found {
    Work(Done),
    Disks(Vec<Place>),
    Opened(Result<(), String>),
    /// A server mounted, or why not.
    Connected(Result<PathBuf, String>),
    Apps(Vec<App>),
    /// Found deeper, for that search.
    Deep(u64, Vec<Entry>, bool),
    /// Of what is in folders, for the properties: so large, so many, and done.
    Counted(u64, u64, u64, bool),
    /// Where to move or copy them to, as chosen.
    Destination(bool, Vec<PathBuf>, Option<PathBuf>),
    /// Where to open an archive, as chosen.
    ExtractInto(PathBuf, Option<PathBuf>),
}

/// Choosing for another app what to open, or where to save.
pub struct Choosing {
    pub save: bool,
    /// Folders, not files.
    pub folders: bool,
    pub many: bool,
    pub title: String,
    pub accept: String,
    /// Of what is saved.
    pub name: Field,
    /// By their names, and the patterns of files they let be seen.
    pub filters: Vec<(String, Vec<String>)>,
    pub filter: usize,
    /// There is one of the name already: asked whether to put the new in its place.
    pub replace: Option<PathBuf>,
}

impl Choosing {
    /// From the words of `lemnis-own choose`. The folder to begin in comes too.
    pub fn from(words: &[OsString]) -> (Self, Option<PathBuf>) {
        let mut choosing = Choosing {
            save: false, folders: false, many: false, title: "Open".into(), accept: String::new(),
            name: Field::default(), filters: Vec::new(), filter: 0, replace: None,
        };
        let mut start = None;
        let mut words = words.iter().map(|w| w.to_string_lossy().into_owned());
        while let Some(word) = words.next() {
            let mut value = || words.next().unwrap_or_default();
            match word.as_str() {
                "--save" => choosing.save = true,
                "--folder" => choosing.folders = true,
                "--many" => choosing.many = true,
                "--title" => choosing.title = value(),
                "--accept" => choosing.accept = value(),
                "--app" => drop(value()),
                "--name" => {
                    let name = value();
                    choosing.name = Field::new(&name);
                    // The name, not what kind it is.
                    if let Some(dot) = name.rfind('.').filter(|d| *d > 0) {
                        choosing.name.choose(0..dot);
                    }
                }
                "--in" => start = Some(PathBuf::from(value())),
                "--file" => {
                    let file = PathBuf::from(value());
                    let name = file.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
                    choosing.name = Field::new(&name);
                    start = file.parent().map(Path::to_path_buf);
                }
                "--filter" => {
                    let spec = value();
                    let mut parts = spec.split('|');
                    let name = parts.next().unwrap_or_default().to_string();
                    let globs = parts.flat_map(|p| match p.split_once(':') {
                        Some(("m", kind)) => globs_of(kind),
                        Some((_, glob)) => vec![glob.to_lowercase()],
                        None => Vec::new(),
                    }).collect();
                    choosing.filters.push((name, globs));
                }
                _ => {}
            }
        }
        if choosing.accept.is_empty() {
            choosing.accept = match (choosing.save, choosing.folders) {
                (true, _) => "Save",
                (_, true) => "Choose",
                _ => "Open",
            }.into();
        }
        (choosing, start)
    }

    /// Whether a file of that name is let be seen.
    fn lets(&self, name: &str) -> bool {
        let Some((_, globs)) = self.filters.get(self.filter) else { return true };
        let name = name.to_lowercase();
        globs.is_empty() || globs.iter().any(|g| glob(g, &name))
    }
}

/// The patterns of names of a kind, as `image/*`, from the shared list of kinds.
fn globs_of(kind: &str) -> Vec<String> {
    let places = lemnis_apps::Places::from_env();
    let all = (kind == "*" || kind == "*/*").then(|| vec!["*".to_string()]);
    all.unwrap_or_else(|| {
        let start = kind.strip_suffix('*');
        places.data.iter().filter_map(|d| fs::read_to_string(d.join("mime/globs2")).ok()).flat_map(|text| {
            text.lines().filter_map(|line| {
                let mut parts = line.splitn(4, ':');
                let (_, of, glob) = (parts.next()?, parts.next()?, parts.next()?);
                let fits = match start { Some(start) => of.starts_with(start), None => of == kind };
                fits.then(|| glob.to_lowercase())
            }).collect::<Vec<_>>()
        }).collect()
    })
}

/// A name against a pattern of `*` and `?`.
fn glob(pattern: &str, name: &str) -> bool {
    let (p, n): (Vec<char>, Vec<char>) = (pattern.chars().collect(), name.chars().collect());
    let (mut pi, mut ni, mut star, mut back) = (0, 0, None, 0);
    while ni < n.len() {
        match p.get(pi) {
            Some('*') => {
                star = Some(pi);
                back = ni;
                pi += 1;
            }
            Some(c) if *c == '?' || *c == n[ni] => {
                pi += 1;
                ni += 1;
            }
            _ => match star {
                Some(at) => {
                    pi = at + 1;
                    back += 1;
                    ni = back;
                }
                None => return false,
            },
        }
    }
    p[pi..].iter().all(|c| *c == '*')
}

#[derive(Debug, Clone, Copy, PartialEq)]
enum View {
    List,
    Grid,
}

/// What is shown of files and folders: what they are, and who may do what.
struct Props {
    paths: Vec<PathBuf>,
    /// Of all in them: how large, how many, and whether that is all.
    count: (u64, u64, bool),
    id: u64,
}

/// Many given new names at once: numbered, or with words put for others.
struct Renaming {
    paths: Vec<PathBuf>,
    numbered: bool,
    /// The pattern of numbered names; what is looked for, and what is put for it.
    pattern: Field,
    find: Field,
    put: Field,
    /// Of the fields shown, the one written in.
    at: usize,
}

impl Renaming {
    /// The new names, in order.
    fn names(&self) -> Vec<String> {
        let many = self.paths.len();
        self.paths.iter().enumerate().map(|(i, path)| {
            let name = path.file_name().unwrap_or_default().to_string_lossy().into_owned();
            if !self.numbered {
                return if self.find.text.is_empty() { name } else { name.replace(&self.find.text, &self.put.text) };
            }
            let folder = path.is_dir();
            let (stem, end) = match name.rfind('.').filter(|d| *d > 0 && !folder) {
                Some(dot) => (name[..dot].to_string(), name[dot..].to_string()),
                None => (name.clone(), String::new()),
            };
            numbered(&self.pattern.text, &stem, i + 1, many) + &end
        }).collect()
    }
}

/// "Photo {001}" as the third of many: Photo 003. {name} is the name it had.
fn numbered(pattern: &str, stem: &str, n: usize, many: usize) -> String {
    let mut out = String::new();
    let mut rest = pattern;
    while let Some(open) = rest.find('{') {
        out.push_str(&rest[..open]);
        let Some(close) = rest[open..].find('}') else { break };
        let inside = &rest[open + 1..open + close];
        if inside == "name" {
            out.push_str(stem);
        } else if !inside.is_empty() && inside.chars().all(|c| c.is_ascii_digit()) {
            // As wide as written, or as the largest needs.
            let start: usize = inside.parse().unwrap_or(1);
            let wide = inside.len().max(if inside.len() > 1 { (start + many - 1).to_string().len() } else { 0 });
            out.push_str(&format!("{:0wide$}", start + n - 1));
        } else {
            out.push_str(&rest[open..=open + close]);
        }
        rest = &rest[open + close + 1..];
    }
    out + rest
}

/// An app chosen from all, to open files with.
struct Picker {
    files: Vec<PathBuf>,
    search: Field,
    /// From now on, for that kind.
    always: bool,
    first: usize,
}

/// How the search looks.
#[derive(Clone, PartialEq, Default)]
struct How {
    text: String,
    here_only: bool,
    when: usize,
    kind: usize,
    contents: bool,
}

pub struct Files {
    /// Of COLUMNS, those shown.
    columns: Vec<Sort>,
    /// When the work going on began.
    work_began: Instant,
    /// Of ARCHIVE_KINDS, and whether with a password.
    archive_kind: usize,
    archive_locked: bool,
    /// The work going on, to be asked again with a password.
    task: Option<Task>,
    /// What was done, said for a few seconds, with a way to undo it.
    toast: Option<(String, Instant)>,
    renaming: Option<Renaming>,
    templates: Vec<PathBuf>,
    /// Chosen with the mouse in a box: where it began and where it is.
    band: Option<((f64, f64), (f64, f64))>,
    /// Chosen before the box, kept with Ctrl.
    band_kept: HashSet<PathBuf>,
    page_width: i32,
    props: Option<Props>,
    props_count: u64,
    picker: Option<Picker>,
    how: How,
    /// What was searched for deeper last, and when the search was last changed.
    searched: How,
    changed_at: Instant,
    search_count: u64,
    search_stop: Arc<std::sync::atomic::AtomicBool>,
    /// The deeper search is still going.
    seeking: bool,
    undo: Vec<Vec<Step>>,
    redo: Vec<Vec<Step>>,
    /// The work going on is undoing, or redoing.
    undoing: Option<bool>,
    conflict: Option<Conflict>,
    paste_as: Option<PasteAs>,
    /// All tabs; the one looked at is in the fields below, not here.
    tabs: Vec<Tab>,
    tab: usize,
    /// Tabs closed, to open again.
    closed: Vec<Where>,
    side_shown: bool,
    starred: HashSet<PathBuf>,
    /// The place a menu is for.
    place_at: usize,
    /// As it was sorted before the recent ones, which are by when.
    sort_before: Option<(Sort, bool)>,
    view: View,
    /// Of ZOOMS.
    zoom: usize,
    /// In the grid, so many to a row.
    across: usize,
    thumbs: crate::thumbs::Thumbs,
    /// For another app.
    choosing: Option<Choosing>,
    here: Where,
    before: Vec<Where>,
    after: Vec<Where>,
    all: Vec<Entry>,
    /// Those shown, of `all`.
    shown: Vec<usize>,
    chosen: HashSet<PathBuf>,
    /// Of those shown: the one used last, and the one a row of them begins at.
    at: usize,
    from: usize,
    first: usize,
    rows: usize,
    /// As the theme says: the height of a row of the list, the space between rows, the width of the side.
    row_h: i32,
    row_gap: i32,
    side_w: i32,
    sort: Sort,
    down: bool,
    hidden: bool,
    search: Field,
    /// The search is where keys go.
    searching: bool,
    /// The search field is where the path bar is.
    search_open: bool,
    /// Folders opened in place in the list.
    expanded: HashSet<PathBuf>,
    /// The folder of the path bar that a menu is for.
    crumb: Option<PathBuf>,
    /// A window of its own over the files: preferences, the keys, what this is.
    panel: Option<Panel>,
    panel_first: usize,
    expandable: bool,
    folders_first: bool,
    counts: bool,
    writing: Option<(Writing, Field)>,
    menu: Option<((i32, i32), Vec<(Act, String)>)>,
    menu_at: (i32, i32),
    apps: Vec<App>,
    app_places: lemnis_apps::Places,
    asked: Option<(String, Task)>,
    trouble: String,
    work: Option<Arc<Progress>>,
    places: Vec<Place>,
    disks: Vec<Place>,
    disks_stamp: String,
    /// When the folder was last changed.
    stamp: Option<(i64, i64)>,
    /// What to choose once it is there.
    awaited: Vec<PathBuf>,
    /// Pressed, and how far the mouse has gone with it.
    held: Option<(f64, f64)>,
    /// What the mouse takes along.
    dragged: Vec<PathBuf>,
    /// The keys held as a drop came: Ctrl copies, Shift moves, Alt links.
    drop_keys: Held,
    /// What is free on the disk of the folder, as it was read.
    free: Option<u64>,
    /// Of a sound or a video in Properties: its length, artist…, read once.
    media: Option<(PathBuf, Vec<(String, String)>)>,
    /// From the settings: one click opens; pictures are shown small.
    single: bool,
    thumbnails: bool,
    /// Work that waits for the one in hand.
    later: Vec<Task>,
    /// Only the one pressed stays chosen, if it is let go there.
    only: Option<usize>,
    wants: Vec<Want>,
    tell: Sender<Found>,
    found: Receiver<Found>,
    wake: Wake,
}

impl Files {
    pub fn new(wake: Wake, words: Vec<OsString>) -> Self {
        let (tell, found) = mpsc::channel();
        let given = words.first().map(|w| work::from_link(&w.to_string_lossy()).unwrap_or_else(|| w.into()));
        let given = given.and_then(|p| std::path::absolute(p).ok()).unwrap_or_else(places::home);
        let is_folder = given.is_dir();
        let here = if is_folder { given.clone() } else { given.parent().map_or_else(places::home, Path::to_path_buf) };
        let mut files = Self {
            columns: vec![Sort::Size, Sort::Time],
            work_began: Instant::now(),
            archive_kind: 0, archive_locked: false, task: None, toast: None,
            renaming: None,
            templates: Vec::new(), band: None, band_kept: HashSet::new(), page_width: 0,
            props: None, props_count: 0, picker: None,
            how: How::default(), searched: How::default(), changed_at: Instant::now(), search_count: 0,
            search_stop: Arc::default(), seeking: false,
            undo: Vec::new(), redo: Vec::new(), undoing: None, conflict: None, paste_as: None,
            tabs: Vec::new(), tab: 0, closed: Vec::new(), side_shown: true, place_at: 0, sort_before: None,
            starred: places::starred().into_iter().collect(),
            view: View::List, zoom: 2, across: 1, thumbs: crate::thumbs::Thumbs::new(wake.clone()),
            choosing: None,
            here: Where::Folder(here), before: Vec::new(), after: Vec::new(), all: Vec::new(),
            shown: Vec::new(), chosen: HashSet::new(), at: 0, from: 0, first: 0, rows: 1, row_h: 18, row_gap: 0, side_w: 128,
            sort: Sort::Name, down: false, hidden: false, search: Field::default(), searching: false, search_open: false, expanded: HashSet::new(), crumb: None, panel: None, panel_first: 0, expandable: true, folders_first: true, counts: true, writing: None,
            menu_at: (0, 0), apps: Vec::new(), app_places: lemnis_apps::Places::from_env(), menu: None, asked: None, trouble: String::new(), work: None, places: places::all(&[]),
            disks: Vec::new(), disks_stamp: String::new(), stamp: None,
            awaited: if is_folder { Vec::new() } else { vec![given] }, held: None, dragged: Vec::new(), drop_keys: Held::default(), free: None, media: None, single: false, thumbnails: true, later: Vec::new(),
            only: None, wants: Vec::new(), tell, found, wake,
        };
        files.as_left();
        files.tabs.push(files.blank_tab());
        files.read();
        // As the trash is asked for elsewhere.
        if words.first().is_some_and(|w| w.to_str().is_some_and(|w| w.starts_with("trash:"))) {
            files.show(Where::Trash);
        }
        files.beside(|| Found::Apps(lemnis_apps::all(&lemnis_apps::Places::from_env())));
        files
    }

    /// To choose for another app.
    pub fn choosing(wake: Wake, words: Vec<OsString>) -> Self {
        let (choosing, start) = Choosing::from(&words);
        let start = start.filter(|s| s.is_dir()).unwrap_or_else(places::home);
        let mut files = Self::new(wake, vec![start.into_os_string()]);
        files.choosing = Some(choosing);
        files.arrange();
        files
    }

    fn foot(&self) -> i32 {
        if self.choosing.is_some() { CHOOSER_FOOT } else { FOOT }
    }

    /// Say what was chosen, and be done.
    fn chosen_for(&mut self, paths: &[PathBuf]) {
        use std::io::Write;
        let mut out = std::io::stdout().lock();
        for path in paths {
            let _ = writeln!(out, "{}", path.to_string_lossy());
        }
        let _ = out.flush();
        self.wants.push(Want::Close);
    }

    fn cancel(&mut self) {
        self.wants.push(Want::Close);
    }

    /// Open, Save or Choose was pressed, or Enter, or a file twice.
    fn accept(&mut self) {
        let Some(choosing) = &self.choosing else { return };
        let chosen = self.all_chosen();
        // Among the recent or starred, the folder of the one chosen.
        let folder = self.folder().map(Path::to_path_buf).or_else(|| match chosen.as_slice() {
            [one] if !one.folder => one.path.parent().map(Path::to_path_buf),
            _ => None,
        });
        if choosing.save {
            let Some(folder) = folder else {
                self.trouble = "Choose a folder to save in".into();
                return;
            };
            let name = choosing.name.text.trim().to_string();
            // A folder chosen is gone into first.
            if let [one] = chosen.as_slice() {
                if one.folder && (name.is_empty() || choosing.name.text == one.name) {
                    let path = one.path.clone();
                    return self.go(Where::Folder(path));
                }
            }
            if name.is_empty() || name == "." || name == ".." || name.contains('/') {
                self.trouble = "That cannot be a name".into();
                return;
            }
            let path = folder.join(&name);
            if path.is_dir() {
                return self.go(Where::Folder(path));
            }
            if path.exists() && choosing.replace.as_ref() != Some(&path) {
                if let Some(c) = self.choosing.as_mut() {
                    c.replace = Some(path);
                }
                return;
            }
            return self.chosen_for(&[path]);
        }
        if choosing.folders {
            let folders: Vec<PathBuf> = chosen.iter().filter(|e| e.folder).map(|e| e.path.clone()).collect();
            let all = match folder {
                _ if !folders.is_empty() => folders,
                Some(folder) => vec![folder],
                None => return,
            };
            let all = if choosing.many { all } else { all[..1].to_vec() };
            return self.chosen_for(&all);
        }
        let files: Vec<PathBuf> = chosen.iter().filter(|e| !e.folder).map(|e| e.path.clone()).collect();
        if files.is_empty() {
            if let Some(one) = chosen.iter().find(|e| e.folder) {
                let path = one.path.clone();
                self.go(Where::Folder(path));
            }
            return;
        }
        let files = if choosing.many { files } else { files[..1].to_vec() };
        self.chosen_for(&files);
    }

    fn beside(&self, what: impl FnOnce() -> Found + Send + 'static) {
        let (tell, wake) = (self.tell.clone(), self.wake.clone());
        std::thread::spawn(move || {
            let _ = tell.send(what());
            wake.wake();
        });
    }

    // ---- what is there --------------------------------------------------

    fn folder(&self) -> Option<&Path> {
        match &self.here {
            Where::Folder(path) => Some(path),
            _ => None,
        }
    }

    fn top(&self) -> i32 {
        TOP + if self.tabs.len() > 1 { TABS } else { 0 } + if self.search_shown() { HOW } else { 0 }
    }

    fn search_shown(&self) -> bool {
        !self.search.text.is_empty()
    }

    /// Of the search: what it is now, to be compared.
    fn how_now(&self) -> How {
        How { text: self.search.text.clone(), ..self.how.clone() }
    }

    /// Deeper in the folders, in the background; what is found comes bit by bit.
    fn seek(&mut self) {
        use std::sync::atomic::AtomicBool;
        self.search_stop.store(true, Relaxed);
        self.search_count += 1;
        self.searched = self.how_now();
        if self.all.iter().any(|e| e.deep) {
            let used = self.used();
            self.all.retain(|e| !e.deep);
            self.shown.clear();
            self.arrange_around(used);
        }
        self.seeking = false;
        let how = self.searched.clone();
        let Some(top) = self.folder().map(Path::to_path_buf) else { return };
        if how.text.is_empty() || how.here_only && !how.contents {
            return;
        }
        let stop = Arc::new(AtomicBool::new(false));
        self.search_stop = stop.clone();
        self.seeking = true;
        let (tell, wake, count, hidden) = (self.tell.clone(), self.wake.clone(), self.search_count, self.hidden);
        std::thread::spawn(move || {
            let words = how.text.to_lowercase();
            let mut batch = Vec::new();
            let mut sent = 0;
            let mut folders = std::collections::VecDeque::from([(top, 0)]);
            let mut last = Instant::now();
            while let Some((folder, depth)) = folders.pop_front() {
                let Ok(all) = fs::read_dir(&folder) else { continue };
                for entry in all.flatten() {
                    if stop.load(Relaxed) {
                        return;
                    }
                    let name = entry.file_name().to_string_lossy().to_lowercase();
                    if name.starts_with('.') && !hidden {
                        continue;
                    }
                    let Ok(kind) = entry.file_type() else { continue };
                    if kind.is_dir() && !how.here_only {
                        // Not into what the computer makes up as it goes.
                        let path = entry.path();
                        if !["/proc", "/sys", "/dev", "/run"].iter().any(|p| path == Path::new(p)) {
                            folders.push_back((path, depth + 1));
                        }
                    }
                    let by_name = name.contains(&words);
                    // Those at the top are there already, if their names say it.
                    let found = if depth == 0 { !by_name && how.contents && kind.is_file() && holds(&entry.path(), &words) }
                        else { by_name || how.contents && kind.is_file() && holds(&entry.path(), &words) };
                    if found {
                        if let Some(mut entry) = entry_of(entry.path()) {
                            entry.deep = true;
                            batch.push(entry);
                        }
                    }
                }
                if !batch.is_empty() && last.elapsed() > Duration::from_millis(150) || batch.len() >= 200 {
                    sent += batch.len();
                    if tell.send(Found::Deep(count, std::mem::take(&mut batch), false)).is_err() {
                        return;
                    }
                    wake.wake();
                    last = Instant::now();
                }
                if sent + batch.len() >= MOST_FOUND {
                    break;
                }
            }
            let _ = tell.send(Found::Deep(count, batch, true));
            wake.wake();
        });
    }

    fn side(&self) -> i32 {
        if self.side_shown { self.side_w } else { 0 }
    }

    /// How far one row of the list is from the next.
    fn pitch(&self) -> i32 {
        self.row_h + self.row_gap
    }

    fn name_of(there: &Where) -> String {
        match there {
            Where::Folder(path) if *path == places::home() => "Home".into(),
            Where::Folder(path) => path.file_name().map_or_else(|| "Computer".into(), |n| n.to_string_lossy().into_owned()),
            Where::Recent => "Recent".into(),
            Where::Starred => "Starred".into(),
            Where::Trash => "Trash".into(),
            Where::Other => "Other Locations".into(),
        }
    }

    fn changed(&self) -> Option<(i64, i64)> {
        let meta = self.folder()?.metadata().ok()?;
        Some((meta.mtime(), meta.mtime_nsec()))
    }

    fn read(&mut self) {
        let used = self.used();
        self.free = self.folder().and_then(free_space).map(|f| f.0);
        let deep: Vec<Entry> = std::mem::take(&mut self.all).into_iter().filter(|e| e.deep).collect();
        self.stamp = self.changed();
        let mut trouble = None;
        self.all = match &self.here {
            Where::Trash => work::thrown().into_iter().map(|t| {
                let meta = t.file.symlink_metadata();
                let size = meta.as_ref().map_or(0, |m| m.len());
                Entry {
                    path: t.file.clone(), name: t.from.file_name().unwrap_or_default().to_string_lossy().into(),
                    folder: meta.is_ok_and(|m| m.is_dir()), link: false, size,
                    time: t.when.get(..16).unwrap_or_default().replace('T', " "),
                    stamp: t.when.bytes().filter(u8::is_ascii_digit).fold(0, |n, b| n * 10 + (b - b'0') as i64),
                    mtime: 0, thrown: Some(t), deep: false, items: None, mode: 0, owner: 0, group: 0, used: 0, made: 0, note: String::new(), device: None, depth: 0, parent: None,
                }
            }).collect(),
            Where::Recent => places::recent().into_iter().filter_map(|(path, used)| {
                let mut entry = entry_of(path)?;
                entry.stamp = used;
                entry.time = short_time(used);
                Some(entry)
            }).collect(),
            Where::Starred => self.starred.iter().filter_map(|p| entry_of(p.clone())).collect(),
            Where::Other => self.other_places(),
            Where::Folder(path) => match fs::read_dir(path) {
                Ok(all) => all.flatten().filter_map(|e| entry_of(e.path())).map(|mut e| {
                    if e.folder {
                        e.items = fs::read_dir(&e.path).ok().map(|r| r.filter(|f| f.as_ref().is_ok_and(|f| !f.file_name().as_encoded_bytes().starts_with(b"."))).count());
                    }
                    e
                }).collect(),
                Err(e) => {
                    trouble = Some(format!("This folder cannot be opened: {}", work::plain(&e)));
                    Vec::new()
                }
            },
        };
        if let Some(trouble) = trouble {
            self.trouble = trouble;
        }
        if matches!(self.here, Where::Folder(_)) && !self.expanded.is_empty() {
            let mut at = 0;
            while at < self.all.len() {
                let entry = &self.all[at];
                if entry.folder && self.expanded.contains(&entry.path) {
                    let (folder, depth) = (entry.path.clone(), entry.depth + 1);
                    let kids: Vec<Entry> = fs::read_dir(&folder).into_iter().flatten().flatten().filter_map(|e| entry_of(e.path())).map(|mut e| {
                        e.depth = depth;
                        e.parent = Some(folder.clone());
                        if e.folder {
                            e.items = fs::read_dir(&e.path).ok().map(|r| r.filter(|f| f.as_ref().is_ok_and(|f| !f.file_name().as_encoded_bytes().starts_with(b"."))).count());
                        }
                        e
                    }).collect();
                    self.all.extend(kids);
                }
                at += 1;
            }
        }
        self.all.extend(deep);
        self.arrange_around(used);
    }

    /// What the Other Locations page lists: this computer, its disks.
    fn other_places(&self) -> Vec<Entry> {
        let one = |name: String, path: PathBuf, note: String, device: Option<String>| Entry {
            path, name, folder: true, link: false, size: 0, time: String::new(), stamp: 0, mtime: 0, deep: false, items: None,
            mode: 0, owner: 0, group: 0, used: 0, made: 0, thrown: None, note, device, depth: 0, parent: None,
        };
        let free = |p: &Path| free_space(p).map(|(free, all)| format!("{} available / {} total", sized(free), sized(all))).unwrap_or_default();
        let mut all = vec![one("Computer".into(), "/".into(), free(Path::new("/")), None)];
        let open = net::mounted();
        for (shown, mount) in &open {
            let name = net::parse(shown).map_or_else(|_| shown.clone(), |a| a.short());
            all.push(one(name, mount.clone(), shown.clone(), Some(format!("net:{}", mount.display()))));
        }
        let bare = |s: &str| net::parse(s).map(|a| net::Address { user: String::new(), ..a }.shown()).unwrap_or_else(|_| s.to_string());
        let open_bare: Vec<String> = open.iter().map(|(o, _)| bare(o)).collect();
        for shown in net::recent().into_iter().filter(|r| !open_bare.contains(r)) {
            let name = net::parse(&shown).map_or_else(|_| shown.clone(), |a| a.short());
            all.push(one(name, PathBuf::new(), format!("{shown}   Not connected"), Some(format!("connect:{shown}"))));
        }
        for disk in &self.disks {
            match &disk.goal {
                Goal::Folder(path) => all.push(one(disk.name.clone(), path.clone(), free(path), disk.device.clone())),
                Goal::Closed(device) => all.push(one(disk.name.clone(), PathBuf::new(), "Not mounted".into(), Some(device.clone()))),
                _ => {}
            }
        }
        all
    }

    fn used(&self) -> Option<PathBuf> {
        self.entry(self.at).map(|e| e.path.clone())
    }

    fn arrange(&mut self) {
        self.arrange_around(self.used());
    }

    /// Those that are shown, in their order. The same one stays in use.
    fn arrange_around(&mut self, used: Option<PathBuf>) {
        let searched = self.search.text.to_lowercase();
        let now = std::time::UNIX_EPOCH.elapsed().map_or(0, |d| d.as_secs() as i64);
        let all = &self.all;
        let mut shown: Vec<usize> = (0..all.len())
            .filter(|i| all[*i].depth == 0 || self.view == View::List && self.search.text.is_empty())
            .filter(|i| self.hidden || !all[*i].name.starts_with('.') || all[*i].thrown.is_some())
            .filter(|i| all[*i].deep || all[*i].name.to_lowercase().contains(&searched))
            .filter(|i| searched.is_empty() || self.how.when == 0 || all[*i].mtime >= now - WHEN[self.how.when].1)
            .filter(|i| searched.is_empty() || self.how.kind == 0 || kind_of(&all[*i]) == self.how.kind)
            .filter(|i| match &self.choosing {
                Some(c) if c.folders => all[*i].folder,
                Some(c) => all[*i].folder || c.lets(&all[*i].name),
                None => true,
            })
            .collect();
        shown.sort_by_cached_key(|i| places::order(&all[*i].name));
        match self.sort {
            Sort::Name => {}
            Sort::Size => shown.sort_by_key(|i| if all[*i].folder { all[*i].items.unwrap_or(0) as u64 } else { all[*i].size }),
            Sort::Time => shown.sort_by_key(|i| all[*i].stamp),
            Sort::Kind => shown.sort_by_key(|i| KINDS[kind_of(&all[*i])]),
            Sort::Owner => shown.sort_by_cached_key(|i| user_name(all[*i].owner)),
            Sort::Group => shown.sort_by_cached_key(|i| group_name(all[*i].group)),
            Sort::Starred => shown.sort_by_key(|i| !self.starred.contains(&all[*i].path)),
            Sort::Rights => shown.sort_by_key(|i| all[*i].mode & 0o777),
            Sort::Where => shown.sort_by_cached_key(|i| all[*i].path.parent().map(Path::to_path_buf)),
            Sort::Used => shown.sort_by_key(|i| all[*i].used),
            Sort::Made => shown.sort_by_key(|i| all[*i].made),
        }
        if self.down {
            shown.reverse();
        }
        if self.folders_first {
            shown.sort_by_key(|i| !all[*i].folder);
        }
        // What is inside an opened folder comes after it.
        if shown.iter().any(|i| all[*i].depth > 0) {
            let mut under: HashMap<&PathBuf, Vec<usize>> = HashMap::new();
            let mut roots = Vec::new();
            for i in shown {
                match &all[i].parent {
                    Some(parent) if all[i].depth > 0 => under.entry(parent).or_default().push(i),
                    _ => roots.push(i),
                }
            }
            fn walk(i: usize, all: &[Entry], under: &HashMap<&PathBuf, Vec<usize>>, out: &mut Vec<usize>) {
                out.push(i);
                for kid in under.get(&all[i].path).into_iter().flatten() {
                    walk(*kid, all, under, out);
                }
            }
            let mut out = Vec::new();
            for root in roots {
                walk(root, all, &under, &mut out);
            }
            shown = out;
        }
        self.shown = shown;
        let there: HashSet<&PathBuf> = self.shown.iter().map(|i| &self.all[*i].path).collect();
        self.chosen.retain(|p| there.contains(p));
        let find = |path: &Path| self.shown.iter().position(|i| self.all[*i].path == *path);
        let awaited: Vec<usize> = self.awaited.iter().filter_map(|p| find(p)).collect();
        if let Some(first) = awaited.first().copied() {
            self.chosen = self.awaited.drain(..).collect();
            (self.at, self.from) = (first, first);
            self.first = follow(self.first, first, self.rows);
        } else if let Some(at) = used.and_then(|p| find(&p)) {
            self.at = at;
        }
        let last = self.shown.len().saturating_sub(1);
        (self.at, self.from) = (self.at.min(last), self.from.min(last));
        self.first = self.first.min(self.shown.len().saturating_sub(self.rows));
    }

    fn entry(&self, row: usize) -> Option<&Entry> {
        self.shown.get(row).map(|i| &self.all[*i])
    }

    /// In the order they are seen.
    fn all_chosen(&self) -> Vec<&Entry> {
        self.shown.iter().map(|i| &self.all[*i]).filter(|e| self.chosen.contains(&e.path)).collect()
    }

    fn chosen_paths(&self) -> Vec<PathBuf> {
        self.all_chosen().iter().map(|e| e.path.clone()).collect()
    }

    // ---- going about ----------------------------------------------------

    fn show(&mut self, there: Where) {
        // Where one came from is found again on the way up.
        self.awaited = match (&self.here, &there) {
            (Where::Folder(from), Where::Folder(to)) => {
                from.strip_prefix(to).ok().and_then(|p| p.components().next()).map(|c| to.join(c)).into_iter().collect()
            }
            _ => Vec::new(),
        };
        // The recent ones are by when, latest first; as it was after.
        match (self.here == Where::Recent, there == Where::Recent) {
            (false, true) => {
                self.sort_before = Some((self.sort, self.down));
                (self.sort, self.down) = (Sort::Time, true);
            }
            (true, false) => {
                if let Some((sort, down)) = self.sort_before.take() {
                    (self.sort, self.down) = (sort, down);
                }
            }
            _ => {}
        }
        self.here = there;
        self.chosen.clear();
        self.search = Field::default();
        self.searching = false;
        self.search_open = false;
        self.expanded.clear();
        self.trouble.clear();
        self.writing = None;
        (self.at, self.from, self.first) = (0, 0, 0);
        // What was found elsewhere is not of here.
        self.search_stop.store(true, Relaxed);
        self.all.clear();
        self.shown.clear();
        self.read();
        self.awaited.clear();
    }

    fn go(&mut self, there: Where) {
        if there != self.here {
            self.before.push(self.here.clone());
            self.after.clear();
            self.show(there);
        }
    }

    fn back(&mut self) {
        if let Some(there) = self.before.pop() {
            self.after.push(self.here.clone());
            self.show(there);
        }
    }

    fn ahead(&mut self) {
        if let Some(there) = self.after.pop() {
            self.before.push(self.here.clone());
            self.show(there);
        }
    }

    fn up(&mut self) {
        if let Some(there) = self.folder().and_then(Path::parent).map(Path::to_path_buf) {
            self.go(Where::Folder(there));
        }
    }

    fn blank_tab(&self) -> Tab {
        Tab { here: self.here.clone(), before: Vec::new(), after: Vec::new(), chosen: HashSet::new(), at: 0, first: 0 }
    }

    /// What is looked at, put back in its tab.
    fn keep_tab(&mut self) {
        let tab = Tab {
            here: self.here.clone(), before: self.before.clone(), after: self.after.clone(),
            chosen: self.chosen.clone(), at: self.at, first: self.first,
        };
        if let Some(kept) = self.tabs.get_mut(self.tab) {
            *kept = tab;
        }
    }

    fn to_tab(&mut self, i: usize) {
        if i >= self.tabs.len() || i == self.tab {
            return;
        }
        self.keep_tab();
        self.to_tab_kept(i);
    }

    fn new_tab(&mut self, there: Where) {
        self.keep_tab();
        let at = (self.tab + 1).min(self.tabs.len());
        self.tabs.insert(at, Tab { here: there.clone(), before: Vec::new(), after: Vec::new(), chosen: HashSet::new(), at: 0, first: 0 });
        self.tab = at;
        self.show(there);
        (self.before, self.after) = (Vec::new(), Vec::new());
    }

    fn close_tab(&mut self, i: usize) {
        if self.tabs.len() <= 1 {
            self.wants.push(Want::Close);
            return;
        }
        self.keep_tab();
        let gone = self.tabs.remove(i);
        self.closed.push(gone.here);
        let now = match i.cmp(&self.tab) {
            std::cmp::Ordering::Less => self.tab - 1,
            std::cmp::Ordering::Equal => i.min(self.tabs.len() - 1),
            std::cmp::Ordering::Greater => self.tab,
        };
        self.to_tab_kept(now);
    }

    /// To a tab, as it was left.
    fn to_tab_kept(&mut self, i: usize) {
        let Tab { here, before, after, chosen, at, first } = std::mem::replace(&mut self.tabs[i], Tab {
            here: Where::Trash, before: Vec::new(), after: Vec::new(), chosen: HashSet::new(), at: 0, first: 0,
        });
        self.tab = i;
        self.show(here.clone());
        (self.before, self.after) = (before, after);
        self.chosen = chosen;
        (self.at, self.from, self.first) = (at, at, first);
        self.tabs[i] = Tab { here, before: Vec::new(), after: Vec::new(), chosen: HashSet::new(), at: 0, first: 0 };
        self.arrange();
    }

    fn move_tab(&mut self, by: isize) {
        let to = self.tab as isize + by;
        if to < 0 || to as usize >= self.tabs.len() {
            return;
        }
        self.tabs.swap(self.tab, to as usize);
        self.tab = to as usize;
    }

    fn history_menu(&mut self, at: (i32, i32), ahead: bool) {
        let list = if ahead { &self.after } else { &self.before };
        let all: Vec<(Act, String)> = list.iter().rev().take(12).enumerate()
            .map(|(n, w)| (if ahead { Act::Ahead(n + 1) } else { Act::Back(n + 1) }, Self::name_of(w)))
            .collect();
        if !all.is_empty() {
            self.menu = Some((at, all));
        }
    }

    fn star(&mut self, paths: &[PathBuf]) {
        let all_starred = paths.iter().all(|p| self.starred.contains(p));
        for path in paths {
            if all_starred {
                self.starred.remove(path);
            } else {
                self.starred.insert(path.clone());
            }
        }
        let mut list: Vec<PathBuf> = self.starred.iter().cloned().collect();
        list.sort();
        if let Err(e) = places::keep_starred(&list) {
            self.trouble = format!("The stars could not be kept: {}", work::plain(&e));
        }
        if self.here == Where::Starred {
            self.read();
        }
    }

    fn bookmark_here(&mut self) {
        let Some(here) = self.folder().map(Path::to_path_buf) else { return };
        let mut all = places::bookmarks();
        let link = work::link(&here);
        if all.iter().any(|(l, _)| *l == link) || here == places::home() {
            self.trouble = "It is at the side already".into();
            return;
        }
        all.push((link, String::new()));
        self.keep_bookmarks(&all);
    }

    fn keep_bookmarks(&mut self, all: &[(String, String)]) {
        match places::keep_bookmarks(all) {
            Ok(()) => self.places = places::all(&self.disks),
            Err(e) => self.trouble = format!("The bookmarks could not be kept: {}", work::plain(&e)),
        }
    }

    fn open(&mut self, row: usize) {
        let Some(entry) = self.entry(row) else { return };
        if entry.thrown.is_some() {
            self.trouble = "It is opened after it is put back".into();
            return;
        }
        let path = entry.path.clone();
        if let (Some(address), true) = (entry.device.as_deref().and_then(|d| d.strip_prefix("connect:")).map(String::from), path.as_os_str().is_empty()) {
            return self.connect_to(&address);
        }
        if let (Some(device), true) = (entry.device.clone(), path.as_os_str().is_empty()) {
            self.beside(move || Found::Opened(places::udisks("mount", &device)));
            return;
        }
        if entry.folder {
            return self.go(Where::Folder(path));
        }
        if self.choosing.is_some() {
            self.chosen = [path].into();
            return self.accept();
        }
        self.open_in(None, &[path]);
    }

    /// With the app for it, or another that was chosen.
    fn open_in(&mut self, app: Option<&str>, files: &[PathBuf]) {
        let Some(first) = files.first() else { return };
        let (apps, places) = (&self.apps, &self.app_places);
        let app = match app {
            Some(id) => apps.iter().find(|a| a.entry.id == id),
            None => lemnis_apps::openers(apps, places, &lemnis_apps::kinds(first, places)).first().map(|i| &apps[*i]),
        };
        let Some(entry) = app.map(|a| &a.entry) else {
            self.trouble = "No app here opens this".into();
            return;
        };
        let mut command = entry.to_open(&files.iter().map(PathBuf::as_path).collect::<Vec<_>>());
        if entry.terminal {
            let (_, mut whole) = lemnis_apps::terminal(apps, &lemnis_settings::Settings::read().get("terminal"));
            whole.extend(command);
            command = whole;
        }
        let folder = first.parent().map(Path::to_path_buf);
        let with: Vec<OsString> = command[1..].iter().map(Into::into).collect();
        self.start(&command[0], &with, folder.as_deref());
    }

    /// Something of its own, that stays when the window is closed.
    fn start(&mut self, program: &str, with: &[OsString], folder: Option<&Path>) {
        use std::os::unix::process::CommandExt;
        let mut start = Command::new(program);
        start.args(with).stdin(Stdio::null()).stdout(Stdio::null()).process_group(0);
        if let Some(folder) = folder {
            start.current_dir(folder);
        }
        match start.spawn() {
            // Waited for, so that it does not stay when it has ended.
            Ok(mut child) => drop(std::thread::spawn(move || child.wait())),
            Err(_) => self.trouble = format!("{program} is not installed"),
        }
    }

    // ---- what is done ---------------------------------------------------

    fn work(&mut self, task: Task) {
        if self.work.is_some() {
            if self.undoing.is_some() || self.later.len() >= 8 {
                self.trouble = "The one before is not done yet".into();
            } else {
                self.later.push(task);
            }
            return;
        }
        self.trouble.clear();
        let progress = Arc::new(Progress::default());
        self.work = Some(progress.clone());
        self.task = Some(task.clone());
        self.work_began = Instant::now();
        self.beside(move || Found::Work(work::run(&task, &progress)));
    }

    fn act(&mut self, act: Act) {
        let chosen = self.chosen_paths();
        let some = !chosen.is_empty();
        let thrown = || self.all_chosen().iter().filter_map(|e| e.thrown.clone()).collect::<Vec<_>>();
        let in_trash = self.here == Where::Trash;
        let many = match chosen.len() {
            1 => format!("“{}”", self.all_chosen()[0].name),
            n => format!("{n} Selected Items"),
        };
        match act {
            Act::Open if self.choosing.is_some() => self.accept(),
            Act::Open if chosen.len() == 1 => {
                if let Some(row) = self.shown.iter().position(|i| self.all[*i].path == chosen[0]) {
                    self.open(row);
                }
            }
            Act::OpenWith if some => self.picker = Some(Picker { files: chosen, search: Field::default(), always: false, first: 0 }),
            Act::Copy | Act::Cut if some && !in_trash => {
                let word = if act == Act::Cut { "cut" } else { "copy" };
                self.wants.push(Want::Copy(given(&chosen, word)));
            }
            Act::Paste if self.folder().is_some() => self.wants.push(Want::Paste),
            Act::Rename if chosen.len() > 1 && !in_trash => {
                self.renaming = Some(Renaming {
                    paths: chosen, numbered: true, pattern: Field::new("{name} {1}"), find: Field::default(), put: Field::default(), at: 0,
                });
            }
            Act::Rename if chosen.len() == 1 && !in_trash => {
                let name = self.all_chosen()[0].name.clone();
                let mut field = Field::new(&name);
                // The name, not what kind it is.
                if let Some(dot) = name.rfind('.').filter(|d| *d > 0 && !self.all_chosen()[0].folder) {
                    field.choose(0..dot);
                }
                self.writing = Some((Writing::Rename(chosen[0].clone()), field));
            }
            Act::NewFolder if self.folder().is_some() => self.writing = Some((Writing::NewFolder, Field::new("Untitled Folder"))),
            Act::Trash if some && !in_trash => self.work(Task::Trash(chosen)),
            Act::Erase if some && in_trash => {
                self.asked = Some((format!("Permanently Delete {many}?"), Task::EraseThrown(thrown())));
            }
            Act::Erase if some => self.asked = Some((format!("Permanently Delete {many}?"), Task::Erase(chosen))),
            Act::Restore if some && in_trash => self.work(Task::Restore(thrown())),
            Act::EmptyTrash if in_trash && !self.all.is_empty() => {
                let all = self.all.iter().filter_map(|e| e.thrown.clone()).collect();
                self.asked = Some(("Empty Trash? All items in the Trash will be permanently deleted".into(), Task::EraseThrown(all)));
            }
            Act::Terminal => {
                let Some(folder) = self.folder().map(Path::to_path_buf) else { return };
                let (command, _) = lemnis_apps::terminal(&self.apps, &lemnis_settings::Settings::read().get("terminal"));
                let with: Vec<OsString> = command[1..].iter().map(Into::into).collect();
                self.start(&command[0], &with, Some(&folder));
            }
            Act::Hidden => {
                self.hidden = !self.hidden;
                self.arrange();
            }
            Act::All => self.chosen = self.shown.iter().map(|i| self.all[*i].path.clone()).collect(),
            Act::FieldCut | Act::FieldCopy | Act::FieldAll => {
                let key = match act { Act::FieldCut => 'x', Act::FieldCopy => 'c', _ => 'a' };
                if let Some(field) = self.field() {
                    let done = field.typed(Key::Letter(key), Held { ctrl: true, ..Held::default() });
                    self.field_done(done);
                }
            }
            Act::FieldPaste => self.wants.push(Want::Paste),
            Act::CopyAddress => {
                if let Some(here) = self.folder() {
                    let text = here.to_string_lossy().into_owned().into_bytes();
                    self.wants.push(Want::Copy(window::TEXT.iter().map(|k| (*k, text.clone())).collect()));
                }
            }
            Act::WriteAddress => self.write_address(),
            Act::NewTab => {
                let folders: Vec<PathBuf> = self.all_chosen().iter().filter(|e| e.folder).map(|e| e.path.clone()).collect();
                if folders.is_empty() {
                    self.new_tab(self.here.clone());
                }
                for folder in folders {
                    self.new_tab(Where::Folder(folder));
                }
            }
            Act::NewWindow => {
                for folder in self.all_chosen().iter().filter(|e| e.folder).map(|e| e.path.clone()).collect::<Vec<_>>() {
                    self.window_for(&folder);
                }
            }
            Act::Location if chosen.len() == 1 => {
                if let Some(up) = chosen[0].parent() {
                    self.go(Where::Folder(up.to_path_buf()));
                    self.awaited = chosen.clone();
                    self.arrange();
                    self.awaited.clear();
                }
            }
            Act::Star if some => self.star(&chosen),
            Act::Forget if some => {
                if let Err(e) = places::forget_recent(&chosen) {
                    self.trouble = format!("It could not be taken out: {}", work::plain(&e));
                }
                self.read();
            }
            Act::Bookmark => self.bookmark_here(),
            Act::PlaceTab | Act::PlaceWindow => {
                let there = match self.places.get(self.place_at).map(|p| p.goal.clone()) {
                    Some(Goal::Folder(path)) => Where::Folder(path),
                    Some(Goal::Recent) => Where::Recent,
                    Some(Goal::Starred) => Where::Starred,
                    Some(Goal::Trash) => Where::Trash,
                    _ => return,
                };
                match (act, there) {
                    (Act::PlaceWindow, Where::Folder(path)) => self.window_for(&path),
                    (_, there) => self.new_tab(there),
                }
            }
            Act::PlaceRename => {
                if let Some((i, place)) = self.places.get(self.place_at).and_then(|p| Some((p.kept?, p))) {
                    self.writing = Some((Writing::Bookmark(i), Field::new(&place.name)));
                }
            }
            Act::PlaceUp | Act::PlaceDown | Act::PlaceRemove => {
                let Some(i) = self.places.get(self.place_at).and_then(|p| p.kept) else { return };
                let mut all = places::bookmarks();
                match act {
                    Act::PlaceRemove if i < all.len() => drop(all.remove(i)),
                    Act::PlaceUp if i > 0 && i < all.len() => all.swap(i, i - 1),
                    Act::PlaceDown if i + 1 < all.len() => all.swap(i, i + 1),
                    _ => return,
                }
                self.keep_bookmarks(&all);
            }
            Act::Properties => {
                let paths = if some { chosen } else { self.folder().map(Path::to_path_buf).into_iter().collect() };
                if !paths.is_empty() {
                    self.properties(paths);
                }
            }
            Act::Matching => self.writing = Some((Writing::Matching, Field::new("*."))),
            Act::Invert => {
                let all: HashSet<PathBuf> = self.shown.iter().map(|i| self.all[*i].path.clone()).collect();
                self.chosen = all.difference(&self.chosen).cloned().collect();
            }
            Act::NewDocument if self.folder().is_some() => {
                let folder = places::own("XDG_TEMPLATES_DIR").unwrap_or_else(|| places::home().join("Templates"));
                let mut found: Vec<PathBuf> = fs::read_dir(folder).into_iter().flatten().flatten().map(|e| e.path())
                    .filter(|p| p.is_file() && !p.file_name().is_some_and(|n| n.to_string_lossy().starts_with('.'))).collect();
                found.sort_by_cached_key(|p| places::order(&p.file_name().unwrap_or_default().to_string_lossy()));
                self.templates = found;
                let mut all: Vec<(Act, String)> = self.templates.iter().enumerate().take(14).map(|(i, p)| {
                    (Act::Template(i), p.file_stem().unwrap_or_default().to_string_lossy().into_owned())
                }).collect();
                all.push((Act::Template(usize::MAX), "Empty Text File".into()));
                self.menu = Some((self.menu_at, all));
            }
            Act::Template(i) => {
                let Some(here) = self.folder().map(Path::to_path_buf) else { return };
                let template = self.templates.get(i).cloned();
                let name = template.as_ref().and_then(|t| t.file_name()).map_or_else(|| "Untitled Document".into(), |n| n.to_os_string());
                let path = work::free_name(&here, &name);
                let made = match &template {
                    Some(t) => fs::copy(t, &path).map(|_| ()),
                    None => fs::OpenOptions::new().write(true).create_new(true).open(&path).map(|_| ()),
                };
                match made {
                    Ok(()) => {
                        self.undo.push(vec![Step::Made(path.clone())]);
                        self.redo.clear();
                        self.awaited = vec![path.clone()];
                        self.read();
                        self.awaited.clear();
                        // Named at once, as a new folder is.
                        self.act(Act::Rename);
                    }
                    Err(e) => self.trouble = format!("It could not be made: {}", work::plain(&e)),
                }
            }
            Act::Compress if some && self.folder().is_some() => {
                let name = if chosen.len() == 1 {
                    let first = &chosen[0];
                    let name = first.file_name().unwrap_or_default().to_string_lossy();
                    if first.is_dir() { name.into_owned() } else { first.file_stem().unwrap_or_default().to_string_lossy().into_owned() }
                } else {
                    "Archive".into()
                };
                let mut field = Field::new(&name);
                field.choose(0..name.len());
                self.writing = Some((Writing::Compress(chosen), field));
            }
            Act::ExtractHere | Act::ExtractTo if chosen.len() == 1 && work::is_archive(&chosen[0]) => {
                let archive = chosen[0].clone();
                match (act, self.folder().map(Path::to_path_buf).or_else(|| archive.parent().map(Path::to_path_buf))) {
                    (Act::ExtractHere, Some(to)) => self.work(Task::Extract { archive, to, password: None }),
                    _ => {
                        let own = std::env::current_exe().unwrap_or_else(|_| "lemnis-own".into());
                        let here = archive.parent().map_or_else(places::home, Path::to_path_buf);
                        self.beside(move || {
                            let out = Command::new(own).arg("choose")
                                .args(["--folder", "--title", "Open the archive in", "--accept", "Open it here", "--in"]).arg(here)
                                .stdin(Stdio::null()).stderr(Stdio::null()).output();
                            let chosen = out.ok().and_then(|o| String::from_utf8_lossy(&o.stdout).lines().next().map(PathBuf::from));
                            Found::ExtractInto(archive, chosen.filter(|p| p.is_dir()))
                        });
                    }
                }
            }
            Act::FolderFor if some && self.folder().is_some() => {
                self.writing = Some((Writing::FolderFor(chosen), Field::new("Untitled Folder")));
            }
            Act::Run if chosen.len() == 1 => {
                let program = chosen[0].clone();
                let folder = program.parent().map(Path::to_path_buf);
                self.start(&program.to_string_lossy(), &[], folder.as_deref());
            }
            Act::Background if chosen.len() == 1 => {
                if let Err(e) = background(&chosen[0]) {
                    self.trouble = format!("It could not be the background: {e}");
                }
            }
            Act::Column(i) => {
                let column = COLUMNS[i].0;
                if !self.columns.contains(&column) {
                    self.columns.push(column);
                } else if self.columns.len() > 1 || column != Sort::Time {
                    self.columns.retain(|c| *c != column);
                }
                self.columns.sort_by_key(|c| COLUMNS.iter().position(|k| k.0 == *c));
                let keys: Vec<&str> = self.columns.iter().filter_map(|c| COLUMNS.iter().find(|k| k.0 == *c)).map(|k| k.1).collect();
                let _ = lemnis_settings::keep("files-columns", &keys.join(","));
            }
            Act::CloseOthers => {
                self.keep_tab();
                let mine = self.tabs.remove(self.tab);
                self.closed.extend(self.tabs.drain(..).map(|t| t.here));
                self.tabs.push(mine);
                self.tab = 0;
            }
            Act::SameTab => self.new_tab(self.here.clone()),
            Act::TabLeft => self.move_tab(-1),
            Act::TabRight => self.move_tab(1),
            Act::TabTo(i) => self.to_tab(i),
            Act::CrumbTab | Act::CrumbWindow | Act::CrumbProps => {
                let Some(path) = self.crumb.take() else { return };
                match act {
                    Act::CrumbTab => self.new_tab(Where::Folder(path)),
                    Act::CrumbWindow => self.window_for(&path),
                    _ => self.properties(vec![path]),
                }
            }
            Act::Reload => self.read(),
            Act::StarHere => {
                if let Some(here) = self.folder().map(Path::to_path_buf) {
                    self.star(&[here]);
                }
            }
            Act::UnbookmarkHere => {
                let here = self.folder().map(Path::to_path_buf);
                if let Some(i) = self.places.iter().position(|p| p.kept.is_some() && Some(&p.goal) == here.clone().map(Goal::Folder).as_ref()) {
                    self.place_at = i;
                    self.act(Act::PlaceRemove);
                }
            }
            Act::CopyLocation => {
                if let Some(here) = self.folder() {
                    let text = here.to_string_lossy().into_owned().into_bytes();
                    self.wants.push(Want::Copy(window::TEXT.iter().map(|k| (*k, text.clone())).collect()));
                }
            }
            Act::NewAppWindow => {
                let folder = self.folder().map(Path::to_path_buf).unwrap_or_else(places::home);
                self.window_for(&folder);
            }
            Act::TabsMenu => {
                self.keep_tab();
                let all = (0..self.tabs.len())
                    .map(|n| (Act::TabTo(n), format!("{}{}", if n == self.tab { "• " } else { "  " }, Self::name_of(&self.tabs[n].here))))
                    .collect();
                self.menu = Some((self.menu_at, all));
            }
            Act::Preferences => self.panel = Some(Panel::Preferences),
            Act::Shortcuts => (self.panel, self.panel_first) = (Some(Panel::Shortcuts), 0),
            Act::About => self.panel = Some(Panel::About),
            Act::ZoomIn => self.zoom_by(1),
            Act::ZoomOut => self.zoom_by(-1),
            Act::ZoomReset => self.zoom_by(2 - self.zoom as isize),
            Act::SortBy(sort, down) => {
                (self.sort, self.down) = (sort, down);
                self.arrange();
            }
            Act::Columns => self.column_menu(self.menu_at),
            Act::Unmount => {
                if let Some(device) = self.all_chosen().first().and_then(|e| e.device.clone()) {
                    self.beside(move || Found::Opened(places::udisks("unmount", &device)));
                }
            }
            Act::ForgetServer => {
                if let Some(address) = self.all_chosen().first().and_then(|e| e.device.as_deref()?.strip_prefix("connect:").map(String::from)) {
                    net::forget(&address);
                    self.read();
                }
            }
            Act::Server => self.writing = Some((Writing::Server, Field::new(""))),
            Act::ScriptsMenu => {
                let mut all: Vec<(Act, String)> = scripts().into_iter().enumerate().map(|(i, (name, _))| (Act::Script(i), name)).collect();
                all.push((Act::ScriptsFolder, "Open Scripts Folder".into()));
                self.menu = Some((self.menu_at, all));
            }
            Act::ScriptsFolder => {
                let share = std::env::var_os("XDG_DATA_HOME").map(PathBuf::from).unwrap_or_else(|| places::home().join(".local/share"));
                let folder = share.join("nautilus/scripts");
                let folder = if folder.is_dir() { folder } else { share.join("lemnis/scripts") };
                let _ = fs::create_dir_all(&folder);
                self.new_tab(Where::Folder(folder));
            }
            Act::Script(i) if some => {
                if let Some((_, program)) = scripts().into_iter().nth(i) {
                    let here = self.folder().map(Path::to_path_buf);
                    let with: Vec<OsString> = chosen.iter().map(|p| p.as_os_str().into()).collect();
                    self.start(&program.to_string_lossy(), &with, here.as_deref());
                }
            }
            Act::TabOut => {
                if let Where::Folder(folder) = self.here.clone() {
                    if self.tabs.len() > 1 {
                        self.close_tab(self.tab);
                        self.window_for(&folder);
                    }
                }
            }
            Act::Undo => self.undo_last(false),
            Act::Redo => self.undo_last(true),
            Act::MoveTo | Act::CopyTo if some => self.to_elsewhere(act == Act::MoveTo, chosen),
            Act::Link if some => {
                let Some(here) = self.folder().map(Path::to_path_buf) else { return };
                self.work(Task::Link(chosen, here));
            }
            Act::PasteLink if self.folder().is_some() => {
                self.paste_as = Some(PasteAs::Link);
                self.wants.push(Want::Paste);
            }
            Act::PasteInto if chosen.len() == 1 && chosen[0].is_dir() => {
                self.paste_as = Some(PasteAs::Into(chosen[0].clone()));
                self.wants.push(Want::Paste);
            }
            Act::Back(n) => {
                for _ in 0..n {
                    let Some(there) = self.before.pop() else { break };
                    self.after.push(std::mem::replace(&mut self.here, there));
                }
                let here = self.here.clone();
                self.show(here);
            }
            Act::Ahead(n) => {
                for _ in 0..n {
                    let Some(there) = self.after.pop() else { break };
                    self.before.push(std::mem::replace(&mut self.here, there));
                }
                let here = self.here.clone();
                self.show(here);
            }
            _ => {}
        }
    }

    /// Copied or moved; those of the same name there asked about first.
    fn transfer(&mut self, moves: bool, paths: Vec<PathBuf>, to: PathBuf) {
        let what: Vec<(PathBuf, Same)> = paths.into_iter().map(|p| (p, Same::Both)).collect();
        let queue: Vec<usize> = what.iter().enumerate().filter(|(_, (p, _))| {
            let there = p.file_name().map(|n| to.join(n));
            // Into the folder it is in already: nothing, or a copy beside it.
            there.is_some_and(|t| t != *p && t.symlink_metadata().is_ok())
        }).map(|(i, _)| i).collect();
        let conflict = Conflict { moves, to, what, queue, all: false };
        if conflict.queue.is_empty() {
            return self.go_on(conflict);
        }
        self.conflict = Some(conflict);
    }

    fn go_on(&mut self, conflict: Conflict) {
        let Conflict { moves, to, what, .. } = conflict;
        self.work(Task::Put { what, to, moves });
    }

    fn answer(&mut self, same: Same) {
        let Some(mut conflict) = self.conflict.take() else { return };
        let asked: Vec<usize> = if conflict.all { conflict.queue.drain(..).collect() } else { vec![conflict.queue.remove(0)] };
        for i in asked {
            let (path, answer) = &mut conflict.what[i];
            let there = path.file_name().map(|n| conflict.to.join(n)).unwrap_or_default();
            // Only folders are merged; files of all of them are kept both.
            *answer = if same == Same::Merge && !(path.is_dir() && there.is_dir()) { Same::Both } else { same };
        }
        if conflict.queue.is_empty() {
            self.go_on(conflict);
        } else {
            self.conflict = Some(conflict);
        }
    }

    fn undo_last(&mut self, redo: bool) {
        if self.work.is_some() {
            self.trouble = "The one before is not done yet".into();
            return;
        }
        let Some(steps) = (if redo { self.redo.pop() } else { self.undo.pop() }) else {
            self.trouble = if redo { "There is nothing to redo" } else { "There is nothing to undo" }.into();
            return;
        };
        self.work(Task::Undo(steps));
        self.undoing = Some(redo);
    }

    /// Asks where, with a window of its own, then moves or copies there.
    fn to_elsewhere(&mut self, moves: bool, paths: Vec<PathBuf>) {
        let own = std::env::current_exe().unwrap_or_else(|_| "lemnis-own".into());
        let here = self.folder().map_or_else(places::home, Path::to_path_buf);
        let (title, accept) = if moves { ("Move to", "Move here") } else { ("Copy to", "Copy here") };
        self.beside(move || {
            let out = Command::new(own).arg("choose").args(["--folder", "--title", title, "--accept", accept, "--in"]).arg(here)
                .stdin(Stdio::null()).stderr(Stdio::null()).output();
            let chosen = out.ok().and_then(|o| String::from_utf8_lossy(&o.stdout).lines().next().map(PathBuf::from));
            Found::Destination(moves, paths, chosen.filter(|p| p.is_dir()))
        });
    }

    /// A short question with a field, over the list.
    fn draw_asking(&mut self, page: &mut Page) {
        let label = match &self.writing {
            Some((Writing::NewFolder, _)) => "New Folder: Folder Name",
            Some((Writing::Rename(path), _)) if path.is_dir() => "Rename Folder: Folder Name",
            Some((Writing::Rename(_), _)) => "Rename File: File Name",
            Some((Writing::FolderFor(_), _)) => "New Folder with Selection: Folder Name",
            Some((Writing::Matching, _)) => "Select Items Matching: Pattern, example *.jpg",
            Some((Writing::Compress(_), _)) => "Compress Files and Folders: Archive Name",
            Some((Writing::Server, _)) => "Connect to Server: Server Address",
            Some((Writing::NetUser(_), _)) => "Connect to Server: User Name (empty for none)",
            Some((Writing::NetPassword(..), _)) => "Connect to Server: Password",
            Some((Writing::Password(Task::Extract { .. }), _)) => "Password",
            Some((Writing::Password(_), _)) => "Password",
            _ => return,
        };
        let compress = matches!(self.writing, Some((Writing::Compress(_), _)));
        let x = self.side() + 21;
        let width = 220.min(page.width - x - 20);
        let area = Area::new(x, self.top() + HEAD + 14, width, if compress { 60 } else { 40 });
        if compress {
            let kind = ARCHIVE_KINDS[self.archive_kind];
            let (locked, zip) = (self.archive_locked, self.archive_kind == 0);
            let y = area.y + 40;
            let draw = |page: &mut Page| {
                page.wide_button(kind, Area::new(area.x + 5, y, 50, 15), false, (ARCHIVE_KIND, 0));
                if zip {
                    let text = if locked { "[x] With a password" } else { "[ ] With a password" };
                    page.text(text, area.x + 62, y + 4, area.width - 68);
                    page.spot(Area::new(area.x + 60, y, area.width - 66, 15), (ARCHIVE_LOCK, 0));
                }
            };
            let Some((_, field)) = &mut self.writing else { return };
            let (ground, edge) = (page.theme.surface, page.shade(0.5));
            page.cover(area);
            page.fill(area, edge);
            page.fill(Area::new(area.x + 1, area.y + 1, area.width - 2, area.height - 2), ground);
            page.dim(label, area.x + 6, area.y + 6, area.width - 12);
            field.draw(page, Area::new(area.x + 5, area.y + 18, area.width - 10, 17), true, "", (FIELD, 1));
            draw(page);
            return;
        }
        let Some((_, field)) = &mut self.writing else { return };
        let (ground, edge) = (page.theme.surface, page.shade(0.5));
        page.cover(area);
        page.fill(area, edge);
        page.fill(Area::new(area.x + 1, area.y + 1, area.width - 2, area.height - 2), ground);
        page.dim(label, area.x + 6, area.y + 6, area.width - 12);
        field.draw(page, Area::new(area.x + 5, area.y + 18, area.width - 10, 17), true, "", (FIELD, 1));
    }

    /// Where one of those shown is on the page, if it is seen.
    fn entry_area(&self, index: usize) -> Option<Area> {
        let n = index.checked_sub(self.first).filter(|n| *n < self.rows)?;
        let x = self.side() + 1;
        Some(match self.view {
            View::List => Area::new(x, self.top() + HEAD + n as i32 * self.pitch(), self.page_width - x - 5, self.row_h),
            View::Grid => {
                let (w, h) = self.cell();
                Area::new(x + 6 + (n % self.across) as i32 * w, self.top() + 4 + (n / self.across) as i32 * h, w - 4, h - 4)
            }
        })
    }

    /// Those in the box are chosen.
    fn band_choose(&mut self) {
        let Some(((ax, ay), (bx, by))) = self.band else { return };
        let (left, right, top, bottom) = (ax.min(bx), ax.max(bx), ay.min(by), ay.max(by));
        let mut chosen = self.band_kept.clone();
        for index in self.first..(self.first + self.rows).min(self.shown.len()) {
            let Some(area) = self.entry_area(index) else { continue };
            let (l, t) = (area.x as f64, area.y as f64);
            let (r, b) = (l + area.width as f64, t + area.height as f64);
            // In the list, the names are what is there.
            let r = if self.view == View::List { l + 22.0 + font::width(&self.all[self.shown[index]].name) as f64 } else { r };
            if l < right && r > left && t < bottom && b > top {
                chosen.insert(self.all[self.shown[index]].path.clone());
            }
        }
        self.chosen = chosen;
    }

    fn draw_conflict(&mut self, page: &mut Page) {
        let Some(conflict) = &self.conflict else { return };
        let Some(&first) = conflict.queue.first() else { return };
        let path = &conflict.what[first].0;
        let there = path.file_name().map(|n| conflict.to.join(n)).unwrap_or_default();
        let folders = path.is_dir() && there.is_dir();
        let x = self.side() + 8;
        let width = page.width - x - 8;
        let area = Area::new(x, page.height - self.foot() - 62, width, 58);
        page.spot(Area::new(0, 0, page.width, page.height), (ELSEWHERE, 0));
        page.popup(area);
        let name = path.file_name().unwrap_or_default().to_string_lossy();
        let there_in = path.parent().and_then(|_| conflict.to.file_name()).map_or_else(|| "/".into(), |n| n.to_string_lossy().into_owned());
        let (what, same) = if folders { ("folder", "A folder with the same name") } else { ("file", "Another file with the same name") };
        let title = if folders { format!("Merge folder “{name}”?") } else { format!("Replace file “{name}”?") };
        page.text(&title, area.x + 8, area.y + 7, area.width - 16);
        page.dim(&format!("{same} already exists in “{there_in}”."), area.x + 8, area.y + 21, area.width - 16);
        let _ = what;
        let mut at = area.x + 8;
        let mut buttons = vec![("Replace", Same::Replace), ("Skip", Same::Skip), ("Rename", Same::Both)];
        if folders {
            buttons.insert(0, ("Merge", Same::Merge));
        }
        for (word, same) in &buttons {
            let wide = font::width(word) + 14;
            page.wide_button(word, Area::new(at, area.y + 37, wide, 16), *same == Same::Both, (SAME, *same as usize));
            at += wide + 4;
        }
        let left = conflict.queue.len();
        if left > 1 {
            let mark = if conflict.all { "[x]" } else { "[ ]" };
            let text = format!("{mark} Apply this action to all files and folders");
            let box_area = Area::new(at + 6, area.y + 37, font::width(&text) + 4, 16);
            page.sheet.write(&text, box_area.x + 2, box_area.y + 5, area.x + area.width - box_area.x - 4, false, page.theme.text);
            page.spot(box_area, (SAME_ALL, 0));
        }
    }

    fn properties(&mut self, paths: Vec<PathBuf>) {
        self.props_count += 1;
        let id = self.props_count;
        self.props = Some(Props { paths: paths.clone(), count: (0, 0, false), id });
        let (tell, wake) = (self.tell.clone(), self.wake.clone());
        std::thread::spawn(move || {
            let (mut bytes, mut many) = (0, 0);
            let mut last = Instant::now();
            let mut folders: Vec<PathBuf> = Vec::new();
            for path in &paths {
                let Ok(meta) = path.symlink_metadata() else { continue };
                if meta.is_dir() {
                    folders.push(path.clone());
                } else {
                    bytes += meta.len();
                }
            }
            while let Some(folder) = folders.pop() {
                for entry in fs::read_dir(&folder).into_iter().flatten().flatten() {
                    let Ok(meta) = entry.metadata() else { continue };
                    many += 1;
                    if meta.is_dir() {
                        folders.push(entry.path());
                    } else {
                        bytes += meta.len();
                    }
                }
                if last.elapsed() > Duration::from_millis(200) {
                    last = Instant::now();
                    if tell.send(Found::Counted(id, bytes, many, false)).is_err() {
                        return;
                    }
                    wake.wake();
                }
            }
            let _ = tell.send(Found::Counted(id, bytes, many, true));
            wake.wake();
        });
    }

    /// Who may do what, of three: the owner, the group, the others.
    fn permit(&mut self, who: usize) {
        let Some(props) = &self.props else { return };
        let Some(path) = props.paths.first().cloned() else { return };
        let Ok(meta) = path.metadata() else { return };
        let shift = 6 - 3 * who as u32;
        let mode = meta.permissions().mode();
        let now = (mode >> shift) & 7;
        // Folders: none, see what is in, open what is in, change what is in.
        let ways: &[u32] = if meta.is_dir() { &[0, 4, 5, 7] } else { &[0, 4, 6] };
        let plain = if meta.is_dir() { now } else { now & 6 };
        let at = ways.iter().position(|w| *w == plain).map_or(0, |i| (i + 1) % ways.len());
        let runs = if meta.is_dir() { 0 } else { now & 1 };
        let new = (mode & !(7 << shift)) | ((ways[at] | runs) << shift);
        if let Err(e) = fs::set_permissions(&path, fs::Permissions::from_mode(new & 0o7777)) {
            self.trouble = format!("It cannot be changed: {}", work::plain(&e));
        }
    }

    fn toggle_runs(&mut self) {
        let Some(path) = self.props.as_ref().and_then(|p| p.paths.first().cloned()) else { return };
        let Ok(meta) = path.metadata() else { return };
        let mode = meta.permissions().mode();
        // Who may read it may run it.
        let new = if mode & 0o111 != 0 { mode & !0o111 } else { mode | (mode & 0o444) >> 2 };
        if let Err(e) = fs::set_permissions(&path, fs::Permissions::from_mode(new & 0o7777)) {
            self.trouble = format!("It cannot be changed: {}", work::plain(&e));
        }
    }

    /// The apps the picker shows, by what was written.
    fn picked(&self) -> Vec<usize> {
        let Some(picker) = &self.picker else { return Vec::new() };
        let mut all = lemnis_apps::search(&self.apps, &picker.search.text);
        if picker.search.text.trim().is_empty() {
            all.sort_by_key(|i| self.apps[*i].entry.name.to_lowercase());
        }
        all.retain(|i| !self.apps[*i].entry.terminal || !self.apps[*i].entry.kinds.is_empty());
        all
    }

    fn pick(&mut self, app: usize) {
        let Some(picker) = self.picker.take() else { return };
        let Some(entry) = self.apps.get(app).map(|a| a.entry.clone()) else { return };
        if picker.always {
            if let Some(first) = picker.files.first() {
                let kinds = lemnis_apps::kinds(first, &self.app_places);
                let kinds: Vec<&str> = kinds.iter().take(1).map(String::as_str).collect();
                if let Err(e) = lemnis_apps::choose(&self.app_places, &entry.id, &kinds) {
                    self.trouble = format!("It could not be kept: {}", work::plain(&e));
                }
            }
        }
        if self.props.is_none() {
            self.open_in(Some(&entry.id), &picker.files);
        }
    }

    fn draw_props(&mut self, page: &mut Page) {
        let Some(props) = &self.props else { return };
        let x = self.side() + 12;
        let width = (page.width - x - 12).min(330);
        let area = Area::new(x + (page.width - x - 12 - width) / 2, self.top() + 6, width, 0);
        let one = props.paths.len() == 1;
        let path = props.paths[0].clone();
        let meta = path.symlink_metadata().ok();
        let target = path.metadata().ok().or(meta.clone());
        let mut rows: Vec<(String, String)> = Vec::new();
        let name = if one { path.file_name().map_or_else(|| path.to_string_lossy().into_owned(), |n| n.to_string_lossy().into_owned()) }
            else { things(props.paths.len()) };
        let folder = target.as_ref().is_some_and(|m| m.is_dir());
        if one {
            let kind = {
                let (words, mime) = crate::mimes::told(&path, folder);
                if folder { words } else { format!("{words} ({mime})") }
            };
            let kind = if meta.as_ref().is_some_and(|m| m.is_symlink()) {
                format!("Link to {}", fs::read_link(&path).map(|p| p.display().to_string()).unwrap_or_default())
            } else { kind };
            rows.push(("Type".into(), kind));
        }
        let (bytes, many, done) = props.count;
        let more = if done { "" } else { "…" };
        if folder || !one {
            rows.push(("Contents".into(), format!("{}, totalling {}{more}", things(many as usize), sized(bytes))));
        } else {
            rows.push(("Size".into(), sized(target.as_ref().map_or(0, |m| m.len()))));
        }
        rows.push(("Parent Folder".into(), path.parent().map(places::shown).unwrap_or_default()));
        if let Some(free) = free_space(path.parent().unwrap_or(&path)) {
            rows.push(("Free Space".into(), format!("{} of {}", sized(free.0), sized(free.1))));
        }
        if one {
            if let Some(m) = &target {
                rows.push(("Modified".into(), time_of(m.mtime())));
                rows.push(("Accessed".into(), time_of(m.atime())));
                if let Ok(made) = m.created() {
                    let made = made.duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs() as i64);
                    rows.push(("Created".into(), time_of(made)));
                }
                if crate::pictures::is_one(&path) {
                    if let Ok((w, h)) = image::image_dimensions(&path) {
                        rows.push(("Image Size".into(), format!("{w} × {h} pixels")));
                    }
                } else if !folder {
                    if self.media.as_ref().is_none_or(|(p, _)| *p != path) {
                        self.media = Some((path.clone(), media_of(&path)));
                    }
                    rows.extend(self.media.iter().flat_map(|(_, r)| r.iter().cloned()));
                }
            }
        }
        let permissions = one && target.is_some();
        let opens = one && !folder;
        let height = 30 + rows.len() as i32 * 13 + if permissions { 18 + 3 * 17 + 17 } else { 0 } + if opens { 22 } else { 0 } + 24;
        let area = Area { height, ..area };
        page.spot(Area::new(0, 0, page.width, page.height), (ELSEWHERE, 0));
        page.popup(area);
        page.spot(Area::new(area.x, area.y, area.width, area.height), (PANEL_CLOSE, 1));
        page.written(&name, area.x + 10, area.y + 9, area.width - 20, page.theme.text);
        let label = 70;
        let mut y = area.y + 26;
        for (what, value) in &rows {
            page.dim(what, area.x + 10, y, label - 4);
            page.text(value, area.x + 10 + label, y, area.width - label - 20);
            y += 13;
        }
        if permissions {
            let m = target.as_ref().expect("there");
            let mode = m.permissions().mode();
            y += 6;
            let (owner, group) = (user_name(m.uid()), group_name(m.gid()));
            for (i, who) in [format!("Owner {owner}"), format!("Group {group}"), "Others".into()].iter().enumerate() {
                let bits = (mode >> (6 - 3 * i)) & 7;
                let says = match (folder, bits) {
                    (true, 0..=3) => "None",
                    (true, 4) => "List Files Only",
                    (true, 5 | 6) => "Access Files",
                    (true, _) => "Create and Delete Files",
                    (false, b) if b & 6 == 6 => "Read and Write",
                    (false, b) if b & 4 == 4 => "Read-Only",
                    _ => "None",
                };
                page.dim(who, area.x + 10, y + 4, label + 40);
                let wide = font::width(says) + 14;
                page.wide_button(says, Area::new(area.x + area.width - wide - 10, y, wide, 15), false, (PERMISSION, i));
                y += 17;
            }
            if folder {
                page.dim("Enclosed Files", area.x + 10, y + 4, label + 40);
                let says = "The same";
                let wide = font::width(says) + 14;
                page.wide_button(says, Area::new(area.x + area.width - wide - 10, y, wide, 15), false, (PERMIT_INSIDE, 0));
                y += 17;
            }
            if !folder {
                let runs = mode & 0o111 != 0;
                page.dim("Execute", area.x + 10, y + 4, label + 40);
                let says = if runs { "Yes" } else { "No" };
                page.wide_button(says, Area::new(area.x + area.width - 40, y, 30, 15), runs, (RUNS, 0));
                y += 17;
            }
        }
        if opens {
            y += 5;
            let kinds = lemnis_apps::kinds(&path, &self.app_places);
            let opener = lemnis_apps::openers(&self.apps, &self.app_places, &kinds).first().map(|i| self.apps[*i].entry.name.clone());
            page.dim("Open With", area.x + 10, y + 4, label);
            page.text(&opener.unwrap_or_else(|| "nothing yet".into()), area.x + 10 + label, y + 4, area.width - label - 80);
            page.wide_button("Change", Area::new(area.x + area.width - 60, y, 50, 15), false, (OPENS, 0));
        }
        page.wide_button("Close", Area::new(area.x + area.width - 56, area.y + area.height - 21, 46, 15), true, (PANEL_CLOSE, 0));
    }

    fn rename_many(&mut self) {
        let Some(renaming) = self.renaming.take() else { return };
        let pairs: Vec<(PathBuf, PathBuf)> = renaming.paths.iter().zip(renaming.names()).filter_map(|(path, name)| {
            let wrong = name.is_empty() || name == "." || name == ".." || name.contains('/');
            if wrong {
                return None;
            }
            Some((path.clone(), path.parent()?.join(name)))
        }).collect();
        self.awaited = pairs.iter().map(|(_, to)| to.clone()).collect();
        self.work(Task::Rename(pairs));
    }

    fn draw_renaming(&mut self, page: &mut Page) {
        let Some(renaming) = &self.renaming else { return };
        let names = renaming.names();
        let x = self.side() + 12;
        let width = (page.width - x - 12).min(330);
        let shown = names.len().min(6) as i32;
        let height = 92 + shown * 12 + if renaming.numbered { 0 } else { 22 };
        let area = Area::new(x + (page.width - x - 12 - width) / 2, self.top() + 6, width, height);
        page.spot(Area::new(0, 0, page.width, page.height), (ELSEWHERE, 0));
        page.popup(area);
        page.spot(area, (PANEL_CLOSE, 1));
        page.text(&format!("Rename {}", things(renaming.paths.len())), area.x + 10, area.y + 8, area.width - 20);
        let mut at = area.x + 10;
        for (i, word) in ["Numbered", "Words put for others"].iter().enumerate() {
            let wide = font::width(word) + 14;
            page.wide_button(word, Area::new(at, area.y + 20, wide, 15), (i == 0) == renaming.numbered, (RENAMING, i));
            at += wide + 4;
        }
        let mut y = area.y + 40;
        let numbered = renaming.numbered;
        let at_field = renaming.at;
        let Some(renaming) = &mut self.renaming else { return };
        if numbered {
            renaming.pattern.draw(page, Area::new(area.x + 8, y, area.width - 16, 18), true, "", (RENAMING_FIELD, 0));
            y += 22;
            page.dim("{name} is the name it had, {1} or {001} the number", area.x + 10, y, area.width - 20);
        } else {
            page.dim("Look for", area.x + 10, y + 6, 60);
            renaming.find.draw(page, Area::new(area.x + 70, y, area.width - 78, 18), at_field == 0, "", (RENAMING_FIELD, 0));
            y += 22;
            page.dim("Put", area.x + 10, y + 6, 60);
            renaming.put.draw(page, Area::new(area.x + 70, y, area.width - 78, 18), at_field == 1, "", (RENAMING_FIELD, 1));
        }
        y += 16;
        for (path, name) in renaming.paths.iter().zip(&names).take(shown as usize) {
            let was = path.file_name().unwrap_or_default().to_string_lossy();
            let half = (area.width - 40) / 2;
            page.dim(&was, area.x + 10, y, half);
            page.dim("→", area.x + 14 + half, y, 10);
            page.text(name, area.x + 28 + half, y, half);
            y += 12;
        }
        page.wide_button("Rename", Area::new(area.x + area.width - 64, area.y + area.height - 21, 54, 15), true, (RENAMING, 2));
        page.wide_button("Cancel", Area::new(area.x + area.width - 124, area.y + area.height - 21, 54, 15), false, (RENAMING, 3));
    }

    fn draw_picker(&mut self, page: &mut Page) {
        if self.picker.is_none() {
            return;
        }
        let picked = self.picked();
        let x = self.side() + 12;
        let width = (page.width - x - 12).min(260);
        let height = (page.height - self.top() - 16).min(260);
        let area = Area::new(x + (page.width - x - 12 - width) / 2, self.top() + 6, width, height);
        page.spot(Area::new(0, 0, page.width, page.height), (ELSEWHERE, 0));
        page.popup(area);
        page.spot(area, (PANEL_CLOSE, 1));
        let Some(picker) = &mut self.picker else { return };
        page.written("Open With", area.x + 10, area.y + 8, area.width - 20, page.theme.text);
        picker.search.draw(page, Area::new(area.x + 8, area.y + 20, area.width - 16, 18), true, "Search by type, name, or description", (PICK_FIELD, 0));
        let list_top = area.y + 42;
        let rows = ((area.height - 42 - 26) / 17).max(1) as usize;
        // What opens this kind first, with the others after.
        let kinds = picker.files.first().map(|f| lemnis_apps::kinds(f, &self.app_places)).unwrap_or_default();
        let mut lines: Vec<Result<usize, &str>> = Vec::new();
        if picker.search.text.trim().is_empty() {
            let recommended: Vec<usize> = lemnis_apps::openers(&self.apps, &self.app_places, &kinds).into_iter().filter(|i| picked.contains(i)).collect();
            if !recommended.is_empty() {
                lines.push(Err("Recommended Apps"));
                lines.extend(recommended.iter().map(|i| Ok(*i)));
                lines.push(Err("Other Apps"));
            }
            lines.extend(picked.iter().filter(|i| !recommended.contains(i)).map(|i| Ok(*i)));
        } else {
            lines.extend(picked.iter().map(|i| Ok(*i)));
        }
        picker.first = picker.first.min(lines.len().saturating_sub(rows));
        for (n, line) in lines.iter().skip(picker.first).take(rows).enumerate() {
            let row = Area::new(area.x + 4, list_top + n as i32 * 17, area.width - 8, 17);
            match line {
                Ok(app) => {
                    page.row(row, n == 0 && !picker.search.text.is_empty(), (PICK, *app));
                    page.text(&self.apps[*app].entry.name, row.x + 6, row.y + 5, row.width - 12);
                }
                Err(head) => page.sheet.write(head, row.x + 6, row.y + 5, row.width - 12, false, page.theme.accent),
            }
        }
        let kind = kinds.first().cloned().unwrap_or_default();
        let mark = if picker.always { "[x]" } else { "[ ]" };
        let text = format!("{mark} Always use for {kind}");
        let foot = Area::new(area.x + 8, area.y + area.height - 20, area.width - 16, 15);
        page.text(&text, foot.x, foot.y + 4, foot.width);
        page.spot(foot, (PICK_ALWAYS, 0));
    }

    fn window_for(&mut self, folder: &Path) {
        let own = std::env::current_exe().unwrap_or_else(|_| "lemnis-own".into());
        self.start(&own.to_string_lossy(), &["files".into(), folder.as_os_str().into()], None);
    }

    /// The field keys go to, if any.
    fn field(&mut self) -> Option<&mut Field> {
        if let Some(picker) = &mut self.picker {
            return Some(&mut picker.search);
        }
        if let Some(renaming) = &mut self.renaming {
            return Some(match (renaming.numbered, renaming.at) {
                (true, _) => &mut renaming.pattern,
                (false, 0) => &mut renaming.find,
                _ => &mut renaming.put,
            });
        }
        match &mut self.writing {
            Some((_, field)) => Some(field),
            None if self.searching => Some(&mut self.search),
            None => self.choosing.as_mut().filter(|c| c.save).map(|c| &mut c.name),
        }
    }

    fn field_done(&mut self, done: field::Done) {
        match done {
            field::Done::Copy(text) => {
                let text = text.into_bytes();
                self.wants.push(Want::Copy(window::TEXT.iter().map(|k| (*k, text.clone())).collect()));
                if self.writing.is_none() {
                    self.arrange();
                }
            }
            field::Done::Paste => self.wants.push(Want::Paste),
            _ if self.writing.is_none() => self.arrange(),
            _ => {}
        }
    }

    fn here_folder(&self) -> Option<PathBuf> {
        self.folder().map(Path::to_path_buf)
    }

    /// The address, to write another; all of it chosen.
    fn write_address(&mut self) {
        let here = self.folder().map_or_else(String::new, |h| h.to_string_lossy().into_owned());
        self.writing = Some((Writing::Path, Field::new(&here)));
    }

    fn field_menu(&mut self, at: (i32, i32), address: bool) {
        self.menu_at = at;
        let mut all: Vec<(Act, String)> = Vec::new();
        if self.field().is_some() {
            all.extend([(Act::FieldCut, "Cut"), (Act::FieldCopy, "Copy"), (Act::FieldPaste, "Paste"), (Act::FieldAll, "Select All")]
                .map(|(a, n)| (a, n.to_string())));
        } else if address {
            all.push((Act::WriteAddress, "Enter Location".into()));
        }
        if address {
            all.push((Act::CopyAddress, "Copy Location".into()));
        }
        self.menu = Some((at, all));
    }

    fn written(&mut self) {
        let Some((what, field)) = self.writing.take() else { return };
        let text = field.text.clone();
        if let Writing::Compress(what) = &what {
            let name = text.trim();
            let Some(here) = self.folder().map(Path::to_path_buf) else { return };
            if name.is_empty() || name.contains('/') {
                self.trouble = "That cannot be a name".into();
                self.writing = Some((Writing::Compress(what.clone()), field));
                return;
            }
            let to = here.join(format!("{name}{}", ARCHIVE_KINDS[self.archive_kind]));
            let task = Task::Compress { what: what.clone(), to, password: None };
            if self.archive_locked && self.archive_kind == 0 {
                self.writing = Some((Writing::Password(task), Field::secret()));
            } else {
                self.work(task);
            }
            return;
        }
        if let Writing::Server = what {
            return self.connect_to(&text);
        }
        if let Writing::NetUser(address) = what {
            self.writing = Some((Writing::NetPassword(address, text.trim().to_string()), Field::secret()));
            return;
        }
        if let Writing::NetPassword(address, user) = what {
            let Ok(address) = net::parse(&address) else { return };
            self.trouble = format!("Connecting to {}…", address.host);
            self.beside(move || Found::Connected(net::connect(&address, &user, &text)));
            return;
        }
        if let Writing::Password(task) = what {
            let password = Some(text).filter(|t| !t.is_empty());
            let task = match task {
                Task::Compress { what, to, .. } => Task::Compress { what, to, password },
                Task::Extract { archive, to, .. } => Task::Extract { archive, to, password },
                task => task,
            };
            self.work(task);
            return;
        }
        if let Writing::FolderFor(what) = &what {
            let Some(here) = self.folder().map(Path::to_path_buf) else { return };
            let name = text.trim();
            let path = here.join(name);
            let wrong = name.is_empty() || name == "." || name == ".." || name.contains('/');
            match if wrong { Err(std::io::Error::other("that cannot be a name")) } else { fs::create_dir(&path) } {
                Ok(()) => {
                    self.undo.push(vec![Step::Made(path.clone())]);
                    self.redo.clear();
                    self.awaited = vec![path.clone()];
                    self.transfer(true, what.clone(), path);
                }
                Err(e) => {
                    self.trouble = format!("“{name}”: {}", work::plain(&e));
                    self.writing = Some((Writing::FolderFor(what.clone()), field));
                }
            }
            return;
        }
        if let Writing::Matching = what {
            let pattern = text.trim().to_lowercase();
            self.chosen = self.shown.iter().map(|i| &self.all[*i]).filter(|e| glob(&pattern, &e.name.to_lowercase()))
                .map(|e| e.path.clone()).collect();
            if let Some(first) = self.shown.iter().position(|i| self.chosen.contains(&self.all[*i].path)) {
                (self.at, self.from) = (first, first);
                self.first = follow(self.first, first, self.rows);
            }
            return;
        }
        if let Writing::Bookmark(i) = what {
            let mut all = places::bookmarks();
            if let Some(kept) = all.get_mut(i) {
                kept.1 = text.trim().to_string();
            }
            return self.keep_bookmarks(&all);
        }
        let folder = match (&what, self.folder()) {
            (_, Some(folder)) => folder.to_path_buf(),
            (Writing::Rename(from), None) => from.parent().map_or_else(places::home, Path::to_path_buf),
            (Writing::Path, None) => places::home(),
            _ => return,
        };
        let wrong = text.is_empty() || text == "." || text == ".." || text.contains('/');
        let made = match &what {
            Writing::Path if text.contains("://") && !text.starts_with("file://") => return self.connect_to(&text),
            Writing::Path => {
                let path = match text.strip_prefix('~') {
                    Some(rest) => places::home().join(rest.trim_start_matches('/')),
                    None => folder.join(text.trim()),
                };
                let path = plain_path(&path);
                if path.is_dir() {
                    self.go(Where::Folder(path));
                } else if path.is_file() {
                    // As GNOME's: the folder, with the file chosen.
                    if let Some(up) = path.parent() {
                        self.go(Where::Folder(up.to_path_buf()));
                        self.awaited = vec![path.clone()];
                    }
                } else {
                    self.trouble = format!("There is no folder {text}");
                    self.writing = Some((what, field));
                }
                return;
            }
            _ if wrong => {
                self.trouble = "That cannot be a name".into();
                return;
            }
            Writing::NewFolder => {
                let path = folder.join(&text);
                fs::create_dir(&path).map(|_| path)
            }
            Writing::Bookmark(_) | Writing::Matching | Writing::Compress(_) | Writing::Password(_) | Writing::FolderFor(_)
            | Writing::Server | Writing::NetUser(_) | Writing::NetPassword(..) => return,
            Writing::Rename(from) => {
                let to = from.parent().unwrap_or(&folder).join(&text);
                if to == *from { Ok(to) } else { work::rename(from, &to).map(|_| to) }
            }
        };
        match made {
            Ok(path) => {
                self.search = Field::default();
                self.undo.push(vec![match &what {
                    Writing::Rename(from) => Step::Moved(from.clone(), path.clone()),
                    _ => Step::Made(path.clone()),
                }]);
                self.redo.clear();
                if let Writing::Rename(from) = &what {
                    if self.starred.remove(from) {
                        self.starred.insert(path.clone());
                        let list: Vec<PathBuf> = self.starred.iter().cloned().collect();
                        let _ = places::keep_starred(&list);
                    }
                }
                self.awaited = vec![path];
                self.read();
            }
            Err(e) => {
                self.trouble = format!("“{text}”: {}", work::plain(&e));
                self.writing = Some((what, field));
            }
        }
    }

    fn choose(&mut self, row: usize, held: Held) {
        let Some(path) = self.entry(row).map(|e| e.path.clone()) else { return };
        if held.shift {
            let (a, b) = (self.from.min(row), self.from.max(row));
            if !held.ctrl {
                self.chosen.clear();
            }
            let more: Vec<PathBuf> = (a..=b).filter_map(|r| self.entry(r)).map(|e| e.path.clone()).collect();
            self.chosen.extend(more);
        } else if held.ctrl {
            if !self.chosen.remove(&path) {
                self.chosen.insert(path);
            }
            self.from = row;
        } else {
            self.chosen = HashSet::from([path]);
            self.from = row;
        }
        self.at = row;
        // Saving: the name of a file chosen is the name to save with.
        let file = self.entry(row).filter(|e| !e.folder).map(|e| e.name.clone());
        if let (Some(c), Some(name)) = (self.choosing.as_mut().filter(|c| c.save), file) {
            c.name = Field::new(&name);
            c.replace = None;
        }
    }

    fn step(&mut self, to: isize, held: Held) {
        if self.shown.is_empty() {
            return;
        }
        let last = self.shown.len() as isize - 1;
        // The first press only says where one is.
        let to = if self.chosen.is_empty() && !held.shift { self.at as isize } else { to }.clamp(0, last) as usize;
        self.choose(to, Held { ctrl: false, ..held });
        self.first = follow(self.first, to, self.rows);
    }

    fn open_menu(&mut self, at: (i32, i32), on_entry: bool) {
        let trash = self.here == Where::Trash;
        let one = self.chosen.len() == 1;
        self.menu_at = at;
        let mut all: Vec<(Act, &str)> = Vec::new();
        match (trash, on_entry) {
            (true, true) => all.extend([(Act::Restore, "Restore From Trash"), (Act::Erase, "Delete Permanently…")]),
            (true, false) => all.push((Act::EmptyTrash, "Empty Trash…")),
            (false, true) if self.here == Where::Other => {
                let device = self.all_chosen().first().and_then(|e| e.device.clone().map(|d| (d, e.path.as_os_str().is_empty())));
                let server = device.as_ref().is_some_and(|d| d.0.starts_with("connect:"));
                all.push((Act::Open, if server { "Connect" } else if device.as_ref().is_some_and(|d| d.1) { "Mount" } else { "Open" }));
                if server {
                    all.push((Act::ForgetServer, "Remove"));
                }
                all.extend([(Act::NewTab, "Open in New Tab"), (Act::NewWindow, "Open in New Window")]);
                if device.as_ref().is_some_and(|d| !d.1) {
                    all.push((Act::Unmount, "Unmount"));
                }
            }
            (false, false) if self.here == Where::Other => all.push((Act::All, "Select All")),
            (false, true) => {
                let folders = self.all_chosen().iter().all(|e| e.folder);
                let first = self.all_chosen().first().map(|e| e.path.clone());
                all.extend([(Act::Open, "Open")].into_iter().filter(|_| one));
                if folders {
                    all.extend([(Act::NewTab, "Open in New Tab"), (Act::NewWindow, "Open in New Window")]);
                } else {
                    all.push((Act::OpenWith, "Open With…"));
                }
                if one && self.here.gathered() || one && !self.search.text.is_empty() {
                    all.push((Act::Location, "Open Item Location"));
                }
                let runs = one && self.all_chosen().first().is_some_and(|e| {
                    !e.folder && e.path.metadata().is_ok_and(|m| m.permissions().mode() & 0o111 != 0)
                });
                if runs {
                    all.push((Act::Run, "Run as a Program"));
                }
                if one && first.as_deref().is_some_and(work::is_archive) {
                    all.extend([(Act::ExtractHere, "Extract"), (Act::ExtractTo, "Extract to…")]);
                }
                if self.folder().is_some() && !scripts().is_empty() {
                    all.push((Act::ScriptsMenu, "Scripts"));
                }
                all.extend([(Act::Cut, "Cut"), (Act::Copy, "Copy")]);
                if one && folders {
                    all.push((Act::PasteInto, "Paste Into Folder"));
                }
                all.extend([(Act::MoveTo, "Move to…"), (Act::CopyTo, "Copy to…")]);
                all.push((Act::Rename, "Rename…"));
                if self.folder().is_some() {
                    all.extend([(Act::Link, "Create Link"), (Act::Compress, "Compress…")]);
                    all.push((Act::FolderFor, "New Folder with Selection"));
                }
                if one && first.as_deref().is_some_and(crate::pictures::is_one) {
                    all.push((Act::Background, "Set as Background…"));
                }
                let starred = self.chosen.iter().all(|p| self.starred.contains(p));
                all.push((Act::Star, if starred { "Unstar" } else { "Star" }));
                if self.here == Where::Recent {
                    all.push((Act::Forget, "Remove From Recent"));
                }
                all.push((Act::Trash, "Move to Trash"));
                all.push((Act::Properties, "Properties"));
                self.menu = Some((at, all.into_iter().map(|(act, name)| (act, name.into())).collect()));
                return;
            }
            (false, false) if self.here.gathered() => all.extend([(Act::All, "Select All")]),
            (false, false) => all.extend([
                (Act::NewFolder, "New Folder…"), (Act::NewDocument, "New Document"),
                (Act::Paste, "Paste"), (Act::PasteLink, "Paste as Link"), (Act::All, "Select All"),
                (Act::Terminal, "Open in Console"), (Act::Properties, "Properties"),
            ]),
        }
        self.menu = Some((at, all.into_iter().map(|(act, name)| (act, name.into())).collect()));
    }

    fn place_menu(&mut self, at: (i32, i32), i: usize) {
        self.place_at = i;
        self.menu_at = at;
        let Some(place) = self.places.get(i) else { return };
        let mut all: Vec<(Act, &str)> = Vec::new();
        if !matches!(place.goal, Goal::Closed(_)) {
            all.push((Act::PlaceTab, "Open in New Tab"));
        }
        if matches!(place.goal, Goal::Folder(_)) {
            all.push((Act::PlaceWindow, "Open in New Window"));
        }
        if place.kept.is_some() {
            all.extend([(Act::PlaceRename, "Rename…"), (Act::PlaceUp, "Move up"), (Act::PlaceDown, "Move down"), (Act::PlaceRemove, "Remove")]);
        }
        self.menu = Some((at, all.into_iter().map(|(a, n)| (a, n.to_string())).collect()));
    }

    /// Of those shown, the one at a place on the page.
    fn index_at(&self, at: (i32, i32)) -> Option<usize> {
        let (x, y) = at;
        let index = match self.view {
            View::List => {
                let row = (y - self.top() - HEAD).div_euclid(self.pitch());
                (row >= 0 && (row as usize) < self.rows).then(|| self.first + row as usize)?
            }
            View::Grid => {
                let (w, h) = self.cell();
                let (column, row) = ((x - self.side() - 7).div_euclid(w), (y - self.top() - 4).div_euclid(h));
                let ok = column >= 0 && (column as usize) < self.across && row >= 0 && (row as usize) < self.rows / self.across;
                ok.then(|| self.first + row as usize * self.across + column as usize)?
            }
        };
        (index < self.shown.len()).then_some(index)
    }

    /// The folder under a place on the page, for what is let go there.
    fn folder_at(&self, at: (i32, i32)) -> Option<PathBuf> {
        let (x, y) = at;
        if x < self.side() {
            return self.place_areas().find(|(area, _)| area.has(at)).and_then(|(_, i)| match &self.places[i].goal {
                Goal::Folder(path) => Some(path.clone()),
                _ => None,
            });
        }
        let _ = y;
        let under = self.index_at(at).and_then(|i| self.entry(i)).filter(|e| e.folder).map(|e| e.path.clone());
        under.or_else(|| self.folder().map(Path::to_path_buf))
    }

    fn place_areas(&self) -> impl Iterator<Item = (Area, usize)> + '_ {
        let mut y = 4;
        self.places.iter().enumerate().map(move |(i, place)| {
            y += if place.first { 8 } else { 0 };
            y += 17;
            (Area::new(0, y - 17, self.side_w, 17), i)
        })
    }

    // ---- how it looks ---------------------------------------------------

    /// What an empty place says, as GNOME Files says it.
    fn empty_text(&self) -> &'static str {
        match (&self.here, self.search.text.is_empty() && !self.searching) {
            (_, false) => "No Results Found",
            (Where::Recent, _) => "No Recent Files",
            (Where::Starred, _) => "No Starred Files",
            (Where::Trash, _) => "Trash is Empty",
            _ => "Folder is Empty",
        }
    }

    fn draw_side(&mut self, page: &mut Page) {
        if !self.side_shown {
            return;
        }
        let side_w = self.side_w;
        let side = page.theme.tone(Tone::SideBack);
        page.fill(Area::new(0, 0, side_w, page.height), side);
        let line = page.shade(0.2);
        page.fill(Area::new(side_w, 0, 1, page.height), line);
        let areas: Vec<(Area, usize)> = self.place_areas().collect();
        for (area, i) in areas {
            let place = self.places[i].clone();
            if place.first {
                page.fill(Area::new(8, area.y - 5, side_w - 16, 1), line);
            }
            let here = match (&place.goal, &self.here) {
                (Goal::Folder(a), Where::Folder(b)) => a == b,
                (Goal::Trash, Where::Trash) | (Goal::Other, Where::Other) | (Goal::Recent, Where::Recent) | (Goal::Starred, Where::Starred) => true,
                _ => false,
            };
            page.row(area, here, (PLACE, i));
            if let (Some((Writing::Bookmark(b), field)), Some(kept)) = (&mut self.writing, place.kept) {
                if *b == kept {
                    field.draw(page, Area::new(4, area.y, side_w - 8, 17), true, "", (FIELD, 1));
                    continue;
                }
            }
            let closed = matches!(place.goal, Goal::Closed(_));
            let room = side_w - 30 - if place.device.is_some() { 14 } else { 0 };
            let ink = if closed { page.theme.dim } else { page.theme.text };
            let names: &[&str] = match &place.goal {
                Goal::Recent => &["document-open-recent", "folder-recent"],
                Goal::Starred => &["starred", "emblem-favorite", "folder-favorites"],
                Goal::Trash => &["user-trash", "folder-trash"],
                Goal::Other => &["network-workgroup", "computer"],
                Goal::Closed(_) => &["drive-removable-media", "drive-harddisk"],
                Goal::Folder(_) if place.device.as_deref().is_some_and(|d| d.starts_with("net:")) => &["folder-remote", "network-server"],
                Goal::Folder(_) if place.device.is_some() => &["drive-removable-media", "drive-harddisk"],
                Goal::Folder(path) if *path == places::home() => &["user-home", "folder-home"],
                Goal::Folder(_) => &[],
            };
            let picture = match &place.goal {
                Goal::Folder(path) if names.is_empty() => crate::mimes::of(path, true),
                _ => crate::mimes::named_picture(names),
            };
            let icons = page.theme.n(Num::TabIcons) == 1;
            let size = page.theme.n(Num::IconSize).min(16);
            if let (Some(picture), true) = (picture, icons) {
                page.sheet.image.put(&picture.drawn_at(size), 8, area.y + 1 + (16 - size) / 2);
            }
            let ink = if here { page.ink(true) } else { ink };
            let text_x = if icons { 12 + size } else { 12 };
            page.sheet.write(&place.name, text_x, area.y + 5, room - (text_x - 26), false, ink);
            if place.device.is_some() && !closed {
                let eject = Area::new(side_w - 16, area.y + 1, 14, 15);
                let ink = if page.over(eject) { page.theme.accent } else { page.theme.dim };
                page.symbol(symbol::UP, eject, ink);
                page.spot(eject, (EJECT, i));
            }
        }
    }

    fn crumbs(&self) -> Vec<(String, PathBuf)> {
        let Some(here) = self.folder() else { return Vec::new() };
        let home = places::home();
        // A server is the start of its own way, as a home is.
        let server = self.places.iter().find_map(|p| match (&p.goal, &p.device) {
            (Goal::Folder(mount), Some(d)) if d.starts_with("net:") && here.starts_with(mount) => Some((mount.clone(), p.name.clone())),
            _ => None,
        });
        here.ancestors().take_while(|p| match &server {
            Some((mount, _)) => p.starts_with(mount),
            None => p.starts_with(&home) || !here.starts_with(&home),
        }).map(|p| {
            let name = match p.file_name() {
                _ if server.as_ref().is_some_and(|(mount, _)| p == mount) => server.as_ref().map(|s| s.1.clone()).unwrap_or_default(),
                _ if p == home => "Home".into(),
                Some(name) => name.to_string_lossy().into_owned(),
                None => "Computer".into(),
            };
            (name, p.to_path_buf())
        }).collect()
    }

    fn draw_top(&mut self, page: &mut Page) {
        let x = self.side() + 6;
        page.symbol_toggle(symbol::SIDEBAR, x, 5, self.side_shown, (SIDE_BTN, 0));
        page.symbol_button(symbol::LEFT, x + 22, 5, (BACK, 0));
        page.symbol_button(symbol::RIGHT, x + 42, 5, (AHEAD, 0));
        // From the right: the main menu, the view and its menu, the search.
        let menu = page.width - 24;
        page.symbol_button(symbol::MENU, menu, 5, (MAIN_MENU, 0));
        let view = menu - 36;
        let symbol = if self.view == View::List { symbol::GRID } else { symbol::LIST };
        page.symbol_button(symbol, view, 5, (VIEW, 0));
        let more = Area::new(view + 19, 5, 14, 16);
        let ink = if page.over(more) { page.theme.accent } else { page.theme.text };
        page.symbol(symbol::DOWN, Area::new(more.x, more.y, more.width, more.height), ink);
        page.spot(more, (VIEW_MENU, 0));
        let find = view - 22;
        let open = self.search_open || self.search_shown();
        page.symbol_toggle(symbol::SEARCH, find, 5, open, (SEARCH_BTN, 0));
        let path = Area::new(x + 66, 4, find - 6 - (x + 66), 18);
        if let Some((Writing::Path, field)) = &mut self.writing {
            field.draw(page, path, true, "", (PATH, 0));
        } else if open {
            let used = self.searching && self.writing.is_none();
            self.search.draw(page, path, used, "Search Current Folder", (FIELD, 0));
        } else {
            page.spot(path, (PATH, 0));
            if self.folder().is_none() {
                page.text(&Self::name_of(&self.here), path.x + 4, path.y + 6, path.width);
            }
            // From the end: the last ones are what one wants to see.
            let crumbs = self.crumbs();
            let wide = |name: &str| font::width(&font::fit(name, 110)) + 12;
            let mut room = path.width;
            let many = crumbs.iter().take_while(|(name, _)| {
                room -= wide(name);
                room > 0
            }).count().max(1);
            let mut at = path.x;
            for (i, (name, _)) in crumbs.iter().enumerate().take(many).rev() {
                let area = Area::new(at, path.y, wide(name) - 4, 18);
                let ink = if i == 0 || page.over(area) { page.theme.text } else { page.theme.dim };
                page.sheet.write(name, at + 4, path.y + 6, 110.min(path.width), false, ink);
                page.spot(area, (CRUMB, i));
                at += wide(name);
                if i > 0 {
                    page.dim("/", at - 5, path.y + 6, 6);
                }
            }
        }
    }

    fn column_menu(&mut self, at: (i32, i32)) {
        self.menu_at = at;
        let all = COLUMNS.iter().enumerate().map(|(n, (sort, _, title, _))| {
            let mark = if self.columns.contains(sort) { "[x]" } else { "[ ]" };
            let title = if *sort == Sort::Time { "Modified" } else { title };
            (Act::Column(n), format!("{mark} {title}"))
        }).collect();
        self.menu = Some((at, all));
    }

    fn draw_panel(&mut self, page: &mut Page) {
        let Some(panel) = self.panel else { return };
        let x = self.side() + 12;
        let width = (page.width - x - 12).min(340);
        let at = x + (page.width - x - 12 - width) / 2;
        let height = match panel {
            Panel::Preferences => 40 + PREFERENCES.len() as i32 * 20,
            Panel::About => 96,
            Panel::Shortcuts => (page.height - self.top() - self.foot() - 16).min(320),
        };
        let area = Area::new(at, self.top() + 6, width, height);
        page.spot(Area::new(0, 0, page.width, page.height), (ELSEWHERE, 0));
        page.popup(area);
        page.spot(area, (PANEL_CLOSE, 1));
        let title = match panel { Panel::Preferences => "Preferences", Panel::Shortcuts => "Keyboard Shortcuts", Panel::About => "About Files" };
        page.written(title, area.x + 10, area.y + 9, area.width - 20, page.theme.text);
        match panel {
            Panel::Preferences => {
                let settings = lemnis_settings::Settings::read();
                for (i, (key, name, words)) in PREFERENCES.iter().enumerate() {
                    let y = area.y + 28 + i as i32 * 20;
                    let usual = lemnis_settings::NAMES.iter().find(|(n, _)| n == key).map_or("", |(_, v)| *v);
                    let value = settings.get(key);
                    let value = if value.is_empty() { usual.to_string() } else { value };
                    match words {
                        None => page.switch(name, area.x + 6, y, area.width - 12, value != "no", (PREF, i)),
                        Some((on, word)) => {
                            page.text(name, area.x + 10, y + 6, area.width - 130);
                            let shown = if value == *on { *word } else { "Double-Click" };
                            page.wide_button(shown, Area::new(area.x + area.width - 108, y + 1, 98, 16), false, (PREF, i));
                        }
                    }
                }
            }
            Panel::About => {
                page.text("Files", area.x + 10, area.y + 30, area.width - 20);
                page.dim(&format!("Lemnis {}", env!("CARGO_PKG_VERSION")), area.x + 10, area.y + 46, area.width - 20);
                page.dim("The file manager of Lemnis. Everything of GNOME Files, in one program.", area.x + 10, area.y + 62, area.width - 20);
            }
            Panel::Shortcuts => {
                let rows = ((area.height - 30) / 13).max(1) as usize;
                self.panel_first = self.panel_first.min(KEYS.len().saturating_sub(rows));
                for (n, (name, keys)) in KEYS.iter().enumerate().skip(self.panel_first).take(rows) {
                    let y = area.y + 26 + (n - self.panel_first) as i32 * 13;
                    if keys.is_empty() {
                        page.written(name, area.x + 10, y, area.width - 20, page.theme.accent);
                    } else {
                        page.text(name, area.x + 10, y, area.width - 130);
                        page.dim(keys, area.x + area.width - 124, y, 114);
                    }
                }
                page.bar(Area::new(area.x + area.width - 5, area.y + 26, 3, area.height - 32), self.panel_first, rows, KEYS.len());
            }
        }
    }

    /// One of the preferences turned over.
    fn prefer(&mut self, i: usize) {
        let Some((key, _, words)) = PREFERENCES.get(i) else { return };
        let settings = lemnis_settings::Settings::read();
        let usual = lemnis_settings::NAMES.iter().find(|(n, _)| n == key).map_or("", |(_, v)| *v);
        let now = settings.get(key);
        let now = if now.is_empty() { usual.to_string() } else { now };
        let next = match words {
            Some((on, _)) => if now == *on { "double" } else { *on },
            None => if now == "no" { "yes" } else { "no" },
        };
        let _ = lemnis_settings::keep(key, next);
        self.as_left();
        self.arrange();
    }

    /// A folder in the list opened in place, or closed; `None` to turn it over.
    fn expand(&mut self, row: usize, open: Option<bool>) {
        let Some(path) = self.entry(row).filter(|e| e.folder && e.thrown.is_none()).map(|e| e.path.clone()) else { return };
        let was = self.expanded.contains(&path);
        match open.unwrap_or(!was) {
            true => { self.expanded.insert(path); }
            false => self.expanded.retain(|p| !p.starts_with(&path)),
        }
        self.read();
    }

    /// A server written: asked who one is, then the password, then it is opened.
    fn connect_to(&mut self, text: &str) {
        let address = match net::parse(text) {
            Ok(a) => a,
            Err(e) => {
                self.trouble = e;
                return;
            }
        };
        if let Some((_, there)) = net::mounted().into_iter().find(|(shown, _)| *shown == address.shown()) {
            return self.go(Where::Folder(there));
        }
        if address.user.is_empty() {
            let login = if address.scheme == "sftp" { std::env::var("USER").unwrap_or_default() } else { String::new() };
            self.writing = Some((Writing::NetUser(text.to_string()), Field::new(&login)));
        } else {
            self.writing = Some((Writing::NetPassword(text.to_string(), address.user.clone()), Field::secret()));
        }
    }

    /// The search field in place of the path bar, or gone again.
    fn toggle_search(&mut self) {
        if self.search_open || self.search_shown() {
            self.search = Field::default();
            self.search_open = false;
            self.searching = false;
            self.arrange();
        } else {
            self.search_open = true;
            self.searching = true;
        }
    }

    /// What the name of the folder one is in has: it is for what is done to it.
    fn folder_menu(&mut self, at: (i32, i32)) {
        let Some(here) = self.folder().map(Path::to_path_buf) else { return };
        self.menu_at = at;
        let kept = self.places.iter().any(|p| p.kept.is_some() && p.goal == Goal::Folder(here.clone()));
        let starred = self.starred.contains(&here);
        let all = vec![
            (Act::NewFolder, "New Folder…"), (Act::NewDocument, "New Document"), (Act::Terminal, "Open in Console"),
            (Act::Reload, "Reload"),
            if kept { (Act::UnbookmarkHere, "Remove from Bookmarks") } else { (Act::Bookmark, "Add to Bookmarks") },
            (Act::StarHere, if starred { "Unstar Folder" } else { "Star Folder" }),
            (Act::CopyLocation, "Copy Location"),
            (Act::Paste, "Paste"), (Act::PasteLink, "Paste as Link"), (Act::All, "Select All"),
            (Act::Properties, "Properties"),
        ];
        self.menu = Some((at, all.into_iter().map(|(a, n)| (a, n.to_string())).collect()));
    }

    fn main_menu(&mut self, at: (i32, i32)) {
        self.menu_at = at;
        let mut all = vec![(Act::NewAppWindow, "New Window"), (Act::SameTab, "New Tab"), (Act::TabsMenu, "Show All Tabs")];
        all.push((Act::Undo, "Undo"));
        all.push((Act::Redo, "Redo"));
        all.extend([(Act::Preferences, "Preferences"), (Act::Shortcuts, "Keyboard Shortcuts"), (Act::About, "About Files")]);
        self.menu = Some((at, all.into_iter().map(|(a, n)| (a, n.to_string())).collect()));
    }

    fn view_menu(&mut self, at: (i32, i32)) {
        self.menu_at = at;
        let mark = |on: bool, name: &str| format!("{} {name}", if on { "[x]" } else { "[ ]" });
        let all = vec![
            (Act::ZoomIn, "Zoom In".to_string()), (Act::ZoomOut, "Zoom Out".to_string()), (Act::ZoomReset, "Reset Zoom".to_string()),
            (Act::SortBy(Sort::Name, false), mark(self.sort == Sort::Name && !self.down, "A-Z")),
            (Act::SortBy(Sort::Name, true), mark(self.sort == Sort::Name && self.down, "Z-A")),
            (Act::SortBy(Sort::Time, true), mark(self.sort == Sort::Time && self.down, "Last Modified")),
            (Act::SortBy(Sort::Time, false), mark(self.sort == Sort::Time && !self.down, "First Modified")),
            (Act::SortBy(Sort::Size, true), mark(self.sort == Sort::Size, "Size")),
            (Act::SortBy(Sort::Kind, false), mark(self.sort == Sort::Kind, "Type")),
            (Act::Hidden, mark(self.hidden, "Show Hidden Files")),
            (Act::Columns, "Visible Columns…".to_string()),
        ];
        self.menu = Some((at, all));
    }

    fn draw_how(&mut self, page: &mut Page) {
        if !self.search_shown() {
            return;
        }
        let x = self.side() + 1;
        let y = self.top() - HOW;
        let back = page.shade(0.06);
        page.fill(Area::new(x, y, page.width - x, HOW), back);
        let line = page.shade(0.2);
        page.fill(Area::new(x, y + HOW - 1, page.width - x, 1), line);
        let words = [
            if self.how.here_only { "Here only" } else { "In folders inside too" },
            WHEN[self.how.when].0,
            KINDS[self.how.kind],
            if self.how.contents { "Names and what is in them" } else { "Names" },
        ];
        let mut at = x + 6;
        for (i, word) in words.iter().enumerate() {
            let wide = font::width(word) + 12;
            if at + wide > page.width - 4 {
                break;
            }
            let area = Area::new(at, y + 1, wide, HOW - 3);
            let on = match i { 0 => !self.how.here_only, 1 => self.how.when > 0, 2 => self.how.kind > 0, _ => self.how.contents };
            if on || page.over(area) {
                let ground = if on { lemnis_pixels::mix(page.theme.surface, page.theme.accent, 0.22) } else { page.shade(0.1) };
                page.fill(area, ground);
            }
            page.sheet.write(word, at + 6, y + 6, wide, false, if on { page.theme.text } else { page.theme.dim });
            page.spot(area, (SEARCH_HOW, i));
            at += wide + 4;
        }
        if self.seeking && at + 70 < page.width {
            page.dim("Looking…", page.width - 64, y + 6, 60);
        }
    }

    fn draw_tabs(&mut self, page: &mut Page) {
        let n = self.tabs.len();
        if n < 2 {
            return;
        }
        let (x, y) = (self.side() + 1, TOP);
        let line = page.shade(0.2);
        let back = page.shade(0.1);
        page.fill(Area::new(x, y, page.width - x, TABS), back);
        page.fill(Area::new(x, y + TABS - 1, page.width - x, 1), line);
        let list = Area::new(page.width - 20, y + 2, 16, TABS - 5);
        let wide = ((page.width - x - 22) / n as i32).min(150);
        for i in 0..n {
            let area = Area::new(x + i as i32 * wide, y, wide - 1, TABS - 1);
            let name = if i == self.tab { Self::name_of(&self.here) } else { Self::name_of(&self.tabs[i].here) };
            let ground = if i == self.tab { page.theme.surface } else if page.over(area) { page.shade(0.05) } else { back };
            page.fill(area, ground);
            page.fill(Area::new(area.x + area.width, y + 3, 1, TABS - 7), line);
            if i == self.tab {
                page.fill(Area::new(area.x, y + TABS - 3, area.width, 2), page.theme.accent);
            }
            page.spot(area, (TAB, i));
            let ink = if i == self.tab { page.theme.text } else { page.theme.dim };
            let room = area.width - 26;
            let beside = (room - font::width(&font::fit(&name, room))).max(0) / 2;
            page.sheet.write(&name, area.x + 8 + beside, y + 5, room, false, ink);
            if i == self.tab || page.over(area) {
                let close = Area::new(area.x + area.width - 15, y + 3, 11, 11);
                let ink = if page.over(close) { page.theme.accent } else { page.theme.dim };
                page.symbol(symbol::CLOSE, close, ink);
                page.spot(close, (TAB_CLOSE, i));
            }
        }
        let ink = if page.over(list) { page.theme.accent } else { page.theme.dim };
        page.symbol(symbol::DOWN, list, ink);
        page.spot(list, (TAB_LIST, 0));
    }

    /// The columns shown here, from the left: where the recent and the found
    /// are is shown with them.
    fn shown_columns(&self) -> Vec<Sort> {
        if self.here == Where::Other {
            return Vec::new();
        }
        let mut columns = self.columns.clone();
        let gathered = self.here.gathered() || self.shown.iter().any(|i| self.all[*i].deep);
        if gathered && !columns.contains(&Sort::Where) {
            columns.insert(0, Sort::Where);
        }
        columns
    }

    fn draw_rows(&mut self, page: &mut Page) {
        let (x, width) = (self.side() + 1, page.width - self.side() - 1);
        let shade = page.shade(0.08);
        page.fill(Area::new(x, self.top(), width, HEAD), shade);
        // From the right, as many as fit beside a name of some width.
        let mut right = page.width - 8;
        let mut placed: Vec<(Sort, i32, i32)> = Vec::new();
        for column in self.shown_columns().iter().rev() {
            let Some(&(_, _, _, wide)) = COLUMNS.iter().find(|k| k.0 == *column) else { continue };
            if right - wide < x + 22 + 90 {
                break;
            }
            right -= wide;
            placed.insert(0, (*column, right, wide - 6));
        }
        let lead = if self.expandable && matches!(self.here, Where::Folder(_)) { 12 } else { 0 };
        let wide = right - x - 28 - lead;
        let title = |sort: Sort| match (sort, &self.here) {
            (Sort::Time, Where::Trash) => "Trashed On",
            (Sort::Time, Where::Recent) => "Accessed",
            (sort, _) => COLUMNS.iter().find(|k| k.0 == sort).map_or("", |k| k.2),
        };
        let heads: Vec<(&str, Sort, i32, i32)> = std::iter::once(("Name", Sort::Name, x + 22 + lead, wide))
            .chain(placed.iter().map(|(sort, at, room)| (title(*sort), *sort, *at, *room))).collect();
        for (i, (name, sort, at, room)) in heads.into_iter().enumerate() {
            let area = Area::new(at, self.top(), room, HEAD);
            let ink = if page.over(area) { page.theme.text } else { page.theme.dim };
            page.sheet.write(name, at, self.top() + 4, room, false, ink);
            if self.sort == sort {
                let symbol = if self.down { symbol::DOWN } else { symbol::UP };
                page.symbol(symbol, Area::new(at + font::width(name) + 3, self.top() + 3, 9, 8), page.theme.dim);
            }
            page.spot(area, (SORT, if i == 0 { 0 } else { 1 + COLUMNS.iter().position(|k| k.0 == sort).unwrap_or(0) }));
        }
        let list = Area::new(x, self.top() + HEAD, width, self.rows as i32 * self.pitch());
        page.spot(Area::new(x, self.top() + HEAD, width, page.height - self.top() - HEAD - self.foot()), (EMPTY, 0));
        for (row, index) in (self.first..self.shown.len()).take(self.rows).enumerate() {
            let entry = &self.all[self.shown[index]];
            let area = Area::new(x, list.y + row as i32 * self.pitch(), width - 5, self.row_h);
            let dy = (self.row_h - 18) / 2;
            let chosen = self.chosen.contains(&entry.path);
            page.stripe(area, index);
            page.row(area, chosen, (ENTRY, index));
            let indent = entry.depth as i32 * 14;
            if lead > 0 && entry.folder && entry.thrown.is_none() {
                let at = Area::new(x + 2 + indent, area.y, 14, self.row_h);
                let ink = if page.over(at) { page.theme.text } else { page.theme.dim };
                let sign = if self.expanded.contains(&entry.path) { symbol::UNFOLDED } else { symbol::FOLDED };
                page.symbol(sign, Area::new(at.x + 3, at.y + 3, 8, 11), ink);
                page.spot(at, (EXPAND, index));
            }
            sign(&mut page.sheet.image, entry, x + 6 + lead + indent, area.y + dy + 1);
            let star = if self.starred.contains(&entry.path) { 10 } else { 0 };
            page.written(&entry.name, x + 22 + lead + indent, area.y + dy + 6, wide - star - indent, page.ink(chosen));
            if star > 0 {
                let after = x + 22 + lead + indent + (crate::page::measure(page.theme.text_font, page.theme.font_size, &entry.name).ceil() as i32).min(wide - star - indent) + 4;
                page.symbol(symbol::STAR, Area::new(after, area.y + dy + 3, 9, 9), page.theme.accent);
            }
            if !entry.note.is_empty() {
                page.dim(&entry.note, (x + 22 + lead + 170).min(page.width - 120), area.y + dy + 6, page.width - 12 - (x + 22 + lead + 170).min(page.width - 120));
            }
            for (column, at, room) in &placed {
                let text = match column {
                    Sort::Size if !entry.note.is_empty() => entry.note.clone(),
                    Sort::Size if entry.folder => entry.items.filter(|_| self.counts).map(things).unwrap_or_default(),
                    Sort::Size => sized(entry.size),
                    Sort::Kind if entry.thrown.is_some() || !entry.note.is_empty() => String::new(),
                    Sort::Kind => crate::mimes::told(&entry.path, entry.folder).0,
                    Sort::Owner => user_name(entry.owner),
                    Sort::Group => group_name(entry.group),
                    Sort::Starred => String::new(),
                    Sort::Rights => rights(entry.mode, entry.folder),
                    Sort::Where => entry.path.parent().map(places::shown).unwrap_or_default(),
                    Sort::Time => entry.time.clone(),
                    Sort::Used => short_time(entry.used),
                    Sort::Made if entry.made > 0 => short_time(entry.made),
                    _ => String::new(),
                };
                if *column == Sort::Starred && self.starred.contains(&entry.path) {
                    page.symbol(symbol::STAR, Area::new(*at, area.y + dy + 3, 9, 9), page.theme.accent);
                }
                page.dim(&text, *at, area.y + dy + 6, *room);
            }
        }
        page.bar(Area::new(page.width - 4, list.y, 3, list.height), self.first, self.rows, self.shown.len());
        if self.shown.is_empty() {
            let text = self.empty_text();
            page.sheet.write(text, x, list.y + 30, width, true, page.theme.dim);
        }
    }

    fn set_view(&mut self, view: View) {
        self.view = view;
        self.first = follow(self.first, self.at, self.rows);
        let _ = lemnis_settings::keep("files-view", if view == View::Grid { "grid" } else { "list" });
    }

    fn zoom_by(&mut self, by: isize) {
        self.zoom = (self.zoom as isize + by).clamp(0, ZOOMS.len() as isize - 1) as usize;
        let _ = lemnis_settings::keep("files-zoom", &ZOOMS[self.zoom].to_string());
    }

    /// As it was left.
    fn as_left(&mut self) {
        let settings = lemnis_settings::Settings::read();
        let columns = settings.get("files-columns");
        self.columns = COLUMNS.iter().filter(|(_, key, _, _)| columns.split(',').any(|c| c.trim() == *key)).map(|c| c.0).collect();
        self.view = if settings.get("files-view") == "grid" { View::Grid } else { View::List };
        self.single = settings.get("files-click") == "single";
        self.thumbnails = settings.get("files-thumbs") != "no";
        self.expandable = settings.get("files-expand") != "no";
        self.folders_first = settings.get("files-folders-first") != "no";
        self.counts = settings.get("files-count") != "no";
        let size = settings.number("files-zoom", 0.0, 1000.0) as i32;
        self.zoom = ZOOMS.iter().position(|z| *z >= size).unwrap_or(ZOOMS.len() - 1);
    }

    /// Of one in the grid: its width and height.
    fn cell(&self) -> (i32, i32) {
        let size = ZOOMS[self.zoom];
        (size + 28, size + 30)
    }

    fn draw_grid(&mut self, page: &mut Page) {
        let (x, width) = (self.side() + 1, page.width - self.side() - 1);
        let top = self.top() + 4;
        let size = ZOOMS[self.zoom];
        let (w, h) = self.cell();
        let bottom = page.height - self.foot();
        page.spot(Area::new(x, self.top(), width, bottom - self.top()), (EMPTY, 0));
        let unit = page.unit;
        let in_trash = self.here == Where::Trash;
        for (n, index) in (self.first..self.shown.len()).take(self.rows).enumerate() {
            let entry = &self.all[self.shown[index]];
            let (cx, cy) = (x + 6 + (n % self.across) as i32 * w, top + (n / self.across) as i32 * h);
            let area = Area::new(cx, cy, w - 4, h - 4);
            let chosen = self.chosen.contains(&entry.path);
            if chosen {
                let colour = lemnis_pixels::mix(page.theme.surface, page.theme.accent, 0.28);
                page.fill(area, colour);
            } else if page.over(area) {
                let shade = page.shade(0.07);
                page.fill(area, shade);
            }
            page.spot(area, (ENTRY, index));
            let icon = Area::new(cx + (w - 4 - size) / 2, cy + 3, size, size);
            let thumb = (self.thumbnails && !entry.folder && !in_trash).then(|| self.thumbs.get(&entry.path, entry.mtime)).flatten();
            match thumb {
                Some(picture) => {
                    // As large as fits, in the middle, in the screen's own pixels.
                    let (pw, ph) = picture.size();
                    let scale = (size as f64 * unit / pw.max(ph)).min(1.0 * unit.max(1.0));
                    let (sw, sh) = (pw * scale / unit, ph * scale / unit);
                    let at = (icon.x as f64 + (size as f64 - sw) / 2.0, icon.y as f64 + (size as f64 - sh));
                    let edge = page.shade(0.3);
                    page.fill(Area::new(at.0.floor() as i32 - 1, at.1.floor() as i32 - 1, sw.ceil() as i32 + 2, sh.ceil() as i32 + 2), edge);
                    page.photos.push(crate::page::Photo { area: icon, picture, at, scale: scale / unit });
                }
                None => {
                    if let Some(picture) = crate::mimes::of(&entry.path, entry.folder) {
                        page.sheet.image.put(&picture.drawn_at(size), icon.x, icon.y);
                        if entry.link {
                            if let Some(link) = crate::mimes::link() {
                                page.sheet.image.put(&link.drawn_at(size / 2), icon.x + size / 2, icon.y + size / 2);
                            }
                        }
                    }
                }
            }
            let name_y = cy + size + 7;
            // Two lines at most, each in the middle.
            let room = w - 8;
            let (one, two) = split_name(&entry.name, room);
            let ink = page.theme.text;
            for (i, line) in [one, two].iter().enumerate().filter(|(_, l)| !l.is_empty()) {
                let beside = (room - font::width(line).min(room)) / 2;
                page.written(line, cx + 2 + beside, name_y + i as i32 * 10, room, ink);
            }
        }
        let shown_rows = (self.rows / self.across) as i32;
        page.bar(Area::new(page.width - 4, top, 3, shown_rows * h), self.first, self.rows, self.shown.len());
        if self.shown.is_empty() {
            let text = self.empty_text();
            page.sheet.write(text, x, top + 30, width, true, page.theme.dim);
        }
    }

    fn draw_foot(&mut self, page: &mut Page) {
        if self.choosing.is_some() && self.asked.is_none() && self.work.is_none() {
            return self.draw_chooser(page);
        }
        let (x, y) = (self.side() + 8, page.height - FOOT);
        let line = page.shade(0.2);
        page.fill(Area::new(self.side() + 1, y, page.width, 1), line);
        let room = page.width - x - 8;
        if let Some((question, _)) = &self.asked {
            page.text(question, x, y + 6, room - 180);
            let yes = if question.starts_with("Empty") { "Empty" } else { "Delete Permanently" };
            let wide = font::width(yes) + 14;
            page.wide_button(yes, Area::new(page.width - 54 - wide, y + 2, wide, 15), true, (YES, 0));
            page.wide_button("Cancel", Area::new(page.width - 48, y + 2, 42, 15), false, (NO, 0));
        } else if let Some(work) = &self.work {
            let (done, all) = (work.done.load(Relaxed), work.all.load(Relaxed));
            let seconds = self.work_began.elapsed().as_secs_f64();
            // How fast, and how long yet, once that can be said.
            let pace = if seconds > 1.0 && done > 0 {
                let speed = done as f64 / seconds;
                let left = (all.saturating_sub(done) as f64 / speed) as u64;
                let left = if left >= 60 { format!("{} min", left.div_ceil(60)) } else { format!("{left} s") };
                format!("   {}/s, {left} left", sized(speed as u64))
            } else {
                String::new()
            };
            let more = if self.later.is_empty() { String::new() } else { format!("   +{} waiting", self.later.len()) };
            page.dim(&format!("{} of {}{pace}{more}", sized(done), sized(all)), x, y + 6, 230);
            let bar = Area::new(x + 236, y + 6, (room - 294).max(10), 6);
            let rest = page.shade(0.15);
            page.fill(bar, rest);
            let done = (bar.width as f64 * done as f64 / all.max(1) as f64).min(bar.width as f64);
            page.fill(Area::new(bar.x, bar.y, done as i32, 6), page.theme.accent);
            page.wide_button("Stop", Area::new(page.width - 50, y + 2, 44, 15), false, (STOP, 0));
        } else if !self.trouble.is_empty() {
            let wide = if self.here == Where::Other { 136 } else { 0 };
            page.sheet.write(&self.trouble, x, y + 6, room - wide, false, page.theme.accent);
            if wide > 0 {
                page.wide_button("Connect to Server…", Area::new(page.width - 134, y + 2, 128, 15), false, (CONNECT, 0));
            }
        } else if let Some((said, since)) = self.toast.as_ref().filter(|(_, t)| t.elapsed() < Duration::from_secs(7)) {
            let _ = since;
            page.text(said, x, y + 6, room - 70);
            page.wide_button("Undo", Area::new(page.width - 58, y + 2, 50, 15), true, (TOAST_UNDO, 0));
        } else if self.here == Where::Trash && !self.all.is_empty() && self.chosen.is_empty() {
            page.dim("Files in the Trash stay there until they are deleted", x, y + 6, room - 110);
            page.wide_button("Empty Trash…", Area::new(page.width - 104, y + 2, 98, 15), false, (TRASH_EMPTY, 0));
        } else if self.here == Where::Other {
            page.dim("Servers: sftp://, smb://, ftp://, dav://", x, y + 6, room - 140);
            page.wide_button("Connect to Server…", Area::new(page.width - 134, y + 2, 128, 15), false, (CONNECT, 0));
        } else {
            let chosen = self.all_chosen();
            let text = match chosen.len() {
                0 => String::new(),
                1 => {
                    let one = chosen[0];
                    let what = if one.folder {
                        one.items.map(things).unwrap_or_default()
                    } else {
                        sized(one.size)
                    };
                    if what.is_empty() { format!("“{}” selected", one.name) } else { format!("“{}” selected ({what})", one.name) }
                }
                n => {
                    let size: u64 = chosen.iter().filter(|e| !e.folder).map(|e| e.size).sum();
                    if size > 0 { format!("{n} Selected Items ({})", sized(size)) } else { format!("{n} Selected Items") }
                }
            };
            page.dim(&text, x, y + 6, room);
        }
    }

    fn draw_chooser(&mut self, page: &mut Page) {
        let side = self.side();
        let Some(choosing) = &mut self.choosing else { return };
        let y = page.height - CHOOSER_FOOT;
        let line = page.shade(0.2);
        page.fill(Area::new(side + 1, y, page.width, 1), line);
        let (y, x) = (y + 4, side + 8);
        let mut right = page.width - 6;
        let accept_wide = font::width(&choosing.accept) + 16;
        right -= accept_wide;
        page.wide_button(&choosing.accept, Area::new(right, y, accept_wide, 16), true, (ACCEPT, 0));
        right -= 54;
        page.wide_button("Cancel", Area::new(right, y, 50, 16), false, (CANCEL, 0));
        if let Some((name, _)) = choosing.filters.get(choosing.filter) {
            let wide = (font::width(name) + 16).min(120);
            right -= wide + 4;
            page.wide_button(name, Area::new(right, y, wide, 16), false, (FILTER, 0));
        }
        if let Some(path) = &choosing.replace {
            let name = path.file_name().unwrap_or_default().to_string_lossy();
            page.text(&format!("Put it in place of “{name}”?"), x, y + 4, right - x - 64);
            page.wide_button("Replace", Area::new(right - 58, y, 54, 16), true, (REPLACE, 0));
        } else if choosing.save {
            page.dim("Name", x, y + 4, 30);
            let field = Area::new(x + 32, y - 1, right - x - 40, 18);
            let used = self.writing.is_none() && !self.searching;
            choosing.name.draw(page, field, used, "", (NAME, 0));
        } else if !self.trouble.is_empty() {
            page.sheet.write(&self.trouble, x, y + 4, right - x - 8, false, page.theme.accent);
        } else {
            let n = self.chosen.len();
            let text = if n == 0 { things(self.shown.len()) } else { format!("{n} chosen") };
            page.dim(&text, x, y + 4, right - x - 8);
        }
    }

    fn draw_menu(&self, page: &mut Page) {
        let Some((at, all)) = &self.menu else { return };
        let width = all.iter().map(|(_, n)| font::width(n)).max().unwrap_or(0) + 24;
        let height = all.len() as i32 * 17 + 4;
        let (x, y) = (at.0.min(page.width - width - 2).max(0), at.1.min(page.height - height - 2).max(0));
        page.spot(Area::new(0, 0, page.width, page.height), (ELSEWHERE, 0));
        page.popup(Area::new(x, y, width, height));
        for (i, (_, name)) in all.iter().enumerate() {
            let area = Area::new(x + 2, y + 2 + i as i32 * 17, width - 4, 17);
            if page.over(area) {
                let accent = page.theme.accent;
                page.sheet.image.round_box(area.x as f64, area.y as f64, area.width as f64, area.height as f64, 4.0, accent);
            }
            let ink = if page.over(area) { page.theme.on } else { page.theme.text };
            page.sheet.write(name, x + 10, area.y + 5, width - 14, false, ink);
            page.spot(area, (MENU, i));
        }
    }
}

/// Of a sound or a video, as ffprobe tells, when it is there: nothing if not.
fn media_of(path: &Path) -> Vec<(String, String)> {
    let kinds = lemnis_apps::kinds(path, &lemnis_apps::Places::from_env());
    if !kinds.iter().any(|k| k.starts_with("audio/") || k.starts_with("video/")) {
        return Vec::new();
    }
    let shown = "format=duration:format_tags=title,artist,album:stream=width,height";
    let Ok(out) = Command::new("ffprobe").args(["-v", "quiet", "-show_entries", shown, "-of", "default=nw=1"]).arg(path).output() else {
        return Vec::new();
    };
    let text = String::from_utf8_lossy(&out.stdout);
    let get = |key: &str| text.lines().find_map(|l| l.strip_prefix(key)?.strip_prefix('=')).map(str::to_string);
    let mut rows = Vec::new();
    if let Some(seconds) = get("duration").and_then(|d| d.parse::<f64>().ok()) {
        let s = seconds as u64;
        rows.push(("Length".into(), if s >= 3600 { format!("{}:{:02}:{:02}", s / 3600, s / 60 % 60, s % 60) } else { format!("{}:{:02}", s / 60, s % 60) }));
    }
    if let (Some(w), Some(h)) = (get("width"), get("height")) {
        rows.push(("Picture".into(), format!("{w} × {h}")));
    }
    for (key, name) in [("TAG:title", "Title"), ("TAG:artist", "Artist"), ("TAG:album", "Album")] {
        rows.extend(get(key).map(|v| (name.to_string(), v)));
    }
    rows
}

/// The programs in the scripts folder, by name: those made for other file
/// managers there too.
fn scripts() -> Vec<(String, PathBuf)> {
    let share = std::env::var_os("XDG_DATA_HOME").map(PathBuf::from).unwrap_or_else(|| places::home().join(".local/share"));
    let mut all: Vec<(String, PathBuf)> = ["lemnis/scripts", "nautilus/scripts"].iter()
        .flat_map(|d| fs::read_dir(share.join(d)).into_iter().flatten().flatten())
        .filter(|e| e.path().is_file() && e.path().metadata().is_ok_and(|m| m.permissions().mode() & 0o111 != 0))
        .map(|e| (e.file_name().to_string_lossy().into_owned(), e.path()))
        .collect();
    all.sort();
    all.truncate(12);
    all
}

/// What other apps understand of files that are copied.
fn given(paths: &[PathBuf], word: &str) -> Given {
    let links: Vec<String> = paths.iter().map(|p| work::link(p)).collect();
    let names: Vec<_> = paths.iter().map(|p| p.to_string_lossy()).collect();
    vec![
        ("x-special/gnome-copied-files", format!("{word}\n{}", links.join("\n")).into_bytes()),
        ("text/uri-list", (links.join("\r\n") + "\r\n").into_bytes()),
        ("text/plain;charset=utf-8", names.join("\n").into_bytes()),
        ("text/plain", names.join("\n").into_bytes()),
    ]
}

/// Without `.` and `..`, as one means it.
fn plain_path(path: &Path) -> PathBuf {
    let mut plain = PathBuf::new();
    for part in path.components() {
        match part {
            std::path::Component::CurDir => {}
            std::path::Component::ParentDir => {
                plain.pop();
            }
            part => plain.push(part),
        }
    }
    plain
}

/// The name of a folder, as far as it is written; all of it when there is one
/// such, else as far as they agree.
fn complete(field: &mut Field, here: Option<&Path>) {
    let text = field.text.clone();
    let (folder, start) = match text.rfind('/') {
        Some(at) => (&text[..=at], &text[at + 1..]),
        None => ("", text.as_str()),
    };
    let in_folder = match folder.strip_prefix('~') {
        Some(rest) => places::home().join(rest.trim_start_matches('/')),
        None => here.map_or_else(|| PathBuf::from(folder), |h| h.join(folder)),
    };
    let hidden = start.starts_with('.');
    let mut names: Vec<String> = fs::read_dir(&in_folder).into_iter().flatten().flatten()
        .filter(|e| e.path().is_dir())
        .map(|e| e.file_name().to_string_lossy().into_owned())
        .filter(|n| n.starts_with(start) && (hidden || !n.starts_with('.')))
        .collect();
    names.sort();
    let Some(first) = names.first() else { return };
    let mut same = first.clone();
    for name in &names[1..] {
        let agree = same.chars().zip(name.chars()).take_while(|(a, b)| a == b).map(|(c, _)| c.len_utf8()).sum();
        same.truncate(agree);
    }
    let end = if names.len() == 1 { "/" } else { "" };
    let whole = format!("{folder}{same}{end}");
    field.choose(0..text.len());
    field.put(&whole);
}

/// A name in two lines that fit: broken where a word ends if it can be; the
/// second cut with dots.
fn split_name(name: &str, room: i32) -> (String, String) {
    if font::width(name) <= room {
        return (name.into(), String::new());
    }
    let chars: Vec<(usize, char)> = name.char_indices().collect();
    let mut end = 0;
    for (i, (at, _)) in chars.iter().enumerate() {
        if font::width(&name[..*at]) > room {
            break;
        }
        end = i;
    }
    let cut = chars.get(end).map_or(name.len(), |(at, _)| *at);
    // Where a word ends, if one does far enough in.
    let word = name[..cut].rfind([' ', '-', '_', '.']).filter(|w| *w > cut / 2).map_or(cut, |w| w + 1);
    (name[..word].to_string(), font::fit(&name[word..], room))
}

/// The picture behind the windows, in the theme in use: in a copy of it, if
/// that theme is one of Lemnis's own.
fn background(picture: &Path) -> std::io::Result<()> {
    use lemnis_pixels::{theme, Theme};
    let now = lemnis_settings::theme(&lemnis_settings::Settings::read().get("theme"));
    let mut copied = None;
    let mut new = if now.is_own() {
        now.clone()
    } else {
        let taken = lemnis_settings::themes();
        let free = (1..).map(|n| if n == 1 { format!("My {}", now.name) } else { format!("My {} {n}", now.name) })
            .find(|n| !taken.iter().any(|t| t.name.eq_ignore_ascii_case(n)))
            .expect("there is always another number");
        copied = Some(free.clone());
        Theme::from_text(&free, &now.to_text())
    };
    new.picture = theme::keep(&picture.to_string_lossy());
    lemnis_settings::keep_theme(new.name, &new)?;
    if let Some(name) = copied {
        lemnis_settings::keep("theme", &name)?;
    }
    Ok(())
}

/// Of the disk a folder is on: what is free, and all of it.
fn free_space(path: &Path) -> Option<(u64, u64)> {
    let name = std::ffi::CString::new(path.as_os_str().as_encoded_bytes()).ok()?;
    // SAFETY: a name that ends in nothing, and a place it only writes to.
    let mut stat: libc::statvfs = unsafe { std::mem::zeroed() };
    if unsafe { libc::statvfs(name.as_ptr(), &mut stat) } != 0 {
        return None;
    }
    let unit = stat.f_frsize as u64;
    Some((stat.f_bavail as u64 * unit, stat.f_blocks as u64 * unit))
}

/// A name from the list of users or groups, else the number.
fn named_in(file: &str, id: u32) -> String {
    let text = fs::read_to_string(file).unwrap_or_default();
    text.lines().find_map(|l| {
        let parts: Vec<&str> = l.split(':').collect();
        (parts.get(2)?.parse::<u32>().ok()? == id).then(|| parts[0].to_string())
    }).unwrap_or_else(|| id.to_string())
}

fn user_name(id: u32) -> String {
    named_in("/etc/passwd", id)
}

fn group_name(id: u32) -> String {
    named_in("/etc/group", id)
}

/// Who may do what, as ls says it: rwxr-xr-x.
fn rights(mode: u32, folder: bool) -> String {
    let mut out = String::from(if folder { "d" } else { "-" });
    for shift in [6, 3, 0] {
        let bits = (mode >> shift) & 7;
        out.push(if bits & 4 != 0 { 'r' } else { '-' });
        out.push(if bits & 2 != 0 { 'w' } else { '-' });
        out.push(if bits & 1 != 0 { 'x' } else { '-' });
    }
    out
}

/// Of KINDS, which it is.
fn kind_of(entry: &Entry) -> usize {
    if entry.folder {
        return 1;
    }
    let end = entry.path.extension().unwrap_or_default().to_string_lossy().to_lowercase();
    match end.as_str() {
        "pdf" | "epub" | "odt" | "doc" | "docx" | "ods" | "xls" | "xlsx" | "odp" | "ppt" | "pptx" | "rtf" | "djvu" => 2,
        "png" | "jpg" | "jpeg" | "gif" | "webp" | "bmp" | "svg" | "avif" | "heic" | "tif" | "tiff" | "psd" | "xcf" | "ico" => 3,
        "mp3" | "flac" | "ogg" | "opus" | "wav" | "m4a" | "aac" => 4,
        "mp4" | "mkv" | "webm" | "mov" | "avi" | "m4v" => 5,
        "txt" | "md" | "csv" | "log" | "json" | "toml" | "yaml" | "yml" | "xml" | "html" | "css" | "js" | "rs" | "py" | "c" | "h"
        | "sh" | "conf" | "ini" => 6,
        "zip" | "gz" | "xz" | "zst" | "7z" | "rar" | "tar" | "bz2" | "tgz" => 7,
        _ => 0,
    }
}

/// Whether a file that is text has the words in it. Large ones and others are
/// not looked into.
fn holds(path: &Path, words: &str) -> bool {
    let Ok(meta) = path.metadata() else { return false };
    if meta.len() > 8 << 20 {
        return false;
    }
    let Ok(bytes) = fs::read(path) else { return false };
    // What has nothing in it is not text.
    if bytes.iter().take(4096).any(|b| *b == 0) {
        return false;
    }
    String::from_utf8_lossy(&bytes).to_lowercase().contains(words)
}

fn things(n: usize) -> String {
    if n == 1 { "1 item".into() } else { format!("{n} items") }
}

/// How the list says a date: the time today, Yesterday, the day of the week,
/// the day and month, with the year when it is not this one.
fn short_time(seconds: i64) -> String {
    let now = work::when(unsafe { libc::time(std::ptr::null_mut()) } as i64);
    let then = work::when(seconds);
    let day = |t: &libc::tm| (t.tm_year as i64) * 366 + t.tm_yday as i64;
    let ago = day(&now) - day(&then);
    const DAYS: [&str; 7] = ["Sun", "Mon", "Tue", "Wed", "Thu", "Fri", "Sat"];
    const MONTHS: [&str; 12] = ["Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec"];
    match ago {
        0 => format!("{:02}:{:02}", then.tm_hour, then.tm_min),
        1 => "Yesterday".into(),
        2..=6 => DAYS[then.tm_wday as usize % 7].into(),
        _ if then.tm_year == now.tm_year => format!("{} {}", MONTHS[then.tm_mon as usize % 12], then.tm_mday),
        _ => format!("{} {} {}", MONTHS[then.tm_mon as usize % 12], then.tm_mday, then.tm_year + 1900),
    }
}

fn time_of(seconds: i64) -> String {
    let t = work::when(seconds);
    format!("{:04}-{:02}-{:02} {:02}:{:02}", t.tm_year + 1900, t.tm_mon + 1, t.tm_mday, t.tm_hour, t.tm_min)
}

/// What is shown of a file or folder; nothing if it is gone.
fn entry_of(path: PathBuf) -> Option<Entry> {
    let own = path.symlink_metadata().ok()?;
    let link = own.file_type().is_symlink();
    let meta = if link { path.metadata().unwrap_or(own) } else { own };
    let stamp = meta.mtime();
    Some(Entry {
        name: path.file_name().map_or_else(|| path.to_string_lossy().into_owned(), |n| n.to_string_lossy().into_owned()),
        link, stamp, mtime: stamp, folder: meta.is_dir(), size: meta.len(), time: short_time(stamp), path, thrown: None, deep: false, items: None, note: String::new(), device: None, depth: 0, parent: None,
        mode: meta.mode(), owner: meta.uid(), group: meta.gid(), used: meta.atime(),
        made: meta.created().ok().and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok()).map_or(0, |d| d.as_secs() as i64),
    })
}

/// As GLib says sizes, as GNOME Files does: 4 bytes, 3.0 kB, 12.3 MB.
fn sized(bytes: u64) -> String {
    if bytes < 1000 {
        return if bytes == 1 { "1 byte".into() } else { format!("{bytes} bytes") };
    }
    let mut size = bytes as f64 / 1000.0;
    for unit in ["kB", "MB", "GB", "TB"] {
        if size < 1000.0 || unit == "TB" {
            return format!("{size:.1} {unit}");
        }
        size /= 1000.0;
    }
    unreachable!()
}

/// The small picture before a name, 14 wide.
fn sign(image: &mut Image, entry: &Entry, x: i32, y: i32) {
    if let Some(picture) = crate::mimes::of(&entry.path, entry.folder) {
        let side = 14;
        image.put(&picture.drawn_at(side), x, y);
        if entry.link {
            if let Some(link) = crate::mimes::link() {
                image.put(&link.drawn_at(side / 2 + 1), x + side / 2, y + side / 2);
            }
        }
    }
}

impl window::App for Files {
    fn id(&self) -> &'static str {
        if self.choosing.is_some() { "lemnis-chooser" } else { "lemnis-files" }
    }

    fn title(&self) -> String {
        if let Some(choosing) = &self.choosing {
            return choosing.title.clone();
        }
        Self::name_of(&self.here)
    }

    fn size(&self) -> ((i32, i32), (i32, i32)) {
        ((470, 320), (360, 180))
    }

    fn draw(&mut self, page: &mut Page) {
        self.row_h = page.theme.n(Num::ListRow);
        self.row_gap = page.theme.n(Num::ListGap);
        self.side_w = page.theme.n(Num::SideFiles);
        self.rows = ((page.height - self.top() - HEAD - self.foot()) / self.pitch()).max(1) as usize;
        self.across = 1;
        if self.view == View::Grid {
            let (w, h) = self.cell();
            self.across = ((page.width - self.side() - 12) / w).max(1) as usize;
            self.rows = ((page.height - self.top() - 4 - self.foot()) / h).max(1) as usize * self.across;
            self.first -= self.first % self.across;
        }
        self.first = self.first.min(self.shown.len().saturating_sub(self.rows).div_ceil(self.across) * self.across);
        self.page_width = page.width;
        self.draw_side(page);
        self.draw_top(page);
        self.draw_tabs(page);
        self.draw_how(page);
        match self.view {
            View::List => self.draw_rows(page),
            View::Grid => self.draw_grid(page),
        }
        self.draw_foot(page);
        if let Some(((ax, ay), (bx, by))) = self.band {
            let (x, y) = (ax.min(bx) as i32, ay.min(by) as i32);
            let area = Area::new(x, y, (ax - bx).abs() as i32 + 1, (ay - by).abs() as i32 + 1);
            let edge = page.theme.accent;
            page.fill(Area::new(area.x, area.y, area.width, 1), edge);
            page.fill(Area::new(area.x, area.y + area.height - 1, area.width, 1), edge);
            page.fill(Area::new(area.x, area.y, 1, area.height), edge);
            page.fill(Area::new(area.x + area.width - 1, area.y, 1, area.height), edge);
        }
        self.draw_asking(page);
        self.draw_conflict(page);
        self.draw_props(page);
        self.draw_panel(page);
        self.draw_renaming(page);
        self.draw_picker(page);
        self.draw_menu(page);
    }

    fn press(&mut self, press: Press) {
        let (what, i) = press.spot;
        if let Some((_, all)) = self.menu.take() {
            if what == MENU {
                self.act(all[i].0);
            }
            return;
        }
        if self.panel.is_some() {
            match what {
                PREF => self.prefer(i),
                PANEL_CLOSE if i == 1 => {}
                _ => self.panel = None,
            }
            return;
        }
        if let Some(picker) = &mut self.picker {
            match (what, press.button) {
                (PICK, Button::Left) => self.pick(i),
                (PICK_ALWAYS, _) => picker.always = !picker.always,
                (PICK_FIELD, Button::Left) => picker.search.press(press.along, press.double, press.held),
                (PICK_FIELD, Button::Right) => self.field_menu(press.at, false),
                (PANEL_CLOSE, _) | (MENU, _) => {}
                _ => self.picker = None,
            }
            return;
        }
        if let Some(renaming) = &mut self.renaming {
            match (what, i) {
                (RENAMING, 0 | 1) => (renaming.numbered, renaming.at) = (i == 0, 0),
                (RENAMING, 2) => self.rename_many(),
                (RENAMING, _) => self.renaming = None,
                (RENAMING_FIELD, _) if press.button == Button::Right => {
                    renaming.at = i;
                    self.field_menu(press.at, false);
                }
                (RENAMING_FIELD, _) => {
                    renaming.at = i;
                    if let Some(field) = self.field() {
                        field.press(press.along, press.double, press.held);
                    }
                }
                (PANEL_CLOSE, _) => {}
                _ => self.renaming = None,
            }
            return;
        }
        if self.props.is_some() {
            match what {
                PERMISSION => self.permit(i),
                PERMIT_INSIDE => {
                    if let Some(top) = self.props.as_ref().and_then(|p| p.paths.first().cloned()) {
                        self.work(Task::Permit(top));
                    }
                }
                RUNS => self.toggle_runs(),
                OPENS => {
                    let files = self.props.as_ref().map(|p| p.paths.clone()).unwrap_or_default();
                    self.picker = Some(Picker { files, search: Field::default(), always: true, first: 0 });
                }
                PANEL_CLOSE if i == 1 => {}
                _ => self.props = None,
            }
            return;
        }
        if let Some(conflict) = &mut self.conflict {
            match what {
                SAME => self.answer([Same::Both, Same::Replace, Same::Skip, Same::Merge].into_iter().find(|s| *s as usize == i).unwrap_or(Same::Both)),
                SAME_ALL => conflict.all = !conflict.all,
                _ => {}
            }
            return;
        }
        if let Some(choosing) = &mut self.choosing {
            match what {
                ACCEPT => return self.accept(),
                CANCEL => return self.cancel(),
                REPLACE => return self.accept(),
                FILTER => {
                    choosing.filter = (choosing.filter + 1) % choosing.filters.len().max(1);
                    return self.arrange();
                }
                NAME => {
                    choosing.replace = None;
                    choosing.name.press(press.along, press.double, press.held);
                    self.searching = false;
                    self.writing = None;
                    return;
                }
                _ => choosing.replace = None,
            }
        }
        if matches!(self.writing, Some((Writing::Compress(_), _))) {
            match what {
                ARCHIVE_KIND => return self.archive_kind = (self.archive_kind + 1) % ARCHIVE_KINDS.len(),
                ARCHIVE_LOCK => return self.archive_locked = !self.archive_locked,
                _ => {}
            }
        }
        let on_field = match (&self.writing, what, i) {
            (Some((Writing::Path, _)), PATH, _) => true,
            (Some(_), FIELD, 1) => true,
            (None, FIELD, 0) => true,
            _ => false,
        };
        if on_field {
            if press.button == Button::Right {
                self.field_menu(press.at, what == PATH);
                return;
            }
            if what == FIELD && i == 0 {
                self.searching = true;
            }
            if let Some(field) = self.field() {
                field.press(press.along, press.double, press.held);
            }
            return;
        }
        // What was written is kept, as when one goes on to something else.
        match &self.writing {
            Some((Writing::Path, _)) => self.writing = None,
            Some(_) => self.written(),
            None => {}
        }
        if what != FIELD {
            self.searching = false;
        }
        (self.held, self.only) = (None, None);
        match (what, press.button) {
            (ENTRY, Button::Left) if (press.double || self.single) && !press.held.ctrl && !press.held.shift => self.open(i),
            (ENTRY, Button::Left) => {
                self.trouble.clear();
                let chosen = self.entry(i).is_some_and(|e| self.chosen.contains(&e.path));
                // All of them may be about to be taken along.
                if chosen && !press.held.ctrl && !press.held.shift {
                    self.only = Some(i);
                } else {
                    self.choose(i, press.held);
                }
                self.held = Some((0.0, 0.0));
            }
            (ENTRY, Button::Right) => {
                if self.entry(i).is_some_and(|e| !self.chosen.contains(&e.path)) {
                    self.choose(i, Held::default());
                }
                self.open_menu(press.at, true);
            }
            (EMPTY, Button::Left) => {
                self.band_kept = if press.held.ctrl || press.held.shift { self.chosen.clone() } else { HashSet::new() };
                self.chosen = self.band_kept.clone();
                let at = (press.at.0 as f64, press.at.1 as f64);
                self.band = Some((at, at));
            }
            (EMPTY, Button::Right) => {
                self.chosen.clear();
                self.open_menu(press.at, false);
            }
            (PLACE, Button::Left) => match self.places[i].goal.clone() {
                Goal::Folder(path) => self.go(Where::Folder(path)),
                Goal::Recent => self.go(Where::Recent),
                Goal::Starred => self.go(Where::Starred),
                Goal::Trash => self.go(Where::Trash),
                Goal::Other => self.go(Where::Other),
                Goal::Closed(device) => self.beside(move || Found::Opened(places::udisks("mount", &device))),
            },
            (EJECT, Button::Left) => {
                // A window that looks at it keeps it in use.
                if matches!((&self.places[i].goal, &self.here), (Goal::Folder(a), Where::Folder(b)) if b.starts_with(a)) {
                    self.go(Where::Folder(places::home()));
                }
                if let Some(device) = self.places[i].device.clone() {
                    self.beside(move || Found::Opened(places::udisks("unmount", &device)));
                }
            }
            (PLACE, Button::Right) => self.place_menu(press.at, i),
            (PLACE, Button::Middle) => {
                self.place_at = i;
                self.act(Act::PlaceTab);
            }
            (ENTRY, Button::Middle) => {
                if let Some(path) = self.entry(i).filter(|e| e.folder && e.thrown.is_none()).map(|e| e.path.clone()) {
                    self.new_tab(Where::Folder(path));
                }
            }
            (_, Button::Back) => self.back(),
            (_, Button::Forward) => self.ahead(),
            (BACK, Button::Left) => self.back(),
            (AHEAD, Button::Left) => self.ahead(),
            (BACK, Button::Right) => self.history_menu(press.at, false),
            (AHEAD, Button::Right) => self.history_menu(press.at, true),
            (TAB, Button::Left) => self.to_tab(i),
            (TAB, Button::Right) => {
                self.to_tab(i);
                self.menu_at = press.at;
                let all = [(Act::SameTab, "New tab"), (Act::CloseOthers, "Close the others"), (Act::TabLeft, "Move left"), (Act::TabRight, "Move right"), (Act::TabOut, "Move to a new window")];
                self.menu = Some((press.at, all.into_iter().map(|(a, n)| (a, n.to_string())).collect()));
            }
            (TAB, Button::Middle) | (TAB_CLOSE, Button::Left) => self.close_tab(i),
            (TAB_LIST, Button::Left | Button::Right) => {
                self.keep_tab();
                let all = (0..self.tabs.len())
                    .map(|n| (Act::TabTo(n), format!("{}{}", if n == self.tab { "• " } else { "  " }, Self::name_of(&self.tabs[n].here))))
                    .collect();
                self.menu = Some((press.at, all));
            }
            (UP, Button::Left) => self.up(),
            (CRUMB, Button::Left) if i == 0 => self.folder_menu((press.at.0, press.at.1 + 12)),
            (CRUMB, Button::Left) => {
                let there = self.crumbs().swap_remove(i).1;
                self.go(Where::Folder(there));
            }
            (CRUMB, Button::Right) => {
                self.crumb = Some(self.crumbs().swap_remove(i).1);
                self.menu_at = press.at;
                let all = vec![(Act::CrumbWindow, "Open in New Window"), (Act::CrumbTab, "Open in New Tab"), (Act::CrumbProps, "Properties")];
                self.menu = Some((press.at, all.into_iter().map(|(a, n)| (a, n.to_string())).collect()));
            }
            (PATH, Button::Left) => self.write_address(),
            (PATH, Button::Right) => self.field_menu(press.at, true),
            (SEARCH_HOW, Button::Left | Button::Right) => {
                let back = press.button == Button::Right;
                let turn = |v: usize, n: usize| if back { (v + n - 1) % n } else { (v + 1) % n };
                match i {
                    0 => self.how.here_only = !self.how.here_only,
                    1 => self.how.when = turn(self.how.when, WHEN.len()),
                    2 => self.how.kind = turn(self.how.kind, KINDS.len()),
                    _ => self.how.contents = !self.how.contents,
                }
                self.arrange();
            }
            (VIEW, Button::Left) => self.set_view(if self.view == View::List { View::Grid } else { View::List }),
            (SIDE_BTN, Button::Left) => self.side_shown = !self.side_shown,
            (CONNECT, Button::Left) => self.act(Act::Server),
            (TRASH_EMPTY, Button::Left) => self.act(Act::EmptyTrash),
            (TOAST_UNDO, Button::Left) => {
                self.toast = None;
                self.act(Act::Undo);
            }
            (EXPAND, Button::Left) => self.expand(i, None),
            (SEARCH_BTN, Button::Left) => self.toggle_search(),
            (MAIN_MENU, Button::Left) => self.main_menu((press.at.0 - 130, press.at.1 + 14)),
            (VIEW_MENU, Button::Left) => self.view_menu((press.at.0 - 120, press.at.1 + 14)),
            (SORT, Button::Right) => self.column_menu(press.at),
            (SORT, Button::Left) => {
                let sort = if i == 0 { Sort::Name } else { COLUMNS[i - 1].0 };
                // The largest and the latest are what one looks for.
                self.down = if self.sort == sort { !self.down } else { matches!(sort, Sort::Size | Sort::Time | Sort::Used | Sort::Made) };
                self.sort = sort;
                self.arrange();
            }
            (YES, Button::Left) => {
                if let Some((_, task)) = self.asked.take() {
                    self.work(task);
                }
            }
            (NO, Button::Left) => self.asked = None,
            (STOP, Button::Left) => {
                if let Some(work) = &self.work {
                    work.stop.store(true, Relaxed);
                }
            }
            _ => {}
        }
    }

    fn drag(&mut self, spot: Spot, along: f64, by: (f64, f64)) {
        let on_field = matches!((&self.writing, spot), (Some((Writing::Path, _)), (PATH, _)) | (Some(_), (FIELD, 1)))
            || self.writing.is_none() && self.searching && spot == (FIELD, 0);
        if on_field {
            if let Some(field) = self.field() {
                field.drag(along);
            }
            return;
        }
        if spot.0 == EMPTY {
            if let Some((_, to)) = self.band.as_mut() {
                (to.0, to.1) = (to.0 + by.0 / lemnis_pixels::UNIT as f64, to.1 + by.1 / lemnis_pixels::UNIT as f64);
                self.band_choose();
            }
            return;
        }
        let Some((x, y)) = self.held.as_mut().filter(|_| spot.0 == ENTRY) else { return };
        (*x, *y) = (*x + by.0, *y + by.1);
        if x.abs().max(y.abs()) < 8.0 || self.here == Where::Trash {
            return;
        }
        (self.held, self.only) = (None, None);
        let chosen = self.all_chosen();
        let Some(first) = chosen.first() else { return };
        let name = if chosen.len() == 1 { font::fit(&first.name, 120) } else { format!("{} things", chosen.len()) };
        let mut picture = Image::new(font::width(&name) + 24, 18);
        let (w, h) = (picture.width, picture.height);
        picture.fill(0, 0, w, h, 0x17141f);
        picture.fill(1, 1, w - 2, h - 2, 0xf5f2fb);
        sign(&mut picture, first, 3, 2);
        font::write(&mut picture, &name, 19, 6, 0x17141f);
        self.dragged = self.chosen_paths();
        self.wants.push(Want::Drag(given(&self.dragged, "copy"), picture));
    }

    fn released(&mut self, _: Spot) {
        self.held = None;
        self.band = None;
        if let Some(row) = self.only.take() {
            self.choose(row, Held::default());
        }
    }

    fn typed(&mut self, key: Key, held: Held) {
        if self.menu.take().is_some() {
            return;
        }
        if let Some(picker) = &mut self.picker {
            let before = picker.search.text.clone();
            match picker.search.typed(key, held) {
                field::Done::Escape => self.picker = None,
                field::Done::Enter => {
                    if let Some(first) = self.picked().first().copied() {
                        self.pick(first);
                    }
                }
                field::Done::Not if key == Key::Down || key == Key::PageDown => picker.first += 5,
                field::Done::Not if key == Key::Up || key == Key::PageUp => picker.first = picker.first.saturating_sub(5),
                done => {
                    if picker.search.text != before {
                        picker.first = 0;
                    }
                    self.field_done(done);
                }
            }
            return;
        }
        if self.renaming.is_some() {
            if key == Key::Tab {
                if let Some(r) = self.renaming.as_mut() {
                    r.at = if r.numbered { 0 } else { 1 - r.at.min(1) };
                }
                return;
            }
            if let Some(field) = self.field() {
                match field.typed(key, held) {
                    field::Done::Enter => self.rename_many(),
                    field::Done::Escape => self.renaming = None,
                    done => self.field_done(done),
                }
            }
            return;
        }
        if self.panel.is_some() {
            if matches!(key, Key::Escape | Key::Enter) {
                self.panel = None;
            }
            return;
        }
        if self.props.is_some() {
            if matches!(key, Key::Escape | Key::Enter) {
                self.props = None;
            }
            return;
        }
        if self.conflict.is_some() {
            match key {
                Key::Enter | Key::Letter('b' | 'k') => self.answer(Same::Both),
                Key::Letter('r') => self.answer(Same::Replace),
                Key::Letter('s') => self.answer(Same::Skip),
                Key::Letter('m') => self.answer(Same::Merge),
                Key::Letter('a') => {
                    if let Some(c) = self.conflict.as_mut() {
                        c.all = !c.all;
                    }
                }
                Key::Escape => self.conflict = None,
                _ => {}
            }
            return;
        }
        if self.asked.is_some() {
            match key {
                Key::Enter => self.press_yes(),
                Key::Escape => self.asked = None,
                _ => {}
            }
            return;
        }
        let naming = self.writing.is_none() && !self.searching && self.choosing.as_ref().is_some_and(|c| c.save);
        if naming && !matches!(key, Key::Up | Key::Down | Key::PageUp | Key::PageDown | Key::Tab) {
            let Some(c) = self.choosing.as_mut() else { return };
            let before = c.name.text.clone();
            let done = c.name.typed(key, held);
            if c.name.text != before {
                c.replace = None;
            }
            match done {
                field::Done::Enter => return self.accept(),
                field::Done::Escape => return self.cancel(),
                field::Done::Not => {}
                done => return self.field_done(done),
            }
        }
        if self.choosing.is_some() && key == Key::Escape && self.writing.is_none() && !self.searching && self.search.text.is_empty() {
            return self.cancel();
        }
        let folder = self.here_folder();
        if let Some((what, field)) = &mut self.writing {
            if key == Key::Tab && matches!(what, Writing::Path) {
                complete(field, folder.as_deref());
                return;
            }
            match field.typed(key, held) {
                field::Done::Enter => self.written(),
                field::Done::Escape => self.writing = None,
                done => self.field_done(done),
            }
            return;
        }
        if self.searching {
            let before = self.search.text.clone();
            match (key, self.search.typed(key, held)) {
                (_, field::Done::Enter) => {
                    self.searching = false;
                    if self.chosen.is_empty() && !self.shown.is_empty() {
                        self.open(0);
                    } else {
                        self.act(Act::Open);
                    }
                }
                (_, field::Done::Escape) => {
                    self.search = Field::default();
                    self.searching = false;
                    self.search_open = false;
                    self.arrange();
                }
                (Key::Up | Key::Down | Key::Home | Key::End, _) | (_, field::Done::Not) => {
                    self.searching = false;
                    self.search.choose(self.search.text.len()..self.search.text.len());
                    return self.typed(key, held);
                }
                (_, done) => self.field_done(done),
            }
            if self.search.text != before {
                self.changed_at = Instant::now();
                self.chosen.clear();
                (self.at, self.first) = (0, 0);
                self.arrange();
            }
            return;
        }
        self.trouble.clear();
        let at = self.at as isize;
        match key {
            Key::Letter('t' | 'T') if held.ctrl && held.shift => {
                if let Some(there) = self.closed.pop() {
                    self.new_tab(there);
                }
            }
            Key::Letter('t' | 'T') if held.ctrl => self.new_tab(self.here.clone()),
            Key::Letter('w' | 'W') if held.ctrl => self.close_tab(self.tab),
            Key::Letter('d' | 'D') if held.ctrl => self.act(Act::Bookmark),
            Key::Letter(',') if held.ctrl => self.act(Act::Preferences),
            Key::Letter('?' | '/') if held.ctrl => self.act(Act::Shortcuts),
            Key::PageUp if held.ctrl && held.shift => self.move_tab(-1),
            Key::PageDown if held.ctrl && held.shift => self.move_tab(1),
            Key::PageUp if held.ctrl => self.to_tab((self.tab + self.tabs.len() - 1) % self.tabs.len()),
            Key::PageDown if held.ctrl => self.to_tab((self.tab + 1) % self.tabs.len()),
            Key::Letter(c @ '1'..='9') if held.alt => self.to_tab(c as usize - '1' as usize),
            Key::Letter('0') if held.alt => self.to_tab(self.tabs.len() - 1),
            Key::F9 => self.side_shown = !self.side_shown,
            Key::F10 if held.shift => {
                if !self.chosen.is_empty() {
                    let at = self.entry_area(self.at).map_or((self.side() + 40, self.top() + 20), |a| (a.x + 40, a.y + 10));
                    self.open_menu(at, true);
                } else {
                    self.open_menu((self.side() + 40, self.top() + 30), false);
                }
            }
            Key::Letter('1') if held.ctrl => self.set_view(View::List),
            Key::Letter('2') if held.ctrl => self.set_view(View::Grid),
            Key::Letter('+' | '=') if held.ctrl => self.zoom_by(1),
            Key::Letter('-') if held.ctrl => self.zoom_by(-1),
            Key::Letter('0') if held.ctrl => self.zoom_by(2 - self.zoom as isize),
            Key::Right if self.view == View::List && !held.alt && self.expandable && matches!(self.here, Where::Folder(_)) => {
                let row = self.at;
                match self.entry(row).filter(|e| e.folder) {
                    Some(e) if !self.expanded.contains(&e.path) => self.expand(row, Some(true)),
                    Some(_) => self.step(at + 1, held),
                    None => {}
                }
            }
            Key::Left if self.view == View::List && !held.alt && self.expandable && matches!(self.here, Where::Folder(_)) => {
                let row = self.at;
                match self.entry(row) {
                    Some(e) if e.folder && self.expanded.contains(&e.path) => self.expand(row, Some(false)),
                    Some(Entry { parent: Some(parent), .. }) => {
                        if let Some(up) = self.shown.iter().position(|i| self.all[*i].path == *parent) {
                            self.step(up as isize, held);
                        }
                    }
                    _ => {}
                }
            }
            Key::Left if self.view == View::Grid && !held.alt => self.step(at - 1, held),
            Key::Right if self.view == View::Grid && !held.alt => self.step(at + 1, held),
            Key::Up if self.view == View::Grid && !held.alt => self.step(at - self.across as isize, held),
            Key::Down if self.view == View::Grid => self.step(at + self.across as isize, held),
            // Of Turkish keyboards, the I key says ı.
            Key::Letter(c) if held.ctrl => match if c == 'ı' || c == 'İ' { 'i' } else { c.to_ascii_lowercase() } {
                'c' => self.act(Act::Copy),
                'x' => self.act(Act::Cut),
                'v' => self.act(Act::Paste),
                'a' => self.act(Act::All),
                'h' => self.act(Act::Hidden),
                'n' if held.shift => self.act(Act::NewFolder),
                'n' => {
                    let here = self.folder().map(|p| p.as_os_str().into());
                    let own = std::env::current_exe().unwrap_or_else(|_| "lemnis-own".into());
                    self.start(&own.to_string_lossy(), &[vec!["files".into()], here.into_iter().collect()].concat(), None);
                }
                'l' => self.write_address(),
                'z' if held.shift => self.act(Act::Redo),
                'z' => self.act(Act::Undo),
                'y' => self.act(Act::Redo),
                'm' if held.shift => self.act(Act::Link),
                'm' => self.act(Act::PasteLink),
                '.' => self.act(Act::Terminal),
                'f' if held.shift => {
                    self.how.here_only = false;
                    self.search_open = true;
                    self.searching = true;
                }
                'i' if held.shift => self.act(Act::Invert),
                'i' => self.act(Act::Properties),
                's' => self.act(Act::Matching),
                _ => {}
            },
            Key::Letter('/' | '~') if !held.alt && !held.ctrl && self.folder().is_some() && self.search.text.is_empty() => {
                let Key::Letter(c) = key else { return };
                self.writing = Some((Writing::Path, Field::new(&c.to_string())));
            }
            Key::Home if held.alt => self.go(Where::Folder(places::home())),
            Key::Down if held.alt => self.act(Act::Open),
            Key::Left if held.alt => self.back(),
            Key::Right if held.alt => self.ahead(),
            Key::Up if held.alt => self.up(),
            Key::Up => self.step(at - 1, held),
            Key::Down => self.step(at + 1, held),
            Key::PageUp => self.step(at - self.rows as isize, held),
            Key::PageDown => self.step(at + self.rows as isize, held),
            Key::Home => self.step(0, held),
            Key::End => self.step(isize::MAX, held),
            Key::Enter if self.chosen.is_empty() && !self.shown.is_empty() && !self.search.text.is_empty() => self.open(0),
            Key::Enter if held.alt => self.act(Act::Properties),
            Key::Enter => self.act(Act::Open),
            Key::Delete if held.shift || self.here == Where::Trash => self.act(Act::Erase),
            Key::Delete => self.act(Act::Trash),
            Key::F2 => self.act(Act::Rename),
            Key::F5 => self.read(),
            Key::Back if self.search.text.is_empty() => self.up(),
            Key::Back => {
                self.searching = true;
                self.search_open = true;
                return self.typed(key, held);
            }
            Key::Escape if !self.search.text.is_empty() || self.search_open => {
                self.search = Field::default();
                self.search_open = false;
                self.searching = false;
                self.arrange();
            }
            Key::Escape => self.chosen.clear(),
            Key::Letter('f' | 'F') if held.ctrl => {
                self.search_open = true;
                self.searching = true;
            }
            Key::Letter(c) if !held.alt && (c != ' ' || !self.search.text.is_empty()) => {
                self.searching = true;
                self.search_open = true;
                let end = self.search.text.len();
                self.search.choose(end..end);
                return self.typed(key, held);
            }
            _ => {}
        }
    }

    fn wheel(&mut self, steps: f64, at: (i32, i32), held: Held) {
        if self.panel == Some(Panel::Shortcuts) {
            self.panel_first = (self.panel_first as f64 + steps.signum() * 3.0).max(0.0) as usize;
            return;
        }
        if held.ctrl && self.view == View::Grid {
            return self.zoom_by(if steps < 0.0 { 1 } else { -1 });
        }
        if at.0 > self.side() && self.menu.is_none() {
            let across = self.across.max(1);
            let rows = scrolled(self.first / across, steps, self.rows / across, self.shown.len().div_ceil(across));
            self.first = rows * across;
        }
    }

    fn heard(&mut self) -> bool {
        let mut new = self.work.is_some() | self.thumbs.heard();
        if self.toast.as_ref().is_some_and(|(_, t)| t.elapsed() > Duration::from_secs(7)) {
            self.toast = None;
            new = true;
        }
        let how = self.how_now();
        if how != self.searched {
            if how.text != self.searched.text && how.text.len() > 1 && self.changed_at.elapsed() < Duration::from_millis(250) {
                // Still being written.
            } else {
                self.seek();
                self.arrange();
                new = true;
            }
        }
        while let Ok(found) = self.found.try_recv() {
            new = true;
            match found {
                Found::Work(done) => {
                    self.work = None;
                    let task = self.task.take();
                    if let (Some(Task::Trash(paths)), None) = (&task, &done.trouble) {
                        let said = match paths.as_slice() {
                            [one] => format!("“{}” moved to trash", one.file_name().unwrap_or_default().to_string_lossy()),
                            all => format!("{} files moved to trash", all.len()),
                        };
                        self.toast = Some((said, Instant::now()));
                    }
                    if let Some(trouble) = done.trouble {
                        if let (true, Some(task @ Task::Extract { .. })) = (trouble.contains(work::LOCKED), task) {
                            self.writing = Some((Writing::Password(task), Field::secret()));
                        } else {
                            self.trouble = trouble;
                        }
                    }
                    if !done.steps.is_empty() {
                        match self.undoing.take() {
                            Some(false) => self.redo.push(done.steps),
                            Some(true) => self.undo.push(done.steps),
                            None => {
                                self.undo.push(done.steps);
                                self.redo.clear();
                            }
                        }
                    }
                    self.undoing = None;
                    let here = self.folder().map(Path::to_path_buf);
                    self.awaited = done.made.into_iter().filter(|p| p.parent() == here.as_deref()).collect();
                    self.read();
                    self.awaited.clear();
                    if !self.later.is_empty() {
                        let next = self.later.remove(0);
                        self.work(next);
                    }
                }
                Found::Apps(apps) => self.apps = apps,
                Found::Deep(count, found, end) if count == self.search_count => {
                    let there: HashSet<PathBuf> = self.all.iter().filter(|e| e.deep).map(|e| e.path.clone()).collect();
                    self.all.extend(found.into_iter().filter(|e| !there.contains(&e.path)));
                    self.seeking &= !end;
                    self.arrange();
                }
                Found::Deep(..) => {}
                Found::Counted(id, bytes, many, done) => {
                    if let Some(props) = self.props.as_mut().filter(|p| p.id == id) {
                        props.count = (bytes, many, done);
                    }
                }
                Found::Destination(moves, paths, Some(to)) => self.transfer(moves, paths, to),
                Found::Destination(..) => {}
                Found::ExtractInto(archive, Some(to)) => self.work(Task::Extract { archive, to, password: None }),
                Found::ExtractInto(..) => {}
                Found::Disks(disks) => self.disks = disks,
                Found::Opened(Err(e)) => self.trouble = e,
                Found::Opened(Ok(())) => {}
                Found::Connected(Err(e)) => self.trouble = e,
                Found::Connected(Ok(path)) => {
                    self.trouble.clear();
                    self.places = places::all(&self.disks);
                    self.go(Where::Folder(path));
                }
            }
        }
        let places = places::all(&self.disks);
        if places != self.places {
            self.places = places;
            new = true;
        }
        let stamp = places::stamp();
        if stamp != self.disks_stamp {
            self.disks_stamp = stamp;
            self.beside(|| Found::Disks(places::disks()));
        }
        if self.folder().is_some() && self.changed() != self.stamp {
            self.read();
            new = true;
        }
        new
    }

    fn every(&self) -> Option<Duration> {
        if self.toast.is_some() {
            return Some(Duration::from_millis(300));
        }
        let waiting = self.how_now() != self.searched;
        Some(Duration::from_millis(if waiting { 120 } else { 700 }))
    }

    fn wants(&mut self) -> Vec<Want> {
        std::mem::take(&mut self.wants)
    }

    fn takes(&self) -> (&'static [&'static str], bool) {
        if self.writing.is_some() || self.searching || self.picker.is_some() || self.renaming.is_some() || self.choosing.as_ref().is_some_and(|c| c.save) {
            return (window::TEXT, false);
        }
        (&["x-special/gnome-copied-files", "text/uri-list"], true)
    }

    fn keys_held(&mut self, held: Held) {
        self.drop_keys = held;
    }

    fn given(&mut self, kind: &'static str, data: Vec<u8>, at: Option<(i32, i32)>) {
        let text = String::from_utf8_lossy(&data);
        if kind.starts_with("text/plain") || kind == "UTF8_STRING" {
            let searching = self.writing.is_none() && self.searching;
            if let Some(field) = self.field() {
                field.paste(&text);
                if searching {
                    self.arrange();
                }
            }
            return;
        }
        let paths: Vec<PathBuf> = text.lines().filter_map(work::from_link).collect();
        let Some(to) = at.map_or_else(|| self.folder().map(Path::to_path_buf), |at| self.folder_at(at)) else { return };
        // Own things are moved from place to place, others' stay where they are.
        let keys = std::mem::take(&mut self.drop_keys);
        let own = at.is_some() && !self.dragged.is_empty() && paths == self.dragged;
        self.dragged.clear();
        if paths.is_empty() || own && !keys.ctrl && !keys.alt && paths.iter().all(|p| p.parent() == Some(&to)) || own && paths.contains(&to) {
            return;
        }
        let moves = if at.is_some() && keys.ctrl { false } else if at.is_some() && keys.shift { true } else { own || at.is_none() && text.starts_with("cut\n") };
        if at.is_some() && keys.alt && !keys.ctrl && !keys.shift {
            self.paste_as = Some(PasteAs::Link);
        }
        match self.paste_as.take() {
            Some(PasteAs::Link) => self.work(Task::Link(paths, to)),
            Some(PasteAs::Into(folder)) => self.transfer(moves, paths, folder),
            None => self.transfer(moves, paths, to),
        }
    }
}

impl Files {
    fn press_yes(&mut self) {
        if let Some((_, task)) = self.asked.take() {
            self.work(task);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::window::App as _;

    #[test]
    fn found_in_folders_inside() {
        let top = std::env::temp_dir().join(format!("lemnis-seek-{}", std::process::id()));
        let _ = fs::remove_dir_all(&top);
        fs::create_dir_all(top.join("Inner/deep")).unwrap();
        fs::write(top.join("Inner/deep/findme.txt"), "a needle in it").unwrap();
        fs::write(top.join("top.txt"), "needle").unwrap();
        let mut files = Files::new(Wake::for_test(), vec![top.clone().into()]);
        let names = |f: &Files| f.shown.iter().map(|i| f.all[*i].name.clone()).collect::<Vec<_>>();
        let wait = |f: &mut Files| for _ in 0..40 {
            std::thread::sleep(Duration::from_millis(25));
            f.heard();
        };
        files.search = Field::new("findme");
        files.changed_at = Instant::now() - Duration::from_secs(1);
        wait(&mut files);
        assert_eq!(names(&files), ["findme.txt"]);
        files.search = Field::new("needle");
        files.how.contents = true;
        wait(&mut files);
        let mut found = names(&files);
        found.sort();
        assert_eq!(found, ["findme.txt", "top.txt"]);
        files.how.kind = 3;
        files.arrange();
        assert!(names(&files).is_empty());
        fs::remove_dir_all(top).unwrap();
    }

    #[test]
    fn who_may_do_what() {
        let file = std::env::temp_dir().join(format!("lemnis-permit-{}", std::process::id()));
        fs::write(&file, "x").unwrap();
        fs::set_permissions(&file, fs::Permissions::from_mode(0o644)).unwrap();
        let mut files = Files::new(Wake::for_test(), vec![std::env::temp_dir().into()]);
        files.props = Some(Props { paths: vec![file.clone()], count: (0, 0, true), id: 0 });
        let mode = || file.metadata().unwrap().permissions().mode() & 0o777;
        files.permit(2);
        assert_eq!(mode(), 0o646);
        files.permit(2);
        assert_eq!(mode(), 0o640);
        files.toggle_runs();
        assert_eq!(mode(), 0o750);
        files.permit(1);
        assert_eq!(mode(), 0o770, "the group may write, and still run it");
        fs::remove_file(file).unwrap();
    }

    #[test]
    fn numbered_names() {
        assert_eq!(numbered("{name} {1}", "IMG", 3, 12), "IMG 3");
        assert_eq!(numbered("Photo {001}", "x", 3, 12), "Photo 003");
        assert_eq!(numbered("{01}", "x", 9, 120), "009");
        assert_eq!(numbered("{5} {x}", "x", 2, 3), "6 {x}");
    }

    #[test]
    fn sizes() {
        assert_eq!([sized(0), sized(999), sized(1500), sized(25_000_000), sized(3_200_000_000_000)], ["0 bytes", "999 bytes", "1.5 kB", "25.0 MB", "3.2 TB"]);
    }

    #[test]
    fn copied_files_are_understood_again() {
        let paths = vec![PathBuf::from("/a b/ç"), PathBuf::from("/c")];
        for (_, data) in &given(&paths, "cut")[..2] {
            let text = String::from_utf8_lossy(data).into_owned();
            assert_eq!(text.lines().filter_map(work::from_link).collect::<Vec<_>>(), paths);
        }
    }
}

#[cfg(test)]
mod media_tests {
    use super::*;

    #[test]
    fn a_sound_tells_its_length() {
        if Command::new("ffprobe").arg("-version").output().is_err() {
            return;
        }
        // One second of silence, as a WAV made here.
        let rate = 8000u32;
        let mut wav = Vec::new();
        wav.extend(b"RIFF");
        wav.extend((36 + rate).to_le_bytes());
        wav.extend(b"WAVEfmt ");
        wav.extend(16u32.to_le_bytes());
        wav.extend([1, 0, 1, 0]);
        wav.extend(rate.to_le_bytes());
        wav.extend(rate.to_le_bytes());
        wav.extend([1, 0, 8, 0]);
        wav.extend(b"data");
        wav.extend(rate.to_le_bytes());
        wav.extend(vec![128u8; rate as usize]);
        let file = std::env::temp_dir().join(format!("lemnis-media-{}.wav", std::process::id()));
        fs::write(&file, wav).unwrap();
        let rows = media_of(&file);
        fs::remove_file(file).unwrap();
        assert_eq!(rows.first().map(|r| r.0.as_str()), Some("Length"));
        assert_eq!(rows[0].1, "0:01");
    }
}
