//! That no knob is a dead one: each changes something that is drawn here, on
//! one theme or another.

use crate::{ask, bar, dock, icon, list, lock, notice, shelf, symbol, theme::{Kind, Part, Theme, What, PIXEL, PROPS, THEMES}, Image};

/// Of all surfaces drawn here, as this theme has them.
fn all(theme: &Theme) -> Vec<Image> {
    let icon = icon::draw(icon::Kind::Any);
    let mut all = Vec::new();
    for (used, hover) in [(true, None), (true, Some(bar::Button::Fill)), (true, Some(bar::Button::Close)), (false, None)] {
        all.push(bar::draw(theme, &bar::Look { width: 300, title: "Title", ordinary: None, in_use: used, filled: false, hover }).0);
    }
    let tiles = vec![dock::Tile { icon: &icon, open: true, in_use: true }; 3];
    let signs = [dock::Sign { symbol: symbol::SOUND, bright: true, count: 2, icon: None, bars: None }, dock::Sign { symbol: symbol::POWER, bright: false, count: 0, icon: None, bars: None }];
    let place = dock::Place::new(theme, (800, 450), 3, 2);
    for hover in [dock::Spot::App(0), dock::Spot::Sign(1)] {
        let look = dock::Look { tiles: &tiles, signs: &signs, hover: Some(hover), name: "Name", time: "14:32", date: "16 Dec" };
        all.push(dock::draw(theme, &place, &look).image);
    }
    let rows = vec![list::Row { symbol: Some(symbol::POWER), text: "Shut down".into(), note: "now".into() }; 3];
    let at = list::Place::sized(theme, 150, 3);
    all.push(list::draw(theme, &at, &list::Look { title: "Computer", rows: &rows, chosen: Some(1), about: "about" }).image);
    for (urgent, hover) in [(false, Some(notice::Spot::Button(0))), (true, None)] {
        let at = notice::Place::new(theme, 0, 0, 2, 2);
        let lines = ["one".into(), "two".into()];
        let look = notice::Look { app: "App", title: "Title", lines: &lines, buttons: &["A", "B"], icon: &icon, urgent, hover };
        all.push(notice::draw(theme, &at, &look).image);
    }
    all.push(notice::level(theme, symbol::SOUND, Some(0.5), false, "50%").image);
    let at = shelf::Place::new((800, 450));
    let cards = vec![shelf::Card { name: "App", icon: &icon, colour: 0x3f8fd8, kept: true }; 7];
    for searched in ["", "ap"] {
        let look = shelf::Look { cards: &cards, chosen: Some(2), searched, count: 7, about: "about", above: true, below: true };
        all.push(shelf::draw(theme, &at, &look).image);
    }
    all.push(lock::draw(theme, &lock::Look { time: "14:32", date: "16 Dec", user: "someone", typed: 3, checking: false, about: "x" }).image);
    all.push(ask::draw(theme, &ask::Look { wanted: &["wanted".into()], user: "me", typed: 2, checking: false, wrong: "" }).image);
    all
}

/// The themes there are, and each of them written in Lemnis's own pixels too:
/// ordinary fonts are drawn elsewhere.
fn probes() -> Vec<Theme> {
    let mut all: Vec<Theme> = THEMES.to_vec();
    for theme in THEMES.iter() {
        let mut theme = theme.clone();
        (theme.title_font, theme.menu_font, theme.text_font) = (PIXEL, PIXEL, PIXEL);
        all.push(theme);
    }
    all
}

#[test]
fn every_knob_of_what_is_drawn_here_does_something() {
    let mut dead = Vec::new();
    for prop in PROPS {
        // The canvas and the apps are drawn elsewhere, and so are these: the
        // shadows, where the dock is, and the size of ordinary fonts.
        let elsewhere = ["shadow", "shadow-offset", "shadow-soft", "shadow-colour", "dock-margin", "font-size", "title-size"];
        let colours = matches!(prop.what, What::Base("ground" | "ground2" | "dot"));
        if matches!(prop.part, Part::Canvas | Part::Apps) || elsewhere.contains(&prop.key) || colours {
            continue;
        }
        let seen = probes().iter().any(|theme| {
            let before = all(theme);
            let values: Vec<i64> = match prop.kind {
                Kind::Choice(all) => (0..all.len() as i64).collect(),
                Kind::Number(from, to, ..) => vec![from as i64, to as i64],
                Kind::Steps(all) => all.iter().map(|(v, _)| *v as i64).collect(),
                Kind::Colour => vec![0x3355aa, 0xaa7733],
            };
            values.into_iter().any(|value| {
                let mut other = theme.clone();
                other.set(prop, value);
                all(&other) != before
            })
        });
        if !seen {
            dead.push(prop.key);
        }
    }
    assert!(dead.is_empty(), "nothing changes with {dead:?}");
}

/// What is pressed is where it is drawn, at any size the knobs give.
#[test]
fn presses_keep_up_with_the_sizes() {
    let ends = |key: &str| {
        let prop = PROPS.iter().find(|p| p.key == key).unwrap();
        let Kind::Number(from, to, ..) = prop.kind else { panic!("{key} is no number") };
        (prop, [from as i64, to as i64])
    };
    let sized = |changes: &[(&str, i64)]| {
        let mut theme = THEMES[0].clone();
        for (key, value) in changes {
            theme.set(ends(key).0, *value);
        }
        theme
    };
    for tile in ends("dock-tile").1 {
        for row in ends("dock-height").1 {
            let theme = sized(&[("dock-tile", tile), ("dock-height", row)]);
            let at = dock::Place::new(&theme, (900, 450), 4, 2);
            assert_eq!(at.y + at.height <= 450, true);
            for i in 0..=4 {
                let (x, y) = at.middle(i);
                let spot = if i == 0 { dock::Spot::All } else { dock::Spot::App(i - 1) };
                assert_eq!(at.at(x as f64, y as f64), Some(spot), "{tile} {row}");
            }
            for i in 0..2 {
                let (x, y) = at.sign_middle(i);
                assert_eq!(at.at(x as f64, y as f64), Some(dock::Spot::Sign(i)));
            }
        }
    }
    for row in ends("menu-row").1 {
        let at = list::Place::sized(&sized(&[("menu-row", row)]), 150, 4);
        for i in 0..4 {
            let (x, y) = at.middle(i);
            assert_eq!(at.at(x as f64, y as f64), Some(list::Spot::Row(i)), "{row}");
        }
    }
    for width in ends("notice-width").1 {
        let at = notice::Place::new(&sized(&[("notice-width", width)]), 10, 10, 2, 2);
        for spot in [notice::Spot::Close, notice::Spot::Button(0), notice::Spot::Button(1)] {
            let (x, y) = at.middle(spot);
            assert_eq!(at.at(x as f64, y as f64), Some(spot), "{width}");
        }
    }
}
