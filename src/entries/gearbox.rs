//! Whole reducers, every part a component in its place and joined so that they turn together:
//! a planetary gearbox of one stage or several, a compound gear train between two plates, and a
//! cycloidal reducer.
//!
//! They are drawn to be printed: every part lies flat, and the pins that planets and output discs
//! turn on are holes for steel pins or screws, not printed studs.

use super::cylindrical::{Style, Wheel};
use super::ring::{ring_part, rim_of, Set, RIM_HELP};
use super::{blame, entry, place_fields, print_notes, refuse, round, slab, tooth_fields, warn};
use crate::bore::{bore_fields, fit_fields, Bore, BoreKeys, Fit, Shape, BORE};
use crate::gear::{CycloidalDrive, Mods, Planetary, SpurGear};
use crate::model::{Place, Run};
use crate::outline::{polar, polygon, Piece};
use crate::schema::{above, choice, flag, int, num, opt, Entry, Field, Params, When, FAR};
use crate::sketch::{Plane, Sketch};
use crate::{Failure, Host};
use serde_json::{json, Value};
use std::f64::consts::PI;

/// The output shaft's fields: its section, size and length.
fn output_fields() -> Vec<Field> {
    vec![
        choice("output_shape", "Output shaft", "round", &[opt("round", "Round"), opt("d", "D (one flat)"), opt("hex", "Hexagon"), opt("square", "Square")]).section("Output"),
        above("output_diameter", "Output shaft size (mm)", 8.0, 0.0, FAR).help("Its diameter, or its width across flats"),
        above("output_length", "Output shaft length (mm)", 15.0, 0.0, FAR),
        above("carrier", "Carrier plate thickness (mm)", 4.0, 0.0, FAR).help("The disc that holds the pins"),
    ]
}

/// The output shaft's section as an outline: a bore's shape, solid.
fn output_shaft(p: &Params) -> Bore {
    let shape = match p.choice("output_shape") {
        "d" => Shape::D,
        "hex" => Shape::Hex,
        "square" => Shape::Square,
        _ => Shape::Round,
    };
    Bore { shape, size: p.num("output_diameter"), flat: 0.0, clearance: 0.0 }
}

pub fn planetary_gearbox() -> Entry {
    let mut f = vec![
        int("sun_teeth", "Sun teeth", 12, 6, 150),
        int("planet_teeth", "Planet teeth", 18, 6, 150).help("The ring has sun + 2 x planet teeth"),
        int("planets", "Planets", 3, 2, 12).help("They space evenly only when sun + ring teeth divide by their number"),
        int("stages", "Stages", 1, 1, 4).help("Each stage reduces again by 1 + ring / sun teeth, inside the same ring"),
        num("module", "Module (mm)", 1.5, 0.1, 50.0),
        num("pressure_angle", "Pressure angle (°)", 20.0, 14.5, 30.0),
        above("thickness", "Face width of a stage (mm)", 8.0, 0.0, FAR),
        num("rim", "Rim (mm, 0 = auto)", 0.0, 0.0, FAR).help(RIM_HELP),
        above("planet_pin", "Planet pins (mm)", 3.0, 0.0, FAR).help("Each planet turns on a steel pin or screw of this diameter, held in its carrier's holes"),
    ];
    f.extend(bore_fields(&BORE, "Sun's bore (mm, 0 = none)").into_iter().enumerate().map(|(i, x)| if i == 0 { x.section("Input") } else { x }));
    f.extend(output_fields());
    f.extend(fit_fields(Some("Backlash (mm)")));
    f.extend(place_fields(Some(None)));
    entry("planetary-gearbox", "Planetary gearbox", "Gearbox", false, f)
}

pub fn gear_train() -> Entry {
    let mut f = vec![
        int("pinion_teeth", "Pinion teeth", 12, 6, 150),
        int("gear_teeth", "Gear teeth", 36, 6, 150).help("Each stage reduces by gear / pinion teeth"),
        int("stages", "Stages", 2, 1, 6).help("The compound gears, each a gear with the next stage's pinion on it, alternate between two shafts"),
    ];
    f.extend(tooth_fields(20, false).into_iter().skip(1));
    f.push(above("thickness", "Face width (mm)", 10.0, 0.0, FAR));
    f.push(above("shaft", "Shafts (mm)", 5.0, 0.0, FAR).help("The two shafts the compound gears turn on"));
    f.extend(bore_fields(&BORE, "Input pinion's bore (mm, 0 = none)").into_iter().enumerate().map(|(i, x)| if i == 0 { x.section("Input and output") } else { x }));
    f.push(num("output_bore", "Output gear's bore (mm, 0 = as the shafts)", 0.0, 0.0, FAR).help("In the same shape as the input pinion's bore"));
    f.push(flag("frame", "Build the two plates", true).help("One under and one over the gears, with holes for the shafts and for a spacer at each corner").section("Frame"));
    f.push(above("plate", "Plate thickness (mm)", 4.0, 0.0, FAR).when(When::On("frame")));
    f.extend(fit_fields(Some("Backlash (mm)")));
    f.extend(place_fields(Some(None)));
    entry("gear-train", "Gear train", "Gear train", false, f)
}

pub fn cycloidal_reducer() -> Entry {
    let mut f = vec![
        int("pins", "Pins (ratio = pins − 1)", 12, 4, 60),
        num("pin_circle_diameter", "Pin circle diameter (mm)", 60.0, 10.0, FAR),
        above("pin_diameter", "Pin diameter (mm)", 6.0, 0.0, FAR),
        above("eccentricity", "Eccentricity (mm)", 1.5, 0.0, FAR).help("How far the disc's centre is from the drive's axis: less than the pin circle's radius over the pins"),
        above("thickness", "Disc and housing thickness (mm)", 8.0, 0.0, FAR),
        above("housing_wall", "Housing wall (mm)", 5.0, 0.0, FAR),
        above("journal", "Eccentric's journal (mm)", 15.0, 0.0, FAR).help("The disc turns on it: its diameter, or the outside of a ball bearing fitted over a smaller one"),
        int("output_pins", "Output pins", 6, 3, 24).help("Steel pins held in the output plate; each runs round a hole of the disc"),
        above("output_pin_diameter", "Output pin diameter (mm)", 5.0, 0.0, FAR).help("Each hole is the pin plus twice the eccentricity"),
    ];
    f.extend(bore_fields(&BORE, "Input bore (mm, 0 = none)").into_iter().enumerate().map(|(i, x)| if i == 0 { x.section("Input") } else { x }));
    f.extend(output_fields());
    f.extend(fit_fields(Some("Gap between disc and pins (mm)")));
    f.extend(place_fields(Some(None)));
    entry("cycloidal-reducer", "Cycloidal reducer", "Cyclo reducer", false, f)
}

pub fn build(host: &mut dyn Host, entry: &str, p: &Params) -> Result<Value, Failure> {
    match entry {
        "planetary-gearbox" => build_planetary(host, p),
        "gear-train" => build_train(host, p),
        _ => build_cycloidal(host, p),
    }
}

/// The room between parts that turn against each other along the axis.
fn axial_gap(fit: &Fit) -> f64 {
    fit.clearance.max(0.1) + 0.1
}

/// A plate with something on it, as the part being built: `plate` extruded `thickness` up from
/// the part's base makes the body, and `top` extruded `height` up from the plate joins it.
fn plate_with(run: &mut Run, name: &str, plate: &[Piece], thickness: f64, top: &[Piece], height: f64, top_name: &str) -> Result<String, Failure> {
    let sketch = run.sketch(&Sketch::of(format!("{name} plate profile"), Plane::Across(0.0), plate))?;
    let body = run.feature("solid.extrude", json!({"sketch": sketch, "distance": round(thickness), "operation": "new", "name": format!("{name} plate"), "body_name": name}))?;
    let sketch = run.sketch(&Sketch::of(format!("{name} {top_name} profile"), Plane::Across(thickness), top))?;
    run.feature("solid.extrude", json!({"sketch": sketch, "distance": round(height), "operation": "join", "targets": [body], "name": format!("{name} {top_name}")}))?;
    Ok(body)
}

fn build_planetary(host: &mut dyn Host, p: &Params) -> Result<Value, Failure> {
    let module = p.num("module");
    let fit = Fit::of(p, module);
    let set = Set::of(Planetary {
        sun_teeth: p.int("sun_teeth"),
        planet_teeth: p.int("planet_teeth"),
        planets: p.int("planets"),
        module,
        pressure_angle: p.num("pressure_angle"),
        backlash: fit.backlash,
        flank_points: 8,
        rim: rim_of(p, module),
        mods: Mods { root_fillet: 0.3, ..Mods::default() },
    })
    .map_err(refuse)?;
    let g = &set.p;
    let (stages, face, plate, gap) = (p.int("stages") as usize, p.num("thickness"), p.num("carrier"), axial_gap(&fit));
    let wheel = |stem: String, teeth: u32, bore: Bore| Wheel { stem, gear: g.spur(teeth), style: Style::Straight, right: true, thickness: face, crowning: 0.0, bore, hub: None };
    let tag = format!("z{}/{}/{} m{}", g.sun_teeth, g.planet_teeth, g.ring_teeth(), module);
    let sun = wheel(format!("Gearbox sun {tag}"), g.sun_teeth, Bore::of(p, &BORE, &fit));
    sun.check(&BORE).map_err(blame("teeth", "sun_teeth"))?;
    // A planet runs on its pin: the fit's clearance and a little more.
    const PIN: BoreKeys = BoreKeys { size: "planet_pin", shape: "planet_pin", flat: "planet_pin" };
    let pin = p.num("planet_pin");
    let planet = wheel(format!("Gearbox planet {tag}"), g.planet_teeth, Bore::round(pin, fit.clearance + 0.1));
    planet.check(&PIN).map_err(blame("teeth", "planet_teeth"))?;
    let ring = g.ring();
    ring.bore_outline(set.ring_turn).map_err(refuse)?;
    // A carrier turns inside the ring's teeth and holds the planets' pins.
    let orbit = g.carrier_radius();
    let most = ring.circles().tip - 0.5;
    let plate_radius = most.min(orbit + pin / 2.0 + 3.0);
    if plate_radius < orbit + pin / 2.0 + 1.2 {
        return Err(Failure::Input("planet_pin", format!("must be at most {:.3} mm: the carrier turns inside the ring's teeth and must reach round the pins", 2.0 * (most - 1.2 - orbit))));
    }
    let shaft = output_shaft(p);
    if shaft.reach() > plate_radius {
        return Err(Failure::Input("output_diameter", format!("must be at most {:.3} mm, the carrier's diameter", 2.0 * plate_radius)));
    }
    let length = p.num("output_length");
    let mut carrier_plate = vec![Piece::Circle { c: [0.0, 0.0], r: plate_radius }];
    carrier_plate.extend((0..g.planets as usize).map(|i| Piece::Circle { c: set.planet_centre(i), r: pin / 2.0 }));
    // The sun of the next stage stands on a carrier: through the gap, then a stage's face.
    let next_sun = g.spur(g.sun_teeth).outline(0.0).map_err(refuse)?;

    let ring_stem = format!("Gearbox ring {tag}");
    let (carrier_stem, output_stem) = (format!("Gearbox carrier {tag}"), format!("Gearbox output {tag}"));
    let mut stems = vec![ring_stem.clone(), sun.stem.clone(), planet.stem.clone(), output_stem.clone()];
    if stages > 1 {
        stems.push(carrier_stem.clone());
    }
    let mut run = Run::start(host, &stems, p.choice("plane"))?;
    // Stage k's gears start `rise` above the one before: a face, a gap, a carrier, a gap.
    let rise = face + gap + plate + gap;
    let height = stages as f64 * (face + gap + plate) + (stages - 1) as f64 * gap;
    run.progress(0.05, "ring");
    let ring_index = ring_part(&mut run, &ring_stem, &ring, height, set.ring_turn)?;
    let ring_body = run.body();
    run.progress(0.25, "sun");
    let sun_index = sun.build(&mut run, 0.0)?;
    let sun_body = run.body();
    run.progress(0.4, "planets");
    // One planet is drawn; the others, in every stage, are placements of the same part.
    let first_planet = planet.build(&mut run, 0.0)?;
    let planet_body = run.body();
    let mut planets: Vec<Vec<usize>> = Vec::new();
    for stage in 0..stages {
        let mut row = Vec::new();
        for i in 0..g.planets as usize {
            let centre = set.planet_centre(i);
            let place = Place::about_z(set.planet_turns[i]).then(&Place::shift([centre[0], centre[1], stage as f64 * rise]));
            if stage == 0 && i == 0 {
                run.place(first_planet, place);
                row.push(first_planet);
            } else {
                row.push(run.again(first_planet, place)?);
            }
        }
        planets.push(row);
    }
    // The carriers: the last carries the output shaft, and each one before it the next stage's
    // sun. The output is made first, so that it stays the same part whatever the stages.
    let mut bodies = vec![ring_body, sun_body, planet_body];
    run.progress(0.6, "output");
    let (output, name) = run.part(&output_stem)?;
    bodies.push(plate_with(&mut run, &name, &carrier_plate, plate, &shaft.outline([0.0, 0.0], 0.0), length, "shaft")?);
    run.place(output, Place::shift([0.0, 0.0, (stages - 1) as f64 * rise + face + gap]));
    let mut carriers = Vec::new();
    if stages > 1 {
        run.progress(0.8, "carriers");
        let (index, name) = run.part(&carrier_stem)?;
        bodies.push(plate_with(&mut run, &name, &carrier_plate, plate, &next_sun, gap + face, "sun")?);
        for stage in 0..stages - 1 {
            let place = Place::shift([0.0, 0.0, stage as f64 * rise + face + gap]);
            if stage == 0 {
                run.place(index, place);
                carriers.push(index);
            } else {
                carriers.push(run.again(index, place)?);
            }
        }
    }
    carriers.push(output);

    let (zs, zp, zr) = (f64::from(g.sun_teeth), f64::from(g.planet_teeth), f64::from(g.ring_teeth()));
    if p.flag("joints") {
        run.fixed(ring_index);
        run.turns(sun_index);
        for (stage, carrier) in carriers.iter().enumerate() {
            // A stage is driven by the sun before it: the input sun, or the one on the carrier below.
            let driver = if stage == 0 { sun_index } else { carriers[stage - 1] };
            run.turns(*carrier);
            // The carrier follows the sun the same way round, sun / (sun + ring) as far.
            run.geared(driver, *carrier, zs, zs + zr, true, false);
            for planet in &planets[stage] {
                // A planet turns on its carrier, backwards: sun x ring / (planet x (sun + ring)) as far.
                run.turns_on(*planet, *carrier);
                run.geared(driver, *planet, zs * zr, zp * (zs + zr), false, false);
            }
        }
    }
    let limit = 2.0 / g.pressure_angle.to_radians().sin().powi(2);
    let mut warnings: Vec<String> = [g.sun_teeth, g.planet_teeth]
        .iter()
        .filter(|&&t| f64::from(t) < limit)
        .map(|t| format!("{t} teeth is below the undercut limit ({limit:.1}): real cut gears would be undercut; these profiles are not"))
        .collect();
    warnings.dedup();
    let mut out = json!({
        "bodies": bodies,
        "sun_teeth": g.sun_teeth,
        "planet_teeth": g.planet_teeth,
        "ring_teeth": g.ring_teeth(),
        "planets": g.planets,
        "stages": stages,
        "module_mm": module,
        "ratio_per_stage": g.ratio(),
        "ratio": g.ratio().powi(stages as i32),
        "ratio_note": "the ring is the housing and stays still; the output shaft turns the same way as the input sun, ratio times slower",
        "housing_outer_diameter_mm": 2.0 * ring.outer_radius(),
        "housing_height_mm": round(height),
        "carrier_diameter_mm": round(2.0 * plate_radius),
        "planet_pin_circle_diameter_mm": 2.0 * orbit,
        "axial_gap_mm": round(gap),
        "assembly_note": format!("every part prints flat. Each planet turns on a {pin} mm pin or screw held in the holes of the carrier above it; the planets of every stage are placements of one part"),
        "warnings": warnings,
        "fit": fit.describe(),
    });
    if sun.bore.is_some() {
        out["bore"] = sun.bore.describe();
    }
    if fit.name == "print" {
        let land = |teeth: u32| g.spur(teeth).tooth().map_or(0.0, |t| 2.0 * t.tip.0 * t.tip.1);
        warn(&mut out, print_notes(module, land(g.sun_teeth).min(land(g.planet_teeth))));
    }
    run.finish(&mut out)?;
    Ok(out)
}

fn build_train(host: &mut dyn Host, p: &Params) -> Result<Value, Failure> {
    let module = p.num("module");
    let fit = Fit::of(p, module);
    let (zp, zg, stages) = (p.int("pinion_teeth"), p.int("gear_teeth"), p.int("stages") as usize);
    let (face, gap) = (p.num("thickness"), axial_gap(&fit));
    let gear = |teeth: u32| SpurGear { teeth, module, pressure_angle: p.num("pressure_angle"), helix_angle: 0.0, backlash: fit.backlash, flank_points: 8, mods: Mods { root_fillet: 0.3, ..Mods::default() } };
    let wheel = |stem: String, teeth: u32, bore: Bore| Wheel { stem, gear: gear(teeth), style: Style::Straight, right: true, thickness: face, crowning: 0.0, bore, hub: None };
    // The compound gears turn on the shafts; the input pinion and the output gear take a bore of
    // their own shape.
    const SHAFT: BoreKeys = BoreKeys { size: "shaft", shape: "shaft", flat: "shaft" };
    const OUTPUT: BoreKeys = BoreKeys { size: "output_bore", shape: "bore_shape", flat: "bore_flat" };
    let shaft = p.num("shaft");
    let running = Bore::round(shaft, fit.clearance + 0.1);
    let input = Bore::of(p, &BORE, &fit);
    let pinion = wheel(format!("Train pinion z{zp} m{module}"), zp, input);
    pinion.check(&BORE).map_err(blame("teeth", "pinion_teeth"))?;
    let given = p.num("output_bore");
    let output_bore = if given > 0.0 { Bore { size: given, flat: 0.0, ..input } } else { running };
    let output = wheel(format!("Train output gear z{zg} m{module}"), zg, output_bore);
    output.check(if given > 0.0 { &OUTPUT } else { &SHAFT }).map_err(blame("teeth", "gear_teeth"))?;
    // A compound gear: the gear below, the next stage's pinion on it through the gap.
    let compound = stages > 1;
    let cluster_stem = format!("Train compound gear z{zg}/{zp} m{module}");
    let mut big = gear(zg).outline(0.0).map_err(blame("teeth", "gear_teeth"))?;
    let mut small = gear(zp).outline(0.0).map_err(blame("teeth", "pinion_teeth"))?;
    if compound {
        running.check(&SHAFT, gear(zp).circles().root)?;
    }
    big.extend(running.outline([0.0, 0.0], 0.0));
    small.extend(running.outline([0.0, 0.0], 0.0));
    let centre = module * f64::from(zp + zg) / 2.0;
    let frame = p.flag("frame");
    let plate = if frame { p.num("plate") } else { 0.0 };
    let plate_stem = format!("Train plate z{zp}/{zg} m{module}");
    let mut stems = vec![pinion.stem.clone(), output.stem.clone()];
    if compound {
        stems.push(cluster_stem.clone());
    }
    if frame {
        stems.push(plate_stem.clone());
    }
    let mut run = Run::start(host, &stems, p.choice("plane"))?;
    // Element 0 is the input pinion on the first shaft, at the origin; each one after is on the
    // other shaft from the one that drives it. Its turn puts a tooth space on the driver's tooth.
    let level = face + gap;
    let (ratio_p, ratio_g) = (f64::from(zp), f64::from(zg));
    let mut turn = 0.0;
    let mut places = Vec::new();
    for j in 1..=stages {
        // The driver sits on the first shaft when j is odd, and this element then on the second.
        let (towards, x) = if j % 2 == 1 { (0.0, centre) } else { (PI, 0.0) };
        turn = towards + PI - PI / ratio_g - (turn - towards) * ratio_p / ratio_g;
        places.push(Place::about_z(turn).then(&Place::shift([x, 0.0, (j - 1) as f64 * level])));
    }
    run.progress(0.1, "pinion");
    let mut elements = vec![pinion.build(&mut run, 0.0)?];
    let mut bodies = vec![run.body()];
    // The output gear is made before the compound gears, so that it stays the same part whatever
    // the stages.
    run.progress(0.3, "output gear");
    let last = output.build(&mut run, 0.0)?;
    bodies.push(run.body());
    run.place(last, places[stages - 1]);
    if compound {
        run.progress(0.5, "compound gears");
        let (index, name) = run.part(&cluster_stem)?;
        let sketch = run.sketch(&Sketch::of(format!("{name} gear profile"), Plane::Across(0.0), &big))?;
        let body = run.feature("solid.extrude", json!({"sketch": sketch, "distance": round(face), "operation": "new", "name": format!("{name} gear"), "body_name": name}))?;
        let sketch = run.sketch(&Sketch::of(format!("{name} pinion profile"), Plane::Across(face), &small))?;
        run.feature("solid.extrude", json!({"sketch": sketch, "distance": round(gap + face), "operation": "join", "targets": [body], "name": format!("{name} pinion")}))?;
        bodies.push(body);
        run.place(index, places[0]);
        elements.push(index);
        for place in &places[1..stages - 1] {
            elements.push(run.again(index, *place)?);
        }
    }
    elements.push(last);
    let height = stages as f64 * face + (stages - 1) as f64 * gap;
    let mut plates = Vec::new();
    if frame {
        run.progress(0.85, "plates");
        // A rectangle round both shafts' gears, with the shafts' holes and a hole for a spacer or
        // screw at each corner, outside the gears.
        let reach = gear(zg).circles().tip + 4.0;
        let (x0, x1) = (-reach, centre + reach);
        let mut pieces = vec![polygon(&[[x0, -reach], [x1, -reach], [x1, reach], [x0, reach]])];
        pieces.extend([0.0, centre].map(|x| Piece::Circle { c: [x, 0.0], r: (shaft + fit.clearance) / 2.0 }));
        pieces.extend([[x0 + 4.0, -reach + 4.0], [x1 - 4.0, -reach + 4.0], [x1 - 4.0, reach - 4.0], [x0 + 4.0, reach - 4.0]].map(|c| Piece::Circle { c, r: 1.7 }));
        let (index, name) = run.part(&plate_stem)?;
        slab(&mut run, &name, &pieces, plate)?;
        bodies.push(run.body());
        run.place(index, Place::shift([0.0, 0.0, -gap - plate]));
        plates.push(index);
        plates.push(run.again(index, Place::shift([0.0, 0.0, height + gap]))?);
    }
    if p.flag("joints") {
        for plate in &plates {
            run.fixed(*plate);
        }
        for (j, element) in elements.iter().enumerate() {
            run.turns(*element);
            if j > 0 {
                run.geared(elements[j - 1], *element, ratio_p, ratio_g, false, false);
            }
        }
    }
    let ratio = (ratio_g / ratio_p).powi(stages as i32);
    let mut out = json!({
        "bodies": bodies,
        "pinion_teeth": zp,
        "gear_teeth": zg,
        "stages": stages,
        "module_mm": module,
        "ratio": ratio,
        "ratio_note": format!("the output gear turns {} the input pinion, ratio times slower", if stages % 2 == 1 { "against" } else { "the same way as" }),
        "centre_distance_mm": centre,
        "shafts_mm": [[0.0, 0.0], [centre, 0.0]],
        "stack_height_mm": round(height),
        "axial_gap_mm": round(gap),
        "assembly_note": format!("the compound gears turn freely on two {shaft} mm shafts, alternating between them; the input pinion is on the first shaft's axis and the output gear on the {} one's", if stages % 2 == 1 { "second" } else { "first" }),
        "pinion": pinion.describe(),
        "fit": fit.describe(),
    });
    if fit.name == "print" {
        warn(&mut out, print_notes(module, gear(zp).tooth().map_or(0.0, |t| 2.0 * t.tip.0 * t.tip.1)));
    }
    if frame {
        out["plates"] = json!({"thickness_mm": plate, "apart_mm": round(height + 2.0 * gap), "spacer_holes_mm": 3.4, "note": "the two plates are placements of one part; join them with four spacers of apart_mm"});
    }
    run.finish(&mut out)?;
    Ok(out)
}

fn build_cycloidal(host: &mut dyn Host, p: &Params) -> Result<Value, Failure> {
    let fit = Fit::of(p, 1.0);
    let d = CycloidalDrive { pins: p.int("pins"), pin_circle: p.num("pin_circle_diameter") / 2.0, pin_radius: p.num("pin_diameter") / 2.0, eccentricity: p.num("eccentricity"), lobe_points: 60 };
    d.validate().map_err(refuse)?;
    let e = d.eccentricity;
    // The disc is drawn against pins larger by the gap: it stands clear of the real pins by it.
    let clear = CycloidalDrive { pin_radius: d.pin_radius + fit.backlash, ..d.clone() };
    let lobes = clear.disc_outline().map_err(refuse)?;
    let housing = d.housing_outline(fit.backlash).map_err(refuse)?;
    let (thickness, wall, plate, gap) = (p.num("thickness"), p.num("housing_wall"), p.num("carrier"), axial_gap(&fit));
    let inner = lobes.iter().flat_map(|piece| piece.sample(0.1)).map(|q| q[0].hypot(q[1])).fold(f64::MAX, f64::min);
    // The disc runs on the eccentric's journal, and the journal holds the input bore, which is on
    // the drive's axis: off the journal's centre by the eccentricity.
    let journal = p.num("journal");
    let bore = Bore::of(p, &BORE, &fit);
    if bore.is_some() && bore.reach() + e + 1.2 > journal / 2.0 {
        return Err(Failure::Input("bore", format!("is too large for the journal: {:.3} mm from the axis is the most that leaves a wall where the journal is thinnest", journal / 2.0 - e - 1.2)));
    }
    bore.check(&BORE, journal)?;
    let running = Bore::round(journal, fit.clearance + 0.1);
    // The output pins' holes: the pin and twice the eccentricity, midway between the journal and
    // the lobes' valleys.
    let (count, out_pin) = (p.int("output_pins"), p.num("output_pin_diameter"));
    let hole = out_pin + 2.0 * e + fit.clearance;
    let circle = (running.reach() + inner) / 2.0;
    let fits = circle - hole / 2.0 > running.reach() + 1.0 && circle + hole / 2.0 < inner - 1.0 && 2.0 * circle * (PI / f64::from(count)).sin() > hole + 1.0;
    if !fits {
        let why = format!("{count} holes of {hole:.3} mm (output pin + 2 x eccentricity) do not fit between the journal and the lobes: use fewer or thinner pins, a smaller journal or a larger pin circle");
        return Err(Failure::Input("output_pins", why));
    }
    let centres: Vec<[f64; 2]> = (0..count).map(|k| polar(circle, 2.0 * PI * f64::from(k) / f64::from(count))).collect();
    let shaft = output_shaft(p);
    let plate_radius = circle + out_pin / 2.0 + 3.0;
    if shaft.reach() > plate_radius {
        return Err(Failure::Input("output_diameter", format!("must be at most {:.3} mm, the output plate's diameter", 2.0 * plate_radius)));
    }
    let tag = format!("{} pins", d.pins);
    let stems = [format!("Reducer housing {tag}"), format!("Reducer disc {tag}"), format!("Reducer eccentric {tag}"), format!("Reducer output {tag}")];
    let mut run = Run::start(host, &stems, p.choice("plane"))?;
    run.progress(0.1, "housing");
    let (housing_index, name) = run.part(&stems[0])?;
    let outer = d.wall_radius(fit.backlash) + wall;
    let mut pieces = vec![Piece::Circle { c: [0.0, 0.0], r: outer }];
    pieces.extend(housing);
    slab(&mut run, &name, &pieces, thickness)?;
    let mut bodies = vec![run.body()];
    run.progress(0.35, "disc");
    // The disc is drawn about its own centre, and sits with the eccentric pointing along +X.
    let (disc, name) = run.part(&stems[1])?;
    let mut pieces = lobes;
    pieces.extend(running.outline([0.0, 0.0], 0.0));
    pieces.extend(centres.iter().map(|c| Piece::Circle { c: *c, r: hole / 2.0 }));
    slab(&mut run, &name, &pieces, thickness)?;
    bodies.push(run.body());
    run.place(disc, Place::shift([e, 0.0, 0.0]));
    run.progress(0.6, "eccentric");
    // The eccentric: a round base under the disc, on the drive's axis, and on it the journal, off
    // the axis by the eccentricity, through the gap and the disc.
    let (eccentric, name) = run.part(&stems[2])?;
    let base_radius = journal / 2.0 + e + 2.0;
    let hole_outline = bore.outline([0.0, 0.0], 0.0);
    let mut base = vec![Piece::Circle { c: [0.0, 0.0], r: base_radius }];
    base.extend(hole_outline.iter().cloned());
    let mut pin = vec![Piece::Circle { c: [e, 0.0], r: journal / 2.0 }];
    pin.extend(hole_outline.iter().cloned());
    bodies.push(plate_with(&mut run, &name, &base, plate, &pin, gap + thickness, "journal")?);
    run.place(eccentric, Place::shift([0.0, 0.0, -gap - plate]));
    run.progress(0.8, "output");
    // The output: a plate over the disc with a hole for each pin, and the shaft on it.
    let (output, name) = run.part(&stems[3])?;
    let mut holes = vec![Piece::Circle { c: [0.0, 0.0], r: plate_radius }];
    holes.extend(centres.iter().map(|c| Piece::Circle { c: *c, r: out_pin / 2.0 }));
    bodies.push(plate_with(&mut run, &name, &holes, plate, &shaft.outline([0.0, 0.0], 0.0), p.num("output_length"), "shaft")?);
    run.place(output, Place::shift([0.0, 0.0, thickness + gap]));
    let n = f64::from(d.pins);
    if p.flag("joints") {
        run.fixed(housing_index);
        run.turns(eccentric);
        // The disc turns on the journal, backwards: pins / (pins - 1) of the eccentric's turn, which
        // leaves it 1 / (pins - 1) of a turn back in the housing. The output turns with the disc.
        run.turns_on(disc, eccentric);
        run.geared(eccentric, disc, n, n - 1.0, false, false);
        run.turns(output);
        run.geared(eccentric, output, 1.0, n - 1.0, false, false);
    }
    let mut out = json!({
        "bodies": bodies,
        "pins": d.pins,
        "lobes": d.pins - 1,
        "ratio": d.ratio(),
        "ratio_note": "one turn of the eccentric moves the disc back by one lobe: the output turns against the input, ratio times slower",
        "eccentricity_mm": e,
        "pin_circle_diameter_mm": 2.0 * d.pin_circle,
        "housing_outer_diameter_mm": 2.0 * outer,
        "journal_mm": journal,
        "disc_bore_mm": running.size + running.clearance,
        "output": {"pins": count, "pin_diameter_mm": out_pin, "hole_diameter_mm": round(hole), "circle_diameter_mm": round(2.0 * circle), "plate_diameter_mm": round(2.0 * plate_radius)},
        "thickness_mm": thickness,
        "axial_gap_mm": round(gap),
        "assembly_note": format!("every part prints flat. The disc runs on the eccentric's journal (a ball bearing between them lasts longer); {count} steel pins of {out_pin} mm, held in the output plate's holes, each run round a hole of the disc. One disc is not balanced: keep the speed low or add a counterweight"),
        "fit": fit.describe(),
    });
    if bore.is_some() {
        out["bore"] = bore.describe();
    }
    run.finish(&mut out)?;
    Ok(out)
}
