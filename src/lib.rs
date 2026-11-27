//! SolidCraft gear plugin: involute spur, helical, herringbone, straight bevel and hypoid gears,
//! worms and worm wheels, racks, internal and planetary gears, cycloidal gears and cycloidal
//! drives. Each entry computes a tooth profile and builds it with native sketches, extrudes,
//! sweeps, lofts and coils, so the result is an ordinary editable feature.

pub mod edit;
pub mod gear;

use gear::{BevelGear, Blank, CycloidalDrive, CycloidalGear, Hypoid, InternalGear, Mods, Piece, Planetary, Rack, SpurGear, Worm};
use serde_json::{json, Value};
use std::f64::consts::PI;

/// A failure reported back to the host, mirroring the WIT `plugin-error` cases we use.
#[derive(Debug)]
pub enum Failure {
    Input(&'static str, String),
    Command(String, String),
    Cancelled,
}

/// The host calls the plugin needs. Lets `build` run in native tests with a fake host.
pub trait Host {
    fn run(&mut self, command: &str, args: Value) -> Result<Value, Failure>;
    fn progress(&mut self, fraction: f32, message: &str);
    fn cancelled(&mut self) -> bool;
    /// Asks SolidCraft to open `entry`'s form filled with `params` once this run succeeds.
    fn open_form(&mut self, entry: &str, params: &Value) -> Result<(), Failure>;
}

fn num(params: &Value, key: &'static str, default: f64) -> Result<f64, Failure> {
    match params.get(key) {
        None | Some(Value::Null) => Ok(default),
        Some(v) => v.as_f64().filter(|x| x.is_finite()).ok_or_else(|| Failure::Input(key, "must be a number".into())),
    }
}

/// A whole number: a JSON integer, or a number with no fraction (`20.0`), as JSON Schema counts
/// integers.
fn int(params: &Value, key: &'static str, default: u32) -> Result<u32, Failure> {
    match params.get(key) {
        None | Some(Value::Null) => Ok(default),
        Some(v) => v
            .as_u64()
            .or_else(|| v.as_f64().filter(|x| x.fract() == 0.0 && *x >= 0.0 && *x <= f64::from(u32::MAX)).map(|x| x as u64))
            .and_then(|x| u32::try_from(x).ok())
            .ok_or_else(|| Failure::Input(key, "must be a whole number".into())),
    }
}

/// The plugin's entries.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Kind {
    Spur,
    Helical,
    Herringbone,
    Bevel,
    Worm,
    WormWheel,
    Rack,
    Hypoid,
    Internal,
    Planetary,
    Cycloidal,
    CycloidalDrive,
}

impl Kind {
    pub fn from_entry(entry: &str) -> Option<Kind> {
        match entry {
            "spur" => Some(Kind::Spur),
            "helical" => Some(Kind::Helical),
            "herringbone" => Some(Kind::Herringbone),
            "bevel" => Some(Kind::Bevel),
            "worm" => Some(Kind::Worm),
            "worm-wheel" => Some(Kind::WormWheel),
            "rack" => Some(Kind::Rack),
            "hypoid" => Some(Kind::Hypoid),
            "internal" => Some(Kind::Internal),
            "planetary" => Some(Kind::Planetary),
            "cycloidal" => Some(Kind::Cycloidal),
            "cycloidal-drive" => Some(Kind::CycloidalDrive),
            _ => None,
        }
    }
}

/// Where the point `d` mm along `plane`'s normal from the origin lies in the path sketch, and
/// which plane that sketch is on. Sketch axes: XY → (+X, +Y), XZ → (+X, -Z), YZ → (+Y, +Z).
fn path_plane(plane: &str) -> &'static str {
    match plane {
        "XY" => "XZ",
        _ => "XY",
    }
}

fn axis_point(plane: &str, d: f64) -> Value {
    let d = round(d);
    match plane {
        "XZ" => json!([0.0, d]), // normal +Y = XY sketch +y
        "YZ" => json!([d, 0.0]), // normal +X = XY sketch +x
        _ => json!([0.0, -d]),   // normal +Z = XZ sketch -y
    }
}

/// For a worm on `plane`: the plane through its axis that holds the thread's section, and the
/// axis the coil climbs (the plane's normal).
fn coil_frame(plane: &str) -> (&'static str, &'static str) {
    match plane {
        "XZ" => ("XY", "Y"),
        "YZ" => ("XY", "X"),
        _ => ("XZ", "Z"),
    }
}

/// A thread section corner at radius `r` and `z` mm along the axis, in the section plane's sketch,
/// on the side where the gear plane's sketch has its +x (where tooth 0 and thread 0 sit).
fn coil_point(plane: &str, r: f64, z: f64) -> [f64; 2] {
    match plane {
        "XZ" => [r, z], // XY sketch: +X is the XZ sketch's +x, +Y the axis
        "YZ" => [z, r], // XY sketch: +X is the axis, +Y the YZ sketch's +x
        _ => [r, -z],   // XZ sketch: +X, and world +Z is sketch -y
    }
}

/// The inputs every entry shares.
struct Common {
    plane: &'static str,
    bore: f64,
    backlash: f64,
    flank_points: u32,
}

fn common(params: &Value) -> Result<Common, Failure> {
    let plane = match params.get("plane").and_then(Value::as_str).unwrap_or("XY") {
        "XY" => "XY",
        "XZ" => "XZ",
        "YZ" => "YZ",
        _ => return Err(Failure::Input("plane", "must be XY, XZ or YZ".into())),
    };
    Ok(Common {
        plane,
        bore: num(params, "bore", 0.0)?,
        backlash: num(params, "backlash", 0.0)?,
        flank_points: asked_points(params, "flank_points", 2, 40)?,
    })
}

/// Points per flank (or lobe) as asked: 0 is Automatic, the default.
fn asked_points(params: &Value, key: &'static str, min: u32, max: u32) -> Result<u32, Failure> {
    match int(params, key, 0)? {
        n if n == 0 || (min..=max).contains(&n) => Ok(n),
        _ => Err(Failure::Input(key, format!("must be 0 (automatic) or {min} to {max}"))),
    }
}

/// The points per flank to draw: `asked`, or with Automatic (0) the fewest that keep each flank of
/// `outline` within 1% of the module of its true curve ([`gear::auto_points`]).
fn points(asked: u32, module: f64, teeth: u32, outline: impl Fn(u32) -> Result<Vec<[f64; 2]>, (&'static str, String)>) -> u32 {
    if asked != 0 {
        asked
    } else {
        gear::auto_points(module, teeth, 40, (3, 40), 8, outline)
    }
}

fn length(params: &Value, key: &'static str, default: f64) -> Result<f64, Failure> {
    let v = num(params, key, default)?;
    if v > 0.0 && v <= 10_000.0 {
        Ok(v)
    } else {
        Err(Failure::Input(key, "must be more than 0 and at most 10000 mm".into()))
    }
}

/// True for right hand.
fn hand(params: &Value) -> Result<bool, Failure> {
    match params.get("hand").and_then(Value::as_str).unwrap_or("right") {
        "right" => Ok(true),
        "left" => Ok(false),
        _ => Err(Failure::Input("hand", "must be right or left".into())),
    }
}

fn check_bore(bore: f64, root_radius: f64) -> Result<(), Failure> {
    let max = 2.0 * root_radius * 0.9;
    if bore < 0.0 || bore >= max {
        return Err(Failure::Input("bore", format!("must be 0 (none) or less than {max:.3} mm")));
    }
    Ok(())
}

fn profile_err((f, r): (&'static str, String)) -> Failure {
    Failure::Input(f, r)
}

/// The most segments an outline may have around a hole (a bore, or a ring's outer circle).
/// SolidCraft's extrude (0.49 to 0.51 at least) builds a ring of 5000 segments and fails on one
/// of 6000 with "SMLib's result is not a closed solid", after many seconds; an outline without a
/// hole of 6000 still builds. Refusing first, with the number to use, saves that wait.
const MAX_RING_SEGMENTS: usize = 5000;

/// Refuses a run whose largest outline around a hole is over [`MAX_RING_SEGMENTS`]. `rings(p)`
/// is that outline's segment count (0 when no outline has a hole) with `p` points per flank or
/// lobe, the input `field`, now `per` and at least `min`. The refusal names the most points that
/// fit, else `fewer` (teeth or pins).
fn ring_fits(field: &'static str, per: u32, min: u32, fewer: &str, rings: impl Fn(u32) -> usize) -> Result<(), Failure> {
    let segments = rings(per);
    if segments <= MAX_RING_SEGMENTS {
        return Ok(());
    }
    // More points never make fewer segments: find the most that fit by halving.
    let advice = if rings(min) > MAX_RING_SEGMENTS {
        format!("use {fewer}")
    } else {
        let (mut fits, mut over) = (min, per);
        while over - fits > 1 {
            let mid = (fits + over) / 2;
            if rings(mid) <= MAX_RING_SEGMENTS {
                fits = mid;
            } else {
                over = mid;
            }
        }
        format!("use {fits} or fewer, or {fewer}")
    };
    Err(Failure::Input(
        field,
        format!("makes an outline of {segments} segments around a hole, and SolidCraft's extrude fails on more than about {MAX_RING_SEGMENTS}: {advice}"),
    ))
}

/// Segment count of an outline, or more than any limit when it cannot be drawn.
fn segments<T>(outline: Result<Vec<T>, (&'static str, String)>) -> usize {
    outline.map_or(usize::MAX, |v| v.len())
}

/// The same input failure, reported against `field`.
fn as_field(field: &'static str) -> impl Fn(Failure) -> Failure {
    move |f| match f {
        Failure::Input(_, r) => Failure::Input(field, r),
        other => other,
    }
}

/// One run's commands, after every input has been checked.
///
/// Every name it gives (sketches, features, bodies) is one of the stems it was started with plus
/// a common suffix: `""`, else `" (2)"`, `" (3)"`… the first that no name in the design already
/// is or starts with (and a space). SolidCraft refuses a second feature of the same name, and a
/// body named as another gets a default name instead; a run reads the name a body really got
/// from the command's reply. When it finishes it asks for the sketches it drew to be hidden, as
/// Extrude hides its own. (SolidCraft 0.49 to 0.51 drop a plugin's sketch visibility when they
/// accept its run, keeping only bodies, placements, folders and joints, so a sweep's, loft's or
/// coil's sketches stay shown there for now.)
struct Run<'h> {
    host: &'h mut dyn Host,
    suffix: String,
    sketches: Vec<Value>,
}

impl<'h> Run<'h> {
    fn start(host: &'h mut dyn Host, stems: &[String]) -> Result<Self, Failure> {
        let design = host.run("document.inspect", json!({"measure": false, "timeline": "summary", "bodies": "names"}))?;
        let suffix = unique_suffix(&names_in(&design), stems);
        Ok(Run { host, suffix, sketches: Vec::new() })
    }

    /// `stem` with this run's suffix.
    fn name(&self, stem: &str) -> String {
        format!("{stem}{}", self.suffix)
    }

    fn progress(&mut self, fraction: f32, message: &str) {
        self.host.progress(fraction, message);
    }

    fn check_cancel(&mut self) -> Result<(), Failure> {
        if self.host.cancelled() {
            Err(Failure::Cancelled)
        } else {
            Ok(())
        }
    }

    /// A sketch named `name` on `plane`, `offset` mm along its normal, holding a closed polyline
    /// through `outline` (when it has points) and circles (centre, diameter; none for 0).
    /// Returns the sketch's reference for later commands.
    fn sketch(&mut self, plane: &str, offset: f64, name: &str, outline: &[[f64; 2]], circles: &[([f64; 2], f64)]) -> Result<Value, Failure> {
        let mut args = json!({"plane": plane, "name": name});
        if offset != 0.0 {
            args["offset"] = json!(round(offset));
        }
        let created = self.host.run("sketch.create", args)?;
        if !outline.is_empty() {
            let pts: Vec<Value> = outline.iter().map(|p| json!([round(p[0]), round(p[1])])).collect();
            self.host.run("sketch.line", json!({"points": pts, "closed": true}))?;
        }
        for (centre, diameter) in circles.iter().filter(|(_, d)| *d > 0.0) {
            self.host.run("sketch.circle.center", json!({"center": [round(centre[0]), round(centre[1])], "diameter": round(*diameter)}))?;
        }
        self.host.run("sketch.finish", json!({}))?;
        let sketch = reference(&created, name);
        self.sketches.push(sketch.clone());
        self.check_cancel()?;
        Ok(sketch)
    }

    /// A sketch named `name` on `plane`, `offset` mm along its normal, holding a closed outline
    /// drawn in pieces: polylines, and arcs about the origin. Pieces that meet share end points,
    /// which SolidCraft joins.
    fn outline(&mut self, plane: &str, offset: f64, name: &str, pieces: &[Piece]) -> Result<Value, Failure> {
        let mut args = json!({"plane": plane, "name": name});
        if offset != 0.0 {
            args["offset"] = json!(round(offset));
        }
        let created = self.host.run("sketch.create", args)?;
        let at = |p: &[f64; 2]| json!([round(p[0]), round(p[1])]);
        for piece in pieces {
            match piece {
                Piece::Line(pts) => self.host.run("sketch.line", json!({"points": pts.iter().map(at).collect::<Vec<_>>()}))?,
                Piece::Arc(a, b) => self.host.run("sketch.arc.center_point", json!({"center": [0.0, 0.0], "start": at(a), "end": at(b)}))?,
            };
        }
        self.host.run("sketch.finish", json!({}))?;
        let sketch = reference(&created, name);
        self.sketches.push(sketch.clone());
        self.check_cancel()?;
        Ok(sketch)
    }

    /// A sketch holding only the point [`APEX`] at its origin, on `plane` `offset` mm along its
    /// normal: a loft's apex.
    fn apex(&mut self, plane: &str, offset: f64, name: &str) -> Result<Value, Failure> {
        let created = self.host.run("sketch.create", json!({"plane": plane, "offset": round(offset), "name": name}))?;
        self.host.run("sketch.point", json!({"point": [0.0, 0.0], "id": APEX, "connect": false}))?;
        self.host.run("sketch.finish", json!({}))?;
        let sketch = reference(&created, name);
        self.sketches.push(sketch.clone());
        Ok(sketch)
    }

    /// A sketch of straight path segments along the gear's axis, each `(id, from, to)` in mm
    /// along the normal of the gear's plane.
    fn axis(&mut self, plane: &str, name: &str, segments: &[(&str, f64, f64)]) -> Result<Value, Failure> {
        let created = self.host.run("sketch.create", json!({"plane": path_plane(plane), "name": name}))?;
        for (id, a, b) in segments {
            self.host.run("sketch.line", json!({"points": [axis_point(plane, *a), axis_point(plane, *b)], "ids": [id]}))?;
        }
        self.host.run("sketch.finish", json!({}))?;
        let sketch = reference(&created, name);
        self.sketches.push(sketch.clone());
        Ok(sketch)
    }

    /// Runs a feature command. Returns the name of the body it made: the one its reply gives,
    /// else the one it asked for.
    fn feature(&mut self, command: &str, args: Value) -> Result<String, Failure> {
        let wanted = args.get("body_name").and_then(Value::as_str).map(str::to_owned);
        let reply = self.host.run(command, args)?;
        let made = reply.get("created_bodies").and_then(Value::as_array).and_then(|b| b.first()).and_then(Value::as_str);
        Ok(made.map(str::to_owned).or(wanted).unwrap_or_default())
    }

    /// Hides the sketches the run drew, and reports it done.
    fn finish(self) -> Result<(), Failure> {
        if !self.sketches.is_empty() {
            self.host.run("browser.visibility", json!({"visible": false, "items": self.sketches}))?;
        }
        self.host.progress(1.0, "done");
        Ok(())
    }
}

/// The sketch's feature id from `sketch.create`'s reply, or its name when the reply has none.
fn reference(created: &Value, name: &str) -> Value {
    created.get("sketch").filter(|id| id.is_u64()).cloned().unwrap_or_else(|| json!(name))
}

/// Every feature, sketch and body name in `document.inspect`'s reply, in lower case.
fn names_in(design: &Value) -> Vec<String> {
    let mut names = Vec::new();
    for key in ["timeline", "sketches", "bodies"] {
        for item in design.get(key).and_then(Value::as_array).into_iter().flatten() {
            if let Some(name) = item.as_str().or_else(|| item.get("name").and_then(Value::as_str)) {
                names.push(name.to_lowercase());
            }
        }
    }
    names
}

/// The first of `""`, `" (2)"`, `" (3)"`… for which no name in `taken` is a stem plus the suffix,
/// or starts with one and a space.
fn unique_suffix(taken: &[String], stems: &[String]) -> String {
    let clashes = |suffix: &str| {
        stems.iter().any(|stem| {
            let name = format!("{stem}{suffix}").to_lowercase();
            taken.iter().any(|t| t.strip_prefix(name.as_str()).is_some_and(|rest| rest.is_empty() || rest.starts_with(' ')))
        })
    };
    // A name taken clashes with `""` and with at most one numbered suffix per stem, so only
    // finitely many suffixes clash and the search ends.
    (1u64..).map(|n| if n == 1 { String::new() } else { format!(" ({n})") }).find(|s| !clashes(s)).unwrap_or_default()
}

/// A body extruded `thickness` along the plane's normal from a sketch of `outline` and
/// `circles`. The body and the extrude are `stem` with the run's suffix; the sketch is
/// `<name> profile`. Returns the body's name.
fn part(run: &mut Run, plane: &str, thickness: f64, stem: &str, outline: &[[f64; 2]], circles: &[([f64; 2], f64)]) -> Result<String, Failure> {
    let name = run.name(stem);
    let sketch = run.sketch(plane, 0.0, &format!("{name} profile"), outline, circles)?;
    run.feature("solid.extrude", json!({"sketch": sketch, "distance": thickness, "operation": "new", "name": name, "body_name": name}))
}

fn deg(x: f64) -> String {
    format!("{x:.6} deg")
}

/// Tooth modifications from the entry's inputs.
fn mods(params: &Value) -> Result<Mods, Failure> {
    Ok(Mods {
        shift: num(params, "profile_shift", 0.0)?,
        root_fillet: num(params, "root_fillet", 0.0)?,
        tip_relief: num(params, "tip_relief", 0.0)?,
        relief_length: num(params, "relief_length", 0.0)?,
    })
}

fn cylindrical_gear(params: &Value, c: &Common, helix_angle: f64) -> Result<SpurGear, Failure> {
    let mut g = SpurGear {
        teeth: int(params, "teeth", 20)?,
        module: num(params, "module", 2.0)?,
        pressure_angle: num(params, "pressure_angle", 20.0)?,
        helix_angle,
        backlash: c.backlash,
        flank_points: 8,
        mods: mods(params)?,
    };
    g.flank_points = points(c.flank_points, g.module, g.teeth, |n| SpurGear { flank_points: n, ..g.clone() }.profile());
    Ok(g)
}

fn helix(params: &Value) -> Result<f64, Failure> {
    let beta = num(params, "helix_angle", 20.0)?;
    if beta.is_finite() && beta > 0.0 && beta <= 45.0 {
        Ok(beta)
    } else {
        Err(Failure::Input("helix_angle", "must be more than 0 and at most 45 degrees".into()))
    }
}

/// Facts about a spur, helical or herringbone gear (or worm wheel) for the reply.
fn describe(g: &SpurGear) -> Value {
    let c = g.circles();
    let undercut = f64::from(g.teeth) < g.min_teeth_without_undercut();
    let mut out = json!({
        "teeth": g.teeth,
        "flank_points": g.flank_points,
        "module_mm": g.module,
        "pressure_angle_deg": g.pressure_angle,
        "pitch_diameter_mm": 2.0 * c.pitch,
        "tip_diameter_mm": 2.0 * c.tip,
        "root_diameter_mm": 2.0 * c.root,
        "base_diameter_mm": 2.0 * c.base,
        "centre_distance_note": "two meshing gears sit (z1 + z2) * transverse module / 2 apart",
        "warnings": if undercut {
            vec![format!(
                "{} teeth is below {:.1}: a real cut gear would be undercut; this profile is not. A profile shift of {:.3} avoids it",
                g.teeth,
                g.min_teeth_without_undercut(),
                g.shift_to_avoid_undercut()
            )]
        } else { vec![] },
    });
    if g.mods != Mods::default() {
        out["profile_shift"] = json!(g.mods.shift);
        out["root_fillet_mm"] = json!(g.mods.root_fillet * g.module);
        out["tip_relief_mm"] = json!(g.mods.tip_relief);
    }
    if g.mods.shift != 0.0 {
        out["centre_distance_note"] = json!(
            "with profile shift, a mate whose shift is the opposite (x2 = -x1) keeps the standard centre distance (z1 + z2) * transverse module / 2; otherwise the gears sit further apart: inv(aw) = inv(at) + 2 tan(an) (x1 + x2) / (z1 + z2), a = a0 cos(at) / cos(aw)"
        );
    }
    if g.helix_angle > 0.0 {
        out["helix_angle_deg"] = json!(g.helix_angle);
        out["transverse_module_mm"] = json!(g.transverse_module());
        out["transverse_pressure_angle_deg"] = json!(g.transverse_pressure_angle().to_degrees());
        out["lead_mm"] = json!(PI * 2.0 * c.pitch / g.helix_angle.to_radians().tan());
    }
    out
}

/// Sections in a crowned spur's loft (ends, mid-width and between).
const CROWN_SECTIONS: usize = 7;

/// Extra thinning of a crowned tooth (total, both flanks) at height `z` of face width `b`.
fn crown_thinning(c: f64, z: f64, b: f64) -> f64 {
    let t = 2.0 * z / b - 1.0;
    2.0 * c * t * t
}

fn hand_name(right: bool) -> &'static str {
    if right {
        "right"
    } else {
        "left"
    }
}

fn hand_tag(right: bool) -> &'static str {
    if right {
        "RH"
    } else {
        "LH"
    }
}

/// Build a gear. `params` is the entry's JSON input. Every input is checked before the first
/// command, so a refused input leaves the design as it was.
pub fn build(host: &mut dyn Host, kind: Kind, params: &Value) -> Result<Value, Failure> {
    let c = common(params)?;
    match kind {
        Kind::Spur | Kind::Helical | Kind::WormWheel => {
            let (g, right, extra) = if kind == Kind::WormWheel {
                let w = worm(params, &c)?;
                let right = hand(params)?;
                let mut g = w.wheel(int(params, "teeth", 30)?);
                g.flank_points = points(c.flank_points, g.module, g.teeth, |n| SpurGear { flank_points: n, ..g.clone() }.profile());
                let wc = w.circles();
                let centre = wc.pitch + g.circles().pitch;
                let ratio = f64::from(g.teeth) / f64::from(w.starts);
                (g, right, json!({
                    "worm_pitch_diameter_mm": 2.0 * wc.pitch,
                    "centre_distance_mm": centre,
                    "ratio": ratio,
                    "mating_note": "the worm's axis crosses this wheel's axis at 90 degrees, centre_distance_mm away; use the same module, starts, diameter factor, pressure angle and hand",
                    "approximation": "a helical wheel, not throated: line contact becomes point contact, fine for light loads and printing",
                }))
            } else if kind == Kind::Helical {
                let beta = helix(params)?;
                (cylindrical_gear(params, &c, beta)?, hand(params)?, json!({
                    "mating_note": "a mating gear on a parallel shaft needs the same helix angle and the opposite hand",
                }))
            } else {
                (cylindrical_gear(params, &c, 0.0)?, true, json!({}))
            };
            let thickness = length(params, "thickness", 10.0)?;
            let crowning = if kind == Kind::Spur { num(params, "crowning", 0.0)? } else { 0.0 };
            if !(crowning >= 0.0 && crowning <= 0.1 * g.module) {
                return Err(Failure::Input("crowning", format!("must be 0..={:.3} mm (0.1 × module)", 0.1 * g.module)));
            }
            // A crowned spur varies along the face: it is lofted through sections whose teeth are
            // thinned by 2·c·(2z/b − 1)², c at each face and nothing at mid-width. Every section is
            // drawn here, before any command, so one that fails is refused first.
            let heights: Vec<f64> = if crowning > 0.0 {
                (0..CROWN_SECTIONS).map(|k| thickness * k as f64 / (CROWN_SECTIONS - 1) as f64).collect()
            } else {
                vec![0.0]
            };
            let sections = heights
                .iter()
                .map(|&z| SpurGear { backlash: g.backlash + crown_thinning(crowning, z, thickness), ..g.clone() }.profile())
                .collect::<Result<Vec<_>, _>>()
                .map_err(profile_err)?;
            check_bore(c.bore, g.circles().root)?;
            let hole = c.bore > 0.0;
            ring_fits("flank_points", g.flank_points, 2, "fewer teeth", |p| if hole { segments(SpurGear { flank_points: p, ..g.clone() }.profile()) } else { 0 })?;
            let stem = match kind {
                Kind::Spur => format!("Spur gear z{} m{}", g.teeth, g.module),
                Kind::Helical => format!("Helical gear z{} m{} {}{}", g.teeth, g.module, hand_tag(right), g.helix_angle),
                _ => format!("Worm wheel z{} m{} {}", g.teeth, round(g.transverse_module()), hand_tag(right)),
            };
            let mut run = Run::start(host, std::slice::from_ref(&stem))?;
            let name = run.name(&stem);
            let bore = [([0.0, 0.0], c.bore)];
            let mut out = describe(&g);
            let body = if crowning > 0.0 {
                let mut refs = Vec::new();
                for (k, (z, pts)) in heights.iter().zip(&sections).enumerate() {
                    run.progress(0.1 + 0.6 * k as f32 / CROWN_SECTIONS as f32, "sketching crowned sections");
                    refs.push(json!({"sketch": run.sketch(c.plane, *z, &format!("{name} section {}", k + 1), pts, &bore)?}));
                }
                run.progress(0.8, "lofting");
                run.feature("solid.loft", json!({"sections": refs, "operation": "new", "name": name, "body_name": name}))?
            } else if kind == Kind::Spur {
                run.progress(0.1, "sketching profile");
                part(&mut run, c.plane, thickness, &stem, &sections[0], &bore)?
            } else {
                // Right hand: the teeth turn right-handed about the axis as they advance along it,
                // which is the sweep's positive twist (right hand about the direction of travel).
                let twist = g.twist(thickness).to_degrees() * if right { 1.0 } else { -1.0 };
                run.progress(0.1, "sketching profile");
                let profile = run.sketch(c.plane, 0.0, &format!("{name} profile"), &sections[0], &bore)?;
                let axis = run.axis(c.plane, &format!("{name} axis"), &[("axis", 0.0, thickness)])?;
                run.progress(0.5, "sweeping teeth");
                out["hand"] = json!(hand_name(right));
                out["twist_deg"] = json!(twist);
                let sweep = json!({"sketch": profile, "path_sketch": axis, "path": ["axis"], "twist": deg(twist), "operation": "new", "name": name, "body_name": name});
                run.feature("solid.sweep", sweep)?
            };
            run.finish()?;
            out["body"] = json!(body);
            out["profile_points"] = json!(sections[0].len());
            if crowning > 0.0 {
                out["crowning_mm"] = json!(crowning);
                out["crowning_note"] = json!("each flank is thinned by crowning_mm at both faces, parabolically to nothing at mid-width, lofted through 7 sections");
            }
            merge(&mut out, extra);
            Ok(out)
        }
        Kind::Herringbone => {
            let beta = helix(params)?;
            let g = cylindrical_gear(params, &c, beta)?;
            let right = hand(params)?;
            let thickness = length(params, "thickness", 20.0)?;
            let pts = g.profile().map_err(profile_err)?;
            check_bore(c.bore, g.circles().root)?;
            let hole = c.bore > 0.0;
            ring_fits("flank_points", g.flank_points, 2, "fewer teeth", |p| if hole { segments(SpurGear { flank_points: p, ..g.clone() }.profile()) } else { 0 })?;
            let half = thickness / 2.0;
            // Both halves start from the same profile at mid-width and sweep outwards. Equal
            // twists about their own directions of travel would make one helix; opposite twists
            // make the V. `hand` is the hand of the half on the +normal side.
            let twist = g.twist(half).to_degrees() * if right { 1.0 } else { -1.0 };
            let stem = format!("Herringbone gear z{} m{} {}deg {}", g.teeth, g.module, g.helix_angle, hand_tag(right));
            let mut run = Run::start(host, std::slice::from_ref(&stem))?;
            let name = run.name(&stem);
            let bore = [([0.0, 0.0], c.bore)];
            run.progress(0.1, "sketching profiles");
            let upper = run.sketch(c.plane, half, &format!("{name} upper profile"), &pts, &bore)?;
            let lower = run.sketch(c.plane, half, &format!("{name} lower profile"), &pts, &bore)?;
            let axis = run.axis(c.plane, &format!("{name} axis"), &[("up", half, thickness), ("down", half, 0.0)])?;
            run.progress(0.4, "sweeping upper half");
            let sweep = json!({"sketch": upper, "path_sketch": axis, "path": ["up"], "twist": deg(twist), "operation": "new", "name": format!("{name} upper half"), "body_name": name});
            let body = run.feature("solid.sweep", sweep)?;
            run.check_cancel()?;
            run.progress(0.7, "sweeping lower half");
            let sweep = json!({"sketch": lower, "path_sketch": axis, "path": ["down"], "twist": deg(-twist), "operation": "join", "targets": [body], "name": format!("{name} lower half")});
            run.feature("solid.sweep", sweep)?;
            run.finish()?;
            let mut out = describe(&g);
            merge(&mut out, json!({
                "body": body,
                "upper_hand": hand_name(right),
                "twist_each_half_deg": twist.abs(),
                "profile_points": pts.len(),
                "mating_note": "a mating herringbone gear needs the same helix angle and the opposite hand; herringbone gears need no thrust bearing because the halves cancel",
            }));
            Ok(out)
        }
        Kind::Bevel => {
            let mut b = BevelGear {
                teeth: int(params, "teeth", 20)?,
                mate_teeth: int(params, "mate_teeth", 20)?,
                module: num(params, "module", 2.0)?,
                pressure_angle: num(params, "pressure_angle", 20.0)?,
                backlash: c.backlash,
                flank_points: 8,
                face_width: num(params, "face_width", 0.0)?,
                back_thickness: num(params, "back_thickness", 0.0)?,
            };
            b.flank_points = cone_points(&c, &b);
            let (blank, pieces) = cone_parts(&c, &b, 0.0)?;
            let stem = format!("Bevel gear z{}:{} m{}", b.teeth, b.mate_teeth, b.module);
            let mut run = Run::start(host, std::slice::from_ref(&stem))?;
            let name = run.name(&stem);
            let body = cone_gear(&mut run, &c, &blank, &pieces, &name, 0.0)?;
            run.finish()?;
            Ok(json!({
                "body": body,
                "teeth": b.teeth,
                "mate_teeth": b.mate_teeth,
                "module_mm": b.module,
                "pressure_angle_deg": b.pressure_angle,
                "pitch_angle_deg": b.pitch_angle().to_degrees(),
                "pitch_diameter_mm": 2.0 * b.pitch_radius(),
                "outside_diameter_mm": 2.0 * blank.heel_tip[0],
                "cone_distance_mm": b.cone_distance(),
                "face_width_mm": b.face(),
                "back_thickness_mm": blank.back_thickness,
                "height_mm": blank.toe_tip[1].max(blank.heel_tip[1]),
                "apex_distance_mm": blank.apex_height,
                "profile_points": piece_points(&pieces),
                "mating_note": "make the mate with teeth and mate_teeth swapped; the two axes meet at 90 degrees at the cone apex, apex_distance_mm along each gear's axis from its back face, which lies on the sketch plane",
                "tooth_form": "spherical involute, 1 module addendum and 1.25 modules dedendum at the heel, tapering to the apex",
            }))
        }
        Kind::Rack => {
            let module = num(params, "module", 2.0)?;
            let r = Rack {
                teeth: int(params, "teeth", 20)?,
                module,
                pressure_angle: num(params, "pressure_angle", 20.0)?,
                backlash: c.backlash,
                back: num(params, "back", 2.5 * module)?,
            };
            let thickness = length(params, "thickness", 10.0)?;
            let pinion_teeth = int(params, "pinion_teeth", 16)?;
            let rack_pts = r.profile().map_err(profile_err)?;
            // The pinion is checked before any command runs too.
            let pinion = if pinion_teeth > 0 {
                let mut g = r.pinion_with(pinion_teeth, 8, mods(params)?);
                g.flank_points = points(c.flank_points, g.module, g.teeth, |n| SpurGear { flank_points: n, ..g.clone() }.profile());
                let (pts, centre) = r.pinion_in_mesh(&g, r.teeth / 2).map_err(|(field, why)| match field {
                    "teeth" => Failure::Input("pinion_teeth", format!("{why} (0 builds the rack alone)")),
                    _ => Failure::Input(field, why),
                })?;
                let bore = num(params, "pinion_bore", 0.0)?;
                check_bore(bore, g.circles().root).map_err(as_field("pinion_bore"))?;
                ring_fits("flank_points", g.flank_points, 2, "fewer pinion teeth", |p| if bore > 0.0 { segments(SpurGear { flank_points: p, ..g.clone() }.profile()) } else { 0 })?;
                Some((g, pts, centre, bore))
            } else {
                None
            };
            let rack_stem = format!("Rack m{} x{}", r.module, r.teeth);
            let pinion_stem = pinion.as_ref().map(|(g, ..)| format!("Pinion z{} m{}", g.teeth, g.module));
            let stems: Vec<String> = std::iter::once(rack_stem.clone()).chain(pinion_stem.clone()).collect();
            let mut run = Run::start(host, &stems)?;
            run.progress(0.1, "sketching rack");
            let body = part(&mut run, c.plane, thickness, &rack_stem, &rack_pts, &[])?;
            let mut out = json!({
                "body": body,
                "teeth": r.teeth,
                "module_mm": r.module,
                "pressure_angle_deg": r.pressure_angle,
                "circular_pitch_mm": r.pitch(),
                "length_mm": r.length(),
                "pitch_line": "sketch y = 0; tips at y = module, root at y = -1.25 module, back at y = -1.25 module - back",
                "rack_points": rack_pts.len(),
            });
            if let (Some((g, pts, centre, bore)), Some(stem)) = (pinion, pinion_stem) {
                run.progress(0.5, "sketching pinion");
                let pinion_body = part(&mut run, c.plane, thickness, &stem, &pts, &[(centre, bore)])?;
                let mut p = describe(&g);
                if let Some(o) = p.as_object_mut() {
                    o.remove("centre_distance_note");
                }
                p["body"] = json!(pinion_body);
                p["centre_in_sketch_mm"] = json!([centre[0], centre[1]]);
                p["rack_travel_per_turn_mm"] = json!(r.pitch() * f64::from(g.teeth));
                p["profile_points"] = json!(pts.len());
                out["pinion"] = p;
                out["mating_note"] = json!("the pinion's pitch circle touches the rack's pitch line; one pinion turn moves the rack rack_travel_per_turn_mm");
            }
            run.finish()?;
            Ok(out)
        }
        Kind::Hypoid => {
            let h = Hypoid {
                gear_teeth: int(params, "gear_teeth", 37)?,
                pinion_teeth: int(params, "pinion_teeth", 11)?,
                module: num(params, "module", 2.0)?,
                pressure_angle: num(params, "pressure_angle", 20.0)?,
                spiral_angle: num(params, "spiral_angle", 30.0)?,
                offset: num(params, "offset", 8.0)?,
                backlash: c.backlash,
                flank_points: 8,
                face_width: num(params, "face_width", 0.0)?,
                back_thickness: num(params, "back_thickness", 0.0)?,
            };
            let build_pinion = match params.get("member").and_then(Value::as_str).unwrap_or("gear") {
                "gear" => false,
                "pinion" => true,
                _ => return Err(Failure::Input("member", "must be gear or pinion".into())),
            };
            // `hand` is the pinion's; the gear takes the other hand.
            let pinion_right = match params.get("hand").and_then(Value::as_str).unwrap_or("left") {
                "right" => true,
                "left" => false,
                _ => return Err(Failure::Input("hand", "must be right or left".into())),
            };
            let (mut gear, mut pinion) = h.members().map_err(profile_err)?;
            for m in [&mut gear, &mut pinion] {
                m.bevel.flank_points = cone_points(&c, &m.bevel);
            }
            let (m, right) = if build_pinion { (&pinion, pinion_right) } else { (&gear, !pinion_right) };
            let hand = if right { 1.0 } else { -1.0 };
            let twist = m.twist.to_degrees() * hand;
            let (blank, pieces) = cone_parts(&c, &m.bevel, m.twist_rate() * hand)?;
            let stem = format!(
                "Hypoid {} z{}:{} m{} E{} {}",
                if build_pinion { "pinion" } else { "gear" },
                h.gear_teeth,
                h.pinion_teeth,
                h.module,
                h.offset,
                hand_tag(right)
            );
            let mut run = Run::start(host, std::slice::from_ref(&stem))?;
            let name = run.name(&stem);
            let body = cone_gear(&mut run, &c, &blank, &pieces, &name, m.twist_rate() * hand)?;
            run.finish()?;
            // The other member's blank is only checked when it is built, with its own inputs.
            let facts = |mm: &gear::HypoidMember| {
                let blank = mm.bevel.blank(0.0).ok();
                json!({
                    "teeth": mm.bevel.teeth,
                    "heel_module_mm": mm.bevel.module,
                    "spiral_angle_deg": mm.spiral.to_degrees(),
                    "pitch_angle_deg": mm.bevel.pitch_angle().to_degrees(),
                    "pitch_diameter_mm": 2.0 * mm.bevel.pitch_radius(),
                    "outside_diameter_mm": 2.0 * (mm.bevel.pitch_radius() + mm.bevel.module * mm.bevel.pitch_angle().cos()),
                    "cone_distance_mm": mm.bevel.cone_distance(),
                    "apex_distance_mm": blank.as_ref().map(|b| b.apex_height),
                    "back_thickness_mm": blank.as_ref().map(|b| b.back_thickness),
                })
            };
            Ok(json!({
                "body": body,
                "member": if build_pinion { "pinion" } else { "gear" },
                "hand": hand_name(right),
                "twist_deg": twist,
                "offset_mm": h.offset,
                "offset_angle_deg": h.offset_angle().to_degrees(),
                "face_width_mm": m.bevel.face(),
                "ratio": f64::from(h.gear_teeth) / f64::from(h.pinion_teeth),
                "gear": facts(&gear),
                "pinion": facts(&pinion),
                "profile_points": piece_points(&pieces),
                "mating_note": "run the entry again with the other member and the same inputs; the axes cross at 90 degrees, offset_mm apart, each apex about apex_distance_mm from its member's back face, which lies on the sketch plane",
                "approximation": "spiral bevel members sized by first-order hypoid rules (offset angle, pinion spiral angle, enlarged pinion); pitch cones are those of a bevel pair and the flanks are not machine-generated, so expect to tune backlash and placement",
            }))
        }
        Kind::Internal => {
            let module = num(params, "module", 2.0)?;
            let mut g = InternalGear {
                teeth: int(params, "teeth", 60)?,
                module,
                pressure_angle: num(params, "pressure_angle", 20.0)?,
                backlash: c.backlash,
                flank_points: 8,
                rim: num(params, "rim", 3.0 * module)?,
            };
            g.flank_points = points(c.flank_points, module, g.teeth, |n| InternalGear { flank_points: n, ..g.clone() }.profile(0.0));
            let thickness = length(params, "thickness", 10.0)?;
            let pinion_teeth = int(params, "pinion_teeth", 0)?;
            let pts = g.profile(0.0).map_err(profile_err)?;
            ring_fits("flank_points", g.flank_points, 2, "fewer teeth", |p| segments(InternalGear { flank_points: p, ..g.clone() }.profile(0.0)))?;
            let gc = g.circles();
            let stem = format!("Internal gear z{} m{}", g.teeth, g.module);
            let mut run = Run::start(host, std::slice::from_ref(&stem))?;
            run.progress(0.1, "sketching ring");
            // The outer circle and the toothed inner outline: the region between them is the ring.
            let body = part(&mut run, c.plane, thickness, &stem, &pts, &[([0.0, 0.0], 2.0 * g.outer_radius())])?;
            run.finish()?;
            let mut warnings = Vec::new();
            if pinion_teeth > 0 && g.teeth < pinion_teeth + g.min_difference() {
                warnings.push(format!(
                    "a {pinion_teeth}-tooth pinion is within {} teeth of this ring: expect tip interference",
                    g.min_difference()
                ));
            }
            if gc.tip < gc.base {
                warnings.push("the ring's tooth tips lie inside the base circle, so their last part is radial, not involute".to_string());
            }
            Ok(json!({
                "body": body,
                "teeth": g.teeth,
                "module_mm": g.module,
                "pressure_angle_deg": g.pressure_angle,
                "pitch_diameter_mm": 2.0 * gc.pitch,
                "inner_diameter_mm": 2.0 * gc.tip,
                "root_diameter_mm": 2.0 * gc.root,
                "outer_diameter_mm": 2.0 * g.outer_radius(),
                "profile_points": pts.len(),
                "mating_note": "a spur pinion with the same module and pressure angle meshes inside, its centre (ring teeth - pinion teeth) * module / 2 from the ring's centre",
                "warnings": warnings,
            }))
        }
        Kind::Planetary => {
            let module = num(params, "module", 2.0)?;
            let mut p = Planetary {
                sun_teeth: int(params, "sun_teeth", 12)?,
                planet_teeth: int(params, "planet_teeth", 18)?,
                planets: int(params, "planets", 3)?,
                module,
                pressure_angle: num(params, "pressure_angle", 20.0)?,
                backlash: c.backlash,
                flank_points: 8,
                rim: num(params, "rim", 3.0 * module)?,
                mods: Mods { shift: 0.0, ..mods(params)? },
            };
            // Automatic: enough points for the most curved of the sun, the planets and the ring.
            p.flank_points = if c.flank_points != 0 {
                c.flank_points
            } else {
                [p.sun_teeth, p.planet_teeth]
                    .into_iter()
                    .map(|z| points(0, module, z, |n| Planetary { flank_points: n, ..p.clone() }.spur(z).profile()))
                    .chain([points(0, module, p.ring_teeth(), |n| Planetary { flank_points: n, ..p.clone() }.ring().profile(0.0))])
                    .max()
                    .unwrap_or(8)
            };
            let thickness = length(params, "thickness", 10.0)?;
            let ((sun, _), planets, (ring, _)) = p.layout().map_err(profile_err)?;
            let sun_bore = num(params, "sun_bore", 0.0)?;
            check_bore(sun_bore, p.carrier_radius() - module * f64::from(p.planet_teeth) / 2.0 - 1.25 * module).map_err(as_field("sun_bore"))?;
            let planet_bore = num(params, "planet_bore", 0.0)?;
            check_bore(planet_bore, module * f64::from(p.planet_teeth) / 2.0 - 1.25 * module).map_err(as_field("planet_bore"))?;
            // The ring is always one; the sun and the planets when they have bores.
            ring_fits("flank_points", p.flank_points, 2, "fewer teeth", |q| {
                Planetary { flank_points: q, ..p.clone() }.layout().map_or(usize::MAX, |((s, _), pl, (r, _))| {
                    let planet = pl.first().map_or(0, |(v, _)| v.len());
                    r.len().max(if sun_bore > 0.0 { s.len() } else { 0 }).max(if planet_bore > 0.0 { planet } else { 0 })
                })
            })?;

            let z = p.ring_teeth();
            let tag = format!("z{}/{}/{} m{}", p.sun_teeth, p.planet_teeth, z, module);
            let sun_stem = format!("Sun {tag}");
            let planet_stems: Vec<String> = (1..=planets.len()).map(|i| format!("Planet {i} {tag}")).collect();
            let ring_stem = format!("Ring {tag}");
            let stems: Vec<String> = std::iter::once(sun_stem.clone()).chain(planet_stems.iter().cloned()).chain([ring_stem.clone()]).collect();
            let mut run = Run::start(host, &stems)?;
            run.progress(0.05, "sun");
            let mut bodies = vec![part(&mut run, c.plane, thickness, &sun_stem, &sun, &[([0.0, 0.0], sun_bore)])?];
            let mut centres = Vec::new();
            for (i, ((pts, centre), stem)) in planets.iter().zip(&planet_stems).enumerate() {
                run.progress(0.1 + 0.6 * i as f32 / planets.len() as f32, "planets");
                bodies.push(part(&mut run, c.plane, thickness, stem, pts, &[(*centre, planet_bore)])?);
                centres.push(json!([round(centre[0]), round(centre[1])]));
            }
            run.progress(0.8, "ring");
            bodies.push(part(&mut run, c.plane, thickness, &ring_stem, &ring, &[([0.0, 0.0], 2.0 * p.ring().outer_radius())])?);
            run.finish()?;
            let limit = 2.0 / p.pressure_angle.to_radians().sin().powi(2);
            let warnings: Vec<String> = [p.sun_teeth, p.planet_teeth]
                .iter()
                .filter(|&&t| f64::from(t) < limit)
                .map(|t| format!("{t} teeth is below the undercut limit ({limit:.1}): real cut gears would be undercut; these profiles are not"))
                .collect();
            Ok(json!({
                "bodies": bodies,
                "sun_teeth": p.sun_teeth,
                "planet_teeth": p.planet_teeth,
                "ring_teeth": z,
                "planets": p.planets,
                "module_mm": module,
                "carrier_radius_mm": p.carrier_radius(),
                "planet_centres_mm": centres,
                "ratio_ring_fixed": p.ratio(),
                "ratio_note": "ring held: sun to carrier is ratio_ring_fixed : 1; carrier held: sun to ring is ring/sun teeth, reversed; sun held: ring to carrier is 1 + sun/ring teeth",
                "ring_outer_diameter_mm": 2.0 * p.ring().outer_radius(),
                "warnings": warnings,
            }))
        }
        Kind::Cycloidal => {
            let mut g = CycloidalGear {
                teeth: int(params, "teeth", 60)?,
                mate_teeth: int(params, "mate_teeth", 10)?,
                module: num(params, "module", 1.0)?,
                backlash: c.backlash,
                flank_points: 12,
            };
            // Automatic: enough points for the more curved of the gear and its mate.
            g.flank_points = if c.flank_points != 0 {
                c.flank_points
            } else {
                points(0, g.module, g.teeth, |n| CycloidalGear { flank_points: n, ..g.clone() }.profile())
                    .max(points(0, g.module, g.mate_teeth, |n| CycloidalGear { flank_points: n, ..g.clone() }.mate().profile()))
            };
            let both = match params.get("build").and_then(Value::as_str).unwrap_or("both") {
                "both" => true,
                "gear" => false,
                _ => return Err(Failure::Input("build", "must be both or gear".into())),
            };
            let thickness = length(params, "thickness", 6.0)?;
            let ((gear_pts, _), (mate_pts, mate_centre)) = g.pair().map_err(profile_err)?;
            check_bore(c.bore, g.root_radius())?;
            let mate_bore = num(params, "mate_bore", 0.0)?;
            check_bore(mate_bore, g.mate().root_radius()).map_err(as_field("mate_bore"))?;
            ring_fits("flank_points", g.flank_points, 2, "fewer teeth", |q| {
                CycloidalGear { flank_points: q, ..g.clone() }.pair().map_or(usize::MAX, |((a, _), (b, _))| {
                    (if c.bore > 0.0 { a.len() } else { 0 }).max(if both && mate_bore > 0.0 { b.len() } else { 0 })
                })
            })?;
            let stem = format!("Cycloidal gear z{} m{}", g.teeth, g.module);
            let mate_stem = format!("Cycloidal gear z{} m{}", g.mate_teeth, g.module);
            let mate_stem = if mate_stem == stem { format!("{mate_stem} mate") } else { mate_stem };
            let stems = if both { vec![stem.clone(), mate_stem.clone()] } else { vec![stem.clone()] };
            let mut run = Run::start(host, &stems)?;
            run.progress(0.1, "gear");
            let mut bodies = vec![part(&mut run, c.plane, thickness, &stem, &gear_pts, &[([0.0, 0.0], c.bore)])?];
            if both {
                run.progress(0.5, "mate");
                bodies.push(part(&mut run, c.plane, thickness, &mate_stem, &mate_pts, &[(mate_centre, mate_bore)])?);
            }
            run.finish()?;
            Ok(json!({
                "bodies": bodies,
                "teeth": g.teeth,
                "mate_teeth": g.mate_teeth,
                "module_mm": g.module,
                "pitch_diameter_mm": 2.0 * g.pitch_radius(),
                "tip_diameter_mm": 2.0 * g.tip_radius(),
                "root_diameter_mm": 2.0 * g.root_radius(),
                "mate_pitch_diameter_mm": 2.0 * g.mate().pitch_radius(),
                "mate_tip_diameter_mm": 2.0 * g.mate().tip_radius(),
                "centre_distance_mm": mate_centre[0],
                "ratio": f64::from(g.teeth) / f64::from(g.mate_teeth),
                "profile_points": gear_pts.len(),
                "mating_note": "cycloidal teeth are drawn for one mate: they run correctly only with that tooth count and exactly at centre_distance_mm (the mate is placed there on +x)",
            }))
        }
        Kind::CycloidalDrive => {
            let mut d = CycloidalDrive {
                pins: int(params, "pins", 12)?,
                pin_circle: num(params, "pin_circle_diameter", 60.0)? / 2.0,
                pin_radius: num(params, "pin_diameter", 6.0)? / 2.0,
                eccentricity: num(params, "eccentricity", 1.5)?,
                lobe_points: 60,
            };
            // Automatic: the fewest points that keep each lobe within 1% of the eccentricity.
            d.lobe_points = match asked_points(params, "lobe_points", 8, 200)? {
                0 => gear::auto_points(d.eccentricity, d.pins.saturating_sub(1).max(1), 200, (8, 200), 60, |n| CycloidalDrive { lobe_points: n, ..d.clone() }.disc()),
                asked => asked,
            };
            let thickness = length(params, "thickness", 8.0)?;
            let wall = length(params, "housing_wall", 5.0)?;
            let disc = d.disc().map_err(profile_err)?;
            let bore = d.housing_bore().map_err(profile_err)?;
            let e = d.eccentricity;
            // The disc's smallest radius about its own centre bounds what can be cut from it; a
            // bore keeps a 2 mm wall to it.
            let inner = disc.iter().map(|p| p[0].hypot(p[1])).fold(f64::MAX, f64::min);
            let max_bore = 2.0 * inner - 4.0;
            let disc_bore = num(params, "disc_bore", 0.0)?;
            if !(disc_bore == 0.0 || (disc_bore > 0.0 && disc_bore < max_bore)) {
                let why = if max_bore > 0.0 {
                    format!("must be 0 (none) or less than {max_bore:.3} mm")
                } else {
                    "must be 0: this disc leaves no room for a bore".to_string()
                };
                return Err(Failure::Input("disc_bore", why));
            }
            let holes = int(params, "output_holes", 0)?;
            let out_pin = num(params, "output_pin_diameter", 5.0)?;
            // Default: the holes' circle lies midway between the bore and the lobes.
            let out_circle = num(params, "output_circle_diameter", disc_bore / 2.0 + inner)? / 2.0;
            let hole_d = out_pin + 2.0 * e;
            if holes > 0 {
                if holes > 24 {
                    return Err(Failure::Input("output_holes", "must be 0..=24".into()));
                }
                if !(out_pin > 0.0) {
                    return Err(Failure::Input("output_pin_diameter", "must be more than 0".into()));
                }
                let fits = out_circle - hole_d / 2.0 > disc_bore / 2.0 + 1.0
                    && out_circle + hole_d / 2.0 < inner - 1.0
                    && (holes == 1 || 2.0 * out_circle * (PI / f64::from(holes)).sin() > hole_d + 1.0);
                if !fits {
                    return Err(Failure::Input(
                        "output_holes",
                        format!("{holes} holes of {hole_d:.3} mm (output pin + 2 × eccentricity) do not fit on a {:.3} mm circle in this disc", 2.0 * out_circle),
                    ));
                }
            }
            // The housing is always a ring; the disc when it has a bore or holes.
            ring_fits("lobe_points", d.lobe_points, 8, "fewer pins", |q| {
                let d = CycloidalDrive { lobe_points: q, ..d.clone() };
                segments(d.housing_bore()).max(if disc_bore > 0.0 || holes > 0 { segments(d.disc()) } else { 0 })
            })?;
            let tag = format!("{} pins", d.pins);
            let disc_stem = format!("Cycloid disc {tag}");
            let housing_stem = format!("Pin housing {tag}");
            // The disc sits as it does with the eccentric pointing along +x; its bore and output
            // holes are about its own centre.
            let disc_pts: Vec<[f64; 2]> = disc.iter().map(|p| [p[0] + e, p[1]]).collect();
            let mut circles = vec![([e, 0.0], disc_bore)];
            circles.extend((0..holes).map(|k| {
                let a = 2.0 * PI * f64::from(k) / f64::from(holes);
                ([e + out_circle * a.cos(), out_circle * a.sin()], hole_d)
            }));
            let mut run = Run::start(host, &[disc_stem.clone(), housing_stem.clone()])?;
            run.progress(0.1, "disc");
            let disc_body = part(&mut run, c.plane, thickness, &disc_stem, &disc_pts, &circles)?;
            run.check_cancel()?;
            run.progress(0.6, "housing");
            let housing_body = part(&mut run, c.plane, thickness, &housing_stem, &bore, &[([0.0, 0.0], 2.0 * (d.pin_circle + wall))])?;
            run.finish()?;
            let output = if holes > 0 {
                json!({"holes": holes, "hole_diameter_mm": hole_d, "pin_diameter_mm": out_pin, "circle_diameter_mm": 2.0 * out_circle,
                       "note": "output pins sit on a carrier centred on the drive's axis, on this circle; each orbits inside its hole"})
            } else {
                Value::Null
            };
            Ok(json!({
                "bodies": [disc_body, housing_body],
                "pins": d.pins,
                "lobes": d.pins - 1,
                "ratio": d.ratio(),
                "ratio_note": "one input (eccentric) turn moves the disc back by one lobe: ratio : 1, disc turning opposite to the input",
                "eccentricity_mm": e,
                "disc_centre_mm": [e, 0.0],
                "disc_min_radius_mm": inner,
                "pin_circle_diameter_mm": 2.0 * d.pin_circle,
                "housing_outer_diameter_mm": 2.0 * (d.pin_circle + wall),
                "output": output,
                "profile_points": disc_pts.len(),
                "assembly_note": "the disc is placed as it sits with the eccentric pointing along +x; the input shaft is on the housing's axis",
            }))
        }
        Kind::Worm => {
            let w = worm(params, &c)?;
            let right = hand(params)?;
            let wc = w.circles();
            check_bore(c.bore, wc.root)?;
            let lead = w.lead();
            let len = length(params, "length", 6.0 * PI * w.module)?;
            if len / lead > 40.0 {
                return Err(Failure::Input("length", format!("must be at most 40 turns of the thread ({:.1} mm)", 40.0 * lead)));
            }
            // The thread is its axial section coiled one turn per lead around a core cylinder, the
            // exact ZA thread. Each start's section sits a lead below the worm (start k is k axial
            // pitches on), and each coil climbs two leads past its length; cutting to length
            // leaves the thread running out square at both ends.
            let sections = (0..w.starts)
                .map(|k| w.axial_section(f64::from(k) * PI * w.module - lead))
                .collect::<Result<Vec<_>, _>>()
                .map_err(profile_err)?;
            let stem = format!("Worm m{} x{} {}", w.module, w.starts, hand_tag(right));
            let mut run = Run::start(host, std::slice::from_ref(&stem))?;
            let name = run.name(&stem);
            let (section_plane, axis) = coil_frame(c.plane);
            run.progress(0.05, "core");
            let core = run.sketch(c.plane, 0.0, &format!("{name} core"), &[], &[([0.0, 0.0], 2.0 * wc.root), ([0.0, 0.0], c.bore)])?;
            let body = run.feature("solid.extrude", json!({"sketch": core, "distance": round(len), "operation": "new", "name": name, "body_name": name}))?;
            for (k, section) in sections.iter().enumerate() {
                run.check_cancel()?;
                run.progress(0.1 + 0.75 * k as f32 / sections.len() as f32, "winding the thread");
                let thread = if w.starts == 1 { format!("{name} thread") } else { format!("{name} thread {}", k + 1) };
                let pts: Vec<[f64; 2]> = section.iter().map(|&[r, z]| coil_point(c.plane, r, z)).collect();
                let sketch = run.sketch(section_plane, 0.0, &format!("{thread} section"), &pts, &[])?;
                let coil = json!({"sketch": sketch, "axis": axis, "pitch": round(lead), "height": round(len + 2.0 * lead),
                                  "clockwise": !right, "operation": "join", "targets": [body], "name": thread});
                run.feature("solid.coil", coil)?;
            }
            run.check_cancel()?;
            run.progress(0.9, "cutting to length");
            let ends = run.sketch(c.plane, 0.0, &format!("{name} length"), &[], &[([0.0, 0.0], 2.0 * (wc.tip + w.module))])?;
            let cut = json!({"sketch": ends, "distance": round(len), "operation": "intersect", "targets": [body], "name": format!("{name} cut to length")});
            run.feature("solid.extrude", cut)?;
            run.finish()?;
            Ok(json!({
                "body": body,
                "starts": w.starts,
                "hand": hand_name(right),
                "axial_module_mm": w.module,
                "axial_pitch_mm": PI * w.module,
                "lead_mm": lead,
                "lead_angle_deg": w.lead_angle().to_degrees(),
                "pitch_diameter_mm": 2.0 * wc.pitch,
                "tip_diameter_mm": 2.0 * wc.tip,
                "root_diameter_mm": 2.0 * wc.root,
                "length_mm": len,
                "turns": len / lead,
                "mating_note": "make the wheel with the worm-wheel entry using the same module, starts, diameter factor, pressure angle and hand",
            }))
        }
    }
}

/// Points per flank for a cone gear: as asked, or with Automatic the fewest that keep its flanks
/// within 1% of the module ([`BevelGear::auto_points`]).
fn cone_points(c: &Common, b: &BevelGear) -> u32 {
    if c.flank_points != 0 {
        c.flank_points
    } else {
        b.auto_points()
    }
}

/// A cone gear's blank, once the bore is known to fit it, and the section of its teeth below its
/// back face, in pieces. `rate` turns spiral teeth, radians per mm towards the apex.
fn cone_parts(c: &Common, b: &BevelGear, rate: f64) -> Result<(Blank, Vec<Piece>), Failure> {
    let blank = b.blank(c.bore).map_err(profile_err)?;
    check_bore(c.bore, blank.face_radius)?;
    let pieces = b.section_pieces(blank.apex_height - blank.sweep.0, rate).map_err(profile_err)?;
    Ok((blank, pieces))
}

/// The points the polylines of an outline in pieces go through.
fn piece_points(pieces: &[Piece]) -> usize {
    pieces.iter().map(|p| if let Piece::Line(pts) = p { pts.len() } else { 0 }).sum()
}

/// The id the apex point of a straight cone gear's loft has in its sketch.
const APEX: &str = "apex";

/// A cone gear: the section of its teeth below the back face carried to the apex, then cut to the
/// turned blank, which holds the bore. Straight teeth are lofted to the apex point, so that each
/// side is a plane through it: the cut to the blank's back and front cones is then one SolidCraft's
/// check accepts, where a sweep's or a two-section loft's sides of a nearly flat gear make it refuse
/// the result. Spiral teeth turn by `rate` radians per mm, so they are swept with a twist and a
/// scale. Returns the body.
fn cone_gear(run: &mut Run, c: &Common, blank: &Blank, section: &[Piece], name: &str, rate: f64) -> Result<String, Failure> {
    let (from, to) = blank.sweep;
    run.progress(0.1, "sketching the teeth");
    let large = run.outline(c.plane, from, &format!("{name} section"), section)?;
    let body = if rate == 0.0 {
        let apex = run.apex(c.plane, blank.apex_height, &format!("{name} apex"))?;
        run.progress(0.3, "lofting the teeth to the apex");
        run.feature("solid.loft", json!({"sections": [{"sketch": large}, {"sketch": apex, "point": APEX}], "operation": "new", "name": format!("{name} teeth"), "body_name": name}))?
    } else {
        let scale = (blank.apex_height - to) / (blank.apex_height - from);
        let axis = run.axis(c.plane, &format!("{name} axis"), &[("axis", from, to)])?;
        run.progress(0.3, "sweeping the teeth towards the apex");
        let sweep = json!({"sketch": large, "path_sketch": axis, "path": ["axis"], "scale": round(scale).to_string(), "twist": deg((rate * (to - from)).to_degrees()),
                           "operation": "new", "name": format!("{name} teeth"), "body_name": name});
        run.feature("solid.sweep", sweep)?
    };
    run.check_cancel()?;
    run.progress(0.6, "cutting to the blank");
    let (plane, axis_name) = coil_frame(c.plane);
    let corners: Vec<[f64; 2]> = blank.corners.iter().map(|p| coil_point(c.plane, p[0], p[1])).collect();
    let outline = run.sketch(plane, 0.0, &format!("{name} blank"), &corners, &[])?;
    run.feature("solid.revolve", json!({"sketch": outline, "axis": axis_name, "operation": "intersect", "targets": [body], "name": name}))?;
    Ok(body)
}

fn worm(params: &Value, c: &Common) -> Result<Worm, Failure> {
    let w = Worm {
        starts: int(params, "starts", 1)?,
        module: num(params, "module", 2.0)?,
        diameter_factor: num(params, "diameter_factor", 10.0)?,
        pressure_angle: num(params, "pressure_angle", 20.0)?,
        backlash: c.backlash,
        // The worm's thread section is exact; a wheel made from it chooses its own points.
        flank_points: 8,
    };
    w.validate().map_err(profile_err)?;
    Ok(w)
}

fn merge(out: &mut Value, extra: Value) {
    if let (Some(o), Value::Object(e)) = (out.as_object_mut(), extra) {
        o.extend(e);
    }
}

/// Micrometre precision keeps the JSON small.
fn round(x: f64) -> f64 {
    // `+ 0.0` turns -0.0 into 0.0.
    (x * 1e6).round() / 1e6 + 0.0
}

#[cfg(target_arch = "wasm32")]
mod component {
    wit_bindgen::generate!({ world: "command-plugin", path: "wit" });

    use super::{Failure, Host};
    use craft::plugin::types::{CommandFailure, FieldFailure, PluginError};
    use craft::plugin::{commands, control, forms, log};
    use serde_json::Value;

    /// Commands whose replies the plugin never reads. A drawing or editing command's reply can
    /// list thousands of ids: not worth parsing.
    const UNREAD: [&str; 11] = [
        "sketch.line",
        "sketch.circle.center",
        "sketch.finish",
        "browser.visibility",
        "sketch.replace",
        "timeline.redefine",
        "timeline.rename",
        "body.rename",
        "timeline.roll_to",
        "timeline.roll_to_end",
        "storage.patch",
    ];

    struct Wasm;
    impl Host for Wasm {
        fn run(&mut self, command: &str, args: Value) -> Result<Value, Failure> {
            match commands::run(command, &args.to_string()) {
                Ok(_) if UNREAD.contains(&command) => Ok(Value::Null),
                Ok(text) => Ok(serde_json::from_str(&text).unwrap_or(Value::Null)),
                Err(e) => Err(Failure::Command(command.to_string(), format!("{e:?}"))),
            }
        }
        fn progress(&mut self, fraction: f32, message: &str) {
            control::progress(fraction, message);
        }
        fn cancelled(&mut self) -> bool {
            control::cancelled()
        }
        fn open_form(&mut self, entry: &str, params: &Value) -> Result<(), Failure> {
            forms::open(entry, &params.to_string()).map_err(|e| Failure::Command("forms.open".into(), format!("{e:?}")))
        }
    }

    struct Plugin;
    impl exports::craft::plugin::entry::Guest for Plugin {
        fn execute(entry: String, params: String) -> Result<String, PluginError> {
            let params: Value = serde_json::from_str(&params).map_err(|e| {
                PluginError::InvalidInput(FieldFailure { field: "params".into(), reason: e.to_string() })
            })?;
            match super::edit::execute(&mut Wasm, &entry, &params) {
                Ok(v) => Ok(v.to_string()),
                Err(Failure::Input(field, reason)) => {
                    Err(PluginError::InvalidInput(FieldFailure { field: field.into(), reason }))
                }
                Err(Failure::Command(command, reason)) => {
                    log::log(log::Level::Error, &format!("{command} failed: {reason}"));
                    Err(PluginError::CommandFailed(CommandFailure { command, reason }))
                }
                Err(Failure::Cancelled) => Err(PluginError::Cancelled),
            }
        }
    }

    export!(Plugin);
}

#[cfg(test)]
mod tests;
