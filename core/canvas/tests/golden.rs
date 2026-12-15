//! The canvas answers as the GNOME extension does; golden.js made the answers.

use lemnis_canvas::{camera, place, Camera, Point, Rect};
use serde_json::Value;

fn n(v: &Value, key: &str) -> f64 {
    v[key].as_f64().unwrap()
}
fn cam(v: &Value) -> Camera {
    Camera { x: n(v, "x"), y: n(v, "y"), zoom: n(v, "zoom") }
}
fn rect(v: &Value) -> Rect {
    Rect::new(n(v, "x"), n(v, "y"), n(v, "width"), n(v, "height"))
}
fn same(what: &str, i: usize, a: Camera, b: Camera) {
    let off = (a.x - b.x).abs().max((a.y - b.y).abs()).max((a.zoom - b.zoom).abs());
    assert!(off < 1e-6, "{what} {i}: {a:?} is not {b:?}");
}

#[test]
fn as_the_extension() {
    let all: Value = serde_json::from_str(include_str!("golden.json")).unwrap();
    let area = rect(&all["area"]);
    for (i, c) in all["cameras"].as_array().unwrap().iter().enumerate() {
        let (a, b, r) = (cam(&c["a"]), cam(&c["b"]), rect(&c["r"]));
        let at = Point { x: n(c, "sx"), y: n(c, "sy") };
        same("zoomed", i, a.zoomed_at(at, n(c, "zoom")), cam(&c["zoomed"]));
        same("panned", i, a.panned(at.x, at.y), cam(&c["panned"]));
        same("mixed", i, Camera::mix(a, b, n(c, "t"), area), cam(&c["mixed"]));
        same("window", i, Camera::for_window(r, area, a.zoom), cam(&c["window"]));
        same("fit", i, Camera::fitting(r, area, 60.0), cam(&c["fit"]));
        let zoom = if i % 2 == 1 { 1.001 } else { a.zoom };
        same("snapped", i, Camera { zoom, ..a }.snapped(), cam(&c["snapped"]));
        let third = Rect { x: r.x / 3.0, y: r.y / 3.0, ..r };
        assert!((camera::visible_share(third, area) - n(c, "share")).abs() < 1e-9, "share {i}");
        assert_eq!(camera::grid_spacing(a.zoom), n(c, "grid"), "grid {i}");
    }
    let places = all["places"].as_array().unwrap();
    assert!(places.len() > 900);
    for (i, c) in places.iter().enumerate() {
        let occupied: Vec<Rect> = c["occupied"].as_array().unwrap().iter().map(rect).collect();
        let size = (n(&c["size"], "width"), n(&c["size"], "height"));
        let home = Point { x: n(&c["home"], "x"), y: n(&c["home"], "y") };
        let near = (!c["near"].is_null()).then(|| rect(&c["near"]));
        let spot = place::cluster_spot(&occupied, size, home, near, n(c, "gap"));
        assert_eq!((spot.x, spot.y), (n(&c["spot"], "x"), n(&c["spot"], "y")), "place {i}");
    }
}
