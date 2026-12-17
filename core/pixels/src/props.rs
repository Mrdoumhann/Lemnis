//! All of a theme that can be set, in one table: how it is written in a file,
//! what the editor calls it and shows it as, and what it starts as. The
//! drawing reads these; a new knob is a new line here.

/// Numbers beyond those a theme began with; see the table for each.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Num {
    Radius,
    BarHeight,
    FrameWidth,
    ButtonSize,
    ButtonsSide,
    TabSlant,
    TabStripes,
    TitleSize,
    ShadowOffset,
    ShadowSoft,
    DockKind,
    DockTile,
    DockRow,
    DockName,
    DockMargin,
    MenuRow,
    NoticeWidth,
}

pub const NUMS: usize = Num::NoticeWidth as usize + 1;

/// In the order of Num.
pub const NUM_DEFAULTS: [i32; NUMS] = [5, 16, 1, 11, 0, 50, 3, 100, 4, 0, 0, 38, 42, 15, 6, 20, 220];

/// Colours that follow from the others until they are set.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Tone {
    On,
    BarFace,
    BarText,
    BarFaceIdle,
    BarTextIdle,
    Tab,
    TabIdle,
    Frame,
    FrameIdle,
    Close,
    ButtonHover,
    Chosen,
    Shadow,
    Band,
    DockBack,
    DockText,
    DockDim,
    DockAccent,
    DockLine,
    DockStripe,
    DockHover,
    CardHead,
    CardBack,
    CardText,
    CardDim,
    CardBorder,
    FootText,
    Urgent,
    Selected,
    ShelfBack,
    ShelfGrid,
    Search,
    SearchHint,
    BoxText,
    Arrow,
    SideBack,
    Button,
    ButtonEdge,
    Folder,
    /// The six colours a note can be.
    Note0,
    Note1,
    Note2,
    Note3,
    Note4,
    Note5,
}

pub const TONES: usize = Tone::Note5 as usize + 1;

/// Of a tone that was not set.
pub const AUTO: u32 = 1 << 24;

/// Which of a theme's values a knob is.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum What {
    Style,
    Mark,
    Canvas,
    Blend,
    Fit,
    Over,
    Centred,
    Shadow,
    Edges,
    Corner,
    Spacing,
    Weight,
    FontSize,
    Num(Num),
    Tone(Tone),
    /// One of the nine colours all else follows from, by name.
    Base(&'static str),
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Kind {
    /// One of a few: as written, and as shown.
    Choice(&'static [(&'static str, &'static str)]),
    /// One of a few numbers, each with a name.
    Steps(&'static [(i32, &'static str)]),
    /// From, to, in steps of, and what it is counted in.
    Number(i32, i32, i32, &'static str),
    Colour,
}

/// Where in the editor.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Part {
    Window,
    Dock,
    Cards,
    Apps,
    Canvas,
    Text,
    Colours,
}

pub const PARTS: [(Part, &str); 7] = [
    (Part::Colours, "Colours"),
    (Part::Window, "Window"),
    (Part::Dock, "Dock"),
    (Part::Cards, "Menus"),
    (Part::Apps, "Apps"),
    (Part::Text, "Text"),
    (Part::Canvas, "Canvas"),
];

#[derive(Debug, Clone, Copy)]
pub struct Prop {
    pub key: &'static str,
    pub label: &'static str,
    pub part: Part,
    pub what: What,
    pub kind: Kind,
}

const fn prop(key: &'static str, label: &'static str, part: Part, what: What, kind: Kind) -> Prop {
    Prop { key, label, part, what, kind }
}

const fn tone(key: &'static str, label: &'static str, part: Part, tone: Tone) -> Prop {
    prop(key, label, part, What::Tone(tone), Kind::Colour)
}

const fn number(key: &'static str, label: &'static str, part: Part, num: Num, from: i32, to: i32, unit: &'static str) -> Prop {
    prop(key, label, part, What::Num(num), Kind::Number(from, to, 1, unit))
}

const fn base(key: &'static str, label: &'static str) -> Prop {
    prop(key, label, Part::Colours, What::Base(key), Kind::Colour)
}

const NO_YES: &[(&str, &str)] = &[("no", "No"), ("yes", "Yes")];

use Part::{Apps, Canvas, Cards, Colours, Dock, Text, Window};

pub const PROPS: &[Prop] = &[
    // ---- the colours all else follows from ----
    base("accent", "Accent"),
    base("surface", "Window"),
    base("text", "Text"),
    base("dim", "Faint text"),
    base("line", "Lines"),
    base("ink", "Ink"),
    base("ground", "Canvas"),
    base("ground2", "Canvas 2"),
    base("dot", "Pattern"),
    tone("on-accent", "On accent", Colours, Tone::On),
    tone("chosen", "Chosen", Colours, Tone::Chosen),
    tone("urgent", "Urgent", Colours, Tone::Urgent),
    // ---- windows ----
    prop("style", "Frame", Window, What::Style, Kind::Choice(&[("line", "Line"), ("classic", "Classic"), ("console", "Console"), ("cartridge", "Cartridge")])),
    prop("edges", "Edges", Window, What::Edges, Kind::Choice(&[("pixel", "Pixel"), ("sharp", "Sharp"), ("round", "Round")])),
    number("radius", "Roundness", Window, Num::Radius, 0, 16, "px"),
    prop("corner", "Steps", Window, What::Corner, Kind::Steps(&[(0, "Square"), (1, "One"), (2, "Two")])),
    number("bar-height", "Bar height", Window, Num::BarHeight, 14, 32, "px"),
    number("frame-width", "Line width", Window, Num::FrameWidth, 1, 4, "px"),
    number("button-size", "Buttons", Window, Num::ButtonSize, 9, 18, "px"),
    prop("buttons", "Buttons at", Window, What::Num(Num::ButtonsSide), Kind::Choice(&[("right", "Right"), ("left", "Left")])),
    prop("centred", "Title", Window, What::Centred, Kind::Choice(&[("no", "Left"), ("yes", "Centre")])),
    prop("mark", "In use", Window, What::Mark, Kind::Choice(&[("lines", "Lines"), ("filled", "Filled"), ("handles", "Corners"), ("nothing", "Nothing")])),
    number("tab-slant", "Tab slant", Window, Num::TabSlant, 0, 100, "%"),
    number("tab-stripes", "Stripes", Window, Num::TabStripes, 0, 6, ""),
    prop("shadow", "Shadow", Window, What::Shadow, Kind::Choice(&[("no", "None"), ("yes", "On")])),
    number("shadow-offset", "Shadow far", Window, Num::ShadowOffset, 0, 16, "px"),
    number("shadow-soft", "Shadow soft", Window, Num::ShadowSoft, 0, 32, "px"),
    tone("shadow-colour", "Shadow", Window, Tone::Shadow),
    tone("bar-face", "Bar", Window, Tone::BarFace),
    tone("bar-text", "Title", Window, Tone::BarText),
    tone("bar-face-idle", "Bar, idle", Window, Tone::BarFaceIdle),
    tone("bar-text-idle", "Title, idle", Window, Tone::BarTextIdle),
    tone("tab", "Tab", Window, Tone::Tab),
    tone("tab-idle", "Tab, idle", Window, Tone::TabIdle),
    tone("frame", "Line", Window, Tone::Frame),
    tone("frame-idle", "Line, idle", Window, Tone::FrameIdle),
    tone("close", "Close", Window, Tone::Close),
    tone("button-hover", "Button", Window, Tone::ButtonHover),
    // ---- the dock ----
    prop("dock", "Shape", Dock, What::Num(Num::DockKind), Kind::Choice(&[("auto", "By frame"), ("band", "Band"), ("panel", "Panel")])),
    number("dock-tile", "App width", Dock, Num::DockTile, 36, 64, "px"),
    number("dock-height", "Height", Dock, Num::DockRow, 38, 60, "px"),
    number("dock-name", "Name band", Dock, Num::DockName, 12, 24, "px"),
    number("dock-margin", "From edge", Dock, Num::DockMargin, 0, 24, "px"),
    tone("dock-back", "Back", Dock, Tone::DockBack),
    tone("dock-text", "Text", Dock, Tone::DockText),
    tone("dock-dim", "Faint", Dock, Tone::DockDim),
    tone("dock-accent", "Marks", Dock, Tone::DockAccent),
    tone("dock-line", "Lines", Dock, Tone::DockLine),
    tone("dock-stripe", "Stripes", Dock, Tone::DockStripe),
    tone("dock-hover", "Pointed", Dock, Tone::DockHover),
    tone("band", "Name band", Dock, Tone::Band),
    // ---- menus and cards ----
    number("menu-row", "Row height", Cards, Num::MenuRow, 16, 32, "px"),
    number("notice-width", "Notices", Cards, Num::NoticeWidth, 180, 320, "px"),
    tone("card-head", "Head", Cards, Tone::CardHead),
    tone("card-back", "Back", Cards, Tone::CardBack),
    tone("card-text", "Text", Cards, Tone::CardText),
    tone("card-dim", "Faint", Cards, Tone::CardDim),
    tone("card-line", "Line", Cards, Tone::CardBorder),
    tone("card-chosen", "Chosen row", Cards, Tone::Selected),
    tone("foot-text", "Foot text", Cards, Tone::FootText),
    tone("shelf-back", "Shelf", Cards, Tone::ShelfBack),
    tone("shelf-grid", "Shelf grid", Cards, Tone::ShelfGrid),
    tone("search", "Search", Cards, Tone::Search),
    tone("search-hint", "Hint", Cards, Tone::SearchHint),
    tone("box-text", "App names", Cards, Tone::BoxText),
    tone("arrow", "Arrows", Cards, Tone::Arrow),
    // ---- apps ----
    tone("side-back", "Side", Apps, Tone::SideBack),
    tone("button", "Button", Apps, Tone::Button),
    tone("button-line", "Its line", Apps, Tone::ButtonEdge),
    tone("folder", "Folders", Apps, Tone::Folder),
    tone("note-1", "Note colour 1", Apps, Tone::Note0),
    tone("note-2", "Note colour 2", Apps, Tone::Note1),
    tone("note-3", "Note colour 3", Apps, Tone::Note2),
    tone("note-4", "Note colour 4", Apps, Tone::Note3),
    tone("note-5", "Note colour 5", Apps, Tone::Note4),
    tone("note-6", "Note colour 6", Apps, Tone::Note5),
    // ---- words ----
    prop("font-size", "Size", Text, What::FontSize, Kind::Number(70, 150, 5, "%")),
    number("title-size", "Titles", Text, Num::TitleSize, 70, 180, "%"),
    // ---- the canvas ----
    prop("canvas", "Pattern", Canvas, What::Canvas, Kind::Choice(&[("plain", "Plain"), ("dots", "Dots"), ("crosses", "Crosses"), ("lines", "Lines"), ("board", "Board"), ("slants", "Slants"), ("rain", "Digital rain")])),
    prop("spacing", "Spacing", Canvas, What::Spacing, Kind::Steps(&[(1, "Near"), (2, "Far"), (4, "Farther")])),
    prop("weight", "Marks", Canvas, What::Weight, Kind::Steps(&[(0, "Usual"), (1, "Thin"), (2, "Middle"), (3, "Thick")])),
    prop("blend", "Blend", Canvas, What::Blend, Kind::Choice(&[("none", "None"), ("down", "Down"), ("across", "Across"), ("corner", "Corner")])),
    prop("fit", "Picture fits", Canvas, What::Fit, Kind::Choice(&[("fill", "Fill"), ("whole", "Whole"), ("middle", "Middle")])),
    prop("over", "Pattern on it", Canvas, What::Over, Kind::Choice(NO_YES)),
];
