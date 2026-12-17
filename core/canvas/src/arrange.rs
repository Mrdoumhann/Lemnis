//! Putting windows in order, as the extension does: the places given are for
//! the rects in the order they came, and the whole stays where its middle was.

use crate::camera::{Point, Rect};

fn middle(r: Rect) -> (f64, f64) {
    (r.x + r.width / 2.0, r.y + r.height / 2.0)
}

/// Moved so that the middle of the whole is where it was.
fn about(was: &[Rect], rects: &[Rect], at: Vec<Point>) -> Vec<Point> {
    let now: Vec<Rect> = rects.iter().zip(&at).map(|(r, p)| Rect::new(p.x, p.y, r.width, r.height)).collect();
    let (Some(was), Some(now)) = (Rect::around(was), Rect::around(&now)) else { return at };
    let ((ax, ay), (bx, by)) = (middle(was), middle(now));
    let (dx, dy) = ((ax - bx).round(), (ay - by).round());
    at.into_iter().map(|p| Point { x: p.x + dx, y: p.y + dy }).collect()
}

/// The order of rects by one measure, then another.
fn order(rects: &[Rect], by: impl Fn(Rect) -> (f64, f64)) -> Vec<usize> {
    let mut all: Vec<usize> = (0..rects.len()).collect();
    all.sort_by(|a, b| {
        let ((a1, a2), (b1, b2)) = (by(rects[*a]), by(rects[*b]));
        a1.total_cmp(&b1).then(a2.total_cmp(&b2))
    });
    all
}

/// In rows, keeping their rough order: those at about one height in one.
pub fn tidy(rects: &[Rect], gap: f64) -> Vec<Point> {
    let mut rows: Vec<(f64, f64, Vec<usize>)> = Vec::new();
    for i in order(rects, |r| (middle(r).1, middle(r).0)) {
        let r = rects[i];
        match rows.last_mut() {
            Some((centre, height, all)) if middle(r).1 - *centre <= r.height.min(*height) / 2.0 => all.push(i),
            _ => rows.push((middle(r).1, r.height, vec![i])),
        }
    }
    // Rows much wider than the whole would be if square-ish wrap.
    let total: f64 = rects.iter().map(|r| (r.width + gap) * (r.height + gap)).sum();
    let limit = rects.iter().map(|r| r.width).fold(total.sqrt() * 1.7, f64::max);
    let mut at = vec![Point { x: 0.0, y: 0.0 }; rects.len()];
    let mut y = 0.0;
    for (_, _, mut row) in rows {
        row.sort_by(|a, b| middle(rects[*a]).0.total_cmp(&middle(rects[*b]).0));
        let (mut x, mut height) = (0.0, 0.0f64);
        for i in row {
            let r = rects[i];
            if x > 0.0 && x + r.width > limit {
                y += height + gap;
                (x, height) = (0.0, 0.0);
            }
            at[i] = Point { x, y };
            x += r.width + gap;
            height = height.max(r.height);
        }
        y += height + gap;
    }
    about(rects, rects, at)
}

/// All in one row from left to right, tops in line; or with `column` in one
/// column from top to bottom, left edges in line.
pub fn line_up(rects: &[Rect], gap: f64, column: bool) -> Vec<Point> {
    let by = |r: Rect| if column { (middle(r).1, middle(r).0) } else { middle(r) };
    let mut at = vec![Point { x: 0.0, y: 0.0 }; rects.len()];
    let mut along = 0.0;
    for i in order(rects, by) {
        at[i] = if column { Point { x: 0.0, y: along } } else { Point { x: along, y: 0.0 } };
        along += if column { rects[i].height } else { rects[i].width } + gap;
    }
    about(rects, rects, at)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn placed(rects: &[Rect], at: &[Point]) -> Vec<Rect> {
        rects.iter().zip(at).map(|(r, p)| Rect::new(p.x, p.y, r.width, r.height)).collect()
    }

    fn apart(all: &[Rect]) {
        for (i, a) in all.iter().enumerate() {
            for b in &all[i + 1..] {
                let over = a.x < b.x + b.width && b.x < a.x + a.width && a.y < b.y + b.height && b.y < a.y + a.height;
                assert!(!over, "{a:?} {b:?}");
            }
        }
    }

    #[test]
    fn in_order_and_none_over_another() {
        let rects = [Rect::new(500.0, 40.0, 300.0, 200.0), Rect::new(0.0, 0.0, 400.0, 300.0), Rect::new(100.0, 600.0, 200.0, 100.0)];
        let tidied = placed(&rects, &tidy(&rects, 16.0));
        apart(&tidied);
        assert!(tidied[1].x < tidied[0].x && tidied[2].y > tidied[1].y);
        let row = placed(&rects, &line_up(&rects, 16.0, false));
        apart(&row);
        assert!(row[1].x < row[2].x && row[2].x < row[0].x && row.iter().all(|r| r.y == row[0].y));
        let column = placed(&rects, &line_up(&rects, 16.0, true));
        apart(&column);
        assert!(column[1].y < column[2].y || column[0].y < column[2].y);
        assert!(column.iter().all(|r| r.x == column[0].x));
    }
}
