//! The signs of apps that stay without a window, beside the clock. Apps show
//! them over the bus as StatusNotifierItem, and their lists as
//! com.canonical.dbusmenu, which is what they have for every desktop.

use std::{collections::HashMap, time::Duration};

use lemnis_pixels::{icon, Image};
use smithay::reexports::calloop::channel::{self, Sender};

use crate::{bus::{Bus, Message, Wrong}, menu, state::Lemnis};

const WATCHER: &str = "org.kde.StatusNotifierWatcher";
const WATCHER_C: &std::ffi::CStr = c"org.kde.StatusNotifierWatcher";
const ITEM: &str = "org.kde.StatusNotifierItem";
const MENU: &str = "com.canonical.dbusmenu";
const PROPERTIES: &str = "org.freedesktop.DBus.Properties";
const DRIVER: &str = "org.freedesktop.DBus";
const PATIENCE: Duration = Duration::from_secs(2);
/// More than any dock has room for, and more rows than any list should have.
const MOST: usize = 16;
const ROWS: usize = 60;

const INTROSPECT: &str = r#"<!DOCTYPE node PUBLIC "-//freedesktop//DTD D-BUS Object Introspection 1.0//EN" "http://www.freedesktop.org/standards/dbus/1.0/introspect.dtd">
<node><interface name="org.kde.StatusNotifierWatcher">
<method name="RegisterStatusNotifierItem"><arg type="s" direction="in"/></method>
<method name="RegisterStatusNotifierHost"><arg type="s" direction="in"/></method>
<property name="RegisteredStatusNotifierItems" type="as" access="read"/>
<property name="IsStatusNotifierHostRegistered" type="b" access="read"/>
<property name="ProtocolVersion" type="i" access="read"/>
<signal name="StatusNotifierItemRegistered"><arg type="s"/></signal>
<signal name="StatusNotifierItemUnregistered"><arg type="s"/></signal>
<signal name="StatusNotifierHostRegistered"/>
</interface></node>"#;

#[derive(Debug, Clone)]
pub struct Item {
    /// Who it is on the bus, and where.
    pub name: String,
    pub path: String,
    pub title: String,
    pub icon: Option<Image>,
    /// Its list, if it says where it is.
    pub menu: Option<String>,
    /// A press is for the list.
    pub only_menu: bool,
    pub hidden: bool,
}

impl Item {
    fn key(&self) -> String {
        format!("{}{}", self.name, self.path)
    }
}

/// A row of an app's list.
#[derive(Debug, Clone, PartialEq)]
pub struct Row {
    pub id: i32,
    pub text: String,
    pub enabled: bool,
}

pub enum Heard {
    Items(Vec<Item>),
    Rows(Item, Vec<Row>),
}

pub struct Tray {
    pub items: Vec<Item>,
    /// The list that is up, and whose it is.
    pub rows: Vec<Row>,
    pub of: Option<Item>,
    /// Where lists that were asked for come to.
    tell: Sender<Heard>,
}

pub fn listen(state: &mut Lemnis) -> Result<(), Box<dyn std::error::Error>> {
    let (tell, told) = channel::channel();
    state.handle.insert_source(told, |event, _, state| {
        if let channel::Event::Msg(heard) = event {
            state.hear_tray(heard);
        }
    })?;
    state.tray = Some(Tray { items: Vec::new(), rows: Vec::new(), of: None, tell: tell.clone() });
    std::thread::Builder::new().name("tray".into()).spawn(move || {
        if let Err(e) = follow(&tell) {
            tracing::warn!("apps cannot show signs: {e}");
        }
    })?;
    Ok(())
}

fn follow(tell: &Sender<Heard>) -> Result<(), Wrong> {
    let bus = Bus::session(Some(WATCHER), PATIENCE)?;
    bus.watch("type='signal',sender='org.freedesktop.DBus',member='NameOwnerChanged'")?;
    bus.watch(&format!("type='signal',interface='{ITEM}'"))?;
    let mut items: Vec<Item> = Vec::new();
    let mut pictures = None;
    loop {
        let Some(message) = bus.next()? else {
            bus.flush();
            bus.wait()?;
            continue;
        };
        let mut changed = false;
        if message.is(WATCHER_C, c"RegisterStatusNotifierItem") {
            let service = message.text()?;
            let (sender, _) = message.from();
            // Some give where it is, and mean themselves; others who they are.
            let (name, path) = match service.starts_with('/') {
                true => (sender, service),
                false => (service, "/StatusNotifierItem".into()),
            };
            bus.answer(&message, |_| Ok(()))?;
            bus.flush();
            items.retain(|i| i.name != name || i.path != path);
            if items.len() < MOST {
                let pictures = pictures.get_or_insert_with(finder);
                let item = read(&bus, name, path, pictures);
                bus.signal(c"/StatusNotifierWatcher", WATCHER_C, c"StatusNotifierItemRegistered", |m| m.add_text(&item.key()));
                items.push(item);
                changed = true;
            }
        } else if message.is(WATCHER_C, c"RegisterStatusNotifierHost") {
            bus.answer(&message, |_| Ok(()))?;
        } else if message.is(c"org.freedesktop.DBus.Properties", c"Get") {
            let (_, property) = (message.text()?, message.text()?);
            bus.answer(&message, |m| value(m, &property, &items))?;
        } else if message.is(c"org.freedesktop.DBus.Properties", c"GetAll") {
            bus.answer(&message, |m| {
                m.open(b'a', c"{sv}")?;
                for property in ["RegisteredStatusNotifierItems", "IsStatusNotifierHostRegistered", "ProtocolVersion"] {
                    m.open(b'e', c"sv")?;
                    m.add_text(property)?;
                    value(m, property, &items)?;
                    m.close()?;
                }
                m.close()
            })?;
        } else if message.is(c"org.freedesktop.DBus.Introspectable", c"Introspect") {
            bus.answer(&message, |m| m.add_text(INTROSPECT))?;
        } else if message.says(DRIVER, "NameOwnerChanged") {
            let (name, _, now) = (message.text()?, message.text()?, message.text()?);
            if now.is_empty() {
                let before = items.len();
                items.retain(|i| i.name != name);
                changed = items.len() != before;
            }
        } else if ["NewIcon", "NewStatus", "NewTitle", "NewAttentionIcon", "NewToolTip"].iter().any(|s| message.says(ITEM, s)) {
            let (sender, path) = message.from();
            let pictures = pictures.get_or_insert_with(finder);
            for item in items.iter_mut().filter(|i| i.path == path) {
                // Known by a name of its own, or by the one the bus gave.
                if item.name == sender || bus.owner(&item.name).is_ok_and(|o| o == sender) {
                    *item = read(&bus, item.name.clone(), item.path.clone(), pictures);
                    changed = true;
                }
            }
        }
        if changed && tell.send(Heard::Items(items.clone())).is_err() {
            return Ok(());
        }
    }
}

fn finder() -> lemnis_apps::Pictures {
    lemnis_apps::Pictures::new(&lemnis_apps::Places::from_env())
}

/// A property of the watcher, as a variant.
fn value(m: &Message, property: &str, items: &[Item]) -> Result<(), Wrong> {
    match property {
        "RegisteredStatusNotifierItems" => {
            let keys: Vec<String> = items.iter().map(Item::key).collect();
            m.open(b'v', c"as")?;
            m.add_texts(&keys.iter().map(String::as_str).collect::<Vec<_>>())?;
        }
        "IsStatusNotifierHostRegistered" => {
            m.open(b'v', c"b")?;
            m.add_truth(true)?;
        }
        _ => {
            m.open(b'v', c"i")?;
            m.add_signed(0)?;
        }
    }
    m.close()
}

fn get(bus: &Bus, name: &str, path: &str, property: &str) -> Result<Message, Wrong> {
    bus.call(name, path, PROPERTIES, "Get", &[ITEM, property])
}

fn read(bus: &Bus, name: String, path: String, pictures: &lemnis_apps::Pictures) -> Item {
    let text = |p: &str| get(bus, &name, &path, p).and_then(|a| a.text_inside()).unwrap_or_default();
    let status = text("Status");
    let attention = status == "NeedsAttention";
    let title = [text("Title"), text("Id")].into_iter().find(|t| !t.is_empty()).unwrap_or_else(|| "An app".into());
    let beside = text("IconThemePath");
    let named = |p: &str| Some(text(p)).filter(|n| !n.is_empty()).and_then(|n| pictures.find(&n, &beside));
    let given = |p: &str| get(bus, &name, &path, p).ok().and_then(|a| pixmap(&a).ok().flatten());
    let icon = attention.then(|| named("AttentionIconName").or_else(|| given("AttentionIconPixmap"))).flatten()
        .or_else(|| named("IconName"))
        .or_else(|| given("IconPixmap"));
    let menu = get(bus, &name, &path, "Menu").and_then(|a| a.path_inside()).ok().filter(|p| p.len() > 1);
    let only_menu = get(bus, &name, &path, "ItemIsMenu").and_then(|a| {
        a.enter(b'v', c"b")?;
        a.truth()
    });
    let only_menu = only_menu.unwrap_or(false);
    Item { hidden: status == "Passive", icon, menu, only_menu, title, name, path }
}

/// The picture of the size nearest above what is drawn, from all that are
/// given: each its width, height and ARGB bytes.
fn pixmap(answer: &Message) -> Result<Option<Image>, Wrong> {
    answer.enter(b'v', c"a(iiay)")?;
    answer.enter(b'a', c"(iiay)")?;
    let mut best: Option<(i32, i32, Vec<u8>)> = None;
    while answer.enter(b'r', c"iiay")? {
        let (width, height, bytes) = (answer.signed()?, answer.signed()?, answer.bytes()?);
        answer.exit()?;
        let better = best.as_ref().is_none_or(|b| if b.0 < icon::SIZE { width > b.0 } else { width >= icon::SIZE && width < b.0 });
        if better && width > 0 && height > 0 && width <= 512 && height <= 512 {
            best = Some((width, height, bytes));
        }
    }
    Ok(best.and_then(|(width, height, bytes)| {
        // To red, green, blue, seen; colours as much as they are seen.
        let rgba: Vec<u8> = bytes.chunks_exact(4).flat_map(|p| {
            let part = |v: u8| (v as u32 * p[0] as u32 / 255) as u8;
            [part(p[1]), part(p[2]), part(p[3]), p[0]]
        }).collect();
        icon::smooth_from_picture(&rgba, width as usize, height as usize)
    }))
}

/// Say something to an app, beside everything else.
fn tell_item(item: Item, x: i32, y: i32, member: &'static str) {
    std::thread::spawn(move || {
        let said = Bus::session(None, PATIENCE).and_then(|bus| {
            bus.ask(&item.name, &item.path, ITEM, member, |m| m.add_signed(x).and_then(|_| m.add_signed(y))).map(|_| ())
        });
        if let Err(e) = said {
            tracing::warn!("{} did not take {member}: {e}", item.title);
        }
    });
}

/// The rows of an app's list, those of a part of it under it, set in.
fn rows(bus: &Bus, item: &Item, menu: &str) -> Result<Vec<Row>, Wrong> {
    // Some fill their list only when told it is about to be seen.
    let _ = bus.ask(&item.name, menu, MENU, "AboutToShow", |m| m.add_signed(0));
    let answer = bus.ask(&item.name, menu, MENU, "GetLayout", |m| {
        m.add_signed(0)?;
        m.add_signed(-1)?;
        m.add_texts(&[])
    })?;
    answer.unsigned()?;
    let mut all = Vec::new();
    node(&answer, 0, &mut all)?;
    Ok(all)
}

/// One entry and what is under it: (ia{sv}av).
fn node(m: &Message, depth: usize, all: &mut Vec<Row>) -> Result<(), Wrong> {
    if !m.enter(b'r', c"ia{sv}av")? {
        return Ok(());
    }
    let id = m.signed()?;
    let mut texts: HashMap<String, String> = HashMap::new();
    let (mut enabled, mut visible, mut state) = (true, true, 0);
    m.enter(b'a', c"{sv}")?;
    while m.enter(b'e', c"sv")? {
        let key = m.text()?;
        match (key.as_str(), m.inside()?) {
            ("label" | "type" | "toggle-type", b's') => {
                texts.insert(key, m.text_inside()?);
                m.exit()?;
            }
            ("enabled" | "visible", b'b') => {
                m.enter(b'v', c"b")?;
                let on = m.truth()?;
                m.exit()?;
                *if key == "enabled" { &mut enabled } else { &mut visible } = on;
            }
            ("toggle-state", b'i') => {
                m.enter(b'v', c"i")?;
                state = m.signed()?;
                m.exit()?;
            }
            _ => m.skip(c"v")?,
        }
        m.exit()?;
    }
    m.exit()?;
    let line = texts.get("type").is_some_and(|t| t == "separator");
    if depth > 0 && visible && !line && all.len() < ROWS {
        let mut text = plain(texts.get("label").map_or("", String::as_str));
        if texts.contains_key("toggle-type") {
            text = format!("{} {text}", if state == 1 { "✓" } else { "  " });
        }
        all.push(Row { id, text: "   ".repeat(depth - 1) + &text, enabled });
    }
    m.enter(b'a', c"v")?;
    while visible && depth < 3 && m.enter(b'v', c"(ia{sv}av)")? {
        node(m, depth + 1, all)?;
        m.exit()?;
    }
    // What is too deep is passed over, not left half read.
    while m.enter(b'v', c"(ia{sv}av)")? {
        m.skip(c"(ia{sv}av)")?;
        m.exit()?;
    }
    m.exit()?;
    m.exit()
}

/// A label without the marks of its letters for the keyboard: "_Quit", and
/// two for one that is meant.
fn plain(label: &str) -> String {
    let mut out = String::new();
    let mut marks = label.chars().peekable();
    while let Some(c) = marks.next() {
        if c != '_' {
            out.push(c);
        } else if marks.next_if_eq(&'_').is_some() {
            out.push('_');
        }
    }
    out
}

impl Lemnis {
    fn hear_tray(&mut self, heard: Heard) {
        let Some(tray) = &mut self.tray else { return };
        match heard {
            Heard::Items(items) => tray.items = items,
            Heard::Rows(item, rows) => {
                if !rows.is_empty() {
                    (tray.rows, tray.of) = (rows, Some(item));
                    self.open_menu(menu::Kind::Tray);
                }
            }
        }
        self.dirty = true;
    }

    /// Those to be seen, by their place in the list.
    pub fn tray_shown(&self) -> Vec<usize> {
        let items = self.tray.as_ref().map(|t| t.items.as_slice()).unwrap_or_default();
        (0..items.len()).filter(|i| !items[*i].hidden).collect()
    }

    pub fn tray_item(&self, index: usize) -> Option<&Item> {
        self.tray.as_ref()?.items.get(index)
    }

    /// Ask for its list; it comes up when it is here.
    fn tray_list(&self, item: Item) {
        let (Some(tray), Some(menu)) = (&self.tray, item.menu.clone()) else {
            return tell_item(item, 0, 0, "ContextMenu");
        };
        let tell = tray.tell.clone();
        std::thread::spawn(move || match Bus::session(None, PATIENCE).and_then(|bus| rows(&bus, &item, &menu)) {
            Ok(rows) => drop(tell.send(Heard::Rows(item, rows))),
            Err(e) => tracing::warn!("{} did not give its list: {e}", item.title),
        });
    }

    pub fn press_tray(&mut self, index: usize, button: u32) {
        let Some(item) = self.tray_item(index).cloned() else { return };
        match button {
            crate::ui::LEFT if !item.only_menu => tell_item(item, 0, 0, "Activate"),
            crate::ui::MIDDLE => tell_item(item, 0, 0, "SecondaryActivate"),
            _ => self.tray_list(item),
        }
    }

    pub fn take_tray_row(&mut self, index: usize) {
        let Some(tray) = &self.tray else { return };
        let (Some(row), Some(item)) = (tray.rows.get(index).filter(|r| r.enabled), tray.of.clone()) else { return };
        let (id, Some(menu)) = (row.id, item.menu.clone()) else { return };
        std::thread::spawn(move || {
            let said = Bus::session(None, PATIENCE).and_then(|bus| {
                bus.ask(&item.name, &menu, MENU, "Event", |m| {
                    m.add_signed(id)?;
                    m.add_text("clicked")?;
                    m.open(b'v', c"i")?;
                    m.add_signed(0)?;
                    m.close()?;
                    m.add_unsigned(0)
                })
                .map(|_| ())
            });
            if let Err(e) = said {
                tracing::warn!("{} did not take the choice: {e}", item.title);
            }
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn labels_without_their_marks() {
        assert_eq!(plain("_Quit"), "Quit");
        assert_eq!(plain("a__b _c"), "a_b c");
    }
}
