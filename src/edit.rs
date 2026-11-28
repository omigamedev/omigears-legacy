//! Gears that stay editable.
//!
//! Every run records what it made in the design's OmiGears data (`storage@0.1`): the entry, its
//! inputs, and its steps in order: the parts (components and where the run placed them), their
//! sketches and features, and the joints. **Edit gear** finds the record of a picked body, through
//! the feature that made the body, and reopens the entry's form filled with the recorded inputs
//! (`forms@0.1`), with the record's key in `op`. Applying the form runs the entry with `op`, and so
//! does a script that gives `op` with the inputs it changes: they are laid over the recorded ones.
//!
//! An edit runs the entry again through an [`Editor`], which turns what the run asks for into
//! changes of what the record has, part by part:
//!
//! - A part whose sketches and features are all still there, and are the same kinds in the same
//!   order as the new inputs make, changes in place. A sketch takes the contents of one drawn
//!   afresh (`sketch.replace`, keeping curve ids, so a sweep still finds its path) and moves to
//!   that one's plane (`sketch.redefine`); a feature is rebuilt with its new inputs
//!   (`timeline.redefine`). The timeline keeps its order, and later features keep what they refer
//!   to.
//! - A part that now takes other steps (crowning turned on, a bore of another kind) keeps its
//!   component, and its old steps are deleted and the new ones built. A later feature that
//!   referred to the old ones may need its references picked again: the reply lists those that
//!   fail (`failing`).
//! - A part the new inputs no longer make (a mate left out) is deleted with its component; one
//!   they add is made new.
//!
//! The parts stay where the user put the gear: the placement its first part has now, against the
//! one the run gave it, is applied to every part the edit places. Joints hold their parts still,
//! so they are deleted before the edit and made again by it, turned as far as they were. Names
//! follow the new inputs.
//!
//! Records are written only by an entry's run, so they follow undo and redo with the gear.

use crate::entries;
use crate::model::Place;
use crate::schema::{pick, Entry, Ty};
use crate::{Failure, Host};
use serde_json::{json, Map, Value};

/// The input that carries a record's key from the edit form to its run. It is not a gear input:
/// the entries' schemas allow other properties that are numbers in a string, and SolidCraft keeps
/// them from the form to Apply.
pub const OP: &str = "op";

/// The commands that make a feature.
const FEATURES: [&str; 5] = ["solid.extrude", "solid.sweep", "solid.loft", "solid.coil", "solid.revolve"];

/// The records' format: 2 has parts. A record without one is from OmiGears 0.50.2, which drew
/// every gear in the design itself.
const FORMAT: u64 = 2;

pub fn entry() -> Entry {
    Entry {
        name: "edit",
        title: "Edit gear",
        ribbon: "Edit gear",
        group: "Gears",
        icon: "icons/edit.svg",
        job: false,
        read: true,
        fields: vec![pick("gear", "Gear", &["body", "face"]).help("The gear to change: pick its body or one of its faces")],
    }
}

/// One thing a run made.
#[derive(Clone, Debug, PartialEq)]
enum Step {
    /// A part: its component, that component's first placement, and where the run put it (none:
    /// where it was made).
    Part { component: u64, occurrence: u64, at: Option<Vec<f64>> },
    /// Another placement of the part with component `of`.
    Copy { of: u64, occurrence: u64, at: Option<Vec<f64>> },
    Sketch(u64),
    /// A feature, and the body it made.
    Feature { id: u64, command: String, body: Option<String> },
    Joint(u64),
}

impl Step {
    /// The timeline id of a sketch or feature.
    fn timeline_id(&self) -> Option<u64> {
        match self {
            Step::Sketch(id) | Step::Feature { id, .. } => Some(*id),
            _ => None,
        }
    }

    fn to_json(&self) -> Value {
        let placed = |mut v: Value, at: &Option<Vec<f64>>| {
            if let Some(at) = at {
                v["at"] = json!(at);
            }
            v
        };
        match self {
            Step::Part { component, occurrence, at } => placed(json!({"part": component, "occurrence": occurrence}), at),
            Step::Copy { of, occurrence, at } => placed(json!({"copy": occurrence, "of": of}), at),
            Step::Sketch(id) => json!({"sketch": id}),
            Step::Feature { id, command, body } => {
                let mut v = json!({"feature": id, "command": command});
                if let Some(body) = body {
                    v["body"] = json!(body);
                }
                v
            }
            Step::Joint(id) => json!({"joint": id}),
        }
    }

    fn from_json(v: &Value) -> Option<Step> {
        let at = || v.get("at").and_then(Value::as_array).map(|a| a.iter().filter_map(Value::as_f64).collect::<Vec<_>>()).filter(|a| a.len() == 12);
        if let Some(component) = v.get("part").and_then(Value::as_u64) {
            return Some(Step::Part { component, occurrence: v.get("occurrence")?.as_u64()?, at: at() });
        }
        if let Some(occurrence) = v.get("copy").and_then(Value::as_u64) {
            return Some(Step::Copy { of: v.get("of")?.as_u64()?, occurrence, at: at() });
        }
        if let Some(id) = v.get("sketch").and_then(Value::as_u64) {
            return Some(Step::Sketch(id));
        }
        if let Some(id) = v.get("joint").and_then(Value::as_u64) {
            return Some(Step::Joint(id));
        }
        Some(Step::Feature { id: v.get("feature")?.as_u64()?, command: v.get("command")?.as_str()?.to_owned(), body: v.get("body").and_then(Value::as_str).map(str::to_owned) })
    }
}

/// A gear's record: the entry that made it, its inputs and its steps.
#[derive(Clone, Debug)]
struct Record {
    entry: String,
    params: Value,
    steps: Vec<Step>,
    /// The component the parts were made in (0: the design itself).
    home: u64,
    format: u64,
}

impl Record {
    fn to_json(&self) -> Value {
        let mut v = json!({"v": FORMAT, "entry": self.entry, "params": self.params, "steps": self.steps.iter().map(Step::to_json).collect::<Vec<_>>()});
        if self.home != 0 {
            v["home"] = json!(self.home);
        }
        v
    }

    fn from_json(v: &Value) -> Option<Record> {
        let steps = v.get("steps")?.as_array()?.iter().map(Step::from_json).collect::<Option<Vec<_>>>()?;
        Some(Record {
            entry: v.get("entry")?.as_str()?.to_owned(),
            params: v.get("params")?.clone(),
            steps,
            home: v.get("home").and_then(Value::as_u64).unwrap_or(0),
            format: v.get("v").and_then(Value::as_u64).unwrap_or(1),
        })
    }
}

/// The plugin's records in the open design: `{"records": {key: record}}`.
struct Data {
    records: Map<String, Value>,
    /// False when a newer version of the plugin saved the data: this one only reads it.
    writable: bool,
}

impl Data {
    fn load(host: &mut dyn Host) -> Result<Data, Failure> {
        let reply = host.run("storage.get", json!({}))?;
        let records = reply.pointer("/document/records").and_then(Value::as_object).cloned().unwrap_or_default();
        Ok(Data { records, writable: !reply.get("read_only").and_then(Value::as_bool).unwrap_or(false) })
    }

    fn get(&self, key: &str) -> Option<Record> {
        self.records.get(key).and_then(Record::from_json)
    }

    /// A key no record has: one more than the largest.
    fn new_key(&self) -> String {
        (self.records.keys().filter_map(|k| k.parse::<u64>().ok()).max().unwrap_or(0) + 1).to_string()
    }

    /// The record that made the sketch or feature `id`.
    fn holding(&self, id: u64) -> Option<(String, Record)> {
        self.records.iter().filter_map(|(k, v)| Record::from_json(v).map(|r| (k.clone(), r))).find(|(_, r)| r.steps.iter().any(|s| s.timeline_id() == Some(id)))
    }
}

/// Writes `record` under `key`. `storage.patch` merges objects, which would keep the inputs a
/// record no longer has: an existing record is cleared first.
fn save(host: &mut dyn Host, key: &str, record: &Record, replaces: bool) -> Result<(), Failure> {
    if replaces {
        host.run("storage.patch", json!({"patch": {"records": {key: null}}}))?;
    }
    host.run("storage.patch", json!({"patch": {"records": {key: record.to_json()}}}))?;
    Ok(())
}

/// Runs `entry`: Edit gear, or a gear entry, which makes a gear or, given `op`, edits the gear of
/// that record.
pub fn execute(host: &mut dyn Host, entry: &str, params: &Value) -> Result<Value, Failure> {
    if entry == "edit" {
        return open_edit_form(host, params);
    }
    let mut inputs = params.clone();
    let key = inputs.as_object_mut().and_then(|m| m.remove(OP)).and_then(|v| match v {
        Value::String(s) => Some(s),
        Value::Number(n) => Some(n.to_string()),
        _ => None,
    });
    let Some(key) = key else {
        // An input out of its range is refused before anything is asked of the design.
        entries::check(entry, &inputs)?;
        let data = Data::load(host)?;
        return if data.writable {
            create(host, &data.new_key(), entry, &inputs, false)
        } else {
            // A newer version's data: make the gear and leave the records alone.
            entries::build(host, entry, &inputs)
        };
    };
    let data = Data::load(host)?;
    if !data.writable {
        return Err(Failure::Input(OP, "this design's OmiGears data was saved by a newer OmiGears: update the plugin to edit its gears".into()));
    }
    let Some(record) = data.get(&key).filter(|r| r.entry == entry) else {
        return Err(Failure::Input(OP, format!("names no {entry} gear of this design (record {key}); leave it out to make a new gear")));
    };
    edit(host, &key, &record, &inputs)
}

/// Makes a gear and records it under `key`.
fn create(host: &mut dyn Host, key: &str, entry: &str, inputs: &Value, replaces: bool) -> Result<Value, Failure> {
    let mut recorder = Recorder { host: &mut *host, steps: Vec::new(), home: None };
    let mut out = entries::build(&mut recorder, entry, inputs)?;
    let (steps, home) = (recorder.steps, recorder.home.unwrap_or(0));
    if !steps.is_empty() {
        save(host, key, &Record { entry: entry.to_owned(), params: inputs.clone(), steps, home, format: FORMAT }, replaces)?;
        out["record"] = json!(key);
    }
    Ok(out)
}

/// What an older record's inputs meant, spelled out: before parts, backlash and bores were drawn
/// as given, roots were sharp, nothing was joined, and a mate was built only where asked.
fn as_recorded(record: &Record) -> Value {
    let mut params = record.params.clone();
    if record.format >= FORMAT {
        return params;
    }
    let Some(declared) = entries::find(&record.entry) else { return params };
    let Some(map) = params.as_object_mut() else { return params };
    let mut default = |key: &str, value: Value| {
        if declared.field(key).is_some() && !map.contains_key(key) {
            map.insert(key.to_owned(), value);
        }
    };
    default("fit", json!("custom"));
    default("backlash", json!(0.0));
    default("clearance", json!(0.0));
    default("root_fillet", json!(0.0));
    default("joints", json!(false));
    match record.entry.as_str() {
        "bevel" => default("mate", json!(false)),
        "cycloidal" => {
            let both = record.params.get("build").and_then(Value::as_str) != Some("gear");
            default("mate", json!(both));
        }
        "rack" => {
            if let Some(bore) = record.params.get("pinion_bore").cloned() {
                default("bore", bore);
            }
        }
        // The pinion's teeth were only checked against the ring, and none was built.
        "internal" => {
            map.insert("pinion_teeth".into(), json!(0));
        }
        _ => {}
    }
    params
}

/// The inputs an edit runs with: the recorded ones with `given` laid over them, less what the
/// entry no longer declares.
fn merged(record: &Record, given: &Value) -> Value {
    let mut params = as_recorded(record);
    if let (Some(map), Some(new)) = (params.as_object_mut(), given.as_object()) {
        for (k, v) in new {
            map.insert(k.clone(), v.clone());
        }
        if let Some(declared) = entries::find(&record.entry) {
            map.retain(|k, _| declared.field(k).is_some());
        }
    }
    params
}

/// A recorded part: its component and placements, and its sketches and features in order.
#[derive(Clone, Debug, Default)]
struct OldPart {
    component: u64,
    occurrence: u64,
    at: Option<Vec<f64>>,
    steps: Vec<Step>,
    copies: Vec<u64>,
}

/// What a run would make of one part: learnt without a design.
#[derive(Clone, Debug, Default, PartialEq)]
struct Plan {
    /// "sketch", or a feature's command.
    kinds: Vec<String>,
    copies: usize,
}

/// How a part of the new run is made.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Mode {
    /// Each step changes the one the record has.
    InPlace,
    /// The record's component is kept; its steps were deleted and are made anew.
    Rebuild,
    /// A new component.
    Fresh,
}

/// Changes the gear of `record` to `given`, laid over its recorded inputs.
fn edit(host: &mut dyn Host, key: &str, record: &Record, given: &Value) -> Result<Value, Failure> {
    let inputs = merged(record, given);
    // Every input is checked, and the new steps planned, before anything changes.
    let mut planner = Planner::default();
    entries::build(&mut planner, &record.entry, &inputs)?;
    let design = host.run("document.inspect", json!({"measure": false, "timeline": "summary", "bodies": true}))?;
    let mut components = host.run("component.list", json!({"compact": true}))?;
    let order = timeline_ids(&design);
    let alive = |s: &Step| s.timeline_id().is_some_and(|id| order.contains(&id));
    let there: Vec<u64> = components_in(&components).iter().map(|c| c.0).collect();

    // The record's steps, part by part. An older record has no parts: its steps are loose.
    let mut old: Vec<OldPart> = Vec::new();
    let mut loose: Vec<Step> = Vec::new();
    let mut joints = Vec::new();
    for step in &record.steps {
        match step {
            Step::Part { component, occurrence, at } => old.push(OldPart { component: *component, occurrence: *occurrence, at: at.clone(), ..OldPart::default() }),
            Step::Copy { of, occurrence, .. } => {
                if let Some(part) = old.iter_mut().find(|p| p.component == *of) {
                    part.copies.push(*occurrence);
                }
            }
            Step::Joint(id) => joints.push(*id),
            other => match old.last_mut() {
                Some(part) => part.steps.push(other.clone()),
                None => loose.push(other.clone()),
            },
        }
    }
    if !old.iter().any(|p| there.contains(&p.component)) && !loose.iter().any(&alive) {
        // The gear was deleted: the entry makes it anew under the same key.
        return create(host, key, &record.entry, &inputs, true);
    }

    // The gear's joints, with how far each was turned. One that follows another through a
    // coupling is turned by that one.
    let listed = host.run("joint.list", json!({"quiet": true}))?;
    let followers: Vec<u64> = listed.get("links").and_then(Value::as_array).into_iter().flatten().filter_map(|l| l.get("b").and_then(Value::as_u64)).collect();
    let mut turned: Vec<Option<f64>> = Vec::new();
    let mut doomed_joints = Vec::new();
    for id in &joints {
        let joint = listed.get("joints").and_then(Value::as_array).into_iter().flatten().find(|j| j.get("id").and_then(Value::as_u64) == Some(*id));
        let value = joint.and_then(|j| j.pointer("/values/0/value")).and_then(Value::as_f64).filter(|v| v.abs() > 1e-9 && !followers.contains(id));
        turned.push(value);
        if joint.is_some() {
            doomed_joints.push(*id);
        }
    }
    // The parts are read where they rest: a turned joint goes back to zero first.
    if turned.iter().any(Option::is_some) {
        for (id, _) in joints.iter().zip(&turned).filter(|(_, value)| value.is_some()) {
            host.run("joint.drive", json!({"joint": id, "value": 0}))?;
        }
        components = host.run("component.list", json!({"compact": true}))?;
    }
    // Joints hold their parts still: they go, and the run makes them again.
    for id in &doomed_joints {
        host.run("joint.delete", json!({"joint": id}))?;
    }

    // Where the user put the gear: the first part's placement now, against the one its run gave it.
    let user = old
        .iter()
        .find(|p| there.contains(&p.component))
        .and_then(|p| {
            let now = place_of(&placement(&components, p.occurrence)?);
            let given = p.at.as_deref().map_or(Place::HOME, place_of);
            Some(given.inverse().then(&now))
        })
        .unwrap_or(Place::HOME);

    // How each new part is made, and what goes first.
    let occurrences = occurrences_in(&components);
    let mut modes = Vec::new();
    let mut doomed_steps: Vec<u64> = loose.iter().filter(|s| alive(s)).filter_map(Step::timeline_id).collect();
    let mut doomed_components = Vec::new();
    for (i, plan) in planner.parts.iter().enumerate() {
        let mode = match old.get(i).filter(|p| there.contains(&p.component)) {
            None => Mode::Fresh,
            Some(part) => {
                let kinds: Vec<String> = part.steps.iter().map(kind_of).collect();
                if part.copies.len() != plan.copies || !part.copies.iter().all(|c| occurrences.contains(c)) {
                    // A placement cannot be taken away on its own: the part is made anew.
                    doomed_components.push(part.component);
                    Mode::Fresh
                } else if kinds == plan.kinds && part.steps.iter().all(&alive) {
                    Mode::InPlace
                } else {
                    doomed_steps.extend(part.steps.iter().filter(|s| alive(s)).filter_map(Step::timeline_id));
                    Mode::Rebuild
                }
            }
        };
        modes.push(mode);
    }
    doomed_components.extend(old.iter().skip(planner.parts.len()).filter(|p| there.contains(&p.component)).map(|p| p.component));
    let in_place = record.format >= FORMAT && modes.iter().all(|m| *m == Mode::InPlace) && doomed_components.is_empty() && doomed_steps.is_empty();

    // Each change rebuilds everything after it in the timeline, so the history marker first goes
    // back to just before the gear (when it is past it): then nothing rebuilds until the marker
    // returns, once, after the last change.
    let position = |id: u64| order.iter().position(|x| *x == id);
    let marker = marker_of(&design, &order);
    let first = record.steps.iter().filter_map(Step::timeline_id).filter_map(position).min().unwrap_or(order.len());
    let rolled = first < marker;
    if rolled {
        host.run("timeline.roll_to", json!({"position": first}))?;
    }
    let going: Vec<u64> = doomed_steps.iter().copied().chain(old.iter().filter(|p| doomed_components.contains(&p.component)).flat_map(|p| p.steps.iter().filter_map(Step::timeline_id))).collect();
    let deleted_before = going.iter().filter(|id| position(**id).is_some_and(|i| i < marker)).count();
    if !doomed_steps.is_empty() {
        host.run("timeline.delete", json!({"features": doomed_steps}))?;
    }
    for component in &doomed_components {
        host.run("component.delete", json!({"component": component}))?;
    }

    let active = components.get("active").and_then(Value::as_u64).unwrap_or(0);
    let bodies = bodies_in(&design);
    let mut editor = Editor {
        host: &mut *host,
        old: old.clone(),
        modes,
        user,
        home: if there.contains(&record.home) { record.home } else { 0 },
        active,
        activated: false,
        own_names: own_names(&design, &components, record, &old),
        paths: old.iter().map(|p| path_to(&components, p.occurrence)).collect(),
        part: None,
        cursor: 0,
        copy_cursors: vec![0; old.len()],
        wanted: Vec::new(),
        feature_bodies: bodies,
        later: Vec::new(),
        steps: Vec::new(),
        placed: Vec::new(),
        made: Vec::new(),
        added: 0,
    };
    let mut out = entries::build(&mut editor, &record.entry, &inputs)?;
    editor.place_the_rest()?;
    let (wanted, later, mut steps, added) = (std::mem::take(&mut editor.wanted), std::mem::take(&mut editor.later), std::mem::take(&mut editor.steps), editor.added);

    // The new joints turn as far as the old ones were.
    let new_joints: Vec<u64> = steps.iter().filter_map(|s| if let Step::Joint(id) = s { Some(*id) } else { None }).collect();
    for (id, value) in new_joints.iter().zip(&turned) {
        if let Some(value) = value {
            host.run("joint.drive", json!({"joint": id, "value": value}))?;
        }
    }

    // The marker goes back where it was, among the features there are now.
    if marker >= order.len() {
        if rolled || added > 0 {
            host.run("timeline.roll_to_end", json!({}))?;
        }
    } else if rolled || added > 0 || deleted_before > 0 {
        host.run("timeline.roll_to", json!({"position": marker - deleted_before + if rolled { added } else { 0 }}))?;
    }

    // What there is now: a step of the gear that fails undoes the edit; others are reported.
    let after = host.run("document.inspect", json!({"measure": false, "timeline": "summary", "bodies": true}))?;
    let own: Vec<u64> = steps.iter().filter_map(Step::timeline_id).collect();
    let mut failing = Vec::new();
    for feature in after.get("timeline").and_then(Value::as_array).into_iter().flatten() {
        let Some(error) = feature.get("error").filter(|e| !e.is_null()) else { continue };
        let name = feature.get("name").and_then(Value::as_str).unwrap_or_default();
        if feature.get("id").and_then(Value::as_u64).is_some_and(|id| own.contains(&id)) {
            return Err(Failure::Command(name.to_owned(), format!("failed with the new inputs: {}", error.as_str().map_or_else(|| error.to_string(), str::to_owned))));
        }
        failing.push(json!({"feature": name, "error": error}));
    }
    if !failing.is_empty() {
        out["failing"] = json!(failing);
    }

    // Names follow the new inputs, now that every body is there to rename.
    let listed = host.run("component.list", json!({"compact": true}))?;
    let renamed = rename(host, wanted, &after, &listed);
    for (command, args) in later {
        host.run(&command, args)?;
    }
    // The reply names the bodies as the run knew them; the record keeps them as they are now.
    rename_bodies(&mut out, &renamed);
    let now = bodies_in(&after);
    for step in steps.iter_mut() {
        if let Step::Feature { id, body, .. } = step {
            if let Some((name, _)) = now.iter().find(|(_, feature)| feature == id) {
                *body = Some(renamed.iter().find(|(from, _)| from == name).map_or(name, |(_, to)| to).clone());
            }
        }
    }
    save(host, key, &Record { entry: record.entry.clone(), params: inputs, steps, home: record.home, format: FORMAT }, true)?;
    out["record"] = json!(key);
    out["edited"] = json!(if in_place { "in place" } else { "rebuilt" });
    Ok(out)
}

fn kind_of(step: &Step) -> String {
    match step {
        Step::Feature { command, .. } => command.clone(),
        _ => "sketch".to_owned(),
    }
}

/// The ids of the timeline in `document.inspect`'s reply, in order.
fn timeline_ids(design: &Value) -> Vec<u64> {
    design.get("timeline").and_then(Value::as_array).into_iter().flatten().filter_map(|f| f.get("id").and_then(Value::as_u64)).collect()
}

/// Timeline names by id.
fn names_in(design: &Value) -> Vec<(u64, String)> {
    design.get("timeline").and_then(Value::as_array).into_iter().flatten().filter_map(|f| Some((f.get("id")?.as_u64()?, f.get("name")?.as_str()?.to_owned()))).collect()
}

/// Bodies by name, with the feature that made each.
fn bodies_in(design: &Value) -> Vec<(String, u64)> {
    design.get("bodies").and_then(Value::as_array).into_iter().flatten().filter_map(|b| Some((b.get("name")?.as_str()?.to_owned(), b.get("feature")?.as_u64()?))).collect()
}

/// Components by id, with their names (the design itself, 0, left out).
fn components_in(list: &Value) -> Vec<(u64, String)> {
    list.get("components").and_then(Value::as_array).into_iter().flatten().filter_map(|c| Some((c.get("id")?.as_u64()?, c.get("name")?.as_str()?.to_owned()))).filter(|c| c.0 != 0).collect()
}

fn occurrences_in(list: &Value) -> Vec<u64> {
    list.get("components").and_then(Value::as_array).into_iter().flatten().flat_map(|c| c.get("occurrences").and_then(Value::as_array).into_iter().flatten()).filter_map(|o| o.get("id").and_then(Value::as_u64)).collect()
}

/// The placement of `occurrence` in its parent, from `component.list`'s reply, as a row-major
/// 3 x 4 matrix. The reply's `transform` has the images of X, Y and Z and then the origin's as
/// its rows, and leaves out a placement that is where it was made. `None` when the placement is
/// gone.
fn placement(list: &Value, occurrence: u64) -> Option<Vec<f64>> {
    let found = list.get("components").and_then(Value::as_array)?.iter().flat_map(|c| c.get("occurrences").and_then(Value::as_array).into_iter().flatten()).find(|o| o.get("id").and_then(Value::as_u64) == Some(occurrence))?;
    let Some(rows) = found.get("transform").and_then(Value::as_array) else { return Some(Place::HOME.matrix()) };
    let at = |r: usize, c: usize| rows.get(r).and_then(|row| row.get(c)).and_then(Value::as_f64).unwrap_or(0.0);
    Some((0..3).flat_map(|i| [at(0, i), at(1, i), at(2, i), at(3, i)]).collect())
}

/// The placement `occurrence` as its path from the design: the occurrences that hold it,
/// outermost first, each component by its first placement.
fn path_to(list: &Value, occurrence: u64) -> Vec<u64> {
    let components: Vec<&Value> = list.get("components").and_then(Value::as_array).into_iter().flatten().collect();
    let placements = |c: &&Value| c.get("occurrences").and_then(Value::as_array).into_iter().flatten().cloned().collect::<Vec<_>>();
    let mut path = vec![occurrence];
    for _ in 0..64 {
        let inner = path[0];
        let holder = components.iter().flat_map(placements).find(|o| o.get("id").and_then(Value::as_u64) == Some(inner)).and_then(|o| o.get("parent").and_then(Value::as_u64)).unwrap_or(0);
        let outer = components.iter().find(|c| holder != 0 && c.get("id").and_then(Value::as_u64) == Some(holder)).and_then(|c| c.pointer("/occurrences/0/id")).and_then(Value::as_u64);
        match outer {
            Some(outer) => path.insert(0, outer),
            None => break,
        }
    }
    path
}

/// A row-major 3 x 4 matrix as a placement.
fn place_of(m: &[f64]) -> Place {
    let column = |c: usize| [m[c], m[4 + c], m[8 + c]];
    Place { x: column(0), y: column(1), z: column(2), at: column(3) }
}

/// Where `document.inspect` puts the history marker: the number of features before it.
fn marker_of(design: &Value, order: &[u64]) -> usize {
    design.get("marker").and_then(Value::as_u64).map_or(order.len(), |m| (m as usize).min(order.len()))
}

/// The gear's own names, in lower case: its sketches, features, bodies and components, as they are
/// now. The run picks its names as if they were free.
fn own_names(design: &Value, components: &Value, record: &Record, old: &[OldPart]) -> Vec<String> {
    let ids: Vec<u64> = record.steps.iter().filter_map(Step::timeline_id).collect();
    let mut own: Vec<String> = names_in(design).into_iter().filter(|(id, _)| ids.contains(id)).map(|(_, n)| n.to_lowercase()).collect();
    own.extend(bodies_in(design).into_iter().filter(|(_, f)| ids.contains(f)).map(|(n, _)| n.to_lowercase()));
    own.extend(record.steps.iter().filter_map(|s| if let Step::Feature { body: Some(body), .. } = s { Some(body.to_lowercase()) } else { None }));
    own.extend(components_in(components).into_iter().filter(|(id, _)| old.iter().any(|p| p.component == *id)).map(|(_, n)| n.to_lowercase()));
    own
}

/// A name an edit wants for one of the gear's things.
enum Wanted {
    Timeline(u64, String),
    Component(u64, String),
    /// The body the feature made.
    Body(u64, String),
}

/// Gives the gear's sketches, features, components and bodies the names the edit wants, from the
/// names there are now. Returns the bodies renamed: (from, to). A name SolidCraft will not give
/// stays as it is: the gear is right either way.
fn rename(host: &mut dyn Host, wanted: Vec<Wanted>, design: &Value, components: &Value) -> Vec<(String, String)> {
    let timeline = names_in(design);
    let parts = components_in(components);
    let bodies = bodies_in(design);
    let (mut features, mut comps, mut solids) = (Vec::new(), Vec::new(), Vec::new());
    for w in wanted {
        match w {
            Wanted::Timeline(id, to) => features.extend(timeline.iter().find(|(i, _)| *i == id).map(|(_, now)| (id, now.clone(), to))),
            Wanted::Component(id, to) => comps.extend(parts.iter().find(|(i, _)| *i == id).map(|(_, now)| (id, now.clone(), to))),
            Wanted::Body(feature, to) => solids.extend(bodies.iter().find(|(_, f)| *f == feature).map(|(now, _)| (feature, now.clone(), to))),
        }
    }
    settle(features, timeline.iter().map(|(_, n)| n.clone()).collect(), &mut |id, _, to| host.run("timeline.rename", json!({"feature": id, "name": to})).is_ok());
    settle(comps, parts.iter().map(|(_, n)| n.clone()).collect(), &mut |id, _, to| host.run("component.rename", json!({"component": id, "name": to})).is_ok());
    settle(solids, bodies.iter().map(|(n, _)| n.clone()).collect(), &mut |_, now, to| host.run("body.rename", json!({"body": now, "name": to})).is_ok())
}

/// Gives each of `items` (its key, its name now, the name wanted) its wanted name with `rename`.
/// `taken` holds every name of the kind. A name another item still has waits for that one; names
/// that wait on each other go through a temporary one; a name something else has is left. Returns
/// (name before, name after) for those renamed.
fn settle(items: Vec<(u64, String, String)>, mut taken: Vec<String>, rename: &mut dyn FnMut(u64, &str, &str) -> bool) -> Vec<(String, String)> {
    struct Item {
        key: u64,
        first: String,
        now: String,
        to: String,
    }
    let mut waiting: Vec<Item> = items.into_iter().filter(|(_, now, to)| now != to).map(|(key, now, to)| Item { key, first: now.clone(), now, to }).collect();
    let mut done = Vec::new();
    let mut aside = 0;
    let finish = |item: Item, done: &mut Vec<(String, String)>| {
        if item.now != item.first {
            done.push((item.first, item.now));
        }
    };
    while !waiting.is_empty() {
        let has = |name: &str, taken: &[String]| taken.iter().any(|n| n.eq_ignore_ascii_case(name));
        if let Some(i) = waiting.iter().position(|it| !has(&it.to, &taken) || it.to.eq_ignore_ascii_case(&it.now)) {
            let mut item = waiting.remove(i);
            if rename(item.key, &item.now, &item.to) {
                taken.retain(|n| *n != item.now);
                taken.push(item.to.clone());
                item.now = item.to.clone();
            }
            finish(item, &mut done);
            continue;
        }
        // Every name wanted is taken. One that nothing waiting has can never come free.
        let stuck = waiting.iter().position(|it| !waiting.iter().any(|other| other.now.eq_ignore_ascii_case(&it.to)));
        if let Some(i) = stuck {
            let item = waiting.remove(i);
            finish(item, &mut done);
            continue;
        }
        // They wait on each other: one steps aside.
        aside += 1;
        let temporary = format!("OmiGears edit {aside}");
        let item = &mut waiting[0];
        if rename(item.key, &item.now, &temporary) {
            taken.retain(|n| *n != item.now);
            taken.push(temporary.clone());
            item.now = temporary;
        } else {
            let item = waiting.remove(0);
            finish(item, &mut done);
        }
    }
    done
}

/// Replaces the bodies' names in a reply: every `body` that is a name, and every name in a
/// `bodies` list, that is one of the `renamed` old names.
fn rename_bodies(value: &mut Value, renamed: &[(String, String)]) {
    let swap = |v: &mut Value| {
        if let Some((_, to)) = v.as_str().and_then(|s| renamed.iter().find(|(from, _)| from == s)) {
            *v = json!(to);
        }
    };
    match value {
        Value::Array(items) => items.iter_mut().for_each(|v| rename_bodies(v, renamed)),
        Value::Object(map) => {
            for (key, v) in map.iter_mut() {
                match (key.as_str(), &mut *v) {
                    ("body", Value::String(_)) => swap(v),
                    ("bodies", Value::Array(names)) => names.iter_mut().for_each(swap),
                    _ => rename_bodies(v, renamed),
                }
            }
        }
        _ => {}
    }
}

/// Edit gear: opens the form of the entry that made the picked body, filled with its inputs.
fn open_edit_form(host: &mut dyn Host, params: &Value) -> Result<Value, Failure> {
    let pick = params.get("gear").and_then(Value::as_array).and_then(|a| a.first()).ok_or_else(|| Failure::Input("gear", "pick a gear OmiGears made".into()))?;
    let picked = pick.get("name").or_else(|| pick.get("body")).and_then(Value::as_str).ok_or_else(|| Failure::Input("gear", "pick the gear's body".into()))?.to_owned();
    let design = host.run("document.inspect", json!({"measure": false, "timeline": false, "bodies": true}))?;
    // A body seen through another placement of its component may carry more than its name: the
    // longest body name the pick holds is its body.
    let bodies = bodies_in(&design);
    let (body, feature) = bodies
        .iter()
        .find(|(name, _)| *name == picked)
        .or_else(|| bodies.iter().filter(|(name, _)| picked.contains(name.as_str())).max_by_key(|(name, _)| name.len()))
        .cloned()
        .ok_or_else(|| Failure::Input("gear", format!("there is no body called {picked}")))?;
    let (key, record) = Data::load(host)?
        .holding(feature)
        .ok_or_else(|| Failure::Input("gear", format!("{body} has no OmiGears inputs to edit: it was not made by OmiGears 0.50.2 or later")))?;
    let mut form = merged(&record, &json!({}));
    if let Some(map) = form.as_object_mut() {
        // A pick does not belong in a reopened form's values.
        if let Some(declared) = entries::find(&record.entry) {
            map.retain(|k, _| declared.field(k).is_some_and(|f| !matches!(f.ty, Ty::Pick { .. })));
        }
        map.insert(OP.into(), json!(key));
    }
    host.open_form(&record.entry, &form)?;
    Ok(json!({"gear": body, "entry": record.entry, "record": key}))
}

/// Notes in `steps` what `command` made, from its inputs and its reply.
fn note(steps: &mut Vec<Step>, command: &str, args: &Value, reply: &Value) {
    let id = |key: &str| reply.get(key).and_then(Value::as_u64);
    match command {
        "component.create" => {
            if let (Some(component), Some(occurrence)) = (id("component"), id("occurrence")) {
                steps.push(Step::Part { component, occurrence, at: None });
            }
        }
        "occurrence.copy" => {
            if let (Some(of), Some(occurrence)) = (args.get("component").and_then(Value::as_u64), id("occurrence")) {
                steps.push(Step::Copy { of, occurrence, at: None });
            }
        }
        "occurrence.move" => {
            let target = args.get("occurrence").and_then(Value::as_u64);
            let matrix: Option<Vec<f64>> = args.get("to_matrix").and_then(Value::as_array).map(|a| a.iter().filter_map(Value::as_f64).collect());
            for step in steps.iter_mut() {
                match step {
                    Step::Part { occurrence, at, .. } | Step::Copy { occurrence, at, .. } if Some(*occurrence) == target => *at = matrix.clone(),
                    _ => {}
                }
            }
        }
        "timeline.add" => {
            if let Some(feature) = id("feature") {
                steps.push(Step::Sketch(feature));
            }
        }
        "joint.as_built" => {
            if let Some(joint) = id("joint") {
                steps.push(Step::Joint(joint));
            }
        }
        c if FEATURES.contains(&c) => {
            if let Some(feature) = id("feature") {
                let body = reply.get("created_bodies").and_then(Value::as_array).and_then(|b| b.first()).and_then(Value::as_str).map(str::to_owned);
                steps.push(Step::Feature { id: feature, command: c.to_owned(), body });
            }
        }
        _ => {}
    }
}

/// Passes every command on, noting the parts, sketches, features and joints it makes.
struct Recorder<'a> {
    host: &'a mut dyn Host,
    steps: Vec<Step>,
    /// The component the first part went into.
    home: Option<u64>,
}

impl Host for Recorder<'_> {
    fn run(&mut self, command: &str, args: Value) -> Result<Value, Failure> {
        let reply = self.host.run(command, args.clone())?;
        if command == "component.create" && self.home.is_none() {
            self.home = Some(args.get("parent").and_then(Value::as_u64).unwrap_or(0));
        }
        note(&mut self.steps, command, &args, &reply);
        Ok(reply)
    }
    fn progress(&mut self, fraction: f32, message: &str) {
        self.host.progress(fraction, message);
    }
    fn cancelled(&mut self) -> bool {
        self.host.cancelled()
    }
    fn open_form(&mut self, entry: &str, params: &Value) -> Result<(), Failure> {
        self.host.open_form(entry, params)
    }
}

/// Answers like SolidCraft without a design, to learn the steps a run would make.
#[derive(Default)]
struct Planner {
    parts: Vec<Plan>,
    components: Vec<u64>,
    next: u64,
}

impl Host for Planner {
    fn run(&mut self, command: &str, args: Value) -> Result<Value, Failure> {
        self.next += 1;
        let id = self.next;
        Ok(match command {
            "component.list" => json!({"active": 0, "components": []}),
            "component.create" => {
                self.parts.push(Plan::default());
                self.components.push(id);
                self.next += 1;
                json!({"component": id, "occurrence": id + 1})
            }
            "occurrence.copy" => {
                if let Some(i) = args.get("component").and_then(Value::as_u64).and_then(|c| self.components.iter().position(|x| *x == c)) {
                    self.parts[i].copies += 1;
                }
                json!({"occurrence": id})
            }
            "timeline.add" => {
                if let Some(part) = self.parts.last_mut() {
                    part.kinds.push("sketch".into());
                }
                json!({"feature": id})
            }
            "joint.as_built" => json!({"joint": id}),
            c if FEATURES.contains(&c) => {
                if let Some(part) = self.parts.last_mut() {
                    part.kinds.push(c.to_owned());
                }
                json!({"feature": id, "created_bodies": args.get("body_name").filter(|_| args["operation"] == json!("new")).into_iter().collect::<Vec<_>>()})
            }
            _ => json!({}),
        })
    }
    fn progress(&mut self, _: f32, _: &str) {}
    fn cancelled(&mut self) -> bool {
        false
    }
    fn open_form(&mut self, _: &str, _: &Value) -> Result<(), Failure> {
        Ok(())
    }
}

/// Turns a run's parts, sketches and features into changes of the record's (see the module's
/// text). The run sees the old ids and the bodies' names as they are, so its later joins and cuts
/// find them; names follow the new inputs at the end.
struct Editor<'a> {
    host: &'a mut dyn Host,
    old: Vec<OldPart>,
    modes: Vec<Mode>,
    /// The placement the user gave the gear, on top of the run's own.
    user: Place,
    /// The component the gear's parts are in: where the run puts new ones.
    home: u64,
    /// The component that was active before the edit, and is again after it.
    active: u64,
    /// Whether the edit made another component the active one.
    activated: bool,
    own_names: Vec<String>,
    /// Each old part's first placement, as its path from the design.
    paths: Vec<Vec<u64>>,
    /// The part being built, by its index in the run.
    part: Option<usize>,
    /// The next of the old part's steps to change.
    cursor: usize,
    /// The next of each old part's other placements to reuse.
    copy_cursors: Vec<usize>,
    wanted: Vec<Wanted>,
    /// The bodies there were, with the features that made them.
    feature_bodies: Vec<(String, u64)>,
    /// Commands for the gear's sketches held until the marker is back past them.
    later: Vec<(String, Value)>,
    steps: Vec<Step>,
    /// Placements the run has placed.
    placed: Vec<u64>,
    /// Every placement of the run: its occurrence, whether it is new, and whether an earlier run
    /// placed it.
    made: Vec<(u64, bool, bool)>,
    /// Sketches and features added to the timeline.
    added: usize,
}

impl Editor<'_> {
    fn drift(&self, command: &str) -> Failure {
        Failure::Command(command.into(), "the edited gear's steps no longer match its record".into())
    }

    fn mode(&self) -> Mode {
        self.part.and_then(|i| self.modes.get(i).copied()).unwrap_or(Mode::Fresh)
    }

    /// The step of the record that the next sketch or feature of the part being built changes.
    fn next_old(&mut self) -> Option<Step> {
        let part = self.old.get(self.part?)?;
        let step = part.steps.get(self.cursor).cloned();
        self.cursor += 1;
        step
    }

    /// A part the run leaves where it is made is not moved by it. A kept one that an earlier run
    /// did place, and a new one when the user has moved the gear, go where the user's placement
    /// puts such a part.
    fn place_the_rest(&mut self) -> Result<(), Failure> {
        for (occurrence, new, was_placed) in std::mem::take(&mut self.made) {
            if !self.placed.contains(&occurrence) && (was_placed || new && !self.user.is_home()) {
                self.host.run("occurrence.move", json!({"occurrence": occurrence, "to_matrix": self.user.matrix()}))?;
            }
        }
        Ok(())
    }
}

impl Host for Editor<'_> {
    fn run(&mut self, command: &str, args: Value) -> Result<Value, Failure> {
        match command {
            "document.inspect" | "component.list" => {
                let mut reply = self.host.run(command, args)?;
                for key in ["timeline", "sketches", "bodies", "components"] {
                    if let Some(items) = reply.get_mut(key).and_then(Value::as_array_mut) {
                        items.retain(|item| item.as_str().or_else(|| item.get("name").and_then(Value::as_str)).is_none_or(|n| !self.own_names.contains(&n.to_lowercase())));
                    }
                }
                if command == "component.list" {
                    // New parts go where the gear's parts are, whatever is active now.
                    reply["active"] = json!(self.home);
                }
                Ok(reply)
            }
            "component.create" => {
                let index = self.part.map_or(0, |i| i + 1);
                self.part = Some(index);
                self.cursor = 0;
                if self.mode() == Mode::Fresh {
                    let reply = self.host.run(command, args.clone())?;
                    self.activated = true;
                    note(&mut self.steps, command, &args, &reply);
                    if let Some(occurrence) = reply.get("occurrence").and_then(Value::as_u64) {
                        self.made.push((occurrence, true, false));
                    }
                    return Ok(reply);
                }
                let part = self.old[index].clone();
                if self.mode() == Mode::Rebuild {
                    // Its new features are made in it.
                    self.host.run("component.activate", json!({"component": part.component}))?;
                    self.activated = true;
                }
                if let Some(name) = args.get("name").and_then(Value::as_str) {
                    self.wanted.push(Wanted::Component(part.component, name.to_owned()));
                }
                self.steps.push(Step::Part { component: part.component, occurrence: part.occurrence, at: None });
                self.made.push((part.occurrence, false, part.at.is_some()));
                Ok(json!({"component": part.component, "occurrence": part.occurrence}))
            }
            // The run ends by making active what it found active: what really was.
            "component.activate" => {
                if self.activated {
                    self.host.run(command, json!({"component": if self.active == 0 { json!("root") } else { json!(self.active) }}))?;
                }
                Ok(Value::Null)
            }
            "occurrence.copy" => {
                // The part's other placements are kept: an edit that needs another number of them
                // made the part anew.
                let of = args.get("component").and_then(Value::as_u64);
                let reuse = self.old.iter().position(|p| Some(p.component) == of).and_then(|i| {
                    let occurrence = self.old[i].copies.get(self.copy_cursors[i]).copied();
                    self.copy_cursors[i] += 1;
                    occurrence
                });
                match reuse {
                    Some(occurrence) => {
                        self.steps.push(Step::Copy { of: of.unwrap_or(0), occurrence, at: None });
                        self.made.push((occurrence, false, true));
                        Ok(json!({"occurrence": occurrence}))
                    }
                    None => {
                        let reply = self.host.run(command, args.clone())?;
                        note(&mut self.steps, command, &args, &reply);
                        if let Some(occurrence) = reply.get("occurrence").and_then(Value::as_u64) {
                            self.made.push((occurrence, true, false));
                        }
                        Ok(reply)
                    }
                }
            }
            "occurrence.move" => {
                // The run's placement, then the user's.
                let mut placed = args.clone();
                if let Some(matrix) = args.get("to_matrix").and_then(Value::as_array).map(|a| a.iter().filter_map(Value::as_f64).collect::<Vec<_>>()).filter(|m| m.len() == 12) {
                    placed["to_matrix"] = json!(place_of(&matrix).then(&self.user).matrix());
                }
                if let Some(occurrence) = args.get("occurrence").and_then(Value::as_u64) {
                    self.placed.push(occurrence);
                }
                let reply = self.host.run(command, placed)?;
                // The record keeps the run's own placement: the user's is found against it.
                note(&mut self.steps, command, &args, &reply);
                Ok(reply)
            }
            "timeline.add" if self.mode() == Mode::InPlace => {
                let Some(Step::Sketch(old)) = self.next_old() else { return Err(self.drift(command)) };
                let name = args["feature"]["name"].as_str().unwrap_or_default().to_owned();
                let mut fresh = args.clone();
                fresh["feature"]["name"] = json!(format!("OmiGears edit {old}"));
                let reply = self.host.run(command, fresh)?;
                let temp = reply.get("feature").and_then(Value::as_u64).ok_or_else(|| Failure::Command(command.into(), "its reply has no sketch id".into()))?;
                self.host.run("sketch.replace", json!({"sketch": old, "from": temp, "keep_ids": true}))?;
                self.host.run("timeline.delete", json!({"feature": temp}))?;
                // `sketch.replace` keeps the old sketch's plane. `flip: false` puts it on the plane's
                // own side, as a new sketch is.
                let plane = match &args["feature"]["plane"] {
                    p if p["type"] == json!("origin") => json!({"plane": p["name"], "offset": 0.0}),
                    p if p["type"] == json!("offset") => json!({"plane": p["base"]["name"], "offset": p["distance"]}),
                    p => json!({"plane": p["plane"], "offset": 0.0, "frame": "component"}),
                };
                // A part placed more than once (a planet) needs the placement the sketch is drawn in.
                let path = self.part.and_then(|i| self.paths.get(i)).cloned().unwrap_or_default();
                let mut redefine = json!({"sketch": old, "flip": false, "author_path": path});
                crate::entries::merge(&mut redefine, plane);
                self.host.run("sketch.redefine", redefine)?;
                self.wanted.push(Wanted::Timeline(old, name));
                self.steps.push(Step::Sketch(old));
                Ok(json!({"feature": old}))
            }
            c if FEATURES.contains(&c) && self.mode() == Mode::InPlace => {
                let Some(Step::Feature { id: old, command: recorded, body }) = self.next_old() else { return Err(self.drift(c)) };
                if recorded != c {
                    return Err(self.drift(c));
                }
                // The body as SolidCraft knows it: listed by the design, or, with the marker before
                // its feature, as the record has it. A redefined feature's body keeps its name, and
                // the run's later joins and cuts name it so; it takes its new name at the end, if
                // it is there to rename.
                let made = self.feature_bodies.iter().find(|(_, f)| *f == old).map(|(n, _)| n.clone()).or(body);
                let mut params = args.clone();
                if let (Some(now), Some(wanted)) = (&made, args.get("body_name").and_then(Value::as_str)) {
                    params["body_name"] = json!(now);
                    self.wanted.push(Wanted::Body(old, wanted.to_owned()));
                }
                self.host.run("timeline.redefine", json!({"feature": old, "command": c, "params": params}))?;
                if let Some(name) = args.get("name").and_then(Value::as_str) {
                    self.wanted.push(Wanted::Timeline(old, name.to_owned()));
                }
                self.steps.push(Step::Feature { id: old, command: c.to_owned(), body: made.clone() });
                Ok(json!({"feature": old, "created_bodies": made.into_iter().collect::<Vec<_>>()}))
            }
            // Hiding a sketch waits until the marker is back past it.
            "browser.visibility" => {
                self.later.push((command.to_owned(), args));
                Ok(Value::Null)
            }
            _ => {
                let reply = self.host.run(command, args.clone())?;
                if command == "timeline.add" || FEATURES.contains(&command) {
                    self.added += 1;
                }
                note(&mut self.steps, command, &args, &reply);
                Ok(reply)
            }
        }
    }
    fn progress(&mut self, fraction: f32, message: &str) {
        self.host.progress(fraction, message);
    }
    fn cancelled(&mut self) -> bool {
        self.host.cancelled()
    }
    fn open_form(&mut self, entry: &str, params: &Value) -> Result<(), Failure> {
        self.host.open_form(entry, params)
    }
}

#[cfg(test)]
#[path = "edit_tests.rs"]
mod tests;
