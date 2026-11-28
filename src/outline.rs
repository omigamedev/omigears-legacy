//! Outlines as SolidCraft draws them: straight runs, smooth curves through points, arcs and
//! circles. A gear's flank is a curve, so drawing it as one, not as a polyline, gives each flank a
//! single face: lighter bodies, faster features and smooth printed teeth.

use std::f64::consts::PI;

pub type P = [f64; 2];

/// One piece of an outline. Pieces that meet share their end points exactly.
#[derive(Clone, Debug, PartialEq)]
pub enum Piece {
    /// Straight segments through the points, in order.
    Line(Vec<P>),
    /// A smooth curve through the points (SolidCraft's fit-point spline).
    Fit(Vec<P>),
    /// A circular arc about `c`, counter-clockwise from `a` to `b`.
    Arc { c: P, a: P, b: P },
    /// A whole circle.
    Circle { c: P, r: f64 },
    /// A closed smooth curve through the points, which are not repeated at the end.
    Closed(Vec<P>),
}

/// The pieces of one or more closed loops: an outer boundary and the holes in it.
pub type Outline = Vec<Piece>;

pub fn polar(r: f64, a: f64) -> P {
    [r * a.cos(), r * a.sin()]
}

/// An arc about the origin, counter-clockwise from angle `a0` to `a1` at radius `r`.
pub fn arc(r: f64, a0: f64, a1: f64) -> Piece {
    Piece::Arc { c: [0.0, 0.0], a: polar(r, a0), b: polar(r, a1) }
}

/// A closed polygon through `pts`.
pub fn polygon(pts: &[P]) -> Piece {
    let mut v = pts.to_vec();
    if let Some(&first) = pts.first() {
        v.push(first);
    }
    Piece::Line(v)
}

/// A rigid move of the plane: a turn about the origin, then a shift.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Move {
    pub turn: f64,
    pub shift: P,
}

impl Move {
    pub const NONE: Move = Move { turn: 0.0, shift: [0.0, 0.0] };

    pub fn turn(angle: f64) -> Move {
        Move { turn: angle, shift: [0.0, 0.0] }
    }

    pub fn at(turn: f64, shift: P) -> Move {
        Move { turn, shift }
    }

    pub fn point(&self, p: P) -> P {
        let (s, c) = self.turn.sin_cos();
        [p[0] * c - p[1] * s + self.shift[0], p[0] * s + p[1] * c + self.shift[1]]
    }
}

impl Piece {
    pub fn moved(&self, m: Move) -> Piece {
        let pts = |v: &[P]| v.iter().map(|&p| m.point(p)).collect();
        match self {
            Piece::Line(v) => Piece::Line(pts(v)),
            Piece::Fit(v) => Piece::Fit(pts(v)),
            Piece::Arc { c, a, b } => Piece::Arc { c: m.point(*c), a: m.point(*a), b: m.point(*b) },
            Piece::Circle { c, r } => Piece::Circle { c: m.point(*c), r: *r },
            Piece::Closed(v) => Piece::Closed(pts(v)),
        }
    }

    /// Mirrored in the x axis and reversed, so a run from A to B becomes its mirror image from
    /// B' to A': a tooth's other flank, in drawing order.
    pub fn mirrored(&self) -> Piece {
        let flip = |p: &P| [p[0], -p[1]];
        let rev = |v: &[P]| v.iter().rev().map(flip).collect();
        match self {
            Piece::Line(v) => Piece::Line(rev(v)),
            Piece::Fit(v) => Piece::Fit(rev(v)),
            // A mirror turns counter-clockwise into clockwise; swapping the ends turns it back.
            Piece::Arc { c, a, b } => Piece::Arc { c: flip(c), a: flip(b), b: flip(a) },
            Piece::Circle { c, r } => Piece::Circle { c: flip(c), r: *r },
            Piece::Closed(v) => Piece::Closed(rev(v)),
        }
    }

    /// Scaled about the origin.
    pub fn scaled(&self, k: f64) -> Piece {
        let pts = |v: &[P]| v.iter().map(|p| [p[0] * k, p[1] * k]).collect();
        match self {
            Piece::Line(v) => Piece::Line(pts(v)),
            Piece::Fit(v) => Piece::Fit(pts(v)),
            Piece::Arc { c, a, b } => Piece::Arc { c: [c[0] * k, c[1] * k], a: [a[0] * k, a[1] * k], b: [b[0] * k, b[1] * k] },
            Piece::Circle { c, r } => Piece::Circle { c: [c[0] * k, c[1] * k], r: r * k },
            Piece::Closed(v) => Piece::Closed(pts(v)),
        }
    }

    /// Where the piece starts and ends; `None` for a closed one.
    pub fn ends(&self) -> Option<(P, P)> {
        match self {
            Piece::Line(v) | Piece::Fit(v) => Some((*v.first()?, *v.last()?)),
            Piece::Arc { a, b, .. } => Some((*a, *b)),
            Piece::Circle { .. } | Piece::Closed(_) => None,
        }
    }

    /// Points along the piece, ends included: arcs and circles in steps of at most `step`
    /// radians, and a curve as a smooth interpolation of its points (a centripetal Catmull-Rom
    /// spline, eight steps a span). SolidCraft fits its own cubic through the same points; the
    /// two differ by far less than either does from the points' chords. For areas and checks.
    pub fn sample(&self, step: f64) -> Vec<P> {
        match self {
            Piece::Line(v) => v.clone(),
            Piece::Fit(v) => smooth(v, false),
            Piece::Closed(v) => smooth(v, true),
            Piece::Arc { c, a, b } => {
                let r = (a[0] - c[0]).hypot(a[1] - c[1]);
                let a0 = (a[1] - c[1]).atan2(a[0] - c[0]);
                let mut sweep = (b[1] - c[1]).atan2(b[0] - c[0]) - a0;
                if sweep <= 1e-12 {
                    sweep += 2.0 * PI;
                }
                let n = ((sweep / step).ceil() as usize).max(1);
                let mut out: Vec<P> = (0..n).map(|i| [c[0] + r * (a0 + sweep * i as f64 / n as f64).cos(), c[1] + r * (a0 + sweep * i as f64 / n as f64).sin()]).collect();
                out[0] = *a;
                out.push(*b);
                out
            }
            Piece::Circle { c, r } => {
                let n = ((2.0 * PI / step).ceil() as usize).max(3);
                (0..n).map(|i| [c[0] + r * (2.0 * PI * i as f64 / n as f64).cos(), c[1] + r * (2.0 * PI * i as f64 / n as f64).sin()]).collect()
            }
        }
    }
}

/// A smooth curve through `pts` as a polyline: a centripetal Catmull-Rom spline. An open curve
/// keeps both ends; a closed one does not repeat its first point.
fn smooth(pts: &[P], closed: bool) -> Vec<P> {
    const STEPS: usize = 8;
    let n = pts.len();
    if n < 3 {
        return pts.to_vec();
    }
    let at = |i: isize| -> P {
        if closed {
            pts[i.rem_euclid(n as isize) as usize]
        } else if i < 0 {
            // Past an end: the end point mirrored through its neighbour, which keeps the end's
            // curvature near that of the span beside it.
            [2.0 * pts[0][0] - pts[1][0], 2.0 * pts[0][1] - pts[1][1]]
        } else if i as usize >= n {
            [2.0 * pts[n - 1][0] - pts[n - 2][0], 2.0 * pts[n - 1][1] - pts[n - 2][1]]
        } else {
            pts[i as usize]
        }
    };
    let spans = if closed { n } else { n - 1 };
    let mut out = Vec::with_capacity(spans * STEPS + 1);
    for i in 0..spans as isize {
        let (p0, p1, p2, p3) = (at(i - 1), at(i), at(i + 1), at(i + 2));
        let knot = |a: P, b: P| (a[0] - b[0]).hypot(a[1] - b[1]).sqrt().max(1e-9);
        let (t0, t1) = (0.0, knot(p0, p1));
        let t2 = t1 + knot(p1, p2);
        let t3 = t2 + knot(p2, p3);
        let lerp = |a: P, b: P, ta: f64, tb: f64, t: f64| [(a[0] * (tb - t) + b[0] * (t - ta)) / (tb - ta), (a[1] * (tb - t) + b[1] * (t - ta)) / (tb - ta)];
        for k in 0..STEPS {
            let t = t1 + (t2 - t1) * k as f64 / STEPS as f64;
            let (a1, a2, a3) = (lerp(p0, p1, t0, t1, t), lerp(p1, p2, t1, t2, t), lerp(p2, p3, t2, t3, t));
            let (b1, b2) = (lerp(a1, a2, t0, t2, t), lerp(a2, a3, t1, t3, t));
            out.push(lerp(b1, b2, t1, t2, t));
        }
    }
    if !closed {
        out.push(pts[n - 1]);
    }
    out
}

pub fn moved(pieces: &[Piece], m: Move) -> Outline {
    pieces.iter().map(|p| p.moved(m)).collect()
}

/// The closed loops of an outline as polygons (see [`Piece::sample`]). Pieces that meet at their
/// ends make one loop, whichever way each runs; a circle or a closed curve is a loop of its own.
pub fn loops(pieces: &[Piece], step: f64) -> Vec<Vec<P>> {
    let same = |a: P, b: P| (a[0] - b[0]).abs() < 1e-6 && (a[1] - b[1]).abs() < 1e-6;
    let mut out: Vec<Vec<P>> = Vec::new();
    let mut open: Vec<P> = Vec::new();
    for piece in pieces {
        let mut pts = piece.sample(step);
        if piece.ends().is_none() {
            out.push(pts);
            continue;
        }
        if let (Some(&head), Some(&tail)) = (open.first(), open.last()) {
            let (first, last) = (pts[0], pts[pts.len() - 1]);
            if same(tail, first) {
            } else if same(tail, last) {
                pts.reverse();
            } else if same(head, first) {
                open.reverse();
            } else if same(head, last) {
                open.reverse();
                pts.reverse();
            } else {
                out.push(std::mem::take(&mut open));
            }
        }
        if open.is_empty() {
            open = pts;
        } else {
            open.extend_from_slice(&pts[1..]);
        }
        if open.len() > 2 && same(open[0], open[open.len() - 1]) {
            open.pop();
            out.push(std::mem::take(&mut open));
        }
    }
    if !open.is_empty() {
        out.push(open);
    }
    out
}

/// Signed area of a polygon: positive when it runs counter-clockwise.
pub fn area(poly: &[P]) -> f64 {
    let n = poly.len();
    (0..n).map(|i| poly[i][0] * poly[(i + 1) % n][1] - poly[(i + 1) % n][0] * poly[i][1]).sum::<f64>() / 2.0
}

/// The area an outline encloses: its largest loop less the others (its holes), from chords.
pub fn enclosed_area(pieces: &[Piece], step: f64) -> f64 {
    let mut areas: Vec<f64> = loops(pieces, step).iter().map(|l| area(l).abs()).collect();
    areas.sort_by(|a, b| b.total_cmp(a));
    areas.first().copied().unwrap_or(0.0) - areas.iter().skip(1).sum::<f64>()
}

/// The largest distance from the origin any piece reaches.
pub fn reach(pieces: &[Piece]) -> f64 {
    pieces.iter().flat_map(|p| p.sample(0.2)).map(|p| p[0].hypot(p[1])).fold(0.0, f64::max)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_mirrored_piece_runs_back_along_its_mirror_image() {
        let run = Piece::Fit(vec![[1.0, -0.5], [2.0, -0.4], [3.0, -0.2]]);
        assert_eq!(run.mirrored(), Piece::Fit(vec![[3.0, 0.2], [2.0, 0.4], [1.0, 0.5]]));
        // An arc stays counter-clockwise: the mirror of a quarter turn is a quarter turn.
        let quarter = Piece::Arc { c: [0.0, 0.0], a: [1.0, 0.0], b: [0.0, 1.0] };
        let m = quarter.mirrored();
        assert_eq!(m, Piece::Arc { c: [0.0, 0.0], a: [0.0, -1.0], b: [1.0, 0.0] });
        assert!((m.sample(0.01).len() as f64 * 0.01 - PI / 2.0).abs() < 0.05, "a quarter, not three");
    }

    #[test]
    fn loops_join_pieces_and_keep_circles_apart() {
        let square = polygon(&[[0.0, 0.0], [4.0, 0.0], [4.0, 4.0], [0.0, 4.0]]);
        let hole = Piece::Circle { c: [2.0, 2.0], r: 1.0 };
        let found = loops(&[square.clone(), hole.clone()], 0.01);
        assert_eq!(found.len(), 2);
        assert_eq!(found[0].len(), 4);
        assert!((enclosed_area(&[square, hole], 0.001) - (16.0 - PI)).abs() < 1e-4);
        // A disc drawn as two arcs is one loop.
        let disc = [arc(3.0, 0.0, PI), arc(3.0, PI, 2.0 * PI)];
        assert_eq!(loops(&disc, 0.01).len(), 1);
        assert!((enclosed_area(&disc, 0.001) - 9.0 * PI).abs() < 1e-4);
        assert!((reach(&disc) - 3.0).abs() < 1e-9);
    }

    #[test]
    fn a_move_turns_then_shifts() {
        let m = Move::at(PI / 2.0, [10.0, 0.0]);
        let p = m.point([1.0, 0.0]);
        assert!((p[0] - 10.0).abs() < 1e-12 && (p[1] - 1.0).abs() < 1e-12);
        let c = Piece::Circle { c: [1.0, 0.0], r: 2.0 }.moved(m);
        assert!(matches!(c, Piece::Circle { c, r } if (c[0] - 10.0).abs() < 1e-12 && (c[1] - 1.0).abs() < 1e-12 && r == 2.0));
    }
}
