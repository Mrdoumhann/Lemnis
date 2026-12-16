//! The apps of this computer, and a picture of their shelf as `icons.ppm` in
//! the folder given: cargo run -p lemnis-apps --example icons -- FOLDER
use lemnis_pixels::{shelf, theme::THEMES};

fn main() {
    let places = lemnis_apps::Places::from_env();
    let start = std::time::Instant::now();
    let apps = lemnis_apps::all(&places);
    println!("{} apps in {:?}", apps.len(), start.elapsed());
    for a in &apps {
        println!("{} ({}): {:?}", a.entry.name, a.entry.id, a.entry.command);
    }
    let Some(folder) = std::env::args().nth(1) else { return };
    let place = shelf::Place { columns: 10, rows: 5, width: 760, height: 385, x: 0, y: 0 };
    let cards: Vec<shelf::Card> = apps.iter()
        .map(|a| shelf::Card { name: &a.entry.name, icon: &a.icon, colour: a.colour, kept: false }).collect();
    let look = shelf::Look { cards: &cards, chosen: Some(0), searched: "", count: cards.len(), about: "All", above: false, below: false };
    let sheet = shelf::draw(&THEMES[0], &place, &look);
    let mut out = format!("P6 {} {} 255\n", sheet.image.width, sheet.image.height).into_bytes();
    out.extend(sheet.image.bytes().chunks(4).flat_map(|p| [p[2], p[1], p[0]]));
    std::fs::write(std::path::Path::new(&folder).join("icons.ppm"), out).expect("the picture is written");
}
