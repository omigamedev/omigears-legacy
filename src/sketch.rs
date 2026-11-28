//! A finished sketch, as SolidCraft stores one in a design, handed over whole with one
//! `timeline.add` call. Every point is fixed, so the sketch has no freedom left and nothing to
//! solve, however many teeth it holds. Drawing the same outline with one sketch command per curve
//! takes a host call each (a plugin run has 256) and solves the sketch after every one.
//!
//! The format is the design file's (`solidcraft/69`, SolidCraft 0.50): points by position, curves
//! by the indices of their points. Curves that meet share a point, which is what joins them.

use crate::outline::{Piece, P};
use serde_json::{json, Value};
use std::collections::HashMap;

/// Positions are kept to 0.1 nm: equal points come out equal, and the JSON stays short.
const GRID: f64 = 1e7;

/// Where a sketch lies in its part. Each part is drawn about its own origin with its axis along
/// +Z; where the part goes in the design is its component's placement.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Plane {
    /// Square to the axis, this far along it: sketch x and y are the part's X and Y.
    Across(f64),
    /// Through the axis: sketch x is the distance from the axis (along the part's X), sketch y is
    /// the height along it.
    Axial,
    /// Through the axis and turned about it by this angle from the part's X, radians.
    AxialAt(f64),
    /// Parallel to the axis, this far in front of it: sketch x is the part's X and sketch y the
    /// height along the axis. A rack's side face.
    Front(f64),
}

impl Plane {
    fn json(&self) -> Value {
        let short = |v: f64| if v.abs() < 1e-12 { 0.0 } else { (v * 1e9).round() / 1e9 };
        match *self {
            Plane::Across(z) if z.abs() < 1e-9 => json!({"type": "origin", "name": "XY"}),
            Plane::Across(z) => json!({"type": "offset", "base": {"type": "origin", "name": "XY"}, "distance": format!("{}", (z * 1e6).round() / 1e6)}),
            Plane::Axial => json!({"type": "custom", "plane": {"origin": [0.0, 0.0, 0.0], "x_dir": [1.0, 0.0, 0.0], "y_dir": [0.0, 0.0, 1.0]}}),
            Plane::AxialAt(a) => json!({"type": "custom", "plane": {"origin": [0.0, 0.0, 0.0], "x_dir": [short(a.cos()), short(a.sin()), 0.0], "y_dir": [0.0, 0.0, 1.0]}}),
            Plane::Front(d) => json!({"type": "custom", "plane": {"origin": [0.0, short(-d), 0.0], "x_dir": [1.0, 0.0, 0.0], "y_dir": [0.0, 0.0, 1.0]}}),
        }
    }
}

/// The kinds of curve, in the order of their id letters.
const KINDS: [&str; 5] = ["p", "l", "a", "c", "s"];

pub struct Sketch {
    pub name: String,
    pub plane: Plane,
    points: Vec<Value>,
    index: HashMap<(i64, i64), usize>,
    curves: Vec<Value>,
    counters: [u32; 5],
}

impl Sketch {
    pub fn new(name: impl Into<String>, plane: Plane) -> Sketch {
        Sketch {
            name: name.into(),
            plane,
            points: vec![json!({"id": "origin", "pos": [0.0, 0.0], "fixed": true})],
            index: HashMap::from([((0, 0), 0)]),
            curves: Vec::new(),
            counters: [0; 5],
        }
    }

    /// A sketch holding `pieces`.
    pub fn of(name: impl Into<String>, plane: Plane, pieces: &[Piece]) -> Sketch {
        let mut s = Sketch::new(name, plane);
        s.draw(pieces);
        s
    }

    /// The index of the point at `p`, made when none is there yet.
    fn point(&mut self, p: P) -> usize {
        let key = ((p[0] * GRID).round() as i64, (p[1] * GRID).round() as i64);
        if let Some(&i) = self.index.get(&key) {
            return i;
        }
        self.counters[0] += 1;
        self.points.push(json!({"id": format!("p{}", self.counters[0]), "pos": [key.0 as f64 / GRID, key.1 as f64 / GRID], "fixed": true}));
        self.index.insert(key, self.points.len() - 1);
        self.points.len() - 1
    }

    fn id(&mut self, kind: usize) -> String {
        self.counters[kind] += 1;
        format!("{}{}", KINDS[kind], self.counters[kind])
    }

    fn segment(&mut self, a: usize, b: usize, id: Option<&str>, construction: bool) {
        if a == b {
            return;
        }
        let id = id.map_or_else(|| self.id(1), str::to_owned);
        self.curves.push(json!({"id": id, "type": "line", "a": a, "b": b, "construction": construction, "fixed": true}));
    }

    pub fn draw(&mut self, pieces: &[Piece]) {
        for piece in pieces {
            self.add(piece);
        }
    }

    pub fn add(&mut self, piece: &Piece) {
        match piece {
            Piece::Line(pts) => {
                let idx: Vec<usize> = pts.iter().map(|&p| self.point(p)).collect();
                for w in idx.windows(2) {
                    self.segment(w[0], w[1], None, false);
                }
            }
            Piece::Fit(pts) => {
                let mut idx: Vec<usize> = Vec::with_capacity(pts.len());
                for &p in pts {
                    let i = self.point(p);
                    if idx.last() != Some(&i) {
                        idx.push(i);
                    }
                }
                match idx.len() {
                    0 | 1 => {}
                    2 => self.segment(idx[0], idx[1], None, false),
                    _ => {
                        let id = self.id(4);
                        self.curves.push(json!({"id": id, "type": "spline", "pts": idx, "degree": 3, "construction": false, "fixed": true}));
                    }
                }
            }
            Piece::Arc { c, a, b } => {
                let (c, a, b) = (self.point(*c), self.point(*a), self.point(*b));
                if a != b {
                    let id = self.id(2);
                    self.curves.push(json!({"id": id, "type": "arc", "c": c, "a": a, "b": b, "construction": false, "fixed": true}));
                }
            }
            Piece::Circle { c, r } => {
                let c = self.point(*c);
                let id = self.id(3);
                self.curves.push(json!({"id": id, "type": "circle", "c": c, "r": (r * GRID).round() / GRID, "construction": false, "fixed": true}));
            }
            Piece::Closed(pts) => {
                let mut idx: Vec<usize> = pts.iter().map(|&p| self.point(p)).collect();
                if idx.len() > 2 {
                    idx.push(idx[0]);
                    let id = self.id(4);
                    self.curves.push(json!({"id": id, "type": "spline", "pts": idx, "degree": 3, "periodic": true, "construction": false, "fixed": true}));
                }
            }
        }
    }

    /// A straight line with an id of its own, for a later feature to name: a sweep's path.
    pub fn named_line(&mut self, id: &str, a: P, b: P) {
        let (a, b) = (self.point(a), self.point(b));
        self.segment(a, b, Some(id), false);
    }

    /// How many curves the sketch holds.
    pub fn curves(&self) -> usize {
        self.curves.len()
    }

    /// The sketch as a timeline feature of `component` (0 is the design itself).
    pub fn feature(&self, component: u64) -> Value {
        let mut counters = serde_json::Map::new();
        for (kind, count) in KINDS.iter().zip(self.counters) {
            if count > 0 {
                counters.insert((*kind).into(), json!(count));
            }
        }
        let mut feature = json!({
            "type": "sketch",
            "name": self.name,
            "plane": self.plane.json(),
            "sketch": {"points": self.points, "curves": self.curves, "constraints": [], "counters": counters},
        });
        if component != 0 {
            feature["component"] = json!(component);
        }
        feature
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::outline::{arc, polygon};

    #[test]
    fn curves_that_meet_share_a_point() {
        let mut s = Sketch::new("Outline", Plane::Across(0.0));
        s.draw(&[
            Piece::Fit(vec![[10.0, 0.0], [11.0, 0.5], [12.0, 1.5]]),
            Piece::Arc { c: [0.0, 0.0], a: [12.0, 1.5], b: [0.0, 12.093_386_622_447_824] },
            Piece::Line(vec![[0.0, 12.093_386_622_447_824], [0.0, 10.0], [10.0, 0.0]]),
            Piece::Circle { c: [0.0, 0.0], r: 3.0 },
        ]);
        let f = s.feature(7);
        assert_eq!(f["component"], json!(7));
        assert_eq!(f["plane"], json!({"type": "origin", "name": "XY"}));
        let sk = &f["sketch"];
        // The origin, three points on the curve, the arc's end and the corner: the shared ends
        // are one point each.
        assert_eq!(sk["points"].as_array().unwrap().len(), 6);
        assert!(sk["points"].as_array().unwrap().iter().all(|p| p["fixed"] == json!(true)));
        let kinds: Vec<&str> = sk["curves"].as_array().unwrap().iter().map(|c| c["type"].as_str().unwrap()).collect();
        assert_eq!(kinds, ["spline", "arc", "line", "line", "circle"]);
        assert_eq!(sk["curves"][0]["pts"], json!([1, 2, 3]));
        assert_eq!((sk["curves"][1]["c"].clone(), sk["curves"][1]["a"].clone()), (json!(0), json!(3)));
        assert_eq!(sk["curves"][3]["b"], json!(1), "the outline closes on its first point");
        assert_eq!(sk["counters"], json!({"p": 5, "l": 2, "a": 1, "c": 1, "s": 1}));
        assert_eq!(sk["constraints"], json!([]));
    }

    #[test]
    fn planes_are_the_parts_own() {
        assert_eq!(Sketch::new("a", Plane::Across(2.5)).feature(0)["plane"], json!({"type": "offset", "base": {"type": "origin", "name": "XY"}, "distance": "2.5"}));
        assert_eq!(Sketch::new("a", Plane::Across(-1.0)).feature(0)["plane"]["distance"], json!("-1"));
        let axial = Sketch::new("a", Plane::Axial).feature(0);
        assert_eq!(axial["plane"]["plane"], json!({"origin": [0.0, 0.0, 0.0], "x_dir": [1.0, 0.0, 0.0], "y_dir": [0.0, 0.0, 1.0]}));
        assert!(axial.get("component").is_none(), "the design's own sketch names no component");
        let turned = Sketch::new("a", Plane::AxialAt(std::f64::consts::FRAC_PI_2)).feature(0);
        assert_eq!(turned["plane"]["plane"]["x_dir"], json!([0.0, 1.0, 0.0]));
    }

    #[test]
    fn a_path_keeps_its_id_and_short_curves_fall_back_to_lines() {
        let mut s = Sketch::new("Path", Plane::Axial);
        s.named_line("axis", [0.0, 0.0], [0.0, 10.0]);
        s.add(&Piece::Fit(vec![[1.0, 1.0], [2.0, 2.0]]));
        s.add(&arc(5.0, 0.3, 0.3));
        s.add(&polygon(&[[0.0, 0.0], [1.0, 0.0], [1.0, 1.0]]));
        let f = s.feature(0);
        let curves = f["sketch"]["curves"].as_array().unwrap();
        assert_eq!(curves[0]["id"], json!("axis"));
        assert_eq!(curves[1]["type"], json!("line"), "a curve through two points is a line");
        assert_eq!(curves.len(), 5, "an arc with no length is left out");
        assert_eq!(s.curves(), 5);
    }
}
