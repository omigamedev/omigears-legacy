//! Bores, hubs and fits: what holds a gear on its shaft, and the room a 3D printer needs.

use crate::outline::{arc, polar, polygon, Move, Outline, Piece, P};
use crate::schema::{choice, num, opt, Field, Params, When, FAR};
use crate::Failure;
use serde_json::{json, Value};
use std::f64::consts::PI;

/// How a part is made, which sets the room left between mating surfaces.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Fit {
    /// Taken off each tooth's thickness at the pitch circle, mm.
    pub backlash: f64,
    /// Added to a bore's size (its diameter, or its width across flats), mm.
    pub clearance: f64,
    pub name: &'static str,
}

/// A printed tooth comes out a little thick and a printed hole a little small: FDM outlines grow
/// by 0.05 to 0.1 mm a side. These make a printed pair run and a printed bore fit its shaft.
pub const PRINT_BACKLASH: f64 = 0.1;
pub const PRINT_BACKLASH_PER_MODULE: f64 = 0.04;
pub const PRINT_CLEARANCE: f64 = 0.2;

/// The fields of the Fit section. `backlash` names the gear's backlash field, or `None` for parts
/// without teeth in mesh.
pub fn fit_fields(backlash: Option<&'static str>) -> Vec<Field> {
    let mut fields = vec![choice(
        "fit",
        "Made by",
        "print",
        &[opt("print", "3D printing (FDM)"), opt("exact", "Machining (exact size)"), opt("custom", "Custom")],
    )
    .help("3D printing leaves room for a printer: teeth a little thinner, bores a little larger. Exact draws the nominal size. Custom shows both numbers")
    .section("Fit")];
    if let Some(title) = backlash {
        fields.push(num("backlash", title, PRINT_BACKLASH, 0.0, 5.0).help("Taken off each tooth's thickness at the pitch circle").when(When::Is("fit", "custom")));
    }
    fields.push(num("clearance", "Bore clearance (mm)", PRINT_CLEARANCE, 0.0, 2.0).help("Added to a bore's diameter, or to its width across flats").when(When::Is("fit", "custom")));
    fields
}

impl Fit {
    /// The fit an entry's inputs ask for. `module` scales a printed gear's backlash.
    pub fn of(p: &Params, module: f64) -> Fit {
        let has_backlash = p.entry().field("backlash").is_some();
        match p.choice("fit") {
            "exact" => Fit { backlash: 0.0, clearance: 0.0, name: "exact" },
            "custom" => Fit { backlash: if has_backlash { p.num("backlash") } else { 0.0 }, clearance: p.num("clearance"), name: "custom" },
            _ => Fit { backlash: print_backlash(module), clearance: PRINT_CLEARANCE, name: "print" },
        }
    }

    pub fn describe(&self) -> Value {
        json!({"made_by": self.name, "backlash_mm": self.backlash, "bore_clearance_mm": self.clearance})
    }
}

/// A printed gear's backlash: 0.1 mm, more on coarse teeth (0.04 x module).
pub fn print_backlash(module: f64) -> f64 {
    let b = PRINT_BACKLASH.max(PRINT_BACKLASH_PER_MODULE * module);
    (b * 1000.0).round() / 1000.0
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Shape {
    Round,
    /// Round with one flat: a motor's D shaft.
    D,
    /// Round with two flats opposite each other.
    DoubleD,
    Hex,
    Square,
    /// Round with a keyway for a parallel key (DIN 6885-1).
    Keyway,
}

/// A hole through a part, for its shaft.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Bore {
    pub shape: Shape,
    /// The shaft's size: its diameter, or its width across flats for a hex or square. 0: no bore.
    pub size: f64,
    /// For D and double D: the shaft measured across its flat, or between its flats. 0: automatic.
    pub flat: f64,
    /// Room added to the size.
    pub clearance: f64,
}

const SHAPES: [(&str, &str); 6] = [("round", "Round"), ("d", "D (one flat)"), ("double_d", "Double D (two flats)"), ("hex", "Hexagon"), ("square", "Square"), ("keyway", "Round with a keyway")];

/// The fields of a bore, their keys starting with `prefix` (`""` for the gear's own, `"mate_"`…).
/// `title` names the part in the first field's title.
pub fn bore_fields(keys: &BoreKeys, title: &'static str) -> Vec<Field> {
    let options: Vec<_> = SHAPES.iter().map(|(v, t)| opt(v, t)).collect();
    vec![
        num(keys.size, title, 0.0, 0.0, FAR).help("The shaft's diameter; its width across flats for a hexagon or a square"),
        choice(keys.shape, "Bore shape", "round", &options).when(When::NonZero(keys.size)),
        num(keys.flat, "Across the flat (mm, 0 = auto)", 0.0, 0.0, FAR)
            .help("A D shaft from its flat to the far side, or a double D between its flats. Automatic: 0.5 mm off a D, as motor shafts have (5 mm: 4.5), and 0.7 of a double D")
            .when(When::NonZero(keys.size).and(When::OneOf(keys.shape, &["d", "double_d"]))),
    ]
}

/// The keys of one bore's fields.
#[derive(Clone, Copy, Debug)]
pub struct BoreKeys {
    pub size: &'static str,
    pub shape: &'static str,
    pub flat: &'static str,
}

pub const BORE: BoreKeys = BoreKeys { size: "bore", shape: "bore_shape", flat: "bore_flat" };
pub const MATE_BORE: BoreKeys = BoreKeys { size: "mate_bore", shape: "mate_bore_shape", flat: "mate_bore_flat" };
pub const PINION_BORE: BoreKeys = BoreKeys { size: "pinion_bore", shape: "pinion_bore_shape", flat: "pinion_bore_flat" };

impl Bore {
    pub const NONE: Bore = Bore { shape: Shape::Round, size: 0.0, flat: 0.0, clearance: 0.0 };

    pub fn round(diameter: f64, clearance: f64) -> Bore {
        Bore { shape: Shape::Round, size: diameter, flat: 0.0, clearance }
    }

    /// The bore an entry's inputs ask for under `keys`, with the fit's clearance.
    pub fn of(p: &Params, keys: &BoreKeys, fit: &Fit) -> Bore {
        let shape = match p.choice(keys.shape) {
            "d" => Shape::D,
            "double_d" => Shape::DoubleD,
            "hex" => Shape::Hex,
            "square" => Shape::Square,
            "keyway" => Shape::Keyway,
            _ => Shape::Round,
        };
        Bore { shape, size: p.num(keys.size), flat: p.num(keys.flat), clearance: fit.clearance }
    }

    pub fn is_some(&self) -> bool {
        self.size > 0.0
    }

    /// A D shaft's flat, measured to the far side, when none is given: 0.5 mm off the diameter,
    /// as stepper and gear motors have it (3: 2.5, 4: 3.5, 5: 4.5, 6.35: 5.85, 8: 7.5); a shaft
    /// under 2 mm keeps three quarters of its diameter, one over 10 mm 0.95 of it.
    pub fn d_flat(size: f64) -> f64 {
        if size > 10.0 {
            0.95 * size
        } else {
            (size - 0.5).max(0.75 * size)
        }
    }

    /// The size as drawn: with the clearance.
    fn drawn(&self) -> f64 {
        self.size + self.clearance
    }

    /// The shaft across its flat (D) or between its flats (double D), as drawn.
    fn flat_drawn(&self) -> f64 {
        let nominal = if self.flat > 0.0 {
            self.flat
        } else if self.shape == Shape::D {
            Self::d_flat(self.size)
        } else {
            0.7 * self.size
        };
        nominal + self.clearance
    }

    /// The key's width and the depth of its seat in the hub, for the shaft's diameter (DIN 6885-1;
    /// below 6 mm, a quarter of the diameter wide and an eighth deep).
    pub fn key(&self) -> (f64, f64) {
        const KEYS: [(f64, f64, f64); 15] = [
            (8.0, 2.0, 1.0),
            (10.0, 3.0, 1.4),
            (12.0, 4.0, 1.8),
            (17.0, 5.0, 2.3),
            (22.0, 6.0, 2.8),
            (30.0, 8.0, 3.3),
            (38.0, 10.0, 3.3),
            (44.0, 12.0, 3.3),
            (50.0, 14.0, 3.8),
            (58.0, 16.0, 4.3),
            (65.0, 18.0, 4.4),
            (75.0, 20.0, 4.9),
            (85.0, 22.0, 5.4),
            (95.0, 25.0, 5.4),
            (110.0, 28.0, 6.4),
        ];
        let d = self.size;
        if d < 6.0 {
            return (d / 4.0, d / 8.0);
        }
        KEYS.iter().find(|(up_to, _, _)| d <= *up_to).map_or((d / 4.0, d / 16.0), |&(_, b, t)| (b, t))
    }

    /// The largest distance from the bore's centre to its edge: what the part around it must clear.
    pub fn reach(&self) -> f64 {
        let s = self.drawn();
        match self.shape {
            Shape::Round | Shape::D | Shape::DoubleD => s / 2.0,
            Shape::Hex => s / 3f64.sqrt(),
            Shape::Square => s / 2f64.sqrt(),
            Shape::Keyway => {
                let (b, t) = self.key();
                ((s / 2.0 + t + self.clearance / 2.0).powi(2) + ((b + self.clearance) / 2.0).powi(2)).sqrt()
            }
        }
    }

    /// Refuses a bore that is not a shape (a flat outside the shaft), or that reaches within a
    /// tenth of `room` of it: `room` is the radius the part has for it, such as its root circle.
    pub fn check(&self, keys: &BoreKeys, room: f64) -> Result<(), Failure> {
        if !self.is_some() {
            return Ok(());
        }
        if matches!(self.shape, Shape::D | Shape::DoubleD) && self.flat > 0.0 {
            let least = if self.shape == Shape::D { 0.5 * self.size } else { 0.2 * self.size };
            if !(self.flat > least && self.flat < self.size) {
                return Err(Failure::Input(keys.flat, format!("must be 0 (automatic) or between {least:.3} and {:.3} mm, the shaft's diameter", self.size)));
            }
        }
        let most = 0.9 * room;
        if self.reach() >= most {
            let what = match self.shape {
                Shape::Hex | Shape::Square => "its corners reach",
                Shape::Keyway => "its keyway reaches",
                _ => "it reaches",
            };
            return Err(Failure::Input(keys.size, format!("is too large: {what} {:.3} mm from the centre, and {most:.3} mm is the most that leaves a wall", self.reach())));
        }
        Ok(())
    }

    /// The bore's outline about `centre`, turned by `turn` radians; nothing when there is no bore.
    /// A flat, a hexagon's flat and a keyway face +Y before the turn.
    pub fn outline(&self, centre: P, turn: f64) -> Outline {
        if !self.is_some() {
            return Vec::new();
        }
        let r = self.drawn() / 2.0;
        let pieces: Outline = match self.shape {
            Shape::Round => vec![Piece::Circle { c: [0.0, 0.0], r }],
            Shape::D => {
                // The flat lies at y = flat - r above the centre.
                let y = (self.flat_drawn() - self.drawn() / 2.0).min(r * 0.999);
                let a = (y / r).asin();
                vec![arc(r, PI - a, 2.0 * PI + a), Piece::Line(vec![polar(r, a), polar(r, PI - a)])]
            }
            Shape::DoubleD => {
                let y = (self.flat_drawn() / 2.0).min(r * 0.999);
                let a = (y / r).asin();
                vec![arc(r, -a, a), Piece::Line(vec![polar(r, a), polar(r, PI - a)]), arc(r, PI - a, PI + a), Piece::Line(vec![polar(r, PI + a), polar(r, -a)])]
            }
            Shape::Hex => {
                let corner = self.drawn() / 3f64.sqrt();
                vec![polygon(&(0..6).map(|k| polar(corner, PI / 3.0 * f64::from(k))).collect::<Vec<_>>())]
            }
            Shape::Square => vec![polygon(&[[r, r], [-r, r], [-r, -r], [r, -r]])],
            Shape::Keyway => {
                let (b, t) = self.key();
                let half = (b + self.clearance) / 2.0;
                let top = r + t + self.clearance / 2.0;
                // Where the keyway's sides leave the bore.
                let a = (half / r).min(0.999).acos();
                vec![arc(r, PI - a, 2.0 * PI + a), Piece::Line(vec![polar(r, a), [half, top], [-half, top], polar(r, PI - a)])]
            }
        };
        crate::outline::moved(&pieces, Move::at(turn, centre))
    }

    pub fn describe(&self) -> Value {
        if !self.is_some() {
            return Value::Null;
        }
        let shape = match self.shape {
            Shape::Round => "round",
            Shape::D => "d",
            Shape::DoubleD => "double_d",
            Shape::Hex => "hex",
            Shape::Square => "square",
            Shape::Keyway => "keyway",
        };
        let mut out = json!({"shape": shape, "size_mm": self.size, "drawn_mm": self.drawn()});
        match self.shape {
            Shape::D | Shape::DoubleD => out["across_flat_mm"] = json!(self.flat_drawn() - self.clearance),
            Shape::Keyway => {
                let (b, t) = self.key();
                out["key_width_mm"] = json!(b);
                out["keyway_depth_mm"] = json!(t);
            }
            _ => {}
        }
        out
    }
}

/// A boss on a gear's face, round the bore, for a set screw or simply more grip on the shaft.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Hub {
    pub height: f64,
    pub diameter: f64,
}

pub fn hub_fields() -> Vec<Field> {
    vec![
        num("hub", "Hub height (mm, 0 = none)", 0.0, 0.0, FAR).help("A boss on the top face, round the bore"),
        num("hub_diameter", "Hub diameter (mm, 0 = auto)", 0.0, 0.0, FAR).help("Automatic: twice the bore, at least the bore plus 6 mm").when(When::NonZero("hub")),
    ]
}

impl Hub {
    /// The hub an entry's inputs ask for, round `bore`, on a part whose face has `room` mm of
    /// radius for it (its root circle).
    pub fn of(p: &Params, bore: &Bore, room: f64) -> Result<Option<Hub>, Failure> {
        let height = p.num("hub");
        if height <= 0.0 {
            return Ok(None);
        }
        let given = p.num("hub_diameter");
        let least = 2.0 * bore.reach() + 2.0;
        let diameter = if given > 0.0 { given } else { (2.0 * bore.size).max(bore.size + 6.0).max(least).min(2.0 * room) };
        if diameter < least || diameter > 2.0 * room + 1e-9 {
            return Err(Failure::Input("hub_diameter", format!("must be 0 (automatic) or {least:.3} to {:.3} mm: a wall round the bore, within the gear's root circle", 2.0 * room)));
        }
        Ok(Some(Hub { height, diameter }))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::outline::{enclosed_area, loops, reach};

    fn bore(shape: Shape, size: f64) -> Bore {
        Bore { shape, size, flat: 0.0, clearance: 0.0 }
    }

    #[test]
    fn every_shape_is_one_closed_loop_of_the_right_size() {
        let r: f64 = 2.5;
        let cases = [
            (bore(Shape::Round, 5.0), PI * r * r),
            // A hexagon 5 across flats: 6 triangles of height 2.5.
            (bore(Shape::Hex, 5.0), 2.0 * 3f64.sqrt() * r * r),
            (bore(Shape::Square, 5.0), 25.0),
        ];
        for (b, want) in cases {
            let o = b.outline([0.0, 0.0], 0.0);
            assert_eq!(loops(&o, 0.01).len(), 1, "{:?}", b.shape);
            assert!((enclosed_area(&o, 0.0005) - want).abs() < 1e-3, "{:?}: {}", b.shape, enclosed_area(&o, 0.0005));
            assert!((reach(&o) - b.reach()).abs() < 1e-6, "{:?}", b.shape);
        }
        // A 5 mm D shaft 4.5 across its flat: the circle less a segment 0.5 deep.
        let d = Bore { flat: 4.5, ..bore(Shape::D, 5.0) };
        let segment = |h: f64| r * r * ((r - h) / r).acos() - (r - h) * (2.0 * r * h - h * h).sqrt();
        let o = d.outline([0.0, 0.0], 0.0);
        assert_eq!(loops(&o, 0.01).len(), 1);
        assert!((enclosed_area(&o, 0.0005) - (PI * r * r - segment(0.5))).abs() < 1e-3);
        // The flat faces +Y: the highest point is 2 above the centre.
        let top = o.iter().flat_map(|p| p.sample(0.01)).map(|p| p[1]).fold(f64::MIN, f64::max);
        assert!((top - 2.0).abs() < 1e-9);
        // A double D 3 between its flats.
        let dd = Bore { flat: 3.0, ..bore(Shape::DoubleD, 5.0) };
        let o = dd.outline([0.0, 0.0], 0.0);
        assert_eq!(loops(&o, 0.01).len(), 1);
        assert!((enclosed_area(&o, 0.0005) - (PI * r * r - 2.0 * segment(1.0))).abs() < 1e-3);
        // A keyway on an 8 mm bore: 2 wide, 1 deep above the bore (DIN 6885).
        let k = bore(Shape::Keyway, 8.0);
        assert_eq!(k.key(), (2.0, 1.0));
        let o = k.outline([0.0, 0.0], 0.0);
        assert_eq!(loops(&o, 0.01).len(), 1);
        let top = o.iter().flat_map(|p| p.sample(0.01)).map(|p| p[1]).fold(f64::MIN, f64::max);
        assert!((top - 5.0).abs() < 1e-9);
        assert_eq!(bore(Shape::Keyway, 20.0).key(), (6.0, 2.8));
        assert_eq!(bore(Shape::Keyway, 4.0).key(), (1.0, 0.5));
    }

    #[test]
    fn clearance_grows_every_shape_and_placement_moves_it() {
        let tight = bore(Shape::Hex, 5.0);
        let loose = Bore { clearance: 0.2, ..tight };
        assert!((loose.reach() - 5.2 / 3f64.sqrt()).abs() < 1e-12);
        let d = Bore { clearance: 0.2, flat: 4.5, ..bore(Shape::D, 5.0) };
        let top = d.outline([0.0, 0.0], 0.0).iter().flat_map(|p| p.sample(0.01)).map(|p| p[1]).fold(f64::MIN, f64::max);
        // The flat moves out by half the clearance, as the round part does.
        assert!((top - 2.1).abs() < 1e-9, "{top}");
        // Turned a quarter and shifted: the flat faces -X about (10, 0).
        let turned = d.outline([10.0, 0.0], PI / 2.0);
        let left = turned.iter().flat_map(|p| p.sample(0.01)).map(|p| p[0]).fold(f64::MAX, f64::min);
        assert!((left - 7.9).abs() < 1e-9, "{left}");
        assert!(Bore::NONE.outline([0.0, 0.0], 0.0).is_empty());
    }

    #[test]
    fn a_bore_must_leave_a_wall_and_a_flat_must_be_on_the_shaft() {
        assert!(bore(Shape::Round, 8.0).check(&BORE, 10.0).is_ok());
        assert!(matches!(bore(Shape::Round, 18.0).check(&BORE, 10.0), Err(Failure::Input("bore", _))));
        // A hexagon's corners reach further than its flats.
        assert!(bore(Shape::Round, 15.0).check(&BORE, 10.0).is_ok());
        assert!(matches!(bore(Shape::Hex, 16.0).check(&MATE_BORE, 10.0), Err(Failure::Input("mate_bore", _))));
        for flat in [5.0, 6.0, 2.0] {
            assert!(matches!(Bore { flat, ..bore(Shape::D, 5.0) }.check(&BORE, 10.0), Err(Failure::Input("bore_flat", _))), "{flat}");
        }
        assert!(Bore { flat: 4.5, ..bore(Shape::D, 5.0) }.check(&BORE, 10.0).is_ok());
        assert!(Bore::NONE.check(&BORE, 0.1).is_ok());
    }

    #[test]
    fn printing_leaves_room() {
        assert_eq!(print_backlash(2.0), 0.1);
        assert_eq!(print_backlash(5.0), 0.2);
        assert_eq!(print_backlash(0.5), 0.1);
    }
}
