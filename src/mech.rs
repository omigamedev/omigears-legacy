//! Mechanisms that go with gears: ratchets and their pawls, Geneva drives, chain sprockets and
//! timing pulleys. Outlines only; `entries/mech.rs` builds them.

use crate::outline::{polar, Move, Outline, Piece, P};
use std::f64::consts::PI;

type Refusal = (&'static str, String);

fn add(a: P, b: P) -> P {
    [a[0] + b[0], a[1] + b[1]]
}

fn sub(a: P, b: P) -> P {
    [a[0] - b[0], a[1] - b[1]]
}

fn scale(a: P, k: f64) -> P {
    [a[0] * k, a[1] * k]
}

fn dot(a: P, b: P) -> f64 {
    a[0] * b[0] + a[1] * b[1]
}

fn len(a: P) -> f64 {
    a[0].hypot(a[1])
}

fn unit(a: P) -> P {
    scale(a, 1.0 / len(a))
}

/// `a` turned a quarter turn counter-clockwise.
fn left(a: P) -> P {
    [-a[1], a[0]]
}

fn angle(a: P) -> f64 {
    a[1].atan2(a[0])
}

/// The counter-clockwise turn from angle `from` to angle `to`, 0 to 2 pi.
fn sweep(from: f64, to: f64) -> f64 {
    (to - from).rem_euclid(2.0 * PI)
}

/// Where the circles about `c1` and `c2` cross, if they do.
fn meet(c1: P, r1: f64, c2: P, r2: f64) -> Option<(P, P)> {
    let d = len(sub(c2, c1));
    if d <= 0.0 || d > r1 + r2 || d < (r1 - r2).abs() {
        return None;
    }
    let along = (d * d + r1 * r1 - r2 * r2) / (2.0 * d);
    let across = (r1 * r1 - along * along).max(0.0).sqrt();
    let e = unit(sub(c2, c1));
    let foot = add(c1, scale(e, along));
    Some((add(foot, scale(left(e), across)), sub(foot, scale(left(e), across))))
}

/// The two points where lines from `q` touch the circle about `c`.
fn tangents(q: P, c: P, r: f64) -> Option<(P, P)> {
    let d = len(sub(q, c));
    if d <= r {
        return None;
    }
    let (base, open) = (angle(sub(q, c)), (r / d).acos());
    Some((add(c, polar(r, base + open)), add(c, polar(r, base - open))))
}

/// A ratchet wheel: teeth with one steep face, which a pawl holds, and one long back, which lifts
/// the pawl as the wheel turns the free way.
#[derive(Clone, Debug)]
pub struct Ratchet {
    pub teeth: u32,
    /// Over the tips, mm.
    pub diameter: f64,
    /// The teeth's height, mm; 0 makes it 0.3 of the pitch.
    pub tooth_height: f64,
    /// Turns freely counter-clockwise seen from above, and is held clockwise. False: the mirror.
    pub ccw: bool,
}

/// A pawl for a [`Ratchet`].
#[derive(Clone, Debug)]
pub struct Pawl {
    /// Its pivot, in the wheel's frame.
    pub pivot: P,
    /// Its outline and pivot hole about its pivot, as it sits in the tooth space behind the
    /// wheel's tooth on +X.
    pub outline: Outline,
    /// From the pivot to the face it bears on, mm.
    pub length: f64,
}

impl Ratchet {
    /// How far a tooth's steep face leans back over its foot, so that the load pulls the pawl in.
    const UNDERCUT: f64 = 8.0 * PI / 180.0;

    pub fn pitch(&self) -> f64 {
        PI * self.diameter / f64::from(self.teeth)
    }

    pub fn height(&self) -> f64 {
        if self.tooth_height > 0.0 {
            self.tooth_height
        } else {
            0.3 * self.pitch()
        }
    }

    pub fn tip_radius(&self) -> f64 {
        self.diameter / 2.0
    }

    pub fn root_radius(&self) -> f64 {
        self.tip_radius() - self.height()
    }

    /// The width of a tooth's tip, along the tip circle.
    pub fn land(&self) -> f64 {
        (0.15 * self.pitch()).max(0.6).min(0.4 * self.pitch())
    }

    pub fn validate(&self) -> Result<(), Refusal> {
        if self.teeth < 6 {
            return Err(("teeth", "must be at least 6".into()));
        }
        if !(self.diameter > 0.0 && self.diameter.is_finite()) {
            return Err(("diameter", "must be more than 0".into()));
        }
        let (h, most) = (self.height(), (0.6 * self.pitch()).min(0.5 * self.tip_radius()));
        if !(h > 0.0 && h <= most) {
            return Err(("tooth_height", format!("must be 0 (automatic) or at most {most:.3} mm: 0.6 of the {:.3} mm pitch, and half the radius", self.pitch())));
        }
        Ok(())
    }

    /// Tooth 0 of the wheel that turns counter-clockwise: the foot of its steep face on +X, the
    /// face's top, and the far end of its tip.
    fn tooth(&self) -> (P, P, P) {
        let (r, rf) = (self.tip_radius(), self.root_radius());
        let foot = [rf, 0.0];
        // Along the face, leaning back by the undercut, out to the tip circle.
        let u = Self::UNDERCUT;
        let t = -rf * u.cos() + (rf * rf * u.cos() * u.cos() + r * r - rf * rf).sqrt();
        let top = add(foot, scale([u.cos(), -u.sin()], t));
        (foot, top, polar(r, angle(top) + self.land() / r))
    }

    fn handed(&self, pieces: Outline) -> Outline {
        if self.ccw {
            pieces
        } else {
            pieces.iter().map(Piece::mirrored).collect()
        }
    }

    /// The wheel's outline, a steep face on +X.
    pub fn outline(&self) -> Result<Outline, Refusal> {
        self.validate()?;
        let tau = 2.0 * PI / f64::from(self.teeth);
        let (foot, top, end) = self.tooth();
        let mut pieces = Vec::new();
        for k in 0..self.teeth {
            let m = Move::turn(tau * f64::from(k));
            // The back of the tooth before, down to this tooth's foot, and up its face.
            pieces.push(Piece::Line(vec![Move::turn(tau * (f64::from(k) - 1.0)).point(end), m.point(foot), m.point(top)]));
            pieces.push(Piece::Arc { c: [0.0, 0.0], a: m.point(top), b: m.point(end) });
        }
        Ok(self.handed(pieces))
    }

    /// A pawl that holds the tooth on +X, with a pivot hole of `pivot` mm, standing `clear` mm off
    /// the teeth it does not bear on. Its tip fills the tooth space: one side on the steep face,
    /// the other along the back of the tooth behind, which lifts it as the wheel turns.
    pub fn pawl(&self, pivot: f64, clear: f64) -> Result<Pawl, Refusal> {
        self.validate()?;
        if !(pivot > 0.0) {
            return Err(("pawl_pivot", "must be more than 0".into()));
        }
        let (r, h, tau) = (self.tip_radius(), self.height(), 2.0 * PI / f64::from(self.teeth));
        let (foot, top, end) = self.tooth();
        let behind = Move::turn(-tau).point(end);
        // The space's two sides, and their normals into it.
        let (face, back) = (unit(sub(top, foot)), unit(sub(behind, foot)));
        let (into_face, into_back) = (scale(left(face), -1.0), left(back));
        // The tip's corner: `clear` off both sides.
        let det = into_face[0] * into_back[1] - into_face[1] * into_back[0];
        let corner = add(foot, [clear * (into_back[1] - into_face[1]) / det, clear * (into_face[0] - into_back[0]) / det]);
        // Up the face to just under the tip, and along the back to just past the tip circle.
        let reach = |from: P, along: P, radius: f64| {
            let b = dot(from, along);
            add(from, scale(along, -b + (b * b - dot(from, from) + radius * radius).max(0.0).sqrt()))
        };
        let bearing = reach(corner, face, r - 0.1 * h);
        let heel = reach(corner, back, r + clear.max(0.1) + 0.05 * h);
        // The pivot lies on the tangent at the middle of the face, behind it, so the load passes
        // through the pivot and the undercut pulls the pawl in. It clears the tips by a millimetre,
        // and stands further off if the pawl's arm would otherwise cross them.
        let boss = pivot / 2.0 + 2.5;
        let mid = scale(add(foot, top), 0.5);
        let away = scale(left(unit(mid)), -1.0);
        let least = ((r + boss + 1.0).powi(2) - dot(mid, mid)).max(0.0).sqrt();
        let mut length = least.max(2.0 * self.pitch());
        for _ in 0..40 {
            let centre = add(mid, scale(away, length));
            // The arm's sides leave the tip towards the boss: the outer one from the top of the
            // bearing face, the inner one from the heel.
            let outer_side = if dot(left(away), mid) > 0.0 { left(away) } else { scale(left(away), -1.0) };
            let pick = |from: P, outer: bool| {
                tangents(from, centre, boss).map(|(a, b)| if (dot(sub(a, centre), outer_side) > 0.0) == outer { a } else { b })
            };
            let (Some(out), Some(inn)) = (pick(bearing, true), pick(heel, false)) else {
                length *= 1.15;
                continue;
            };
            // The inner side must stay outside the tips all the way.
            let clear_of_tips = (0..=24).all(|i| len(add(heel, scale(sub(inn, heel), f64::from(i) / 24.0))) >= r + 0.5 * clear.max(0.1));
            if !clear_of_tips {
                length *= 1.15;
                continue;
            }
            // Round the boss, the far way.
            let (a_out, a_in, a_far) = (angle(sub(out, centre)), angle(sub(inn, centre)), angle(away));
            let round = if sweep(a_out, a_far) < sweep(a_out, a_in) { Piece::Arc { c: centre, a: out, b: inn } } else { Piece::Arc { c: centre, a: inn, b: out } };
            let pieces = vec![Piece::Line(vec![heel, corner, bearing, out]), round, Piece::Line(vec![inn, heel]), Piece::Circle { c: centre, r: pivot / 2.0 + clear / 2.0 }];
            let about_pivot = Move::at(0.0, scale(centre, -1.0));
            let outline = self.handed(pieces.iter().map(|p| p.moved(about_pivot)).collect());
            let pivot_at = if self.ccw { centre } else { [centre[0], -centre[1]] };
            return Ok(Pawl { pivot: pivot_at, outline, length });
        }
        Err(("tooth_height", "leaves no pawl that clears the teeth: use lower teeth or more of them".into()))
    }
}

/// A Geneva drive: a driver whose pin enters a slot of the wheel once a turn and moves it one
/// step, and whose disc holds the wheel still for the rest of the turn.
#[derive(Clone, Debug)]
pub struct Geneva {
    pub slots: u32,
    /// Between the driver's and the wheel's axes, mm.
    pub centre: f64,
    /// The driving pin's diameter, mm.
    pub pin: f64,
    /// The room between the pin and a slot, and between the driver's disc and the wheel, mm.
    pub clear: f64,
}

impl Geneva {
    fn half(&self) -> f64 {
        PI / f64::from(self.slots)
    }

    /// The pin's distance from the driver's axis: it enters each slot square to it.
    pub fn crank(&self) -> f64 {
        self.centre * self.half().sin()
    }

    pub fn wheel_radius(&self) -> f64 {
        self.centre * self.half().cos()
    }

    pub fn slot_width(&self) -> f64 {
        self.pin + self.clear
    }

    /// The radius of the hollows in the wheel's rim, about the driver's axis.
    pub fn hollow(&self) -> f64 {
        self.crank() - 1.5 * self.pin
    }

    /// The radius of the driver's disc, which runs in the hollows.
    pub fn disc(&self) -> f64 {
        self.hollow() - self.clear
    }

    /// The innermost point of a slot, from the wheel's axis.
    pub fn slot_floor(&self) -> f64 {
        self.centre - self.crank() - self.slot_width() / 2.0
    }

    /// The disc's smallest radius, in the middle of its cut-away, on the pin's side.
    pub fn disc_waist(&self) -> f64 {
        self.disc() * (self.centre - self.wheel_radius()) / self.crank() - self.clear
    }

    /// The largest pin the drive takes.
    pub fn largest_pin(&self) -> f64 {
        0.25 * self.crank()
    }

    /// Half the angle the rim's hollow spans, seen from the wheel's axis.
    fn hollow_half(&self) -> f64 {
        let (b, c, y) = (self.wheel_radius(), self.centre, self.hollow());
        ((b * b + c * c - y * y) / (2.0 * b * c)).clamp(-1.0, 1.0).acos()
    }

    pub fn validate(&self) -> Result<(), Refusal> {
        if !(3..=24).contains(&self.slots) {
            return Err(("slots", "must be 3 to 24".into()));
        }
        if !(self.centre > 0.0 && self.centre.is_finite()) {
            return Err(("centre_distance", "must be more than 0".into()));
        }
        if !(self.pin > 0.0 && self.pin <= self.largest_pin() + 1e-9) {
            return Err(("pin_diameter", format!("must be 0 (automatic) or at most {:.3} mm, a quarter of the pin's {:.3} mm crank radius", self.largest_pin(), self.crank())));
        }
        let room = self.half() - self.hollow_half() - (self.slot_width() / (2.0 * self.wheel_radius())).asin();
        if !(room > 0.0 && self.slot_floor() > 0.5 && self.disc() > 0.0 && self.disc_waist() > 0.0) {
            return Err(("slots", format!("leave no rim between the slots and the hollows at this size: use fewer slots, a smaller pin or a larger centre distance (the pin's crank radius is {:.3} mm)", self.crank())));
        }
        Ok(())
    }

    /// The wheel's outline about its axis, a slot on +X.
    pub fn wheel_outline(&self) -> Result<Outline, Refusal> {
        self.validate()?;
        let (b, c, w) = (self.wheel_radius(), self.centre, self.slot_width());
        let (tau, beta) = (2.0 * self.half(), self.hollow_half());
        let floor = c - self.crank();
        let mouth = (b * b - w * w / 4.0).sqrt();
        let mut pieces = Vec::new();
        for k in 0..self.slots {
            let slot = Move::turn(tau * f64::from(k));
            let next = Move::turn(tau * f64::from(k + 1));
            let bisector = tau * (f64::from(k) + 0.5);
            let (enter, leave) = (polar(b, bisector - beta), polar(b, bisector + beta));
            // In along the slot's lower side, round its floor, out along its upper side.
            pieces.push(Piece::Line(vec![slot.point([mouth, -w / 2.0]), slot.point([floor, -w / 2.0])]));
            pieces.push(Piece::Arc { c: slot.point([floor, 0.0]), a: slot.point([floor, w / 2.0]), b: slot.point([floor, -w / 2.0]) });
            pieces.push(Piece::Line(vec![slot.point([floor, w / 2.0]), slot.point([mouth, w / 2.0])]));
            // The rim to the hollow, the hollow about the driver's axis, the rim to the next slot.
            pieces.push(Piece::Arc { c: [0.0, 0.0], a: slot.point([mouth, w / 2.0]), b: enter });
            pieces.push(Piece::Arc { c: polar(c, bisector), a: leave, b: enter });
            pieces.push(Piece::Arc { c: [0.0, 0.0], a: leave, b: next.point([mouth, -w / 2.0]) });
        }
        Ok(pieces)
    }

    /// The driver's disc about the driver's axis, the pin on +X: a circle cut away on the pin's
    /// side, from where the pin enters a slot to where it leaves, to let the wheel's rim pass.
    pub fn disc_outline(&self) -> Result<Outline, Refusal> {
        self.validate()?;
        let (z, a) = (self.disc(), self.crank());
        // The cut is the wheel's rim circle shrunk about the driver's axis until it ends where the
        // disc must let go: on the line of centres as the pin enters. The clearance widens it.
        let open = PI / 2.0 - self.half();
        let (centre, radius) = ([self.centre * z / a, 0.0], self.wheel_radius() * z / a + self.clear);
        let (up, down) = meet([0.0, 0.0], z, centre, radius).ok_or(("slots", "leave no disc on the driver".to_string()))?;
        let (up, down) = if up[1] > down[1] { (up, down) } else { (down, up) };
        debug_assert!(angle(up) >= open - 1e-9);
        Ok(vec![Piece::Arc { c: [0.0, 0.0], a: up, b: down }, Piece::Arc { c: centre, a: up, b: down }])
    }

    /// The wheel's turn, radians, when the driver's pin is `at` radians from the line of centres
    /// (0: half way through a step), and whether the pin is in a slot then.
    pub fn wheel_turn(&self, at: f64) -> (f64, bool) {
        let open = PI / 2.0 - self.half();
        let at = (at + PI).rem_euclid(2.0 * PI) - PI;
        if at.abs() >= open {
            return (if at > 0.0 { -self.half() } else { self.half() }, false);
        }
        let pin = polar(self.crank(), at);
        // The slot points from the wheel's axis, at (centre, 0), to the pin.
        ((angle(sub(pin, [self.centre, 0.0])) - PI + PI).rem_euclid(2.0 * PI) - PI, true)
    }
}

/// A sprocket for a roller chain, with the tooth form of ISO 606: a seat for the roller, and
/// flanks that let it roll out.
#[derive(Clone, Debug)]
pub struct Sprocket {
    pub teeth: u32,
    /// The chain's pitch, mm.
    pub pitch: f64,
    /// The chain's roller diameter, mm.
    pub roller: f64,
    /// Added to the roller's seat, mm: room for a printed tooth.
    pub clear: f64,
}

impl Sprocket {
    pub fn pitch_radius(&self) -> f64 {
        self.pitch / (2.0 * (PI / f64::from(self.teeth)).sin())
    }

    pub fn root_radius(&self) -> f64 {
        self.pitch_radius() - self.seat_radius()
    }

    /// The roller's seat: midway in the standard's range, 0.505 d to 0.505 d + 0.069 d^(1/3).
    pub fn seat_radius(&self) -> f64 {
        0.505 * self.roller + 0.0345 * self.roller.cbrt() + self.clear / 2.0
    }

    /// The angle the seat spans: midway between 120 and 140 degrees, less 90 / z.
    fn seat_angle(&self) -> f64 {
        (130.0 - 90.0 / f64::from(self.teeth)).to_radians()
    }

    /// The flanks' radius: midway between 0.12 d (z + 2) and 0.008 d (z^2 + 180).
    fn flank_radius(&self) -> f64 {
        let z = f64::from(self.teeth);
        (0.12 * self.roller * (z + 2.0) + 0.008 * self.roller * (z * z + 180.0)) / 2.0
    }

    /// The tip circle the standard allows, midway between its least and most: d + p (1 - 1.6/z)
    /// - d1 and d + 1.25 p - d1. Teeth whose flanks meet lower end in a point there instead.
    pub fn tip_radius(&self) -> f64 {
        let z = f64::from(self.teeth);
        let (d, p, d1) = (2.0 * self.pitch_radius(), self.pitch, self.roller);
        let standard = (2.0 * d + p * (2.25 - 1.6 / z) - 2.0 * d1) / 4.0;
        self.tooth().map_or(standard, |(_, _, tip)| len(tip).min(standard))
    }

    pub fn validate(&self) -> Result<(), Refusal> {
        if self.teeth < 6 {
            return Err(("teeth", "must be at least 6".into()));
        }
        if !(self.pitch > 0.0 && self.pitch.is_finite()) {
            return Err(("pitch", "must be more than 0".into()));
        }
        if !(self.roller > 0.0 && self.roller < 0.8 * self.pitch) {
            return Err(("roller_diameter", format!("must be more than 0 and less than {:.3} mm, 0.8 of the pitch", 0.8 * self.pitch)));
        }
        Ok(())
    }

    /// The gap on +X: its seat's centre, the upper end of the seat, and where the upper flank
    /// ends, at the tip circle or at the point it makes with the next gap's flank.
    fn tooth(&self) -> Option<(P, P, P)> {
        let z = f64::from(self.teeth);
        let (ri, re, half) = (self.seat_radius(), self.flank_radius(), PI / z);
        let centre = [self.pitch_radius(), 0.0];
        // The seat ends half its angle either side of the line to the axis.
        let towards = polar(1.0, PI - self.seat_angle() / 2.0);
        let seat_end = add(centre, scale(towards, ri));
        let flank_centre = add(centre, scale(towards, ri + re));
        let from = angle(sub(seat_end, flank_centre));
        let first = |candidates: [Option<P>; 2]| candidates.into_iter().flatten().min_by(|a, b| sweep(from, angle(sub(*a, flank_centre))).total_cmp(&sweep(from, angle(sub(*b, flank_centre)))));
        let (d, p, d1) = (2.0 * self.pitch_radius(), self.pitch, self.roller);
        let standard = (2.0 * d + p * (2.25 - 1.6 / z) - 2.0 * d1) / 4.0;
        // Where the flank crosses the tip circle, and where it crosses the middle of the tooth.
        let at_tip = meet(flank_centre, re, [0.0, 0.0], standard).and_then(|(a, b)| first([Some(a), Some(b)]));
        let ray = polar(1.0, half);
        let along = dot(flank_centre, ray);
        let root = along * along - dot(flank_centre, flank_centre) + re * re;
        let at_middle = (root >= 0.0).then(|| first([Some(scale(ray, along - root.sqrt())), Some(scale(ray, along + root.sqrt()))])).flatten();
        let end = match (at_tip, at_middle) {
            (Some(tip), Some(middle)) => {
                if angle(tip) < half {
                    tip
                } else {
                    middle
                }
            }
            (Some(tip), None) if angle(tip) < half => tip,
            (None, Some(middle)) => middle,
            _ => return None,
        };
        Some((centre, seat_end, end))
    }

    /// The sprocket's outline, a roller's seat on +X.
    pub fn outline(&self) -> Result<Outline, Refusal> {
        self.validate()?;
        let unfit = || ("teeth", "make no tooth with this chain: its roller is too large for its pitch".to_string());
        let (centre, seat_end, end) = self.tooth().ok_or_else(unfit)?;
        if !(self.root_radius() > 0.0 && len(end) > self.pitch_radius()) {
            return Err(unfit());
        }
        let (ri, re) = (self.seat_radius(), self.flank_radius());
        let flank_centre = add(centre, scale(unit(sub(seat_end, centre)), ri + re));
        let flip = |p: P| [p[0], -p[1]];
        let upper = Piece::Arc { c: flank_centre, a: seat_end, b: end };
        let gap = [upper.mirrored(), Piece::Arc { c: centre, a: seat_end, b: flip(seat_end) }, upper];
        let tau = 2.0 * PI / f64::from(self.teeth);
        let pointed = angle(end) >= tau / 2.0 - 1e-9;
        let mut pieces = Vec::new();
        for k in 0..self.teeth {
            let m = Move::turn(tau * f64::from(k));
            pieces.extend(gap.iter().map(|p| p.moved(m)));
            if !pointed {
                pieces.push(Piece::Arc { c: [0.0, 0.0], a: m.point(end), b: Move::turn(tau * f64::from(k + 1)).point(flip(end)) });
            }
        }
        Ok(pieces)
    }
}

/// A roller chain's sizes, mm: its pitch, its roller's diameter and the width between its inner
/// plates.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Chain {
    pub key: &'static str,
    pub title: &'static str,
    pub pitch: f64,
    pub roller: f64,
    pub width: f64,
}

/// The chains of ISO 606 (B series) and ANSI B29.1, and the bicycle's two.
pub const CHAINS: [Chain; 14] = [
    Chain { key: "04b", title: "04B (6 mm)", pitch: 6.0, roller: 4.0, width: 2.8 },
    Chain { key: "05b", title: "05B (8 mm)", pitch: 8.0, roller: 5.0, width: 3.0 },
    Chain { key: "06b", title: "06B (3/8 in)", pitch: 9.525, roller: 6.35, width: 5.72 },
    Chain { key: "08b", title: "08B (1/2 in)", pitch: 12.7, roller: 8.51, width: 7.75 },
    Chain { key: "10b", title: "10B (5/8 in)", pitch: 15.875, roller: 10.16, width: 9.65 },
    Chain { key: "12b", title: "12B (3/4 in)", pitch: 19.05, roller: 12.07, width: 11.68 },
    Chain { key: "25", title: "ANSI 25 (1/4 in)", pitch: 6.35, roller: 3.3, width: 3.18 },
    Chain { key: "35", title: "ANSI 35 (3/8 in)", pitch: 9.525, roller: 5.08, width: 4.77 },
    Chain { key: "40", title: "ANSI 40 (1/2 in)", pitch: 12.7, roller: 7.92, width: 7.85 },
    Chain { key: "41", title: "ANSI 41 (1/2 in, narrow)", pitch: 12.7, roller: 7.77, width: 6.35 },
    Chain { key: "50", title: "ANSI 50 (5/8 in)", pitch: 15.875, roller: 10.16, width: 9.4 },
    Chain { key: "60", title: "ANSI 60 (3/4 in)", pitch: 19.05, roller: 11.91, width: 12.57 },
    Chain { key: "bike_1_8", title: "Bicycle 1/2 x 1/8 in", pitch: 12.7, roller: 7.75, width: 3.3 },
    Chain { key: "bike_3_32", title: "Bicycle 1/2 x 3/32 in", pitch: 12.7, roller: 7.75, width: 2.38 },
];

/// Where the line through `q` along the unit vector `d` crosses the circle of radius `r` about
/// the origin: the crossing behind `q` and the one ahead of it.
fn line_circle(q: P, d: P, r: f64) -> Option<(P, P)> {
    let b = dot(q, d);
    let root = b * b - dot(q, q) + r * r;
    (root >= 0.0).then(|| (add(q, scale(d, -b - root.sqrt())), add(q, scale(d, -b + root.sqrt()))))
}

/// The arc about `c` between `p` and `q`, the short way round.
fn minor(c: P, p: P, q: P) -> Piece {
    if sweep(angle(sub(p, c)), angle(sub(q, c))) <= PI {
        Piece::Arc { c, a: p, b: q }
    } else {
        Piece::Arc { c, a: q, b: p }
    }
}

fn flip(p: P) -> P {
    [p[0], -p[1]]
}

/// The shape of a timing pulley's groove, mm.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Groove {
    /// Gates GT: the belt tooth's own arcs. A round bottom of radius `tip`, flanks of radius
    /// `flank` about centres `offset` across the groove's middle on the pulley's outside, and
    /// `fillet` rounding the pulley's teeth.
    Round { depth: f64, tip: f64, flank: f64, offset: f64, fillet: f64 },
    /// HTD: a round bottom of radius `radius` and straight flanks, `width` apart at the pulley's
    /// outside.
    Curved { depth: f64, radius: f64, width: f64, fillet: f64 },
    /// Trapezoidal (T, MXL, XL): `bottom` wide at its foot, flanks `half_angle` degrees off the
    /// groove's middle, `root` rounding its foot.
    Straight { bottom: f64, depth: f64, half_angle: f64, root: f64, fillet: f64 },
}

impl Groove {
    pub fn depth(&self) -> f64 {
        match *self {
            Groove::Round { depth, .. } | Groove::Curved { depth, .. } | Groove::Straight { depth, .. } => depth,
        }
    }
}

/// A timing belt and the pulley that takes it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Belt {
    pub key: &'static str,
    pub title: &'static str,
    pub pitch: f64,
    /// The pitch diameter less the pulley's outside diameter: the belt's cords run that far out.
    pub drop: f64,
    pub groove: Groove,
    /// How far a flange stands over the pulley's outside.
    pub flange: f64,
    pub least_teeth: u32,
}

/// The belts makers use: Gates GT2/GT3 and HTD from their makers' drawings, MXL and XL from
/// ISO 5294, T2.5 to T10 with the narrow gap of DIN 7721.
pub const BELTS: [Belt; 11] = [
    Belt { key: "gt2_2", title: "GT2 2 mm", pitch: 2.0, drop: 0.508, groove: Groove::Round { depth: 0.75, tip: 0.555, flank: 1.0, offset: 0.4, fillet: 0.15 }, flange: 1.5, least_teeth: 12 },
    Belt { key: "gt2_3", title: "GT2 3 mm", pitch: 3.0, drop: 0.762, groove: Groove::Round { depth: 1.14, tip: 0.85, flank: 1.52, offset: 0.61, fillet: 0.25 }, flange: 2.5, least_teeth: 12 },
    Belt { key: "gt2_5", title: "GT2 5 mm", pitch: 5.0, drop: 1.143, groove: Groove::Round { depth: 1.93, tip: 1.37, flank: 2.54, offset: 1.03, fillet: 0.51 }, flange: 3.8, least_teeth: 14 },
    Belt { key: "htd_3m", title: "HTD 3M", pitch: 3.0, drop: 0.762, groove: Groove::Curved { depth: 1.28, radius: 0.91, width: 1.9, fillet: 0.3 }, flange: 2.5, least_teeth: 10 },
    Belt { key: "htd_5m", title: "HTD 5M", pitch: 5.0, drop: 1.143, groove: Groove::Curved { depth: 2.16, radius: 1.56, width: 3.25, fillet: 0.5 }, flange: 3.8, least_teeth: 12 },
    Belt { key: "htd_8m", title: "HTD 8M", pitch: 8.0, drop: 1.372, groove: Groove::Curved { depth: 3.54, radius: 2.57, width: 5.35, fillet: 0.8 }, flange: 5.0, least_teeth: 18 },
    Belt { key: "t2_5", title: "T2.5", pitch: 2.5, drop: 0.5, groove: Groove::Straight { bottom: 1.204, depth: 0.75, half_angle: 20.0, root: 0.2, fillet: 0.3 }, flange: 1.5, least_teeth: 10 },
    Belt { key: "t5", title: "T5", pitch: 5.0, drop: 0.85, groove: Groove::Straight { bottom: 2.05, depth: 1.25, half_angle: 20.0, root: 0.4, fillet: 0.6 }, flange: 2.5, least_teeth: 10 },
    Belt { key: "t10", title: "T10", pitch: 10.0, drop: 1.85, groove: Groove::Straight { bottom: 4.127, depth: 2.6, half_angle: 20.0, root: 0.6, fillet: 0.8 }, flange: 3.1, least_teeth: 12 },
    Belt { key: "mxl", title: "MXL (2.032 mm)", pitch: 2.032, drop: 0.508, groove: Groove::Straight { bottom: 0.84, depth: 0.69, half_angle: 20.0, root: 0.2, fillet: 0.13 }, flange: 1.27, least_teeth: 10 },
    Belt { key: "xl", title: "XL (5.08 mm)", pitch: 5.08, drop: 0.508, groove: Groove::Straight { bottom: 1.32, depth: 1.65, half_angle: 25.0, root: 0.35, fillet: 0.64 }, flange: 2.03, least_teeth: 10 },
];

/// A timing pulley: grooves for a belt's teeth round a cylinder.
#[derive(Clone, Debug)]
pub struct Pulley {
    pub teeth: u32,
    pub belt: Belt,
    /// Added to the grooves all round, mm: room for a printed pulley.
    pub clear: f64,
}

impl Pulley {
    /// The most teeth a pulley has with its teeth's corners rounded.
    pub const ROUNDED: u32 = 72;

    pub fn pitch_radius(&self) -> f64 {
        self.belt.pitch * f64::from(self.teeth) / (2.0 * PI)
    }

    pub fn outer_radius(&self) -> f64 {
        self.pitch_radius() - self.belt.drop / 2.0
    }

    pub fn root_radius(&self) -> f64 {
        self.outer_radius() - self.belt.groove.depth() - self.clear
    }

    pub fn validate(&self) -> Result<(), Refusal> {
        if self.teeth < self.belt.least_teeth {
            return Err(("teeth", format!("must be at least {}: a {} belt does not bend round fewer", self.belt.least_teeth, self.belt.title)));
        }
        Ok(())
    }

    /// The groove on +X: its bottom, from its lower side to its upper one; its upper side, from
    /// the bottom out to the pulley's outside; and where that side ends. `rounding` scales the
    /// rounding of the pulley's teeth: 1 as the belt's maker draws it, 0 for sharp teeth.
    fn groove(&self, rounding: f64) -> Option<(Piece, Vec<Piece>, P)> {
        let (ro, c) = (self.outer_radius(), self.clear);
        // The rounding of a pulley tooth between a straight flank, along `d` from `q` with the
        // tooth on its left, and the pulley's outside.
        let tip_of_line = |q: P, d: P, r: f64| -> Option<(P, P, Option<Piece>)> {
            let n = left(d);
            if r <= 1e-9 {
                let (_, out) = line_circle(q, d, ro)?;
                return Some((out, out, None));
            }
            let (_, centre) = line_circle(add(q, scale(n, r)), d, ro - r)?;
            let (on_flank, on_rim) = (sub(centre, scale(n, r)), scale(unit(centre), ro));
            Some((on_flank, on_rim, Some(minor(centre, on_flank, on_rim))))
        };
        match self.belt.groove {
            Groove::Round { depth, tip, flank, offset, fillet } => {
                let fillet = fillet * rounding;
                let tip_centre = [ro - (depth - tip), 0.0];
                let flank_centre = [ro, -offset];
                let rf = flank + c;
                // The bottom's radius is what makes it tangent to the flanks.
                let rt = rf - len(sub(tip_centre, flank_centre));
                let joint = add(flank_centre, scale(unit(sub(tip_centre, flank_centre)), rf));
                let (a, b) = meet(flank_centre, rf + fillet, [0.0, 0.0], ro - fillet)?;
                let centre = if a[1] > b[1] { a } else { b };
                let (on_flank, on_rim) = (add(flank_centre, scale(unit(sub(centre, flank_centre)), rf)), scale(unit(centre), ro));
                let bottom = Piece::Arc { c: tip_centre, a: joint, b: flip(joint) };
                debug_assert!((len(sub(joint, tip_centre)) - rt).abs() < 1e-9);
                let mut side = vec![minor(flank_centre, joint, on_flank)];
                if fillet > 1e-9 {
                    side.push(minor(centre, on_flank, on_rim));
                }
                Some((bottom, side, on_rim))
            }
            Groove::Curved { depth, radius, width, fillet } => {
                let (centre, r) = ([ro - (depth - radius), 0.0], radius + c);
                let mouth = [ro, width / 2.0 + c];
                let (a, b) = tangents(mouth, centre, r)?;
                let joint = if a[0] < b[0] { a } else { b };
                let (on_flank, on_rim, round) = tip_of_line(joint, unit(sub(mouth, joint)), fillet * rounding)?;
                let mut side = vec![Piece::Line(vec![joint, on_flank])];
                side.extend(round);
                Some((Piece::Arc { c: centre, a: joint, b: flip(joint) }, side, on_rim))
            }
            Groove::Straight { bottom, depth, half_angle, root, fillet } => {
                let floor = ro - depth - c;
                let d = polar(1.0, half_angle.to_radians());
                let n = left(d);
                let q = add([ro - depth, bottom / 2.0], scale(n, c));
                // The foot's rounding, as large as leaves a floor between the two sides.
                let mut r = if rounding > 0.0 { root } else { 0.0 };
                let (on_floor, on_flank, foot) = loop {
                    if r <= 1e-9 {
                        let (_, p) = line_circle(q, d, floor).filter(|(_, p)| p[1] >= 0.0)?;
                        break (p, p, None);
                    }
                    let centre = line_circle(sub(q, scale(n, r)), d, floor + r).map(|(a, b)| if len(sub(a, q)) < len(sub(b, q)) { a } else { b })?;
                    let on_floor = scale(unit(centre), floor);
                    if on_floor[1] >= 0.0 {
                        let on_flank = add(centre, scale(n, r));
                        break (on_floor, on_flank, Some(minor(centre, on_floor, on_flank)));
                    }
                    r *= 0.7;
                };
                let (top, on_rim, round) = tip_of_line(on_flank, d, fillet * rounding)?;
                let mut side: Vec<Piece> = foot.into_iter().collect();
                side.push(Piece::Line(vec![on_flank, top]));
                side.extend(round);
                Some((Piece::Arc { c: [0.0, 0.0], a: flip(on_floor), b: on_floor }, side, on_rim))
            }
        }
    }

    /// The pulley's outline, a groove on +X.
    pub fn outline(&self) -> Result<Outline, Refusal> {
        self.validate()?;
        let tau = 2.0 * PI / f64::from(self.teeth);
        let unfit = || ("teeth", format!("leave no room between the grooves of a {} belt: use more teeth", self.belt.title));
        // Teeth too narrow for their rounding are rounded less: few grooves on a small pulley. A
        // pulley of many teeth is drawn with sharp ones, a third fewer curves for SolidCraft to
        // extrude; the rounding is smaller than a printer's own.
        let fits = |g: &(Piece, Vec<Piece>, P)| angle(g.2) > 0.0 && angle(g.2) < 0.46 * tau;
        let roundings: &[f64] = if self.teeth > Self::ROUNDED { &[0.0] } else { &[1.0, 0.6, 0.3, 0.0] };
        let (bottom, side, end) = roundings.iter().filter_map(|k| self.groove(*k)).find(fits).ok_or_else(unfit)?;
        if !(self.root_radius() > 0.0) {
            return Err(unfit());
        }
        let mut pieces = Vec::new();
        for k in 0..self.teeth {
            let m = Move::turn(tau * f64::from(k));
            // In the order they join: down the lower side, across the bottom, up the upper side.
            pieces.extend(side.iter().rev().map(|p| p.mirrored().moved(m)));
            pieces.push(bottom.moved(m));
            pieces.extend(side.iter().map(|p| p.moved(m)));
            pieces.push(Piece::Arc { c: [0.0, 0.0], a: m.point(end), b: Move::turn(tau * f64::from(k + 1)).point(flip(end)) });
        }
        Ok(pieces)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::outline::{area, loops};

    #[test]
    fn a_pulley_has_a_groove_for_each_tooth_of_its_belt() {
        for belt in BELTS {
            for teeth in [belt.least_teeth, 16, 20, 36, 72, 73, 150] {
                for clear in [0.0, 0.1] {
                    if teeth < belt.least_teeth {
                        continue;
                    }
                    let p = Pulley { teeth, belt, clear };
                    let tag = format!("{} z{teeth} clear {clear}", belt.key);
                    let outline = p.outline().unwrap_or_else(|e| panic!("{tag}: {e:?}"));
                    let poly = one_loop(&outline);
                    let (ro, rf) = (p.outer_radius(), p.root_radius());
                    // The outside diameter is the pitch diameter less the belt's drop.
                    assert!((2.0 * ro - (belt.pitch * f64::from(teeth) / PI - belt.drop)).abs() < 1e-9, "{tag}");
                    let (low, high) = poly.iter().map(|q| len(*q)).fold((f64::MAX, 0.0_f64), |(lo, hi), r| (lo.min(r), hi.max(r)));
                    assert!((high - ro).abs() < 1e-6 && (low - rf).abs() < 0.02, "{tag}: {low} {rf} {high} {ro}");
                    // Grooves and lands: less than the cylinder, more than the root cylinder.
                    let a = area(&poly).abs();
                    assert!(a < PI * ro * ro && a > PI * rf * rf, "{tag}");
                    // The belt's tooth, a pitch wide at most, fits: the groove's mouth is wider than
                    // its foot and narrower than the pitch.
                    let mouth = outline
                        .iter()
                        .filter_map(|piece| match piece {
                            Piece::Arc { c, a, .. } if *c == [0.0, 0.0] && (len(*a) - ro).abs() < 1e-9 && angle(*a) > 0.0 && angle(*a) < PI / f64::from(teeth) => Some(a[1]),
                            _ => None,
                        })
                        .fold(0.0, f64::max);
                    assert!(2.0 * mouth < 0.95 * belt.pitch && 2.0 * mouth > 0.4 * belt.pitch, "{tag}: mouth {mouth}");
                }
            }
        }
        // GT2 2 mm, 20 teeth: 12.73 pitch, 12.22 outside, as its maker lists it.
        let p = Pulley { teeth: 20, belt: BELTS[0], clear: 0.0 };
        assert!((2.0 * p.pitch_radius() - 12.732).abs() < 1e-3 && (2.0 * p.outer_radius() - 12.224).abs() < 1e-3);
        // T5, 20 teeth: 31.00 outside.
        let t5 = BELTS.iter().find(|b| b.key == "t5").unwrap();
        assert!((2.0 * Pulley { teeth: 20, belt: *t5, clear: 0.0 }.outer_radius() - 30.98).abs() < 0.03);
        assert_eq!(Pulley { teeth: 8, belt: BELTS[0], clear: 0.0 }.outline().unwrap_err().0, "teeth");
    }

    /// Whether `p` is inside the polygon.
    fn inside(poly: &[P], p: P) -> bool {
        let mut within = false;
        for (a, b) in poly.iter().zip(poly.iter().cycle().skip(1)) {
            if (a[1] > p[1]) != (b[1] > p[1]) && p[0] < a[0] + (p[1] - a[1]) / (b[1] - a[1]) * (b[0] - a[0]) {
                within = !within;
            }
        }
        within
    }

    /// `poly` shrunk towards its own centroid by `by` mm, roughly: enough to tell touching from
    /// crossing.
    fn shrunk(poly: &[P], by: f64) -> Vec<P> {
        let n = poly.len() as f64;
        let c = poly.iter().fold([0.0, 0.0], |s, p| [s[0] + p[0] / n, s[1] + p[1] / n]);
        poly.iter().map(|p| add(*p, scale(unit(sub(c, *p)), by))).collect()
    }

    fn one_loop(pieces: &[Piece]) -> Vec<P> {
        let all = loops(pieces, 0.06);
        assert_eq!(all.len(), 1, "{} loops", all.len());
        all.into_iter().next().unwrap()
    }

    #[test]
    fn a_ratchet_has_one_steep_face_and_one_long_back_a_tooth() {
        for teeth in [6, 8, 12, 16, 30, 60, 120] {
            let r = Ratchet { teeth, diameter: 50.0, tooth_height: 0.0, ccw: true };
            let outline = r.outline().unwrap();
            assert_eq!(outline.len(), 2 * teeth as usize);
            let poly = one_loop(&outline);
            // Between the root and the tip circles, and nearer the tip circle's area: the backs are long.
            let (tip, root) = (PI * 625.0, PI * r.root_radius().powi(2));
            assert!(area(&poly).abs() > root && area(&poly).abs() < tip, "{teeth}");
            assert!(poly.iter().all(|p| len(*p) < 25.0 + 1e-9 && len(*p) > r.root_radius() - 1e-9));
            // The mirror turns the other way and is as large.
            let other = Ratchet { ccw: false, ..r.clone() }.outline().unwrap();
            assert!((area(&one_loop(&other)).abs() - area(&poly).abs()).abs() < 1e-6);
        }
        let high = Ratchet { teeth: 12, diameter: 50.0, tooth_height: 10.0, ccw: true };
        assert_eq!(high.outline().unwrap_err().0, "tooth_height");
    }

    #[test]
    fn a_pawl_fills_the_tooth_space_and_clears_every_other_tooth() {
        for teeth in [6, 8, 12, 16, 24, 40, 120] {
            for height in [0.0, 0.15, 0.5] {
                for ccw in [true, false] {
                    let r = Ratchet { teeth, diameter: 60.0, tooth_height: 0.0, ccw };
                    let r = Ratchet { tooth_height: (height * r.pitch()).min(0.45 * r.tip_radius()), ..r };
                    let wheel = one_loop(&r.outline().unwrap());
                    let pawl = r.pawl(3.0, 0.2).unwrap_or_else(|e| panic!("z{teeth} h{height}: {e:?}"));
                    let at = Move::at(0.0, pawl.pivot);
                    let placed: Vec<Piece> = pawl.outline.iter().map(|p| p.moved(at)).collect();
                    let body = one_loop(&placed[..placed.len() - 1]);
                    let tag = format!("z{teeth} h{height} ccw {ccw}");
                    // Neither is in the other: they stand 0.2 apart, so a tenth of shrinking tells.
                    let inner = shrunk(&wheel, 0.1);
                    assert!(body.iter().all(|p| !inside(&inner, *p)), "{tag}: the pawl is in the wheel");
                    assert!(wheel.iter().all(|p| !inside(&shrunk(&body, 0.1), *p)), "{tag}: a tooth is in the pawl");
                    // The pivot's boss is outside the tips, and the tip reaches the root.
                    assert!(len(pawl.pivot) - 3.0 / 2.0 - 2.5 > 30.0 + 0.9, "{tag}");
                    let lowest = body.iter().map(|p| len(*p)).fold(f64::MAX, f64::min);
                    assert!(lowest < r.root_radius() + 0.25 * r.height() + 0.5, "{tag}: the tip stops {lowest} from the axis, root {}", r.root_radius());
                    assert!(matches!(placed.last(), Some(Piece::Circle { r, .. }) if (*r - 1.6).abs() < 1e-12));
                }
            }
        }
    }

    #[test]
    fn a_geneva_wheel_has_its_slots_and_hollows() {
        for slots in [3, 4, 5, 6, 8, 10, 12] {
            let g = Geneva { slots, centre: 40.0, pin: 0.0, clear: 0.2 };
            let g = Geneva { pin: 0.2 * g.crank(), ..g };
            let outline = g.wheel_outline().unwrap();
            assert_eq!(outline.len(), 6 * slots as usize);
            let wheel = one_loop(&outline);
            let b = g.wheel_radius();
            assert!((g.crank().powi(2) + b * b - 1600.0).abs() < 1e-9, "the pin enters square to the slot");
            assert!(area(&wheel).abs() < PI * b * b);
            assert!(wheel.iter().all(|p| len(*p) < b + 1e-9 && len(*p) > g.slot_floor() - 1e-9));
            let disc = one_loop(&g.disc_outline().unwrap());
            assert!(area(&disc).abs() < PI * g.disc().powi(2) && area(&disc).abs() > 0.3 * PI * g.disc().powi(2), "{slots}");
            assert!(disc.iter().map(|p| len(*p)).fold(f64::MAX, f64::min) > g.disc_waist() - 1e-6);
        }
        let g = Geneva { slots: 6, centre: 40.0, pin: 8.0, clear: 0.2 };
        assert_eq!(g.wheel_outline().unwrap_err().0, "pin_diameter");
        assert_eq!(Geneva { slots: 2, ..g }.wheel_outline().unwrap_err().0, "slots");
    }

    #[test]
    fn the_geneva_driver_never_fouls_the_wheel_through_a_whole_turn() {
        for slots in [3, 4, 6, 8, 12] {
            let g = Geneva { slots, centre: 40.0, pin: 0.0, clear: 0.2 };
            let g = Geneva { pin: 0.2 * g.crank(), ..g };
            let wheel = one_loop(&g.wheel_outline().unwrap());
            let disc = one_loop(&g.disc_outline().unwrap());
            let steps = 240;
            for i in 0..steps {
                let at = 2.0 * PI * f64::from(i) / f64::from(steps) - PI;
                let (turn, engaged) = g.wheel_turn(at);
                // The wheel about (centre, 0), its slot 0 turned to face the pin (or resting half
                // a step off); the driver's disc turned with the pin.
                let place = Move::at(turn + PI, [g.centre, 0.0]);
                let w: Vec<P> = wheel.iter().map(|p| place.point(*p)).collect();
                let d: Vec<P> = disc.iter().map(|p| Move::turn(at).point(*p)).collect();
                let inner = shrunk(&w, 0.05);
                assert!(d.iter().all(|p| !inside(&inner, *p)), "{slots} slots at {:.1} deg: the disc is in the wheel", at.to_degrees());
                assert!(w.iter().all(|p| !inside(&shrunk(&d, 0.05), *p)), "{slots} slots at {:.1} deg: the wheel is in the disc", at.to_degrees());
                // The pin is in the slot while it drives: within the slot's width of its centre line.
                if engaged {
                    let pin = polar(g.crank(), at);
                    let slot = polar(1.0, turn + PI);
                    let off = sub(pin, [g.centre, 0.0]);
                    assert!((off[0] * slot[1] - off[1] * slot[0]).abs() < 1e-9 && dot(off, slot) > g.slot_floor() - 1e-9);
                }
            }
            // One step each driver turn.
            let (start, _) = g.wheel_turn(-(PI / 2.0 - g.half()) + 1e-9);
            let (end, _) = g.wheel_turn(PI / 2.0 - g.half() - 1e-9);
            assert!(((start - end).abs() - 2.0 * g.half()).abs() < 1e-6, "{slots}");
        }
    }

    #[test]
    fn a_sprocket_seats_its_rollers_on_the_pitch_circle() {
        for chain in CHAINS {
            for teeth in [6, 9, 11, 18, 40, 120] {
                let s = Sprocket { teeth, pitch: chain.pitch, roller: chain.roller, clear: 0.0 };
                let outline = s.outline().unwrap_or_else(|e| panic!("{} z{teeth}: {e:?}", chain.key));
                let poly = one_loop(&outline);
                let (root, tip) = (s.root_radius(), s.tip_radius());
                let reach: Vec<f64> = poly.iter().map(|p| len(*p)).collect();
                let (low, high) = (reach.iter().cloned().fold(f64::MAX, f64::min), reach.iter().cloned().fold(0.0, f64::max));
                assert!((low - root).abs() < 0.01 && (high - tip).abs() < 1e-6, "{} z{teeth}: {low} {root} {high} {tip}", chain.key);
                // Root diameter: the pitch diameter less the roller, within the seat's allowance.
                assert!(s.pitch_radius() - root > chain.roller / 2.0 && s.pitch_radius() - root < chain.roller / 2.0 + 0.1 * chain.roller);
                // The tip is past the pitch circle and inside the standard's largest.
                assert!(tip > s.pitch_radius() && tip <= s.pitch_radius() + 0.625 * chain.pitch - chain.roller / 2.0 + 1e-9, "{} z{teeth}", chain.key);
                // A roller on the pitch circle sits in its seat: no point of the outline is in it.
                let roller = [s.pitch_radius(), 0.0];
                assert!(poly.iter().all(|p| len(sub(*p, roller)) > chain.roller / 2.0 - 1e-9), "{} z{teeth}", chain.key);
                // Rollers a pitch apart: the next seat's centre is a pitch away.
                let next = polar(s.pitch_radius(), 2.0 * PI / f64::from(teeth));
                assert!((len(sub(next, roller)) - chain.pitch).abs() < 1e-9);
            }
        }
        assert_eq!(Sprocket { teeth: 18, pitch: 12.7, roller: 11.0, clear: 0.0 }.outline().unwrap_err().0, "roller_diameter");
    }
}
