//! Tooth outlines as they are drawn: each flank a smooth curve, each land and fillet an exact arc.
//!
//! [`crate::gear`] holds the gears' sizes and the polygon outlines its tests measure; this module
//! turns the same geometry into [`Piece`]s for a sketch.

use crate::gear::{inv, Circles, CycloidalDrive, CycloidalGear, InternalGear, Rack, SpurGear};
use crate::outline::{arc, polar, polygon, Move, Outline, Piece, P};
use std::f64::consts::PI;

type Refusal = (&'static str, String);

/// Points a smooth flank is drawn through, at most. A curve through seven points of an involute
/// stays within a few micrometres of it at any tooth count this plugin takes.
pub const FIT_POINTS: usize = 7;

/// Points for one flank of a gear of `teeth` teeth: more teeth make flatter flanks, which need
/// fewer, and SolidCraft extrudes a curve through fewer points faster.
pub fn fit_points(teeth: u32) -> usize {
    match teeth {
        0..=24 => FIT_POINTS,
        25..=49 => 6,
        50..=99 => 5,
        _ => 4,
    }
}

/// How far above the base circle an involute's curve starts, as a fraction of the way to the tip.
/// On the base circle the involute's radius of curvature is zero, which SolidCraft's checks refuse
/// as a cusp once the face is cut; the short way down to the root is drawn straight instead.
const LIFT: f64 = 0.04;

/// One tooth, as the side of it above its centre line when the tooth points along +X: the pieces
/// from the root circle to the tip circle, each running that way.
#[derive(Clone, Debug)]
pub struct Tooth {
    pub side: Vec<Piece>,
    /// (radius, half angle of the tooth) where the side leaves the root circle and reaches the tip.
    pub root: (f64, f64),
    pub tip: (f64, f64),
    /// The radius of the root fillet drawn, mm: 0 for a sharp root.
    pub fillet: f64,
}

/// `teeth` copies of `tooth` about the origin, the first centred at angle `rotation`, joined by
/// arcs on the tip and root circles. Counter-clockwise.
pub fn gear_outline(teeth: u32, tooth: &Tooth, rotation: f64) -> Result<Outline, Refusal> {
    let step = 2.0 * PI / f64::from(teeth);
    let ((r_root, psi_root), (r_tip, psi_tip)) = (tooth.root, tooth.tip);
    if psi_tip <= 0.0 {
        return Err(("teeth", "teeth come to a point at the tip circle".into()));
    }
    if 2.0 * psi_root >= step {
        return Err(("teeth", "no gap is left between teeth at the root circle".into()));
    }
    let below: Vec<Piece> = tooth.side.iter().map(Piece::mirrored).collect();
    let mut out = Vec::with_capacity(teeth as usize * (2 * tooth.side.len() + 2));
    for k in 0..teeth {
        let th = rotation + step * f64::from(k);
        let turn = Move::turn(th);
        out.extend(below.iter().map(|p| p.moved(turn)));
        out.push(arc(r_tip, th - psi_tip, th + psi_tip));
        out.extend(tooth.side.iter().rev().map(|p| p.moved(turn)));
        out.push(arc(r_root, th + psi_root, th + step - psi_root));
    }
    Ok(out)
}

/// What is taken off a flank near the tip: `amount` mm at the tip circle, growing from nothing at
/// radius `from`.
#[derive(Clone, Copy, Debug)]
pub struct Relief {
    pub amount: f64,
    pub from: f64,
}

/// The side of an involute tooth for `c`, with pressure angle `alpha` (radians) and half the
/// tooth's angular thickness at the pitch circle `half_pitch`. `fillet` rounds the root with an
/// arc of that radius.
pub fn involute_side(c: &Circles, alpha: f64, half_pitch: f64, relief: Option<Relief>, fillet: Option<f64>, teeth: u32) -> Result<Tooth, Refusal> {
    let psi_base = half_pitch + inv(alpha);
    let relief = relief.filter(|r| r.amount > 0.0).map(|r| Relief { from: r.from.max(c.root.max(c.base)).min(c.tip), ..r });
    let psi = |r: f64| {
        let involute = psi_base - inv((c.base / r).clamp(-1.0, 1.0).acos());
        match relief {
            Some(rl) if r > rl.from => involute - rl.amount * (r - rl.from) / (c.tip - rl.from) / r,
            _ => involute,
        }
    };
    if psi(c.tip) <= 0.0 {
        return Err(match relief {
            Some(_) if psi_base - inv((c.base / c.tip).clamp(-1.0, 1.0).acos()) > 0.0 => ("tip_relief", "removes the whole tip; use less relief".into()),
            _ => ("teeth", "teeth come to a point at the tip circle; use more teeth, less profile shift or a smaller pressure angle".into()),
        });
    }
    // Where the curve starts: on the root circle, or a little above the base circle with a straight
    // run down to the root, which keeps the thickness the tooth has on the base circle.
    let foot = if c.root < c.base { c.base + LIFT * (c.tip - c.base) } else { c.root };
    let at = |r: f64| polar(r, psi(r));
    let root_point = polar(c.root, psi_base);
    // The radii the curve is drawn through from `from` up, split where the relief starts.
    let curve = |from: f64| -> Vec<Piece> {
        let run = |a: f64, b: f64, n: usize| Piece::Fit((0..n).map(|i| at(a + (b - a) * i as f64 / (n - 1) as f64)).collect());
        let n = fit_points(teeth);
        match relief {
            // A relief that starts within a hundredth of the flank's length of either end is
            // one curve with it: two would meet in a sliver.
            Some(rl) if rl.from > from + 0.01 * (c.tip - from) && rl.from < c.tip - 0.01 * (c.tip - from) => vec![run(from, rl.from, (n - 2).max(3)), run(rl.from, c.tip, 4)],
            _ => vec![run(from, c.tip, n)],
        }
    };
    let mut side = Vec::new();
    let mut root_angle = if c.root < foot { psi_base } else { psi(foot) };
    match fillet.filter(|rho| *rho > 0.0) {
        None => {
            if c.root < foot {
                side.push(Piece::Line(vec![root_point, at(foot)]));
            }
            side.extend(curve(foot));
        }
        Some(rho) => {
            // The flank as a fine polyline, to find where the fillet's arc leaves it.
            let mut fine = Vec::with_capacity(66);
            if c.root < foot {
                fine.push((c.root, psi_base));
            }
            fine.extend((0..=64).map(|i| {
                let r = foot + (c.tip - foot) * f64::from(i) / 64.0;
                (r, psi(r))
            }));
            let f = fillet_arc(&fine, c.root, rho, f64::from(teeth))?;
            root_angle = f.angle;
            side.push(Piece::Arc { c: f.centre, a: polar(c.root, f.angle), b: f.touch });
            let r_touch = f.touch[0].hypot(f.touch[1]);
            if r_touch < foot - 1e-9 {
                side.push(Piece::Line(vec![f.touch, at(foot)]));
                side.extend(curve(foot));
            } else {
                // The curve starts where the arc ends, at the arc's own point.
                let mut pieces = curve(r_touch.min(c.tip - 1e-6));
                if let Some(Piece::Fit(pts)) = pieces.first_mut() {
                    pts[0] = f.touch;
                }
                side.extend(pieces);
            }
        }
    }
    Ok(Tooth { side, root: (c.root, root_angle), tip: (c.tip, psi(c.tip)), fillet: fillet.filter(|rho| *rho > 0.0).unwrap_or(0.0) })
}

/// A root fillet: an arc of radius `rho` tangent to the root circle and to the flank.
struct Fillet {
    centre: P,
    /// The angle at which the arc leaves the root circle (the centre lies straight out from there).
    angle: f64,
    /// Where the arc meets the flank.
    touch: P,
}

/// The fillet of radius `rho` between the root circle and `flank`, a polyline of (radius, half
/// angle) rising from the root. `teeth` bounds the room in the tooth space.
fn fillet_arc(flank: &[(f64, f64)], root: f64, rho: f64, teeth: f64) -> Result<Fillet, Refusal> {
    let xy = |(r, p): (f64, f64)| polar(r, p);
    let too_big = || ("root_fillet", "the root fillet does not fit; use a smaller one".to_string());
    let fits = |theta: f64| theta < PI / teeth - 1e-6;
    // The segment before, when the arc tangent to it would touch it past its end.
    let mut past = false;
    for w in flank.windows(2) {
        let (a, b) = (xy(w[0]), xy(w[1]));
        let (dx, dy) = (b[0] - a[0], b[1] - a[1]);
        let len = dx.hypot(dy);
        if len < 1e-12 {
            continue;
        }
        // Unit normal pointing into the tooth space (larger angle).
        let n = [-dy / len, dx / len];
        let d0 = n[0] * a[0] + n[1] * a[1];
        // The centre C: |C| = root + ρ and n·C = d0 + ρ.
        let k = (d0 + rho) / (root + rho);
        if !(-1.0..=1.0).contains(&k) {
            return Err(too_big());
        }
        let theta = n[1].atan2(n[0]) - k.acos();
        let centre = polar(root + rho, theta);
        let touch = [centre[0] - rho * n[0], centre[1] - rho * n[1]];
        let u = ((touch[0] - a[0]) * dx + (touch[1] - a[1]) * dy) / (len * len);
        if u < 0.0 && past {
            // Past the end of the segment before and short of the start of this one: the arc
            // touches the corner between them. Its centre is ρ from the corner and root + ρ from
            // the gear's centre, on the tooth space's side.
            let (rv, av) = w[0];
            let cos = ((root + rho).powi(2) + rv * rv - rho * rho) / (2.0 * (root + rho) * rv);
            if !(-1.0..=1.0).contains(&cos) {
                return Err(too_big());
            }
            let theta = av + cos.acos();
            return if fits(theta) { Ok(Fillet { centre: polar(root + rho, theta), angle: theta, touch: a }) } else { Err(too_big()) };
        }
        past = u > 1.0;
        if !(0.0..=1.0).contains(&u) {
            continue;
        }
        return if fits(theta) { Ok(Fillet { centre, angle: theta, touch }) } else { Err(too_big()) };
    }
    Err(too_big())
}

impl SpurGear {
    /// One tooth of the transverse profile.
    pub fn tooth(&self) -> Result<Tooth, Refusal> {
        self.validate()?;
        let c = self.circles();
        let cos_helix = self.helix_angle.to_radians().cos();
        let shift_gain = 2.0 * self.mods.shift * self.pressure_angle.to_radians().tan() * self.transverse_module();
        let half_pitch = (PI * self.transverse_module() / 2.0 + shift_gain - self.backlash / cos_helix) / (2.0 * c.pitch);
        let relief = (self.mods.tip_relief > 0.0).then(|| {
            let fraction = if self.mods.relief_length > 0.0 { self.mods.relief_length } else { 0.5 };
            Relief { amount: self.mods.tip_relief, from: c.tip - fraction * (c.tip - c.pitch) }
        });
        let side = |fillet: Option<f64>| involute_side(&c, self.transverse_pressure_angle(), half_pitch, relief, fillet, self.teeth);
        let asked = self.mods.root_fillet * self.module;
        if asked <= 0.0 {
            return side(None);
        }
        match side(Some(asked)) {
            // A fillet too large for the tooth space is drawn as large as fits: few teeth leave
            // less room at the root than the standard 0.38 x module takes.
            Err(("root_fillet", _)) => {
                let (mut fits, mut over) = (0.0, asked);
                for _ in 0..24 {
                    let mid = (fits + over) / 2.0;
                    if side(Some(mid)).is_ok() {
                        fits = mid;
                    } else {
                        over = mid;
                    }
                }
                side((fits > 0.01 * self.module).then_some(fits))
            }
            other => other,
        }
    }

    /// The transverse profile, counter-clockwise about the origin, with a tooth centred at angle
    /// `rotation`.
    pub fn outline(&self, rotation: f64) -> Result<Outline, Refusal> {
        gear_outline(self.teeth, &self.tooth()?, rotation)
    }
}

impl InternalGear {
    /// The toothed bore, counter-clockwise, with a tooth of the ring centred at angle `rotation`.
    /// The ring's spaces are drawn as the teeth of an external gear: out to the ring's root, in to
    /// its tips.
    pub fn bore_outline(&self, rotation: f64) -> Result<Outline, Refusal> {
        self.validate()?;
        let c = self.circles();
        let spaces = Circles { pitch: c.pitch, base: c.base, tip: c.root, root: c.tip };
        let half_space = (PI * self.module / 2.0 + self.backlash) / (2.0 * c.pitch);
        let tooth = involute_side(&spaces, self.pressure_angle.to_radians(), half_space, None, None, self.teeth)
            .map_err(|_| ("teeth", "the tooth spaces close at the root; use a smaller pressure angle".to_string()))?;
        gear_outline(self.teeth, &tooth, rotation + PI / f64::from(self.teeth)).map_err(|(_, r)| ("teeth", format!("the ring's teeth do not fit: {r}")))
    }
}

impl CycloidalGear {
    /// One tooth: radial below the pitch circle, an epicycloid above it.
    pub fn tooth(&self) -> Result<Tooth, Refusal> {
        self.validate()?;
        let (r, m) = (self.pitch_radius(), self.module);
        let b = m * f64::from(self.mate_teeth) / 4.0;
        let psi_p = (PI * m / 2.0 - self.backlash) / (2.0 * r);
        // The epicycloid's point after the rolling circle has turned through φ about the gear, as
        // (radius, half angle).
        let epi = |phi: f64| {
            let k = (r + b) / b;
            let (x, y) = ((r + b) * phi.cos() - b * (k * phi).cos(), (r + b) * phi.sin() - b * (k * phi).sin());
            (x.hypot(y), psi_p - y.atan2(x))
        };
        // φ where the flank reaches r + m, or where it would cross the tooth's centre line.
        let (mut lo, mut hi) = (0.0, PI / 2.0);
        for _ in 0..100 {
            let mid = (lo + hi) / 2.0;
            let (rr, psi) = epi(mid);
            if rr < r + m && psi > 0.02 * psi_p {
                lo = mid;
            } else {
                hi = mid;
            }
        }
        // The epicycloid leaves the pitch circle at a cusp: its curve starts a little along it,
        // and the straight flank below runs up to there.
        let start = LIFT * lo;
        let at = |phi: f64| {
            let (rr, psi) = epi(phi);
            polar(rr, psi)
        };
        let curve = Piece::Fit((0..FIT_POINTS).map(|i| at(start + (lo - start) * i as f64 / (FIT_POINTS - 1) as f64)).collect());
        let (tip_r, tip_psi) = epi(lo);
        Ok(Tooth { side: vec![Piece::Line(vec![polar(self.root_radius(), psi_p), at(start)]), curve], root: (self.root_radius(), psi_p), tip: (tip_r, tip_psi), fillet: 0.0 })
    }

    pub fn outline(&self, rotation: f64) -> Result<Outline, Refusal> {
        gear_outline(self.teeth, &self.tooth()?, rotation)
    }
}

impl Rack {
    /// The rack's outline: straight flanks, so it is exact.
    pub fn outline(&self) -> Result<Outline, Refusal> {
        Ok(vec![polygon(&self.profile()?)])
    }
}

/// Points per lobe a cycloidal disc's outline is drawn through, as one closed smooth curve.
pub const LOBE_POINTS: u32 = 16;

impl CycloidalDrive {
    /// The disc's outline about its own centre: one closed curve.
    pub fn disc_outline(&self) -> Result<Outline, Refusal> {
        let fine = CycloidalDrive { lobe_points: LOBE_POINTS, ..self.clone() };
        Ok(vec![Piece::Closed(fine.disc()?)])
    }

    /// The radius of the housing's wall between the pins. The disc's lobes reach pin circle −
    /// pin radius + 2 × eccentricity from the drive's axis as the disc orbits, so the wall stands
    /// back to there, and `clear` mm more, when that is past the pin circle.
    pub fn wall_radius(&self, clear: f64) -> f64 {
        self.pin_circle.max(self.pin_circle - self.pin_radius + 2.0 * self.eccentricity + clear)
    }

    /// The housing's bore: its wall ([`wall_radius`](Self::wall_radius)), with each pin standing
    /// in from it.
    pub fn housing_outline(&self, clear: f64) -> Result<Outline, Refusal> {
        self.validate()?;
        let (n, r, rr) = (self.pins, self.pin_circle, self.pin_radius);
        let wall = self.wall_radius(clear);
        if wall >= r + 0.8 * rr {
            return Err(("eccentricity", format!("the disc's lobes reach past the pins; use less than {:.3} mm, or larger pins", (0.9 * rr - clear / 2.0).max(0.0))));
        }
        let step = 2.0 * PI / f64::from(n);
        // Where a pin's circle crosses the wall: δ about the drive's centre from the pin.
        let delta = ((r * r + wall * wall - rr * rr) / (2.0 * r * wall)).clamp(-1.0, 1.0).acos();
        let mut out = Vec::with_capacity(2 * n as usize);
        for k in 0..n {
            let th = step * f64::from(k);
            // The pin's inner arc runs clockwise about its own centre as the bore runs
            // counter-clockwise: drawn from its far crossing back to its near one.
            out.push(Piece::Arc { c: polar(r, th), a: polar(wall, th + delta), b: polar(wall, th - delta) });
            out.push(arc(wall, th + delta, th + step - delta));
        }
        Ok(out)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::gear::Mods;
    use crate::outline::{area, enclosed_area, loops};

    fn spur(teeth: u32) -> SpurGear {
        SpurGear { teeth, module: 2.0, pressure_angle: 20.0, helix_angle: 0.0, backlash: 0.0, flank_points: 40, mods: Mods::default() }
    }

    /// The outline's chords against the 40-point polygon the geometry tests measure.
    fn close_to_polygon(g: &SpurGear, tolerance: f64) {
        let drawn = enclosed_area(&g.outline(0.0).unwrap(), 0.002);
        let polygon = area(&g.profile().unwrap());
        assert!(((drawn - polygon) / polygon).abs() < tolerance, "z{}: drawn {drawn}, polygon {polygon}", g.teeth);
    }

    #[test]
    fn a_spur_outline_is_one_loop_of_curves_and_arcs() {
        for z in [6, 12, 20, 41, 42, 80, 150] {
            let g = spur(z);
            let outline = g.outline(0.0).unwrap();
            assert_eq!(loops(&outline, 0.01).len(), 1, "z{z}");
            let c = g.circles();
            // Below the base circle a straight run, then the curve: three pieces a side.
            let per_tooth = if c.root < c.base { 2 * 2 + 2 } else { 2 + 2 };
            assert_eq!(outline.len(), z as usize * per_tooth, "z{z}");
            // The curve against the 40-point polygon: the areas agree to a few parts in ten
            // thousand. Few teeth lose a little more, where the straight run to the root cuts
            // inside the involute's tight start on the base circle (some 5 µm on 6 teeth).
            close_to_polygon(&g, if z <= 12 { 2e-3 } else { 6e-4 });
        }
    }

    #[test]
    fn modifications_shape_the_side() {
        // A root fillet is one arc, tangent to the root circle: it leaves it further round than
        // the sharp corner did.
        let plain = spur(20).tooth().unwrap();
        let filleted = SpurGear { mods: Mods { root_fillet: 0.38, ..Mods::default() }, ..spur(20) }.tooth().unwrap();
        assert!(matches!(filleted.side[0], Piece::Arc { .. }));
        assert!(filleted.root.1 > plain.root.1);
        let Piece::Arc { c, a, b } = filleted.side[0] else { unreachable!() };
        let radius = |p: P| (p[0] - c[0]).hypot(p[1] - c[1]);
        assert!((radius(a) - 0.76).abs() < 1e-9 && (radius(b) - 0.76).abs() < 1e-9, "radius 0.38 x module");
        assert!((c[0].hypot(c[1]) - (plain.root.0 + 0.76)).abs() < 1e-9);
        // Tip relief thins the tip and splits the curve where it starts.
        let relieved = SpurGear { mods: Mods { tip_relief: 0.05, ..Mods::default() }, ..spur(20) }.tooth().unwrap();
        assert!(relieved.tip.1 < plain.tip.1);
        assert_eq!(relieved.side.len(), plain.side.len() + 1);
        for g in [
            SpurGear { mods: Mods { root_fillet: 0.38, ..Mods::default() }, ..spur(12) },
            SpurGear { mods: Mods { root_fillet: 0.3, tip_relief: 0.04, shift: 0.3, ..Mods::default() }, ..spur(17) },
            SpurGear { mods: Mods { tip_relief: 0.1, relief_length: 1.0, ..Mods::default() }, ..spur(60) },
            SpurGear { helix_angle: 30.0, backlash: 0.1, ..spur(24) },
        ] {
            assert_eq!(loops(&g.outline(0.0).unwrap(), 0.01).len(), 1);
            close_to_polygon(&g, 1.5e-3);
        }
        // What the polygon outline refuses, this one refuses for the same field.
        for g in [SpurGear { mods: Mods { tip_relief: 0.4, ..Mods::default() }, ..spur(20) }, SpurGear { mods: Mods { shift: 1.2, ..Mods::default() }, ..spur(8) }] {
            assert_eq!(g.outline(0.0).map(|_| ()).map_err(|e| e.0), g.profile().map(|_| ()).map_err(|e| e.0), "z{} {:?}", g.teeth, g.mods);
        }
        // A fillet too large for the space is drawn as large as fits, not refused.
        for z in [6, 8, 12, 150] {
            let g = SpurGear { mods: Mods { root_fillet: 0.6, ..Mods::default() }, ..spur(z) };
            let t = g.tooth().unwrap();
            assert!(t.fillet <= 1.2 && t.fillet >= 0.0, "z{z}: {}", t.fillet);
            assert_eq!(loops(&g.outline(0.0).unwrap(), 0.01).len(), 1, "z{z}");
            // The next size up does not fit.
            if t.fillet > 0.0 && t.fillet < 1.2 {
                let c = g.circles();
                let half = (PI * g.module / 2.0) / (2.0 * c.pitch);
                assert!(involute_side(&c, g.transverse_pressure_angle(), half, None, Some(t.fillet + 0.01), z).is_err(), "z{z}");
            }
        }
        assert_eq!(SpurGear { mods: Mods { root_fillet: 0.3, ..Mods::default() }, ..spur(20) }.tooth().unwrap().fillet, 0.6);
    }

    #[test]
    fn a_ring_and_a_cycloidal_gear_draw_as_one_loop() {
        let ring = InternalGear { teeth: 60, module: 2.0, pressure_angle: 20.0, backlash: 0.0, flank_points: 40, rim: 6.0, pinion_teeth: 0 };
        let bore = ring.bore_outline(0.0).unwrap();
        assert_eq!(loops(&bore, 0.01).len(), 1);
        let polygon = area(&ring.profile(0.0).unwrap());
        assert!(((enclosed_area(&bore, 0.002) - polygon) / polygon).abs() < 3e-4);
        let clock = CycloidalGear { teeth: 60, mate_teeth: 10, module: 1.0, backlash: 0.0, flank_points: 40 };
        for g in [clock.clone(), clock.mate()] {
            let outline = g.outline(0.0).unwrap();
            assert_eq!(loops(&outline, 0.01).len(), 1);
            let polygon = area(&g.profile().unwrap());
            assert!(((enclosed_area(&outline, 0.002) - polygon) / polygon).abs() < 2e-3, "z{}", g.teeth);
        }
    }

    #[test]
    fn a_cycloidal_drive_draws_a_closed_curve_and_arcs() {
        let d = CycloidalDrive { pins: 12, pin_circle: 30.0, pin_radius: 3.0, eccentricity: 1.5, lobe_points: 60 };
        let disc = d.disc_outline().unwrap();
        assert!(matches!(&disc[..], [Piece::Closed(pts)] if pts.len() == 11 * LOBE_POINTS as usize));
        let housing = d.housing_outline(0.0).unwrap();
        assert_eq!(housing.len(), 24);
        assert_eq!(loops(&housing, 0.01).len(), 1);
        // The bore is the pin circle less the pins' inner halves: against the polygon of the same.
        let fine = CycloidalDrive { lobe_points: 200, ..d.clone() };
        let polygon = area(&fine.housing_bore().unwrap());
        assert!(((enclosed_area(&housing, 0.001) - polygon) / polygon).abs() < 1e-4);
        // More eccentricity than half the pin radius, and the lobes reach past the pin circle:
        // the wall stands back to clear them, and the pins stand further in from it.
        let deep = CycloidalDrive { pin_radius: 2.5, ..d.clone() };
        assert!((deep.wall_radius(0.1) - (30.0 - 2.5 + 3.0 + 0.1)).abs() < 1e-12);
        let o = deep.housing_outline(0.1).unwrap();
        assert_eq!(loops(&o, 0.01).len(), 1);
        assert!((reach_of(&o) - 30.6).abs() < 1e-9);
        assert_eq!(d.wall_radius(0.0), 30.0, "the defaults' lobes just reach the pin circle");
        assert_eq!(CycloidalDrive { pins: 4, eccentricity: 5.0, ..d.clone() }.housing_outline(0.0).unwrap_err().0, "eccentricity");
    }

    fn reach_of(o: &[Piece]) -> f64 {
        crate::outline::reach(o)
    }

    #[test]
    fn a_fillet_that_would_touch_a_corner_of_the_flank_touches_it() {
        // Every tooth count takes the standard fillet or the largest that fits, never a refusal.
        for z in 6..=150 {
            for fillet in [0.25, 0.3, 0.38] {
                let g = SpurGear { mods: Mods { root_fillet: fillet, ..Mods::default() }, ..spur(z) };
                let t = g.tooth().unwrap_or_else(|e| panic!("z{z} fillet {fillet}: {e:?}"));
                assert!(t.fillet > 0.0, "z{z} fillet {fillet}");
                assert_eq!(loops(&g.outline(0.0).unwrap(), 0.01).len(), 1, "z{z}");
            }
        }
    }

    #[test]
    fn a_ring_keeps_its_tips_off_the_foot_of_a_known_pinion() {
        // 48 teeth round 18: the line of action ends on the planet's base circle 46.26 mm out,
        // further than the standard tips at 46.
        let free = InternalGear { teeth: 48, module: 2.0, pressure_angle: 20.0, backlash: 0.0, flank_points: 8, rim: 6.0, pinion_teeth: 0 };
        let fitted = InternalGear { pinion_teeth: 18, ..free.clone() };
        assert_eq!(free.circles().tip, 46.0);
        let limit = (48.0 * 20f64.to_radians().cos()).hypot(30.0 * 20f64.to_radians().sin());
        assert!((fitted.circles().tip - limit).abs() < 1e-12 && limit > 46.2);
        // A pinion of enough teeth leaves the standard tips (20 degrees: about 19 teeth and more
        // in a ring of 120); a smaller one has more of its flank below its base circle.
        assert_eq!(InternalGear { teeth: 120, pinion_teeth: 30, ..free.clone() }.circles().tip, 118.0);
        assert!(InternalGear { teeth: 120, pinion_teeth: 12, ..free.clone() }.circles().tip > 118.5);
        assert_eq!(loops(&fitted.bore_outline(0.0).unwrap(), 0.01).len(), 1);
    }
}
