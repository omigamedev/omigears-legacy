//! A worm, and optionally the worm wheel it drives, in mesh.

use super::cylindrical::{worm_fields, worm_of, Style, Wheel};
use super::{entry, hand_field, hand_name, hand_tag, place_fields, refuse, round};
use crate::bore::{bore_fields, fit_fields, Bore, BoreKeys, Fit, BORE};
use crate::model::{Place, Run};
use crate::outline::{polygon, Piece};
use crate::schema::{int, num, Entry, Params, When, FAR};
use crate::sketch::{Plane, Sketch};
use crate::{Failure, Host};
use serde_json::{json, Value};
use std::f64::consts::{FRAC_PI_2, PI};

pub fn worm() -> Entry {
    let wheel = || When::NonZero("wheel_teeth");
    let mut f = worm_fields();
    f.push(hand_field("Hand", "right"));
    f.push(num("length", "Length (mm, 0 = auto)", 0.0, 0.0, FAR).help("Automatic: six turns of a single thread. At most 40 turns"));
    f.extend(bore_fields(&BORE, "Bore (mm, 0 = none)"));
    f.push(int("wheel_teeth", "Worm wheel's teeth (0 = none)", 0, 0, 150).help("Also builds the wheel, in mesh. The ratio is its teeth over the worm's starts").section("Worm wheel"));
    f.push(num("wheel_thickness", "Wheel's face width (mm, 0 = auto)", 0.0, 0.0, FAR).help("Automatic: 2 x module x the square root of q + 1").when(wheel()));
    f.push(num("wheel_bore", "Wheel's bore (mm, 0 = none)", 0.0, 0.0, FAR).help("The wheel's shaft, in the same shape as the worm's bore").when(wheel()));
    f.extend(fit_fields(Some("Backlash (mm)")));
    f.extend(place_fields(Some(Some(wheel()))));
    entry("worm", "Worm", "Worm", true, f)
}

pub fn build(host: &mut dyn Host, p: &Params) -> Result<Value, Failure> {
    let fit = Fit::of(p, p.num("module"));
    let w = worm_of(p, fit.backlash)?;
    let right = p.choice("hand") == "right";
    let wc = w.circles();
    let bore = Bore::of(p, &BORE, &fit);
    bore.check(&BORE, wc.root)?;
    let lead = w.lead();
    let asked = p.num("length");
    let len = if asked > 0.0 { asked } else { 6.0 * PI * w.module };
    if len / lead > 40.0 {
        return Err(Failure::Input("length", format!("must be at most 40 turns of the thread ({:.1} mm)", 40.0 * lead)));
    }
    // The thread is its axial section coiled one turn per lead round a core cylinder: the exact ZA
    // thread. Each start's section sits a lead below the worm (start k is k axial pitches on),
    // and each coil climbs two leads past its length; cutting to length leaves the thread running
    // out square at both ends. On the side the sections are drawn, +X, a thread is centred at
    // every whole axial pitch.
    let sections = (0..w.starts).map(|k| w.axial_section(f64::from(k) * PI * w.module - lead)).collect::<Result<Vec<_>, _>>().map_err(refuse)?;
    let stem = format!("Worm m{} x{} {}", w.module, w.starts, hand_tag(right));

    let wheel_teeth = p.int("wheel_teeth");
    let wheel = if wheel_teeth > 0 {
        const KEYS: BoreKeys = BoreKeys { size: "wheel_bore", shape: "bore_shape", flat: "bore_flat" };
        let gear = w.wheel(wheel_teeth);
        let asked = p.num("wheel_thickness");
        let thickness = if asked > 0.0 { asked } else { round(2.0 * w.module * (w.diameter_factor + 1.0).sqrt()) };
        let wheel = Wheel {
            stem: format!("Worm wheel z{} m{} {}", gear.teeth, w.module, hand_tag(right)),
            gear,
            style: Style::Helical,
            right,
            thickness,
            crowning: 0.0,
            bore: Bore { size: p.num("wheel_bore"), flat: 0.0, ..bore },
            hub: None,
        };
        wheel.check(&KEYS).map_err(|(field, why)| Failure::Input(if field == "teeth" { "wheel_teeth" } else { field }, why))?;
        Some(wheel)
    } else {
        None
    };

    let stems: Vec<String> = std::iter::once(stem.clone()).chain(wheel.iter().map(|x| x.stem.clone())).collect();
    let mut run = Run::start(host, &stems, p.choice("plane"))?;
    let (worm_index, name) = run.part(&stem)?;
    run.progress(0.05, "core");
    let mut core = vec![Piece::Circle { c: [0.0, 0.0], r: wc.root }];
    core.extend(bore.outline([0.0, 0.0], 0.0));
    let core = run.sketch(&Sketch::of(format!("{name} core"), Plane::Across(0.0), &core))?;
    let body = run.feature("solid.extrude", json!({"sketch": core, "distance": round(len), "operation": "new", "name": name, "body_name": name}))?;
    for (k, section) in sections.iter().enumerate() {
        run.progress(0.1 + 0.6 * k as f32 / sections.len() as f32, "winding the thread");
        let thread = if w.starts == 1 { format!("{name} thread") } else { format!("{name} thread {}", k + 1) };
        // The section is drawn through the axis: sketch x is the radius, sketch y the height, and
        // the coil climbs the sketch's own y, which is the part's axis wherever the part goes.
        let sketch = run.sketch(&Sketch::of(format!("{thread} section"), Plane::Axial, &[polygon(section)]))?;
        let coil = json!({"sketch": sketch, "axis": {"type": "sketch_axis", "axis": "y"}, "pitch": round(lead), "height": round(len + 2.0 * lead),
                          "clockwise": !right, "operation": "join", "targets": [body], "name": thread});
        run.feature("solid.coil", coil)?;
    }
    run.progress(0.75, "cutting to length");
    let ends = run.sketch(&Sketch::of(format!("{name} length"), Plane::Across(0.0), &[Piece::Circle { c: [0.0, 0.0], r: wc.tip + w.module }]))?;
    run.feature("solid.extrude", json!({"sketch": ends, "distance": round(len), "operation": "intersect", "targets": [body], "name": format!("{name} cut to length")}))?;
    let mut bodies = vec![body];
    let mut out = json!({
        "starts": w.starts,
        "hand": hand_name(right),
        "axial_module_mm": w.module,
        "pitch_diameter_mm": 2.0 * wc.pitch,
        "tip_diameter_mm": 2.0 * wc.tip,
        "root_diameter_mm": 2.0 * wc.root,
        "lead_mm": lead,
        "lead_angle_deg": w.lead_angle().to_degrees(),
        "length_mm": len,
        "turns": len / lead,
    });
    if bore.is_some() {
        out["bore"] = bore.describe();
    }
    if let Some(x) = &wheel {
        run.progress(0.8, "worm wheel");
        // The wheel's teeth lean with the worm's thread where they meet: at the wheel's mid-width,
        // which lies in the plane through the worm's axis. Its profile is turned so that a gap,
        // there, faces the worm.
        let g = &x.gear;
        let twist = g.twist(x.thickness) * if right { 1.0 } else { -1.0 };
        let turn = PI - PI / f64::from(g.teeth) - twist / 2.0;
        let index = x.build(&mut run, turn)?;
        bodies.push(run.body());
        let centre = wc.pitch + g.circles().pitch;
        // Beside the worm on +X, its axis along +Y, level with the thread nearest the worm's middle.
        let level = (len / 2.0 / (PI * w.module)).round() * PI * w.module;
        run.place(index, Place::about_x(-FRAC_PI_2).then(&Place::shift([centre, -x.thickness / 2.0, level])));
        if p.flag("joints") {
            run.turns(worm_index);
            run.turns(index);
            run.geared(worm_index, index, f64::from(w.starts), f64::from(g.teeth), false, !right);
        }
        out["wheel"] = x.describe();
        out["centre_distance_mm"] = json!(centre);
        out["ratio"] = json!(f64::from(g.teeth) / f64::from(w.starts));
        out["approximation"] = json!("the wheel is a helical gear, not throated: line contact becomes point contact, fine for light loads and printing");
        let self_locking = w.lead_angle().to_degrees() < 5.0;
        out["self_locking_note"] = json!(if self_locking { "the lead angle is under 5 degrees: the wheel is unlikely to drive the worm back" } else { "the lead angle is over 5 degrees: the wheel may drive the worm back" });
    } else {
        out["mating_note"] = json!("the Worm wheel command, or Worm wheel's teeth here, makes the wheel: the same module, starts, diameter factor, pressure angle and hand");
    }
    out["body"] = json!(bodies[0]);
    out["bodies"] = json!(bodies);
    out["fit"] = fit.describe();
    run.finish(&mut out)?;
    Ok(out)
}
