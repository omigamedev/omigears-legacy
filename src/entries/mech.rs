//! Mechanisms that go with gears: a ratchet and its pawl, a Geneva drive, a chain sprocket.

use super::{add_hub, entry, merge, place_fields, refuse, round, slab};
use crate::bore::{bore_fields, fit_fields, hub_fields, Bore, BoreKeys, Fit, Hub, BORE};
use crate::mech::{Geneva, Pulley, Ratchet, Sprocket, BELTS, CHAINS};
use crate::model::{Place, Run};
use crate::outline::Piece;
use crate::schema::{above, choice, flag, int, num, opt, Entry, Opt, Params, When, FAR};
use crate::sketch::{Plane, Sketch};
use crate::{Failure, Host};
use serde_json::{json, Value};
use std::f64::consts::PI;

pub fn ratchet() -> Entry {
    let pawl = || When::On("pawl");
    let mut f = vec![
        int("teeth", "Teeth", 16, 6, 200),
        above("diameter", "Outside diameter (mm)", 50.0, 0.0, FAR),
        num("tooth_height", "Tooth height (mm, 0 = auto)", 0.0, 0.0, FAR).help("Automatic: 0.3 of the distance between teeth"),
        choice("direction", "Turns freely", "ccw", &[opt("ccw", "Counter-clockwise"), opt("cw", "Clockwise")]).help("Seen from above. The pawl holds it the other way"),
        above("thickness", "Thickness (mm)", 6.0, 0.0, FAR),
    ];
    f.extend(bore_fields(&BORE, "Bore (mm, 0 = none)"));
    f.extend(hub_fields());
    f.push(flag("pawl", "Build the pawl too", true).help("In the teeth, on a pivot of its own. It needs a spring, or its weight, to stay there").section("Pawl"));
    f.push(above("pawl_pivot", "Pawl's pivot hole (mm)", 3.0, 0.0, FAR).when(pawl()));
    f.extend(fit_fields(None));
    f.extend(place_fields(Some(Some(pawl()))));
    entry("ratchet", "Ratchet and pawl", "Ratchet", false, f)
}

pub fn geneva() -> Entry {
    let mut f = vec![
        int("slots", "Slots (steps a turn)", 6, 3, 24),
        above("centre_distance", "Centre distance (mm)", 40.0, 0.0, FAR).help("Between the driver's and the wheel's axes"),
        num("pin_diameter", "Pin diameter (mm, 0 = auto)", 0.0, 0.0, FAR).help("Automatic: a fifth of the pin's crank radius"),
        above("thickness", "Wheel thickness (mm)", 6.0, 0.0, FAR),
        above("base", "Driver's base thickness (mm)", 3.0, 0.0, FAR).help("The disc under the wheel that carries the pin and the locking disc"),
    ];
    f.extend(bore_fields(&BORE, "Wheel's bore (mm, 0 = none)"));
    f.push(num("driver_bore", "Driver's bore (mm, 0 = none)", 0.0, 0.0, FAR).help("Round. The locking disc leaves little room for it where it is cut away"));
    f.extend(fit_fields(None));
    f.extend(place_fields(Some(None)));
    entry("geneva", "Geneva drive", "Geneva", false, f)
}

pub fn sprocket() -> Entry {
    let custom = || When::Is("chain", "custom");
    let chains: Vec<Opt> = CHAINS.iter().map(|c| opt(c.key, c.title)).chain([opt("custom", "Custom")]).collect();
    let mut f = vec![
        choice("chain", "Chain", "08b", &chains),
        above("pitch", "Pitch (mm)", 12.7, 0.0, 200.0).when(custom()),
        above("roller_diameter", "Roller diameter (mm)", 8.51, 0.0, 200.0).when(custom()),
        above("inner_width", "Width between inner plates (mm)", 7.75, 0.0, 200.0).when(custom()),
        int("teeth", "Teeth", 18, 6, 200),
        num("thickness", "Thickness (mm, 0 = auto)", 0.0, 0.0, FAR).help("Automatic: 0.93 of the chain's inner width, less the fit's clearance"),
    ];
    f.extend(bore_fields(&BORE, "Bore (mm, 0 = none)"));
    f.extend(hub_fields());
    f.extend(fit_fields(None));
    f.extend(place_fields(None));
    entry("sprocket", "Chain sprocket", "Sprocket", false, f)
}

pub fn pulley() -> Entry {
    let belts: Vec<Opt> = BELTS.iter().map(|b| opt(b.key, b.title)).collect();
    let mut f = vec![
        choice("belt", "Belt", "gt2_2", &belts),
        int("teeth", "Teeth", 20, 8, 150),
        above("belt_width", "Belt width (mm)", 6.0, 0.0, 200.0).help("The pulley's face is a little wider"),
        choice("flanges", "Flanges", "both", &[opt("both", "Both sides"), opt("bottom", "Bottom only"), opt("none", "None")]).help("The upper flange has a sloped underside, so it prints without support"),
    ];
    f.extend(bore_fields(&BORE, "Bore (mm, 0 = none)"));
    f.extend(hub_fields());
    f.extend(fit_fields(None));
    f.extend(place_fields(None));
    entry("pulley", "Timing pulley", "Pulley", false, f)
}

pub fn build(host: &mut dyn Host, entry: &str, p: &Params) -> Result<Value, Failure> {
    match entry {
        "ratchet" => build_ratchet(host, p),
        "geneva" => build_geneva(host, p),
        "pulley" => build_pulley(host, p),
        _ => build_sprocket(host, p),
    }
}

fn build_pulley(host: &mut dyn Host, p: &Params) -> Result<Value, Failure> {
    let fit = Fit::of(p, 1.0);
    let belt = *BELTS.iter().find(|b| b.key == p.choice("belt")).unwrap_or(&BELTS[0]);
    // Half the bore's clearance all round the groove: a printed groove comes out narrow.
    let pulley = Pulley { teeth: p.int("teeth"), belt, clear: fit.clearance / 2.0 };
    let mut pieces = pulley.outline().map_err(refuse)?;
    let (ro, root) = (pulley.outer_radius(), pulley.root_radius());
    let flanges = p.choice("flanges");
    let belt_width = p.num("belt_width");
    // The face is wider than the belt: by more without flanges to keep the belt on.
    let small = if belt.pitch <= 2.6 { 0 } else if belt.pitch <= 3.1 { 1 } else { 2 };
    let face = belt_width + if flanges == "none" { [3.0, 4.0, 5.0][small] } else { [1.0, 1.25, 1.5][small] };
    let (rise, rim) = (belt.flange, if belt.pitch <= 3.1 { 1.0 } else { 1.5 });
    // Between two flanges the pulley has a plain core, which the teeth join as a ring.
    let core = root - (0.1 * root).min(0.5);
    let bore = Bore::of(p, &BORE, &fit);
    bore.check(&BORE, core - 0.1)?;
    let hub = Hub::of(p, &bore, core - 0.1)?;
    let (below, above_) = (if flanges == "none" { 0.0 } else { rim }, if flanges == "both" { rise + rim } else { 0.0 });
    let height = below + face + above_;
    let stem = format!("Pulley {} z{}", belt.title, pulley.teeth);
    let mut run = Run::start(host, &[stem.clone()], p.choice("plane"))?;
    run.progress(0.2, "pulley");
    let (_, name) = run.part(&stem)?;
    let hole = bore.outline([0.0, 0.0], 0.0);
    let disc = |r: f64| -> Vec<Piece> { std::iter::once(Piece::Circle { c: [0.0, 0.0], r }).chain(hole.iter().cloned()).collect() };
    // The pulley is a stack of solids that meet on flat faces. The first makes the body and the
    // others join it.
    let mut body: Option<String> = None;
    let layer = |run: &mut Run, body: &mut Option<String>, label: &str, pieces: &[Piece], from: f64, height: f64| -> Result<(), Failure> {
        let feature = if label.is_empty() { name.clone() } else { format!("{name} {label}") };
        let sketch = run.sketch(&Sketch::of(format!("{feature} profile"), Plane::Across(from), pieces))?;
        let mut args = json!({"sketch": sketch, "distance": round(height), "name": feature});
        match body.as_ref() {
            None => merge(&mut args, json!({"operation": "new", "body_name": name})),
            Some(b) => merge(&mut args, json!({"operation": "join", "targets": [b]})),
        }
        let made = run.feature("solid.extrude", args)?;
        body.get_or_insert(made);
        Ok(())
    };
    let solid: Vec<Piece> = pieces.iter().cloned().chain(hole.iter().cloned()).collect();
    match flanges {
        "both" => {
            // The lower flange, the core, the upper flange's slope and its rim are plain solids,
            // quick to join; the teeth, a ring round the core, join them last, so SolidCraft
            // joins the many-faced part once. The upper flange rises at 45 degrees from the
            // pulley's outside, which prints without support: a loft from the pulley's circle to
            // the flange's.
            layer(&mut run, &mut body, "lower flange", &disc(ro + rise), 0.0, rim)?;
            layer(&mut run, &mut body, "core", &disc(core), rim, face)?;
            let joined = body.clone().unwrap_or_default();
            run.progress(0.4, "upper flange");
            let z = below + face;
            let foot = run.sketch(&Sketch::of(format!("{name} upper flange foot"), Plane::Across(z), &disc(ro)))?;
            let top = run.sketch(&Sketch::of(format!("{name} upper flange top"), Plane::Across(z + rise), &disc(ro + rise)))?;
            run.feature("solid.loft", json!({"sections": [{"sketch": foot}, {"sketch": top}], "operation": "join", "targets": [joined], "name": format!("{name} upper flange slope")}))?;
            layer(&mut run, &mut body, "upper flange", &disc(ro + rise), z + rise, rim)?;
            run.progress(0.6, "teeth");
            pieces.push(Piece::Circle { c: [0.0, 0.0], r: core - 0.1 });
            layer(&mut run, &mut body, "teeth", &pieces, rim, face)?;
        }
        "bottom" => {
            layer(&mut run, &mut body, "lower flange", &disc(ro + rise), 0.0, rim)?;
            run.progress(0.4, "teeth");
            layer(&mut run, &mut body, "teeth", &solid, rim, face)?;
        }
        _ => layer(&mut run, &mut body, "", &solid, 0.0, face)?,
    }
    let body = body.unwrap_or_default();
    add_hub(&mut run, &name, hub.as_ref(), &bore, height)?;
    let mut out = json!({
        "body": body,
        "bodies": [body],
        "belt": belt.title,
        "teeth": pulley.teeth,
        "pitch_mm": belt.pitch,
        "pitch_diameter_mm": round(2.0 * pulley.pitch_radius()),
        "outside_diameter_mm": round(2.0 * ro),
        "flange_diameter_mm": if flanges == "none" { Value::Null } else { json!(round(2.0 * (ro + rise))) },
        "belt_width_mm": belt_width,
        "face_width_mm": face,
        "height_mm": round(height),
        "groove_clearance_mm": pulley.clear,
        "centre_distance_note": "two pulleys of z1 and z2 teeth with a belt of zb teeth sit about pitch x (zb - (z1 + z2) / 2) / 2 apart when their sizes are close",
        "fit": fit.describe(),
    });
    if bore.is_some() {
        out["bore"] = bore.describe();
    }
    run.finish(&mut out)?;
    Ok(out)
}

/// A length in a name: `50`, `12.7`.
fn short(x: f64) -> String {
    format!("{}", round(x))
}

fn build_ratchet(host: &mut dyn Host, p: &Params) -> Result<Value, Failure> {
    let fit = Fit::of(p, 1.0);
    let r = Ratchet { teeth: p.int("teeth"), diameter: p.num("diameter"), tooth_height: p.num("tooth_height"), ccw: p.choice("direction") == "ccw" };
    let mut pieces = r.outline().map_err(refuse)?;
    let thickness = p.num("thickness");
    let bore = Bore::of(p, &BORE, &fit);
    bore.check(&BORE, r.root_radius())?;
    let hub = Hub::of(p, &bore, r.root_radius())?;
    let pawl = if p.flag("pawl") { Some(r.pawl(p.num("pawl_pivot"), fit.clearance.max(0.05)).map_err(refuse)?) } else { None };
    let tag = format!("z{} d{}", r.teeth, short(r.diameter));
    let (stem, pawl_stem) = (format!("Ratchet {tag}"), format!("Pawl {tag}"));
    let stems: Vec<String> = std::iter::once(stem.clone()).chain(pawl.iter().map(|_| pawl_stem.clone())).collect();
    let mut run = Run::start(host, &stems, p.choice("plane"))?;
    run.progress(0.1, "ratchet");
    let (wheel, name) = run.part(&stem)?;
    pieces.extend(bore.outline([0.0, 0.0], 0.0));
    slab(&mut run, &name, &pieces, thickness)?;
    add_hub(&mut run, &name, hub.as_ref(), &bore, thickness)?;
    let mut bodies = vec![run.body()];
    let mut out = json!({
        "teeth": r.teeth,
        "outside_diameter_mm": r.diameter,
        "root_diameter_mm": 2.0 * r.root_radius(),
        "tooth_height_mm": round(r.height()),
        "pitch_mm": round(r.pitch()),
        "step_deg": 360.0 / f64::from(r.teeth),
        "turns_freely": if r.ccw { "counter-clockwise" } else { "clockwise" },
        "thickness_mm": thickness,
        "fit": fit.describe(),
    });
    if bore.is_some() {
        out["bore"] = bore.describe();
    }
    if let Some(pawl) = &pawl {
        run.progress(0.6, "pawl");
        let (index, name) = run.part(&pawl_stem)?;
        slab(&mut run, &name, &pawl.outline, thickness)?;
        bodies.push(run.body());
        run.place(index, Place::shift([pawl.pivot[0], pawl.pivot[1], 0.0]));
        if p.flag("joints") {
            run.turns(wheel);
            run.turns(index);
        }
        out["pawl"] = json!({
            "pivot_mm": [round(pawl.pivot[0]), round(pawl.pivot[1])],
            "pivot_hole_mm": p.num("pawl_pivot") + fit.clearance.max(0.05),
            "length_mm": round(pawl.length),
            "note": "the pawl turns on its pivot and holds the tooth on the ratchet's +X; a spring, or its own weight, keeps it in the teeth",
        });
    }
    out["body"] = json!(bodies[0]);
    out["bodies"] = json!(bodies);
    run.finish(&mut out)?;
    Ok(out)
}

fn build_geneva(host: &mut dyn Host, p: &Params) -> Result<Value, Failure> {
    let fit = Fit::of(p, 1.0);
    // Parts that slide past each other need some room even when drawn exact.
    let clear = fit.clearance.max(0.02);
    let (slots, centre) = (p.int("slots"), p.num("centre_distance"));
    let auto = Geneva { slots, centre, pin: 1.0, clear };
    let given = p.num("pin_diameter");
    let pin = if given > 0.0 { given } else { (2.0 * auto.crank()).round() / 10.0 };
    let g = Geneva { pin, ..auto };
    let mut wheel = g.wheel_outline().map_err(refuse)?;
    let disc = g.disc_outline().map_err(refuse)?;
    let (thickness, base) = (p.num("thickness"), p.num("base"));
    let bore = Bore::of(p, &BORE, &fit);
    bore.check(&BORE, g.slot_floor())?;
    const DRIVER: BoreKeys = BoreKeys { size: "driver_bore", shape: "driver_bore", flat: "driver_bore" };
    let driver_bore = Bore::round(p.num("driver_bore"), fit.clearance);
    driver_bore.check(&DRIVER, g.disc_waist())?;
    let tag = format!("{} slots c{}", g.slots, short(centre));
    let (wheel_stem, driver_stem) = (format!("Geneva wheel {tag}"), format!("Geneva driver {tag}"));
    let mut run = Run::start(host, &[driver_stem.clone(), wheel_stem.clone()], p.choice("plane"))?;
    run.progress(0.1, "driver");
    // The driver: a base disc, and on it the pin and the locking disc, as high as the wheel and
    // the gap under it.
    let (driver, name) = run.part(&driver_stem)?;
    let hole = driver_bore.outline([0.0, 0.0], 0.0);
    let base_radius = g.crank() + g.pin / 2.0 + (g.pin / 2.0).max(2.0);
    let mut pieces = vec![Piece::Circle { c: [0.0, 0.0], r: base_radius }];
    pieces.extend(hole.iter().cloned());
    let sketch = run.sketch(&Sketch::of(format!("{name} base profile"), Plane::Across(0.0), &pieces))?;
    let driver_body = run.feature("solid.extrude", json!({"sketch": sketch, "distance": round(base), "operation": "new", "name": format!("{name} base"), "body_name": name}))?;
    let gap = clear.max(0.1);
    let mut pieces = disc;
    pieces.push(Piece::Circle { c: [g.crank(), 0.0], r: g.pin / 2.0 });
    pieces.extend(hole.iter().cloned());
    let sketch = run.sketch(&Sketch::of(format!("{name} pin profile"), Plane::Across(base), &pieces))?;
    run.feature("solid.extrude", json!({"sketch": sketch, "distance": round(thickness + gap), "operation": "join", "targets": [driver_body], "name": format!("{name} pin and disc")}))?;
    // It rests with its pin pointing away from the wheel, so its disc holds the wheel.
    run.place(driver, Place::about_z(PI));
    run.progress(0.6, "wheel");
    let (wheel_part, name) = run.part(&wheel_stem)?;
    wheel.extend(bore.outline([0.0, 0.0], 0.0));
    slab(&mut run, &name, &wheel, thickness)?;
    let wheel_body = run.body();
    // A hollow of its rim faces the driver: half a step round from a slot.
    run.place(wheel_part, Place::about_z(PI - PI / f64::from(slots)).then(&Place::shift([centre, 0.0, base + gap])));
    if p.flag("joints") {
        run.turns(driver);
        run.turns(wheel_part);
    }
    let n = f64::from(slots);
    let mut out = json!({
        "bodies": [driver_body, wheel_body],
        "slots": slots,
        "centre_distance_mm": centre,
        "crank_radius_mm": round(g.crank()),
        "wheel_diameter_mm": round(2.0 * g.wheel_radius()),
        "pin_diameter_mm": g.pin,
        "slot_width_mm": round(g.slot_width()),
        "locking_disc_diameter_mm": round(2.0 * g.disc()),
        "step_deg": 360.0 / n,
        "moving_fraction": round((n - 2.0) / (2.0 * n)),
        "motion_note": "each turn of the driver moves the wheel one step, during moving_fraction of the turn; its disc holds the wheel still for the rest. The step is not a constant ratio, so the two joints are not coupled",
        "wheel_centre_mm": [centre, 0.0, round(base + gap)],
        "fit": fit.describe(),
    });
    if bore.is_some() {
        out["bore"] = bore.describe();
    }
    run.finish(&mut out)?;
    Ok(out)
}

fn build_sprocket(host: &mut dyn Host, p: &Params) -> Result<Value, Failure> {
    let fit = Fit::of(p, 1.0);
    let key = p.choice("chain");
    let (title, pitch, roller, width) = match CHAINS.iter().find(|c| c.key == key) {
        Some(c) => (c.title, c.pitch, c.roller, c.width),
        None => ("custom", p.num("pitch"), p.num("roller_diameter"), p.num("inner_width")),
    };
    let s = Sprocket { teeth: p.int("teeth"), pitch, roller, clear: fit.clearance };
    let mut pieces = s.outline().map_err(refuse)?;
    // The standard's tooth width: 0.93 of the chain's inner width up to a 12.7 mm pitch, 0.95 past it.
    let given = p.num("thickness");
    let thickness = if given > 0.0 { given } else { round(((if pitch <= 12.7 { 0.93 } else { 0.95 }) * width - fit.clearance).max(0.5)) };
    if thickness >= width {
        return Err(Failure::Input("thickness", format!("must be 0 (automatic) or less than {width} mm, the width between the chain's inner plates")));
    }
    let bore = Bore::of(p, &BORE, &fit);
    bore.check(&BORE, s.root_radius())?;
    let hub = Hub::of(p, &bore, s.root_radius())?;
    let stem = format!("Sprocket z{} p{}", s.teeth, short(pitch));
    let mut run = Run::start(host, &[stem.clone()], p.choice("plane"))?;
    run.progress(0.2, "sprocket");
    let (_, name) = run.part(&stem)?;
    pieces.extend(bore.outline([0.0, 0.0], 0.0));
    slab(&mut run, &name, &pieces, thickness)?;
    add_hub(&mut run, &name, hub.as_ref(), &bore, thickness)?;
    let body = run.body();
    let mut out = json!({
        "body": body,
        "bodies": [body],
        "teeth": s.teeth,
        "chain": title,
        "pitch_mm": pitch,
        "roller_diameter_mm": roller,
        "pitch_diameter_mm": round(2.0 * s.pitch_radius()),
        "tip_diameter_mm": round(2.0 * s.tip_radius()),
        "root_diameter_mm": round(2.0 * s.root_radius()),
        "thickness_mm": thickness,
        "tooth_form": "ISO 606: a seat for the roller and flanks it rolls out on, midway in the standard's ranges",
        "fit": fit.describe(),
    });
    if bore.is_some() {
        out["bore"] = bore.describe();
    }
    run.finish(&mut out)?;
    Ok(out)
}
