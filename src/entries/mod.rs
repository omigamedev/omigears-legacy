//! The plugin's commands: each entry's form, and how it builds what the form asks for.

pub mod cone;
pub mod cycloid;
pub mod cylindrical;
pub mod gearbox;
pub mod mech;
pub mod rack;
pub mod ring;
pub mod worm;

use crate::bore::{Bore, Hub};
use crate::model::Run;
use crate::outline::Piece;
use crate::schema::{choice, flag, int, num, opt, Entry, Field, Opt, Params, When};
use crate::sketch::{Plane, Sketch};
use crate::{Failure, Host};
use serde_json::{json, Value};

/// A geometry module's refusal: the input it blames, and why.
pub(crate) type Refusal = (&'static str, String);

pub(crate) fn refuse((field, why): Refusal) -> Failure {
    Failure::Input(field, why)
}

/// The same refusal, blamed on `to` when it blames `from`: a mate's tooth count is its own field.
pub(crate) fn blame(from: &'static str, to: &'static str) -> impl Fn(Refusal) -> Failure {
    move |(field, why)| Failure::Input(if field == from { to } else { field }, why)
}

/// Every entry, in the Gears menu's order.
pub fn all() -> Vec<Entry> {
    vec![
        cylindrical::spur(),
        cylindrical::helical(),
        cylindrical::herringbone(),
        ring::internal(),
        rack::rack(),
        cone::bevel(),
        cone::hypoid(),
        worm::worm(),
        cylindrical::worm_wheel(),
        cycloid::cycloidal(),
        ring::planetary(),
        gearbox::planetary_gearbox(),
        gearbox::gear_train(),
        cycloid::drive(),
        gearbox::cycloidal_reducer(),
        mech::pulley(),
        mech::sprocket(),
        mech::ratchet(),
        mech::geneva(),
    ]
}

pub fn find(name: &str) -> Option<Entry> {
    all().into_iter().find(|e| e.name == name)
}

/// Checks the inputs of `entry` against its form: their types, ranges and choices.
pub fn check(entry: &str, values: &Value) -> Result<(), Failure> {
    let declared = find(entry).ok_or_else(|| Failure::Input("entry", "unknown entry".into()))?;
    Params::check(&declared, values).map(|_| ())
}

/// Builds what `entry` makes from its inputs. Every input is checked before the first command, so
/// a refused input leaves the design as it was.
pub fn build(host: &mut dyn Host, entry: &str, values: &Value) -> Result<Value, Failure> {
    let declared = find(entry).ok_or_else(|| Failure::Input("entry", "unknown entry".into()))?;
    let p = Params::check(&declared, values)?;
    match entry {
        "spur" | "helical" | "herringbone" | "worm-wheel" => cylindrical::build(host, entry, &p),
        "internal" | "planetary" => ring::build(host, entry, &p),
        "rack" => rack::build(host, &p),
        "bevel" | "hypoid" => cone::build(host, entry, &p),
        "worm" => worm::build(host, &p),
        "cycloidal" | "cycloidal-drive" => cycloid::build(host, entry, &p),
        "pulley" | "sprocket" | "ratchet" | "geneva" => mech::build(host, entry, &p),
        "planetary-gearbox" | "gear-train" | "cycloidal-reducer" => gearbox::build(host, entry, &p),
        _ => Err(Failure::Input("entry", "unknown entry".into())),
    }
}

pub(crate) fn entry(name: &'static str, title: &'static str, ribbon: &'static str, job: bool, fields: Vec<Field>) -> Entry {
    Entry { name, title, ribbon, group: group_of(name), icon: icon_of(name), job, read: false, fields }
}

/// The ribbon button an entry is listed under: single gears and pairs under Gears; sets,
/// gearboxes and the mechanisms that go with gears under Gear drives.
fn group_of(name: &str) -> &'static str {
    match name {
        "planetary" | "cycloidal-drive" | "sprocket" | "ratchet" | "geneva" | "pulley" | "planetary-gearbox" | "gear-train" | "cycloidal-reducer" => "Gear drives",
        _ => "Gears",
    }
}

fn icon_of(name: &'static str) -> &'static str {
    match name {
        "spur" => "icons/spur.svg",
        "helical" => "icons/helical.svg",
        "herringbone" => "icons/herringbone.svg",
        "internal" => "icons/internal.svg",
        "planetary" => "icons/planetary.svg",
        "rack" => "icons/rack.svg",
        "bevel" => "icons/bevel.svg",
        "hypoid" => "icons/hypoid.svg",
        "worm" => "icons/worm.svg",
        "worm-wheel" => "icons/worm-wheel.svg",
        "cycloidal" => "icons/cycloidal.svg",
        "cycloidal-drive" => "icons/cycloidal-drive.svg",
        "sprocket" => "icons/sprocket.svg",
        "ratchet" => "icons/ratchet.svg",
        "geneva" => "icons/geneva.svg",
        "pulley" => "icons/pulley.svg",
        "planetary-gearbox" => "icons/planetary-gearbox.svg",
        "gear-train" => "icons/gear-train.svg",
        "cycloidal-reducer" => "icons/cycloidal-reducer.svg",
        "edit" => "icons/edit.svg",
        _ => "icons/gears.svg",
    }
}

/// Teeth, module and pressure angle: what every involute gear starts with.
pub(crate) fn tooth_fields(teeth: u32, normal: bool) -> Vec<Field> {
    vec![
        int("teeth", "Teeth", teeth, 6, 150),
        num("module", if normal { "Normal module (mm)" } else { "Module (mm)" }, 2.0, 0.1, 50.0).help("Tooth size: the pitch diameter is module x teeth. Gears mesh only with the same module"),
        num("pressure_angle", if normal { "Normal pressure angle (°)" } else { "Pressure angle (°)" }, 20.0, 10.0, 35.0),
    ]
}

pub(crate) fn hand_field(title: &'static str, default: &'static str) -> Field {
    let options = [Opt { value: "right", title: "Right hand", icon: Some("icons/hand-right.svg") }, Opt { value: "left", title: "Left hand", icon: Some("icons/hand-left.svg") }];
    choice("hand", title, default, &options)
}

/// The Tooth modifications section. `shift` leaves out profile shift for sets placed at standard
/// centre distances.
pub(crate) fn mods_fields(shift: bool, show: Option<When>) -> Vec<Field> {
    let mut fields = Vec::new();
    if shift {
        fields.push(num("profile_shift", "Profile shift x", 0.0, -0.6, 1.2).help("Moves the teeth out by x times the module: a positive shift thickens the root and avoids undercut on few teeth"));
    }
    fields.push(num("root_fillet", "Root fillet (× module)", 0.3, 0.0, 0.6).help("Rounds the foot of each tooth, which makes it stronger. One too large for the tooth space is drawn as large as fits"));
    fields.push(num("tip_relief", "Tip relief (mm)", 0.0, 0.0, 5.0).help("Taken off each flank at the tip, so teeth enter the mesh without a knock"));
    fields.push(num("relief_length", "Relief length (fraction of the addendum)", 0.5, 0.0, 1.0).when(When::NonZero("tip_relief")));
    let mut fields: Vec<Field> = fields
        .into_iter()
        .map(|f| match &show {
            Some(when) => f.when(when.clone()),
            None => f,
        })
        .collect();
    fields[0] = fields[0].clone().section("Tooth modifications");
    fields
}

/// The Placement section: the plane the part lies on, and for a set whether its parts are joined
/// so that they turn together (`joints` says when the set has more than one part).
pub(crate) fn place_fields(joints: Option<Option<When>>) -> Vec<Field> {
    let planes = [opt("XY", "XY (axis along Z)"), opt("XZ", "XZ (axis along Y)"), opt("YZ", "YZ (axis along X)")];
    let mut fields = vec![choice("plane", "Plane", "XY", &planes).help("The plane the part lies on. It is a component: move or join it afterwards as any other").section("Placement")];
    if let Some(when) = joints {
        let field = flag("joints", "Joints: the parts turn together", true).help("A revolute joint for each part and a gear coupling between them, so driving one turns the others");
        fields.push(match when {
            Some(when) => field.when(when),
            None => field,
        });
    }
    fields
}

/// What a common printer (a 0.4 mm nozzle, lines 0.45 mm wide) makes of teeth of this module
/// whose tips are `tip_land` mm wide: notes for the reply of a gear that is to be printed.
pub(crate) fn print_notes(module: f64, tip_land: f64) -> Vec<String> {
    let mut notes = Vec::new();
    if module < 1.0 {
        notes.push(format!("module {module} is small for a 0.4 mm nozzle: 1 or more prints cleanly, 1.5 to 2 best (or use a 0.25 mm nozzle)"));
    }
    if tip_land > 0.0 && tip_land < 0.45 {
        notes.push(format!("the teeth's tips are {tip_land:.2} mm wide, less than one printed line (0.45 mm), so they print rounded: use a larger module or more teeth"));
    }
    notes
}

/// Adds `notes` to a reply's `warnings`, once each.
pub(crate) fn warn(out: &mut Value, notes: Vec<String>) {
    let mut all: Vec<Value> = out.get("warnings").and_then(Value::as_array).cloned().unwrap_or_default();
    for note in notes {
        if !all.iter().any(|w| w.as_str() == Some(note.as_str())) {
            all.push(json!(note));
        }
    }
    if !all.is_empty() {
        out["warnings"] = json!(all);
    }
}

/// Micrometre precision keeps the commands short.
pub(crate) fn round(x: f64) -> f64 {
    // `+ 0.0` turns -0.0 into 0.0.
    (x * 1e6).round() / 1e6 + 0.0
}

pub(crate) fn deg(x: f64) -> String {
    format!("{x:.6} deg")
}

pub(crate) fn hand_name(right: bool) -> &'static str {
    if right {
        "right"
    } else {
        "left"
    }
}

pub(crate) fn hand_tag(right: bool) -> &'static str {
    if right {
        "RH"
    } else {
        "LH"
    }
}

/// The part being built gets its body: `pieces` (an outline and its holes) drawn on its base and
/// extruded `height` up. Returns the body.
pub(crate) fn slab(run: &mut Run, name: &str, pieces: &[Piece], height: f64) -> Result<String, Failure> {
    let sketch = run.sketch(&Sketch::of(format!("{name} profile"), Plane::Across(0.0), pieces))?;
    run.feature("solid.extrude", json!({"sketch": sketch, "distance": round(height), "operation": "new", "name": name, "body_name": name}))
}

/// A hub on the face at height `top` of the part being built, round its bore.
pub(crate) fn add_hub(run: &mut Run, name: &str, hub: Option<&Hub>, bore: &Bore, top: f64) -> Result<(), Failure> {
    let Some(hub) = hub else { return Ok(()) };
    let mut pieces = vec![Piece::Circle { c: [0.0, 0.0], r: hub.diameter / 2.0 }];
    pieces.extend(bore.outline([0.0, 0.0], 0.0));
    let sketch = run.sketch(&Sketch::of(format!("{name} hub profile"), Plane::Across(top), &pieces))?;
    let body = run.body();
    run.feature("solid.extrude", json!({"sketch": sketch, "distance": round(hub.height), "operation": "join", "targets": [body], "name": format!("{name} hub")}))?;
    Ok(())
}

pub(crate) fn merge(out: &mut Value, extra: Value) {
    if let (Some(o), Value::Object(e)) = (out.as_object_mut(), extra) {
        o.extend(e);
    }
}
