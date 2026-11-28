//! A straight rack, and optionally the spur pinion that runs on it.

use super::cylindrical::{mods_of, Style, Wheel};
use super::{blame, entry, mods_fields, place_fields, refuse, slab};
use crate::bore::{bore_fields, fit_fields, Bore, Fit, BORE};
use crate::gear::{Rack, SpurGear};
use crate::model::{Place, Run};
use crate::schema::{above, int, num, Entry, Params, When, FAR};
use crate::{Failure, Host};
use serde_json::{json, Value};
use std::f64::consts::PI;

pub fn rack() -> Entry {
    let pinion = || When::NonZero("pinion_teeth");
    let mut f = vec![
        int("teeth", "Rack teeth", 20, 1, 500),
        num("module", "Module (mm)", 2.0, 0.1, 50.0).help("The rack's teeth are pi x module apart"),
        num("pressure_angle", "Pressure angle (°)", 20.0, 10.0, 30.0),
        above("thickness", "Face width (mm)", 10.0, 0.0, FAR),
        num("back", "Bar depth below the teeth (mm, 0 = auto)", 0.0, 0.0, FAR).help("Automatic: 2.5 x module"),
        int("pinion_teeth", "Pinion's teeth (0 = rack only)", 16, 0, 150).help("Also builds the spur pinion, in mesh over the middle of the rack").section("Pinion"),
    ];
    f.extend(bore_fields(&BORE, "Pinion's bore (mm, 0 = none)").into_iter().map(|x| x.when(pinion())));
    f.extend(mods_fields(true, Some(pinion())));
    f.extend(fit_fields(Some("Backlash (mm)")));
    f.extend(place_fields(Some(Some(pinion()))));
    entry("rack", "Rack and pinion", "Rack", false, f)
}

pub fn build(host: &mut dyn Host, p: &Params) -> Result<Value, Failure> {
    let module = p.num("module");
    let fit = Fit::of(p, module);
    let back = p.num("back");
    let r = Rack { teeth: p.int("teeth"), module, pressure_angle: p.num("pressure_angle"), backlash: fit.backlash, back: if back > 0.0 { back } else { 2.5 * module } };
    let outline = r.outline().map_err(refuse)?;
    let thickness = p.num("thickness");
    let pinion_teeth = p.int("pinion_teeth");
    let pinion = if pinion_teeth > 0 {
        let gear = SpurGear { teeth: pinion_teeth, module, pressure_angle: r.pressure_angle, helix_angle: 0.0, backlash: fit.backlash, flank_points: 8, mods: mods_of(p, true) };
        let wheel = Wheel { stem: format!("Pinion z{} m{}", gear.teeth, module), gear, style: Style::Straight, right: true, thickness, crowning: 0.0, bore: Bore::of(p, &BORE, &fit), hub: None };
        wheel.check(&BORE).map_err(blame("teeth", "pinion_teeth"))?;
        Some(wheel)
    } else {
        None
    };
    let stem = format!("Rack m{} x{}", module, r.teeth);
    let stems: Vec<String> = std::iter::once(stem.clone()).chain(pinion.iter().map(|w| w.stem.clone())).collect();
    let mut run = Run::start(host, &stems, p.choice("plane"))?;
    run.progress(0.1, "rack");
    let (rack_index, name) = run.part(&stem)?;
    slab(&mut run, &name, &outline, thickness)?;
    let mut bodies = vec![run.body()];
    let mut out = json!({
        "teeth": r.teeth,
        "module_mm": module,
        "pressure_angle_deg": r.pressure_angle,
        "circular_pitch_mm": r.pitch(),
        "length_mm": r.length(),
        "face_width_mm": thickness,
        "pitch_line": "the rack lies along its component's X with its pitch line on y = 0: tips at y = module, roots at y = -1.25 x module, the bar's back below",
    });
    if let Some(wheel) = &pinion {
        run.progress(0.5, "pinion");
        let index = wheel.build(&mut run, 0.0)?;
        bodies.push(run.body());
        // Over the rack's middle tooth: its centre a pitch radius (and its shift) above the pitch
        // line, turned so that a gap straddles that tooth. Tooth 0 is on +X, so a gap is centred
        // at pi/z; it is turned to point down.
        let g = &wheel.gear;
        let centre = [r.tooth_centre(r.teeth / 2), g.circles().pitch + g.mods.shift * module];
        run.place(index, Place::about_z(-PI / 2.0 - PI / f64::from(g.teeth)).then(&Place::shift([centre[0], centre[1], 0.0])));
        if p.flag("joints") {
            run.turns(index);
            run.slides(rack_index);
            run.racked(index, rack_index, g.circles().pitch, false);
        }
        let mut described = wheel.describe();
        described["centre_mm"] = json!([centre[0], centre[1]]);
        described["rack_travel_per_turn_mm"] = json!(r.pitch() * f64::from(g.teeth));
        out["pinion"] = described;
        out["mating_note"] = json!("the pinion's pitch circle touches the rack's pitch line; one pinion turn moves the rack rack_travel_per_turn_mm");
    }
    out["body"] = json!(bodies[0]);
    out["bodies"] = json!(bodies);
    out["fit"] = fit.describe();
    run.finish(&mut out)?;
    Ok(out)
}
