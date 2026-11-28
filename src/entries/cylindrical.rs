//! Cylindrical involute gears: spur, helical and herringbone, each with an optional mating gear in
//! mesh, and the worm wheel, which is a helical gear sized for its worm.

use super::{add_hub, blame, deg, entry, hand_field, hand_name, hand_tag, merge, mods_fields, place_fields, print_notes, refuse, round, slab, tooth_fields, warn};
use crate::bore::{bore_fields, fit_fields, hub_fields, Bore, Fit, Hub, BORE, MATE_BORE};
use crate::gear::{Mods, SpurGear, Worm};
use crate::model::{Place, Run};
use crate::schema::{above, int, num, Entry, Field, Params, When, FAR};
use crate::sketch::{Plane, Sketch};
use crate::{Failure, Host};
use serde_json::{json, Value};
use std::f64::consts::PI;

#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum Style {
    Straight,
    Helical,
    Herringbone,
}

fn fields(style: Style) -> Vec<Field> {
    let slanted = style != Style::Straight;
    let mut f = tooth_fields(20, slanted);
    if slanted {
        f.push(above("helix_angle", "Helix angle (°)", 20.0, 0.0, 45.0).help("How far the teeth lean from the axis. A mating gear has the same angle and the other hand"));
        f.push(hand_field(if style == Style::Herringbone { "Hand of the upper half" } else { "Hand" }, "right"));
    }
    f.push(above("thickness", "Face width (mm)", if style == Style::Herringbone { 20.0 } else { 10.0 }, 0.0, FAR));
    f.extend(bore_fields(&BORE, "Bore (mm, 0 = none)"));
    f.extend(hub_fields());
    f.push(int("mate_teeth", "Mating gear's teeth (0 = none)", 0, 0, 150).help("Also builds the gear this one meshes with, in mesh, as a part of its own").section("Mating gear"));
    f.push(num("mate_bore", "Mate's bore (mm, 0 = none)", 0.0, 0.0, FAR).help("The mating gear's shaft, in the same shape as this gear's bore").when(When::NonZero("mate_teeth")));
    f.extend(mods_fields(true, None));
    if style == Style::Straight {
        f.push(num("crowning", "Crowning (mm)", 0.0, 0.0, 5.0).help("Thins each flank by this much at both faces, to nothing at mid-width, so the teeth bear at their middle on shafts that are not quite parallel"));
    }
    f.extend(fit_fields(Some(if slanted { "Normal backlash (mm)" } else { "Backlash (mm)" })));
    f.extend(place_fields(Some(Some(When::NonZero("mate_teeth")))));
    f
}

pub fn spur() -> Entry {
    entry("spur", "Spur gear", "Spur", false, fields(Style::Straight))
}

pub fn helical() -> Entry {
    entry("helical", "Helical gear", "Helical", false, fields(Style::Helical))
}

pub fn herringbone() -> Entry {
    entry("herringbone", "Herringbone gear", "Herringbone", true, fields(Style::Herringbone))
}

pub fn worm_wheel() -> Entry {
    let mut f = vec![int("teeth", "Teeth", 30, 6, 150)];
    f.extend(worm_fields());
    f.push(hand_field("Hand", "right"));
    f.push(above("thickness", "Face width (mm)", 10.0, 0.0, FAR));
    f.extend(bore_fields(&BORE, "Bore (mm, 0 = none)"));
    f.extend(hub_fields());
    f.extend(fit_fields(Some("Backlash (mm)")));
    f.extend(place_fields(None));
    entry("worm-wheel", "Worm wheel", "Worm wheel", false, f)
}

/// The inputs that size a worm and the wheel that fits it.
pub(crate) fn worm_fields() -> Vec<Field> {
    vec![
        num("module", "Axial module (mm)", 2.0, 0.1, 50.0).help("The worm's thread pitch is pi x module; the wheel's pitch diameter is module x teeth"),
        int("starts", "Thread starts", 1, 1, 6).help("The ratio is the wheel's teeth over the starts"),
        num("diameter_factor", "Diameter factor q", 10.0, 5.0, 30.0).help("The worm's pitch diameter is q x module"),
        num("pressure_angle", "Axial pressure angle (°)", 20.0, 10.0, 30.0),
    ]
}

pub(crate) fn worm_of(p: &Params, backlash: f64) -> Result<Worm, Failure> {
    let w = Worm { starts: p.int("starts"), module: p.num("module"), diameter_factor: p.num("diameter_factor"), pressure_angle: p.num("pressure_angle"), backlash, flank_points: 8 };
    w.validate().map_err(refuse)?;
    // The wheel is a helical gear whose teeth are as deep as its normal module makes them: past
    // about 37 degrees of lead they would reach the worm's root.
    let lead = w.lead_angle().to_degrees();
    if lead > 30.0 {
        return Err(Failure::Input("starts", format!("gives a lead angle of {lead:.1} degrees, and over 30 the wheel's teeth foul the worm's root: use fewer starts or a larger diameter factor")));
    }
    Ok(w)
}

/// Tooth modifications from the entry's inputs.
pub(crate) fn mods_of(p: &Params, shift: bool) -> Mods {
    Mods { shift: if shift { p.num("profile_shift") } else { 0.0 }, root_fillet: p.num("root_fillet"), tip_relief: p.num("tip_relief"), relief_length: p.num("relief_length"), tip_cut: 0.0 }
}

/// Sections in a crowned spur's loft (ends, mid-width and between).
const CROWN_SECTIONS: usize = 7;

/// Extra thinning of a crowned tooth (total, both flanks) at height `z` of face width `b`.
fn crown_thinning(c: f64, z: f64, b: f64) -> f64 {
    let t = 2.0 * z / b - 1.0;
    2.0 * c * t * t
}

/// One cylindrical gear, ready to build.
pub(crate) struct Wheel {
    pub stem: String,
    pub gear: SpurGear,
    pub style: Style,
    /// The hand of a helical gear, or of a herringbone's upper half.
    pub right: bool,
    pub thickness: f64,
    pub crowning: f64,
    pub bore: Bore,
    pub hub: Option<Hub>,
}

impl Wheel {
    /// Checks everything that could refuse the gear, before any command.
    pub fn check(&self, bore_keys: &crate::bore::BoreKeys) -> Result<(), super::Refusal> {
        self.gear.outline(0.0)?;
        let swept = if self.style == Style::Herringbone { self.thickness / 2.0 } else { self.thickness };
        let turns = self.gear.twist(swept) / (2.0 * PI);
        if self.style != Style::Straight && turns > 4.0 {
            return Err(("thickness", format!("winds the teeth {turns:.1} turns round the gear, and SolidCraft sweeps at most 4: use a narrower face or a smaller helix angle")));
        }
        if self.crowning > 0.0 {
            // The thinnest section is at the faces.
            SpurGear { backlash: self.gear.backlash + 2.0 * self.crowning, ..self.gear.clone() }.outline(0.0).map_err(|(_, why)| ("crowning", format!("leaves no tooth at the faces: {why}")))?;
        }
        match self.bore.check(bore_keys, self.gear.circles().root) {
            Err(Failure::Input(field, why)) => Err((field, why)),
            _ => Ok(()),
        }
    }

    /// Builds the gear as a part of its own, about its own origin with a tooth on +X turned by
    /// `turn` radians. Returns the part's index.
    pub fn build(&self, run: &mut Run, turn: f64) -> Result<usize, Failure> {
        let (part, name) = run.part(&self.stem)?;
        let g = &self.gear;
        let hole = self.bore.outline([0.0, 0.0], 0.0);
        let section = |backlash: f64| -> Result<Vec<crate::outline::Piece>, Failure> {
            let mut pieces = SpurGear { backlash, ..g.clone() }.outline(turn).map_err(refuse)?;
            pieces.extend(hole.iter().cloned());
            Ok(pieces)
        };
        match self.style {
            Style::Straight if self.crowning > 0.0 => {
                // A crowned spur varies along the face: it is lofted through sections whose teeth are
                // thinned by 2c(2z/b - 1)^2, c at each face and nothing at mid-width.
                let mut refs = Vec::new();
                for k in 0..CROWN_SECTIONS {
                    run.progress(0.1 + 0.6 * k as f32 / CROWN_SECTIONS as f32, "sketching crowned sections");
                    let z = self.thickness * k as f64 / (CROWN_SECTIONS - 1) as f64;
                    let pieces = section(g.backlash + crown_thinning(self.crowning, z, self.thickness))?;
                    refs.push(json!({"sketch": run.sketch(&Sketch::of(format!("{name} section {}", k + 1), Plane::Across(z), &pieces))?}));
                }
                run.progress(0.8, "lofting");
                run.feature("solid.loft", json!({"sections": refs, "operation": "new", "name": name, "body_name": name}))?;
            }
            Style::Straight => {
                run.progress(0.2, "extruding");
                slab(run, &name, &section(g.backlash)?, self.thickness)?;
            }
            Style::Helical => {
                // Right hand: the teeth turn right-handed about the axis as they advance along it,
                // which is the sweep's positive twist (right hand about the direction of travel).
                let twist = g.twist(self.thickness).to_degrees() * if self.right { 1.0 } else { -1.0 };
                let profile = run.sketch(&Sketch::of(format!("{name} profile"), Plane::Across(0.0), &section(g.backlash)?))?;
                let mut path = Sketch::new(format!("{name} axis"), Plane::Axial);
                path.named_line("axis", [0.0, 0.0], [0.0, self.thickness]);
                let path = run.sketch(&path)?;
                run.progress(0.4, "sweeping teeth");
                run.feature("solid.sweep", json!({"sketch": profile, "path_sketch": path, "path": ["axis"], "twist": deg(twist), "operation": "new", "name": name, "body_name": name}))?;
            }
            Style::Herringbone => {
                // Both halves start from the same profile at mid-width and sweep outwards. Equal
                // twists about their own directions of travel would make one helix; opposite twists
                // make the V. `right` is the hand of the half on the +Z side.
                let half = self.thickness / 2.0;
                let twist = g.twist(half).to_degrees() * if self.right { 1.0 } else { -1.0 };
                let pieces = section(g.backlash)?;
                let upper = run.sketch(&Sketch::of(format!("{name} upper profile"), Plane::Across(half), &pieces))?;
                let lower = run.sketch(&Sketch::of(format!("{name} lower profile"), Plane::Across(half), &pieces))?;
                let mut path = Sketch::new(format!("{name} axis"), Plane::Axial);
                path.named_line("up", [0.0, half], [0.0, self.thickness]);
                path.named_line("down", [0.0, half], [0.0, 0.0]);
                let path = run.sketch(&path)?;
                run.progress(0.4, "sweeping upper half");
                let body = run.feature("solid.sweep", json!({"sketch": upper, "path_sketch": path, "path": ["up"], "twist": deg(twist), "operation": "new", "name": format!("{name} upper half"), "body_name": name}))?;
                run.progress(0.7, "sweeping lower half");
                run.feature("solid.sweep", json!({"sketch": lower, "path_sketch": path, "path": ["down"], "twist": deg(-twist), "operation": "join", "targets": [body], "name": format!("{name} lower half")}))?;
            }
        }
        add_hub(run, &name, self.hub.as_ref(), &self.bore, self.thickness)?;
        Ok(part)
    }

    /// Facts about the gear for the reply.
    pub fn describe(&self) -> Value {
        let g = &self.gear;
        let c = g.circles();
        let mut warnings = Vec::new();
        // The width of the tooth's tip at profile shift `x`: 0 when the tooth comes to a point.
        let land = |x: f64| SpurGear { mods: Mods { shift: x, ..g.mods.clone() }, ..g.clone() }.tooth().map_or(0.0, |t| 2.0 * t.tip.0 * t.tip.1);
        if f64::from(g.teeth) < g.min_teeth_without_undercut() {
            // The shift that avoids undercut, as far as it leaves a tip worth having.
            let needed = g.shift_to_avoid_undercut();
            let mut advised = needed.min(1.2);
            while advised > g.mods.shift + 0.05 && land(advised) < 0.2 * g.module {
                advised -= 0.05;
            }
            let advice = if advised >= needed - 1e-9 {
                format!("A profile shift of {needed:.3} avoids it")
            } else if advised > g.mods.shift + 0.05 {
                format!("A profile shift of {advised:.2} reduces it; the {needed:.3} that avoids it would point the teeth")
            } else {
                "More profile shift would point the teeth: use more teeth".to_string()
            };
            warnings.push(format!("{} teeth is below {:.1}: a real cut gear would be undercut; this profile is not. {advice}", g.teeth, g.min_teeth_without_undercut()));
        }
        if land(g.mods.shift) < 0.2 * g.module {
            warnings.push(format!("the teeth's tips are {:.3} mm wide, under 0.2 x module: they are weak and print poorly; use less profile shift or more teeth", land(g.mods.shift)));
        }
        let fillet = g.tooth().map(|t| t.fillet).unwrap_or(0.0);
        if g.mods.root_fillet > 0.0 && fillet < g.mods.root_fillet * g.module - 1e-9 {
            warnings.push(format!("the root fillet is {:.3} mm, the largest that fits: {} x module ({:.3} mm) does not", fillet, g.mods.root_fillet, g.mods.root_fillet * g.module));
        }
        let mut out = json!({
            "teeth": g.teeth,
            "module_mm": g.module,
            "pressure_angle_deg": g.pressure_angle,
            "pitch_diameter_mm": 2.0 * c.pitch,
            "tip_diameter_mm": 2.0 * c.tip,
            "root_diameter_mm": 2.0 * c.root,
            "base_diameter_mm": 2.0 * c.base,
            "face_width_mm": self.thickness,
            "root_fillet_mm": fillet,
            "warnings": warnings,
        });
        if g.mods.shift != 0.0 {
            out["profile_shift"] = json!(g.mods.shift);
        }
        if g.mods.tip_cut > 0.0 {
            out["tip_shortening_mm"] = json!(g.mods.tip_cut);
        }
        if g.mods.tip_relief > 0.0 {
            out["tip_relief_mm"] = json!(g.mods.tip_relief);
        }
        if g.helix_angle > 0.0 {
            out["helix_angle_deg"] = json!(g.helix_angle);
            out["hand"] = json!(hand_name(self.right));
            out["transverse_module_mm"] = json!(g.transverse_module());
            out["transverse_pressure_angle_deg"] = json!(g.transverse_pressure_angle().to_degrees());
            out["lead_mm"] = json!(PI * 2.0 * c.pitch / g.helix_angle.to_radians().tan());
        }
        if self.crowning > 0.0 {
            out["crowning_mm"] = json!(self.crowning);
        }
        if self.bore.is_some() {
            out["bore"] = self.bore.describe();
        }
        if let Some(hub) = &self.hub {
            out["hub"] = json!({"height_mm": hub.height, "diameter_mm": hub.diameter});
        }
        out
    }
}

pub fn build(host: &mut dyn Host, entry: &str, p: &Params) -> Result<Value, Failure> {
    let style = match entry {
        "herringbone" => Style::Herringbone,
        "spur" => Style::Straight,
        _ => Style::Helical,
    };
    let wheel_of_worm = entry == "worm-wheel";
    let fit = Fit::of(p, p.num("module"));
    let right = style == Style::Straight || p.choice("hand") == "right";
    let (gear, extra) = if wheel_of_worm {
        let w = worm_of(p, fit.backlash)?;
        let g = w.wheel(p.int("teeth"));
        let wc = w.circles();
        let extra = json!({
            "worm_pitch_diameter_mm": 2.0 * wc.pitch,
            "centre_distance_mm": wc.pitch + g.circles().pitch,
            "ratio": f64::from(g.teeth) / f64::from(w.starts),
            "mating_note": "the worm's axis crosses this wheel's axis at 90 degrees, centre_distance_mm away; use the same module, starts, diameter factor, pressure angle and hand. The Worm command builds both in mesh",
            "approximation": "a helical wheel, not throated: line contact becomes point contact, fine for light loads and printing",
        });
        (g, extra)
    } else {
        let g = SpurGear {
            teeth: p.int("teeth"),
            module: p.num("module"),
            pressure_angle: p.num("pressure_angle"),
            helix_angle: if style == Style::Straight { 0.0 } else { p.num("helix_angle") },
            backlash: fit.backlash,
            flank_points: 8,
            mods: mods_of(p, true),
        };
        (g, json!({}))
    };
    let thickness = p.num("thickness");
    let crowning = if style == Style::Straight && !wheel_of_worm { p.num("crowning") } else { 0.0 };
    if crowning > 0.1 * gear.module {
        return Err(Failure::Input("crowning", format!("must be at most {:.3} mm (0.1 x module)", 0.1 * gear.module)));
    }
    let bore = Bore::of(p, &BORE, &fit);
    let hub = Hub::of(p, &bore, gear.circles().root)?;
    let stem = match (wheel_of_worm, style) {
        (true, _) => format!("Worm wheel z{} m{} {}", gear.teeth, p.num("module"), hand_tag(right)),
        (_, Style::Straight) => format!("Spur gear z{} m{}", gear.teeth, gear.module),
        (_, Style::Helical) => format!("Helical gear z{} m{} {}{}", gear.teeth, gear.module, hand_tag(right), gear.helix_angle),
        (_, Style::Herringbone) => format!("Herringbone gear z{} m{} {}deg {}", gear.teeth, gear.module, gear.helix_angle, hand_tag(right)),
    };
    let mut wheel = Wheel { stem, gear, style, right, thickness, crowning, bore, hub };
    wheel.check(&BORE).map_err(|(field, why)| Failure::Input(if wheel_of_worm && field == "helix_angle" { "starts" } else { field }, why))?;

    // The mating gear: the same teeth on another count, the other hand, no profile shift.
    let mate_teeth = if wheel_of_worm { 0 } else { p.int("mate_teeth") };
    let mate = if mate_teeth > 0 {
        let g = SpurGear { teeth: mate_teeth, mods: Mods { shift: 0.0, ..wheel.gear.mods.clone() }, ..wheel.gear.clone() };
        let stem = match style {
            Style::Straight => format!("Spur gear z{} m{}", g.teeth, g.module),
            Style::Helical => format!("Helical gear z{} m{} {}{}", g.teeth, g.module, hand_tag(!right), g.helix_angle),
            Style::Herringbone => format!("Herringbone gear z{} m{} {}deg {}", g.teeth, g.module, g.helix_angle, hand_tag(!right)),
        };
        let stem = if stem == wheel.stem { format!("{stem} mate") } else { stem };
        let mut m = Wheel { stem, gear: g, style, right: !right, thickness, crowning, bore: Bore { size: p.num("mate_bore"), flat: 0.0, ..wheel.bore }, hub: None };
        // A shifted gear sits further from its mate, but by less than its shift: both gears' tips
        // are shortened by the difference, which keeps the standard clearance at the roots.
        let standard = wheel.gear.transverse_module() * f64::from(wheel.gear.teeth + m.gear.teeth) / 2.0;
        let cut = wheel.gear.mods.shift * wheel.gear.module - (wheel.gear.centre_distance_with(m.gear.teeth, 0.0) - standard);
        if cut > 1e-9 {
            wheel.gear.mods.tip_cut = cut;
            m.gear.mods.tip_cut = cut;
            wheel.check(&BORE).map_err(refuse)?;
        }
        m.check(&MATE_BORE).map_err(blame("teeth", "mate_teeth"))?;
        Some(m)
    } else {
        None
    };

    let stems: Vec<String> = std::iter::once(wheel.stem.clone()).chain(mate.iter().map(|m| m.stem.clone())).collect();
    let mut run = Run::start(host, &stems, p.choice("plane"))?;
    run.progress(0.05, "gear");
    let first = wheel.build(&mut run, 0.0)?;
    let mut out = wheel.describe();
    let mut bodies = vec![run.body()];
    if let Some(m) = &mate {
        run.progress(0.5, "mating gear");
        // The gear's tooth 0 points at the mate along +X; the mate is turned so that a gap of
        // its own faces back.
        let second = m.build(&mut run, 0.0)?;
        bodies.push(run.body());
        let centre = wheel.gear.centre_distance_with(m.gear.teeth, 0.0);
        run.place(second, Place::about_z(PI - PI / f64::from(m.gear.teeth)).then(&Place::shift([centre, 0.0, 0.0])));
        if p.flag("joints") {
            run.turns(first);
            run.turns(second);
            run.geared(first, second, f64::from(wheel.gear.teeth), f64::from(m.gear.teeth), false, false);
        }
        out["mate"] = m.describe();
        out["centre_distance_mm"] = json!(centre);
        out["ratio"] = json!(f64::from(m.gear.teeth) / f64::from(wheel.gear.teeth));
    } else if !wheel_of_worm {
        out["mating_note"] = json!(match style {
            Style::Straight => "a gear of the same module and pressure angle meshes (z1 + z2) x module / 2 away; Mating gear's teeth builds it in mesh",
            _ => "a gear on a parallel shaft needs the same module, pressure angle and helix angle and the other hand; Mating gear's teeth builds it in mesh",
        });
    }
    out["body"] = json!(bodies[0]);
    out["bodies"] = json!(bodies);
    out["fit"] = fit.describe();
    merge(&mut out, extra);
    let mut notes = Vec::new();
    if fit.name == "print" {
        for gear in std::iter::once(&wheel).chain(mate.iter()).map(|w| &w.gear) {
            notes.extend(print_notes(gear.module, gear.tooth().map_or(0.0, |t| 2.0 * t.tip.0 * t.tip.1)));
        }
    }
    if style != Style::Straight && !wheel_of_worm {
        // A helical gear runs smoothly because the next tooth takes over along the face before one
        // leaves: fully when a tooth's lean spans a pitch, hardly at all under half of one.
        let swept = if style == Style::Herringbone { thickness / 2.0 } else { thickness };
        let needed = PI * wheel.gear.module / wheel.gear.helix_angle.to_radians().sin();
        if swept < 0.5 * needed {
            let what = if style == Style::Herringbone { "each half of the face" } else { "the face" };
            notes.push(format!("{what} is {} mm wide, and the teeth lean across less than half a pitch of it, so the gear runs little smoother than a spur gear: {:.1} mm, or a larger helix angle, gives a full pitch", round(swept), needed));
        }
    }
    warn(&mut out, notes);
    run.finish(&mut out)?;
    Ok(out)
}
