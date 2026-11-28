//! Cycloidal (clock) gears, and the cycloidal drive: a lobed disc in a ring of pins.

use super::{entry, place_fields, refuse, round, slab};
use crate::bore::{bore_fields, fit_fields, Bore, BoreKeys, Fit, BORE};
use crate::gear::{CycloidalDrive, CycloidalGear};
use crate::model::{Place, Run};
use crate::outline::{reach, Piece};
use crate::schema::{above, flag, int, num, Entry, Params, When, FAR};
use crate::{Failure, Host};
use serde_json::{json, Value};
use std::f64::consts::PI;

pub fn cycloidal() -> Entry {
    let mut f = vec![
        int("teeth", "Teeth", 60, 6, 300),
        int("mate_teeth", "Mating gear's teeth", 10, 6, 300).help("Cycloidal teeth are drawn for one mate: they run correctly only with that tooth count"),
        num("module", "Module (mm)", 1.0, 0.1, 50.0),
        above("thickness", "Face width (mm)", 6.0, 0.0, FAR),
    ];
    f.extend(bore_fields(&BORE, "Bore (mm, 0 = none)"));
    f.push(flag("mate", "Build the mating gear too", true).help("In mesh, at the only centre distance cycloidal teeth run at").section("Mating gear"));
    f.push(num("mate_bore", "Mate's bore (mm, 0 = none)", 0.0, 0.0, FAR).help("The mating gear's shaft, in the same shape as this gear's bore").when(When::On("mate")));
    f.extend(fit_fields(Some("Backlash (mm)")));
    f.extend(place_fields(Some(Some(When::On("mate")))));
    entry("cycloidal", "Cycloidal gear", "Cycloidal", false, f)
}

pub fn drive() -> Entry {
    let holes = || When::NonZero("output_holes");
    let mut f = vec![
        int("pins", "Pins (ratio = pins − 1)", 12, 4, 60),
        num("pin_circle_diameter", "Pin circle diameter (mm)", 60.0, 10.0, FAR),
        above("pin_diameter", "Pin diameter (mm)", 6.0, 0.0, FAR),
        above("eccentricity", "Eccentricity (mm)", 1.5, 0.0, FAR).help("How far the disc's centre is from the drive's axis: less than the pin circle's radius over the pins"),
        above("thickness", "Disc and housing thickness (mm)", 8.0, 0.0, FAR),
        above("housing_wall", "Housing wall (mm)", 5.0, 0.0, FAR),
        num("disc_bore", "Disc bore (mm, 0 = none)", 0.0, 0.0, FAR).help("For the bearing on the eccentric"),
        int("output_holes", "Output holes in the disc (0 = none)", 0, 0, 24).section("Output"),
        above("output_pin_diameter", "Output pin diameter (mm)", 5.0, 0.0, FAR).help("Each hole is the pin plus twice the eccentricity").when(holes()),
        num("output_circle_diameter", "Output hole circle diameter (mm, 0 = auto)", 0.0, 0.0, FAR).when(holes()),
    ];
    f.extend(fit_fields(Some("Gap between disc and pins (mm)")));
    f.extend(place_fields(None));
    entry("cycloidal-drive", "Cycloidal drive", "Cyclo drive", false, f)
}

pub fn build(host: &mut dyn Host, entry: &str, p: &Params) -> Result<Value, Failure> {
    if entry == "cycloidal-drive" {
        return build_drive(host, p);
    }
    let module = p.num("module");
    let fit = Fit::of(p, module);
    let g = CycloidalGear { teeth: p.int("teeth"), mate_teeth: p.int("mate_teeth"), module, backlash: fit.backlash, flank_points: 8 };
    let outline = g.outline(0.0).map_err(refuse)?;
    let thickness = p.num("thickness");
    let bore = Bore::of(p, &BORE, &fit);
    bore.check(&BORE, g.root_radius())?;
    let both = p.flag("mate");
    let m = g.mate();
    const MATE: BoreKeys = BoreKeys { size: "mate_bore", shape: "bore_shape", flat: "bore_flat" };
    let mate_bore = Bore { size: p.num("mate_bore"), flat: 0.0, ..bore };
    let mate_outline = if both {
        let o = m.outline(0.0).map_err(|(field, why)| Failure::Input(if field == "teeth" { "mate_teeth" } else { field }, why))?;
        mate_bore.check(&MATE, m.root_radius())?;
        Some(o)
    } else {
        None
    };
    let stem = format!("Cycloidal gear z{} m{}", g.teeth, module);
    let mate_stem = format!("Cycloidal gear z{} m{}", m.teeth, module);
    let mate_stem = if mate_stem == stem { format!("{mate_stem} mate") } else { mate_stem };
    let stems = if both { vec![stem.clone(), mate_stem.clone()] } else { vec![stem.clone()] };
    let mut run = Run::start(host, &stems, p.choice("plane"))?;
    run.progress(0.1, "gear");
    let (first, name) = run.part(&stem)?;
    let mut pieces = outline;
    pieces.extend(bore.outline([0.0, 0.0], 0.0));
    slab(&mut run, &name, &pieces, thickness)?;
    let mut bodies = vec![run.body()];
    let centre = g.pitch_radius() + m.pitch_radius();
    if let Some(mut pieces) = mate_outline {
        run.progress(0.5, "mating gear");
        let (second, name) = run.part(&mate_stem)?;
        pieces.extend(mate_bore.outline([0.0, 0.0], 0.0));
        slab(&mut run, &name, &pieces, thickness)?;
        bodies.push(run.body());
        run.place(second, Place::about_z(PI - PI / f64::from(m.teeth)).then(&Place::shift([centre, 0.0, 0.0])));
        if p.flag("joints") {
            run.turns(first);
            run.turns(second);
            run.geared(first, second, f64::from(g.teeth), f64::from(m.teeth), false, false);
        }
    }
    let mut out = json!({
        "body": bodies[0],
        "bodies": bodies,
        "teeth": g.teeth,
        "mate_teeth": g.mate_teeth,
        "module_mm": module,
        "face_width_mm": thickness,
        "pitch_diameter_mm": 2.0 * g.pitch_radius(),
        "tip_diameter_mm": 2.0 * g.tip_radius(),
        "root_diameter_mm": 2.0 * g.root_radius(),
        "mate_pitch_diameter_mm": 2.0 * m.pitch_radius(),
        "mate_tip_diameter_mm": 2.0 * m.tip_radius(),
        "centre_distance_mm": centre,
        "ratio": f64::from(g.teeth) / f64::from(g.mate_teeth),
        "mating_note": "cycloidal teeth are drawn for one mate: they run correctly only with that tooth count and exactly at centre_distance_mm",
        "fit": fit.describe(),
    });
    if bore.is_some() {
        out["bore"] = bore.describe();
    }
    run.finish(&mut out)?;
    Ok(out)
}

fn build_drive(host: &mut dyn Host, p: &Params) -> Result<Value, Failure> {
    let fit = Fit::of(p, 1.0);
    let d = CycloidalDrive { pins: p.int("pins"), pin_circle: p.num("pin_circle_diameter") / 2.0, pin_radius: p.num("pin_diameter") / 2.0, eccentricity: p.num("eccentricity"), lobe_points: 60 };
    d.validate().map_err(refuse)?;
    let e = d.eccentricity;
    // The disc is drawn against pins larger by the gap: it stands clear of the real pins by it.
    let clear = CycloidalDrive { pin_radius: d.pin_radius + fit.backlash, ..d.clone() };
    let disc = clear.disc_outline().map_err(|(field, why)| (field, if fit.backlash > 0.0 { format!("{why} (with the {} mm gap)", fit.backlash) } else { why })).map_err(refuse)?;
    let housing = d.housing_outline(fit.backlash).map_err(refuse)?;
    let thickness = p.num("thickness");
    let wall = p.num("housing_wall");
    // The disc's smallest radius about its own centre bounds what can be cut from it; a bore
    // keeps a 2 mm wall to it.
    let inner = disc.iter().flat_map(|piece| piece.sample(0.1)).map(|q| q[0].hypot(q[1])).fold(f64::MAX, f64::min);
    let max_bore = 2.0 * inner - 4.0;
    let disc_bore = p.num("disc_bore");
    if disc_bore > 0.0 && disc_bore + fit.clearance >= max_bore {
        let why = if max_bore > 0.0 { format!("must be 0 (none) or less than {:.3} mm", max_bore - fit.clearance) } else { "must be 0: this disc leaves no room for a bore".to_string() };
        return Err(Failure::Input("disc_bore", why));
    }
    let bore = Bore::round(disc_bore, fit.clearance);
    let holes = p.int("output_holes");
    let out_pin = p.num("output_pin_diameter");
    // Automatic: the holes' circle lies midway between the bore and the lobes.
    let asked = p.num("output_circle_diameter");
    let out_circle = if asked > 0.0 { asked / 2.0 } else { (disc_bore / 2.0 + inner) / 2.0 };
    let hole_d = out_pin + 2.0 * e + fit.clearance;
    if holes > 0 {
        let fits = out_circle - hole_d / 2.0 > disc_bore / 2.0 + 1.0 && out_circle + hole_d / 2.0 < inner - 1.0 && (holes == 1 || 2.0 * out_circle * (PI / f64::from(holes)).sin() > hole_d + 1.0);
        if !fits {
            return Err(Failure::Input("output_holes", format!("{holes} holes of {hole_d:.3} mm (output pin + 2 x eccentricity) do not fit on a {:.3} mm circle in this disc", 2.0 * out_circle)));
        }
    }
    let tag = format!("{} pins", d.pins);
    let (disc_stem, housing_stem) = (format!("Cycloid disc {tag}"), format!("Pin housing {tag}"));
    let mut run = Run::start(host, &[disc_stem.clone(), housing_stem.clone()], p.choice("plane"))?;
    run.progress(0.1, "disc");
    // The disc is drawn about its own centre, and sits where it does with the eccentric pointing
    // along +X.
    let (disc_index, name) = run.part(&disc_stem)?;
    let mut pieces = disc;
    pieces.extend(bore.outline([0.0, 0.0], 0.0));
    pieces.extend((0..holes).map(|k| {
        let a = 2.0 * PI * f64::from(k) / f64::from(holes);
        Piece::Circle { c: [out_circle * a.cos(), out_circle * a.sin()], r: hole_d / 2.0 }
    }));
    let disc_reach = reach(&pieces);
    slab(&mut run, &name, &pieces, thickness)?;
    let disc_body = run.body();
    run.place(disc_index, Place::shift([e, 0.0, 0.0]));
    run.progress(0.6, "housing");
    let (_, name) = run.part(&housing_stem)?;
    let outer = d.wall_radius(fit.backlash) + wall;
    let mut pieces = vec![Piece::Circle { c: [0.0, 0.0], r: outer }];
    pieces.extend(housing);
    slab(&mut run, &name, &pieces, thickness)?;
    let housing_body = run.body();
    let output = if holes > 0 {
        json!({"holes": holes, "hole_diameter_mm": hole_d, "pin_diameter_mm": out_pin, "circle_diameter_mm": 2.0 * out_circle,
               "note": "output pins sit on a carrier centred on the drive's axis, on this circle; each orbits inside its hole"})
    } else {
        Value::Null
    };
    let mut out = json!({
        "bodies": [disc_body, housing_body],
        "pins": d.pins,
        "lobes": d.pins - 1,
        "ratio": d.ratio(),
        "ratio_note": "one input (eccentric) turn moves the disc back by one lobe: ratio : 1, disc turning opposite to the input",
        "eccentricity_mm": e,
        "disc_centre_mm": [e, 0.0],
        "disc_min_radius_mm": round(inner),
        "disc_max_radius_mm": round(disc_reach),
        "pin_circle_diameter_mm": 2.0 * d.pin_circle,
        "housing_outer_diameter_mm": 2.0 * outer,
        "housing_wall_diameter_mm": 2.0 * d.wall_radius(fit.backlash),
        "thickness_mm": thickness,
        "output": output,
        "assembly_note": "the disc is placed as it sits with the eccentric pointing along +X; the input shaft is on the housing's axis",
        "fit": fit.describe(),
    });
    run.finish(&mut out)?;
    Ok(out)
}
