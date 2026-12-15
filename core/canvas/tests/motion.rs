use lemnis_canvas::{place, Camera, Motion, Point, Rect};

const AREA: Rect = Rect { x: 0.0, y: 0.0, width: 1920.0, height: 1080.0 };

fn run(motion: &mut Motion, mut camera: Camera) -> Camera {
    for _ in 0..600 {
        if !motion.busy() {
            return camera;
        }
        camera = motion.step(camera, 1.0 / 60.0, AREA);
    }
    panic!("it never came to rest");
}

#[test]
fn a_flight_ends_where_it_was_going() {
    let mut motion = Motion::default();
    let to = Camera { x: 900.0, y: -400.0, zoom: 0.5 };
    motion.fly(Camera::default(), to);
    assert_eq!(motion.destination(Camera::default()), to);
    assert_eq!(run(&mut motion, Camera::default()), to);
}

#[test]
fn zooming_keeps_what_is_under_the_pointer() {
    let mut motion = Motion::default();
    let (camera, at) = (Camera { x: 10.0, y: 20.0, zoom: 1.0 }, Point { x: 700.0, y: 300.0 });
    motion.zoom_by(camera, 0.8, at);
    motion.zoom_by(camera, 0.8, at);
    let end = run(&mut motion, camera);
    assert!((end.zoom - 0.64).abs() < 1e-9);
    let (a, b) = (camera.to_world(at), end.to_world(at));
    assert!((a.x - b.x).abs() < 1e-6 && (a.y - b.y).abs() < 1e-6);
}

#[test]
fn a_fling_slows_down_and_a_slow_one_does_not_start() {
    let mut motion = Motion::default();
    motion.fling(60.0, 0.0);
    assert!(!motion.busy());
    motion.fling(-2000.0, 0.0);
    let end = run(&mut motion, Camera::default());
    assert!(end.x > 400.0 && end.x < 800.0 && end.y == 0.0, "{end:?}");
}

#[test]
fn the_next_window_in_a_direction() {
    let w = |x: f64, y: f64| Rect::new(x, y, 100.0, 100.0);
    let others = [w(500.0, 0.0), w(200.0, 0.0), w(0.0, 300.0), w(-400.0, 20.0)];
    let go = |d| place::toward(w(0.0, 0.0), &others, d);
    assert_eq!(go((1.0, 0.0)), Some(1));
    assert_eq!(go((-1.0, 0.0)), Some(3));
    assert_eq!(go((0.0, 1.0)), Some(2));
    assert_eq!(go((0.0, -1.0)), None);
}
