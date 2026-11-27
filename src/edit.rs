//! Gears that stay editable.
//!
//! Every gear entry records what its run made in the design's OmiGears data (`storage@0.1`): the
//! entry, its inputs, and the ids of the sketches and features it made, in timeline order.
//! **Edit gear** finds the record of a picked body, through the feature that made the body, and
//! reopens the entry's form filled with the recorded inputs (`forms@0.1`), with the record's key in
//! `op`. Applying the form runs the entry with `op`:
//!
//! - When the record's sketches and features are all still there and the new inputs make steps of
//!   the same kinds in the same order, each changes in place. A sketch takes the contents of one
//!   drawn afresh (`sketch.replace`, keeping curve ids, so a sweep still finds its path) and moves
//!   to that one's plane (`sketch.redefine`: a thicker herringbone's halves meet higher up), and a
//!   feature is rebuilt with its new inputs (`timeline.redefine`); names follow the new inputs.
//!   The timeline keeps its order, and later features keep what they refer to.
//! - When the new inputs make other steps (crowning turned on or off, a mate or a pinion added or
//!   left out), the old steps are deleted and the new ones built where they were in the timeline,
//!   and the history marker goes back where it was. A later feature that referred to the old ones
//!   may need its references picked again: the reply lists those that fail (`failing`).
//! - When none of the record's features are left, the entry makes a new gear under the same key.
//!
//! Records are written only by a gear entry's run, so they follow undo and redo with the gear.

use crate::{build, Failure, Host, Kind};
use serde_json::{json, Map, Value};

/// The input that carries a record's key from the edit form to its run. It is not a gear input:
/// the entries' schemas allow other properties, and SolidCraft keeps them from the form to Apply.
pub const OP: &str = "op";

/// The commands that make a feature.
const FEATURES: [&str; 5] = ["solid.extrude", "solid.sweep", "solid.loft", "solid.coil", "solid.revolve"];

/// One thing a gear's run made, by its timeline id.
#[derive(Clone, Debug, PartialEq, Eq)]
enum Step {
    Sketch(u64),
    Feature(u64, String),
}

impl Step {
    fn id(&self) -> u64 {
        match self {
            Step::Sketch(id) | Step::Feature(id, _) => *id,
        }
    }

    /// Whether `other` is the same kind of step: a sketch, or a feature of the same command.
    fn same_kind(&self, other: &Step) -> bool {
        match (self, other) {
            (Step::Sketch(_), Step::Sketch(_)) => true,
            (Step::Feature(_, a), Step::Feature(_, b)) => a == b,
            _ => false,
        }
    }

    fn to_json(&self) -> Value {
        match self {
            Step::Sketch(id) => json!({"sketch": id}),
            Step::Feature(id, command) => json!({"feature": id, "command": command}),
        }
    }

    fn from_json(v: &Value) -> Option<Step> {
        if let Some(id) = v.get("sketch").and_then(Value::as_u64) {
            return Some(Step::Sketch(id));
        }
        Some(Step::Feature(v.get("feature")?.as_u64()?, v.get("command")?.as_str()?.to_owned()))
    }
}

/// A gear's record: the entry that made it, its inputs and its steps.
#[derive(Clone, Debug)]
struct Record {
    entry: String,
    params: Value,
    steps: Vec<Step>,
}

impl Record {
    fn to_json(&self) -> Value {
        json!({"entry": self.entry, "params": self.params, "steps": self.steps.iter().map(Step::to_json).collect::<Vec<_>>()})
    }

    fn from_json(v: &Value) -> Option<Record> {
        let steps = v.get("steps")?.as_array()?.iter().map(Step::from_json).collect::<Option<Vec<_>>>()?;
        Some(Record { entry: v.get("entry")?.as_str()?.to_owned(), params: v.get("params")?.clone(), steps })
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

    /// The record that made the step `id`.
    fn holding(&self, id: u64) -> Option<(String, Record)> {
        self.records
            .iter()
            .filter_map(|(k, v)| Record::from_json(v).map(|r| (k.clone(), r)))
            .find(|(_, r)| r.steps.iter().any(|s| s.id() == id))
    }
}

fn save(host: &mut dyn Host, key: &str, record: &Record) -> Result<(), Failure> {
    host.run("storage.patch", json!({"patch": {"records": {key: record.to_json()}}}))?;
    Ok(())
}

/// Runs `entry`: Edit gear, or a gear entry, which makes a gear or, given `op`, edits the gear of
/// that record.
pub fn execute(host: &mut dyn Host, entry: &str, params: &Value) -> Result<Value, Failure> {
    if entry == "edit" {
        return open_edit_form(host, params);
    }
    let kind = Kind::from_entry(entry).ok_or_else(|| Failure::Input("entry", format!("unknown entry {entry}")))?;
    let mut inputs = params.clone();
    let key = inputs.as_object_mut().and_then(|m| m.remove(OP)).and_then(|v| match v {
        Value::String(s) => Some(s),
        Value::Number(n) => Some(n.to_string()),
        _ => None,
    });
    let data = Data::load(host)?;
    if !data.writable {
        // A newer version's data: make the gear and leave the records alone.
        return build(host, kind, &inputs);
    }
    match key.and_then(|k| data.get(&k).filter(|r| r.entry == entry).map(|r| (k, r))) {
        Some((key, record)) => edit(host, &key, &record, kind, &inputs),
        None => create(host, &data.new_key(), entry, kind, &inputs),
    }
}

/// Makes a gear and records it under `key`.
fn create(host: &mut dyn Host, key: &str, entry: &str, kind: Kind, inputs: &Value) -> Result<Value, Failure> {
    let mut recorder = Recorder { host: &mut *host, steps: Vec::new() };
    let mut out = build(&mut recorder, kind, inputs)?;
    let steps = recorder.steps;
    if !steps.is_empty() {
        save(host, key, &Record { entry: entry.to_owned(), params: inputs.clone(), steps })?;
        out["record"] = json!(key);
    }
    Ok(out)
}

/// Changes the gear of `record` to `inputs`.
fn edit(host: &mut dyn Host, key: &str, record: &Record, kind: Kind, inputs: &Value) -> Result<Value, Failure> {
    // Every input is checked, and the new steps planned, before anything changes.
    let mut plan = Planner::default();
    build(&mut plan, kind, inputs)?;
    let design = host.run("document.inspect", json!({"measure": false, "timeline": "summary", "bodies": true}))?;
    let order = timeline_ids(&design);
    let alive: Vec<Step> = record.steps.iter().filter(|s| order.contains(&s.id())).cloned().collect();
    if alive.is_empty() {
        return create(host, key, &record.entry, kind, inputs);
    }
    let same = alive.len() == record.steps.len()
        && plan.steps.len() == record.steps.len()
        && plan.steps.iter().zip(&record.steps).all(|(a, b)| a.same_kind(b));
    let (mut out, steps) = if same {
        in_place(host, &design, &record.steps, kind, inputs)?
    } else {
        rebuild(host, &design, &order, &alive, kind, inputs)?
    };
    save(host, key, &Record { entry: record.entry.clone(), params: inputs.clone(), steps })?;
    out["record"] = json!(key);
    out["edited"] = json!(if same { "in place" } else { "rebuilt" });
    Ok(out)
}

/// The ids of the timeline in `document.inspect`'s reply, in order.
fn timeline_ids(design: &Value) -> Vec<u64> {
    design.get("timeline").and_then(Value::as_array).into_iter().flatten().filter_map(|f| f.get("id").and_then(Value::as_u64)).collect()
}

/// Runs the entry through an [`Editor`], so each step changes the one the record has.
///
/// Each change rebuilds everything after it in the timeline, so the history marker first goes back
/// to just before the gear (when it is past it): then nothing rebuilds until the marker returns,
/// once, after the last change.
fn in_place(host: &mut dyn Host, design: &Value, old: &[Step], kind: Kind, inputs: &Value) -> Result<(Value, Vec<Step>), Failure> {
    let order = timeline_ids(design);
    let marker = marker(design, &order);
    let first = old.iter().filter_map(|s| order.iter().position(|&x| x == s.id())).min().unwrap_or(order.len());
    let roll_back = (first < marker).then_some(first);
    let ids: Vec<u64> = old.iter().map(Step::id).collect();
    let names: Vec<(u64, String)> = design
        .get("timeline")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .filter_map(|f| Some((f.get("id")?.as_u64()?, f.get("name")?.as_str()?.to_owned())))
        .collect();
    let bodies: Vec<(u64, String)> = design
        .get("bodies")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .filter_map(|b| Some((b.get("feature")?.as_u64()?, b.get("name")?.as_str()?.to_owned())))
        .filter(|(f, _)| ids.contains(f))
        .collect();
    let own_names = names.iter().filter(|(id, _)| ids.contains(id)).chain(&bodies).map(|(_, n)| n.to_lowercase()).collect();
    let mut editor = Editor {
        host: &mut *host,
        old: old.to_vec(),
        next: 0,
        own_names,
        names,
        bodies,
        roll_back,
        pending: None,
        renames: Vec::new(),
        later: Vec::new(),
        steps: Vec::new(),
    };
    let mut out = build(&mut editor, kind, inputs)?;
    if editor.next != editor.old.len() {
        return Err(Failure::Command("edit".into(), "the gear made fewer steps than its record".into()));
    }
    let rolled = roll_back.is_some() && editor.roll_back.is_none();
    let (renames, later, steps) = (std::mem::take(&mut editor.renames), std::mem::take(&mut editor.later), std::mem::take(&mut editor.steps));
    if rolled {
        restore_marker(host, marker, order.len())?;
    }
    for (now, wanted) in renames {
        host.run("body.rename", json!({"body": now, "name": wanted}))?;
    }
    for (command, args) in later {
        host.run(&command, args)?;
    }
    report_failing(host, &mut out, &steps)?;
    Ok((out, steps))
}

/// Where `document.inspect` puts the history marker: the number of features before it.
fn marker(design: &Value, order: &[u64]) -> usize {
    design.get("marker").and_then(Value::as_u64).map_or(order.len(), |m| m as usize)
}

/// Puts the history marker back at `marker`, of a timeline of `len` features.
fn restore_marker(host: &mut dyn Host, marker: usize, len: usize) -> Result<(), Failure> {
    if marker >= len {
        host.run("timeline.roll_to_end", json!({}))?;
    } else {
        host.run("timeline.roll_to", json!({"position": marker}))?;
    }
    Ok(())
}

/// Lists in `out["failing"]` the features besides the gear's `steps` that now fail: later ones
/// that referred to what the edit changed.
fn report_failing(host: &mut dyn Host, out: &mut Value, steps: &[Step]) -> Result<(), Failure> {
    let after = host.run("document.inspect", json!({"measure": false, "timeline": "summary", "bodies": false}))?;
    let own: Vec<u64> = steps.iter().map(Step::id).collect();
    let failing: Vec<Value> = after
        .get("timeline")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .filter(|f| f.get("error").is_some_and(|e| !e.is_null()) && f.get("id").and_then(Value::as_u64).is_some_and(|id| !own.contains(&id)))
        .map(|f| json!({"feature": f["name"], "error": f["error"]}))
        .collect();
    if !failing.is_empty() {
        out["failing"] = json!(failing);
    }
    Ok(())
}

/// Deletes the old steps and builds the new ones where they were, keeping the history marker.
fn rebuild(host: &mut dyn Host, design: &Value, order: &[u64], old: &[Step], kind: Kind, inputs: &Value) -> Result<(Value, Vec<Step>), Failure> {
    let marker = marker(design, order);
    let index = |id: u64| order.iter().position(|&x| x == id);
    let first = old.iter().filter_map(|s| index(s.id())).min().unwrap_or(order.len());
    let before_marker = old.iter().filter(|s| index(s.id()).is_some_and(|i| i < marker)).count();
    host.run("timeline.roll_to", json!({"position": first}))?;
    host.run("timeline.delete", json!({"features": old.iter().map(Step::id).collect::<Vec<_>>()}))?;
    let mut recorder = Recorder { host: &mut *host, steps: Vec::new() };
    let mut out = build(&mut recorder, kind, inputs)?;
    let steps = recorder.steps;
    if marker >= order.len() {
        host.run("timeline.roll_to_end", json!({}))?;
    } else {
        let added = if first < marker { steps.len() } else { 0 };
        host.run("timeline.roll_to", json!({"position": marker - before_marker + added}))?;
    }
    report_failing(host, &mut out, &steps)?;
    Ok((out, steps))
}

/// Edit gear: opens the form of the entry that made the picked body, filled with its inputs.
fn open_edit_form(host: &mut dyn Host, params: &Value) -> Result<Value, Failure> {
    let pick = params.get("gear").and_then(Value::as_array).and_then(|a| a.first()).ok_or_else(|| Failure::Input("gear", "pick a gear OmiGears made".into()))?;
    let body = pick
        .get("name")
        .or_else(|| pick.get("body"))
        .and_then(Value::as_str)
        .ok_or_else(|| Failure::Input("gear", "pick the gear's body".into()))?
        .to_owned();
    let design = host.run("document.inspect", json!({"measure": false, "timeline": false, "bodies": true}))?;
    let feature = design
        .get("bodies")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .find(|b| b.get("name").and_then(Value::as_str) == Some(body.as_str()))
        .and_then(|b| b.get("feature").and_then(Value::as_u64))
        .ok_or_else(|| Failure::Input("gear", format!("there is no body called {body}")))?;
    let (key, record) = Data::load(host)?
        .holding(feature)
        .ok_or_else(|| Failure::Input("gear", format!("{body} has no OmiGears inputs to edit: it was not made by OmiGears 0.50.2 or later")))?;
    let mut form = record.params.clone();
    if let Some(map) = form.as_object_mut() {
        map.insert(OP.into(), json!(key));
    }
    host.open_form(&record.entry, &form)?;
    Ok(json!({"gear": body, "entry": record.entry, "record": key}))
}

/// Passes every command on, noting the sketches and features it makes.
struct Recorder<'a> {
    host: &'a mut dyn Host,
    steps: Vec<Step>,
}

impl Host for Recorder<'_> {
    fn run(&mut self, command: &str, args: Value) -> Result<Value, Failure> {
        let reply = self.host.run(command, args)?;
        if command == "sketch.create" {
            if let Some(id) = reply.get("sketch").and_then(Value::as_u64) {
                self.steps.push(Step::Sketch(id));
            }
        } else if FEATURES.contains(&command) {
            if let Some(id) = reply.get("feature").and_then(Value::as_u64) {
                self.steps.push(Step::Feature(id, command.to_owned()));
            }
        }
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
    steps: Vec<Step>,
}

impl Host for Planner {
    fn run(&mut self, command: &str, args: Value) -> Result<Value, Failure> {
        let id = self.steps.len() as u64 + 1;
        Ok(if command == "sketch.create" {
            self.steps.push(Step::Sketch(id));
            json!({"sketch": id, "name": args.get("name")})
        } else if FEATURES.contains(&command) {
            self.steps.push(Step::Feature(id, command.to_owned()));
            json!({"feature": id, "created_bodies": args.get("body_name").into_iter().collect::<Vec<_>>()})
        } else {
            json!({})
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

/// Turns a run's sketches and features into changes of the record's: a sketch is drawn afresh and
/// its contents moved into the old one, a feature redefines the old one. The run sees the old ids
/// and the bodies' names as they are, so its later joins and cuts find them; names follow the new
/// inputs at the end.
struct Editor<'a> {
    host: &'a mut dyn Host,
    old: Vec<Step>,
    next: usize,
    /// The gear's own names, in lower case: the run picks its names as if they were free.
    own_names: Vec<String>,
    /// Timeline names by id, as they are now.
    names: Vec<(u64, String)>,
    /// The bodies the gear's features made, by feature id.
    bodies: Vec<(u64, String)>,
    /// Where the history marker goes before the first change, until it has gone there.
    roll_back: Option<usize>,
    /// The sketch being drawn afresh, the record's sketch it replaces, its new name, and the plane
    /// it is drawn on (`sketch.create`'s `plane` and `offset`).
    pending: Option<(u64, u64, String, Value)>,
    /// Body names to change at the end: (now, wanted).
    renames: Vec<(String, String)>,
    /// Commands for the gear's sketches and bodies held until the marker is back past them.
    later: Vec<(String, Value)>,
    steps: Vec<Step>,
}

impl Editor<'_> {
    fn rename(&mut self, id: u64, wanted: &str) -> Result<(), Failure> {
        let now = self.names.iter().find(|(i, _)| *i == id).map(|(_, n)| n.as_str());
        if now != Some(wanted) {
            self.host.run("timeline.rename", json!({"feature": id, "name": wanted}))?;
        }
        Ok(())
    }

    fn drift(&self, command: &str) -> Failure {
        Failure::Command(command.into(), "the edited gear's steps no longer match its record".into())
    }

    /// Before the first change: the history marker goes back to just before the gear.
    fn roll_back(&mut self) -> Result<(), Failure> {
        if let Some(position) = self.roll_back.take() {
            self.host.run("timeline.roll_to", json!({"position": position}))?;
        }
        Ok(())
    }
}

impl Host for Editor<'_> {
    fn run(&mut self, command: &str, args: Value) -> Result<Value, Failure> {
        match command {
            "document.inspect" => {
                let mut reply = self.host.run(command, args)?;
                for key in ["timeline", "sketches", "bodies"] {
                    if let Some(items) = reply.get_mut(key).and_then(Value::as_array_mut) {
                        items.retain(|item| {
                            item.as_str().or_else(|| item.get("name").and_then(Value::as_str)).is_none_or(|n| !self.own_names.contains(&n.to_lowercase()))
                        });
                    }
                }
                Ok(reply)
            }
            "sketch.create" => {
                let Some(Step::Sketch(old)) = self.old.get(self.next).cloned() else { return Err(self.drift(command)) };
                self.roll_back()?;
                let name = args.get("name").and_then(Value::as_str).unwrap_or_default().to_owned();
                let plane = json!({"plane": args["plane"], "offset": args.get("offset").cloned().unwrap_or(json!(0.0))});
                let mut fresh = args;
                fresh["name"] = json!(format!("OmiGears edit {old}"));
                let reply = self.host.run(command, fresh)?;
                let temp = reply.get("sketch").and_then(Value::as_u64).ok_or_else(|| Failure::Command(command.into(), "its reply has no sketch id".into()))?;
                self.pending = Some((temp, old, name.clone(), plane));
                Ok(json!({"sketch": old, "name": name}))
            }
            "sketch.finish" => {
                self.host.run(command, args)?;
                if let Some((temp, old, name, plane)) = self.pending.take() {
                    self.host.run("sketch.replace", json!({"sketch": old, "from": temp, "keep_ids": true}))?;
                    self.host.run("timeline.delete", json!({"feature": temp}))?;
                    // `sketch.replace` keeps the old sketch's plane. `flip: false` puts it on the
                    // plane's own side, as `sketch.create` does.
                    self.host.run("sketch.redefine", json!({"sketch": old, "plane": plane["plane"], "offset": plane["offset"], "flip": false}))?;
                    self.rename(old, &name)?;
                    self.steps.push(Step::Sketch(old));
                    self.next += 1;
                }
                Ok(Value::Null)
            }
            c if FEATURES.contains(&c) => {
                let old = match self.old.get(self.next) {
                    Some(Step::Feature(id, recorded)) if recorded == c => *id,
                    _ => return Err(self.drift(c)),
                };
                self.roll_back()?;
                self.host.run("timeline.redefine", json!({"feature": old, "command": c, "params": args.clone()}))?;
                if let Some(name) = args.get("name").and_then(Value::as_str) {
                    self.rename(old, name)?;
                }
                let made = self.bodies.iter().find(|(f, _)| *f == old).map(|(_, b)| b.clone());
                if let (Some(now), Some(wanted)) = (&made, args.get("body_name").and_then(Value::as_str)) {
                    if now != wanted {
                        self.renames.push((now.clone(), wanted.to_owned()));
                    }
                }
                self.steps.push(Step::Feature(old, c.to_owned()));
                self.next += 1;
                Ok(json!({"feature": old, "created_bodies": made.into_iter().collect::<Vec<_>>()}))
            }
            // Hiding a sketch waits until the marker is back past it.
            "browser.visibility" => {
                self.later.push((command.to_owned(), args));
                Ok(Value::Null)
            }
            _ => self.host.run(command, args),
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
mod tests {
    //! The editing layer against a small model of a SolidCraft design: a timeline with a marker,
    //! sketches with their drawing commands, features with their inputs, bodies with the feature
    //! that made them, and the plugin's stored document.

    use super::*;

    #[derive(Clone, Debug)]
    struct Item {
        id: u64,
        name: String,
        command: String,
        /// A sketch's drawing commands, or a feature's inputs.
        content: Value,
        /// A sketch's plane and offset.
        plane: Value,
    }

    #[derive(Default)]
    struct Design {
        timeline: Vec<Item>,
        marker: usize,
        next_id: u64,
        active: Option<u64>,
        bodies: Vec<(String, u64)>,
        document: Value,
        forms: Vec<(String, Value)>,
        calls: Vec<String>,
    }

    impl Design {
        fn item(&mut self, id: u64) -> &mut Item {
            self.timeline.iter_mut().find(|i| i.id == id).unwrap_or_else(|| panic!("no feature {id}"))
        }
        fn named(&self, name: &str) -> &Item {
            self.timeline.iter().find(|i| i.name == name).unwrap_or_else(|| panic!("no feature called {name}"))
        }
        fn insert(&mut self, command: &str, name: &str, content: Value) -> u64 {
            assert!(!self.timeline.iter().any(|i| i.name == name), "another feature is called {name}");
            self.next_id += 1;
            self.timeline.insert(self.marker, Item { id: self.next_id, name: name.into(), command: command.into(), content, plane: Value::Null });
            self.marker += 1;
            self.next_id
        }
    }

    impl Host for Design {
        fn run(&mut self, command: &str, args: Value) -> Result<Value, Failure> {
            self.calls.push(command.into());
            let name = args.get("name").and_then(Value::as_str).unwrap_or_default().to_owned();
            Ok(match command {
                "document.inspect" => json!({
                    "marker": self.marker,
                    "timeline": self.timeline.iter().map(|i| json!({"id": i.id, "name": i.name})).collect::<Vec<_>>(),
                    "bodies": self.bodies.iter().map(|(n, f)| if args["bodies"] == json!("names") { json!(n) } else { json!({"name": n, "feature": f}) }).collect::<Vec<_>>(),
                }),
                "storage.get" => json!({"document": self.document, "read_only": false}),
                "storage.patch" => {
                    merge(&mut self.document, &args["patch"]);
                    Value::Null
                }
                "sketch.create" => {
                    let id = self.insert(command, &name, json!([]));
                    self.item(id).plane = json!([args["plane"], args.get("offset").cloned().unwrap_or(json!(0.0))]);
                    self.active = Some(id);
                    json!({"sketch": id, "name": name})
                }
                "sketch.redefine" => {
                    self.item(args["sketch"].as_u64().unwrap()).plane = json!([args["plane"], args["offset"]]);
                    Value::Null
                }
                "sketch.line" | "sketch.circle.center" => {
                    let id = self.active.expect("an open sketch");
                    self.item(id).content.as_array_mut().unwrap().push(json!([command, args]));
                    Value::Null
                }
                "sketch.finish" => {
                    self.active = None;
                    Value::Null
                }
                "solid.extrude" | "solid.sweep" | "solid.loft" | "solid.coil" | "solid.revolve" => {
                    let id = self.insert(command, &name, args.clone());
                    let mut made = vec![];
                    if args["operation"] == json!("new") {
                        let body = args.get("body_name").and_then(Value::as_str).unwrap_or("Body").to_owned();
                        self.bodies.push((body.clone(), id));
                        made.push(body);
                    }
                    json!({"feature": id, "name": name, "created_bodies": made})
                }
                "sketch.replace" => {
                    let from = self.item(args["from"].as_u64().unwrap()).content.clone();
                    self.item(args["sketch"].as_u64().unwrap()).content = from;
                    Value::Null
                }
                "timeline.delete" => {
                    let ids: Vec<u64> = match args.get("features") {
                        Some(list) => list.as_array().unwrap().iter().map(|v| v.as_u64().unwrap()).collect(),
                        None => vec![args["feature"].as_u64().unwrap()],
                    };
                    for id in &ids {
                        let at = self.timeline.iter().position(|i| i.id == *id).unwrap();
                        if at < self.marker {
                            self.marker -= 1;
                        }
                        self.timeline.remove(at);
                    }
                    self.bodies.retain(|(_, f)| !ids.contains(f));
                    json!({"deleted": ids})
                }
                "timeline.redefine" => {
                    let item = self.item(args["feature"].as_u64().unwrap());
                    assert_eq!(item.command, args["command"].as_str().unwrap(), "redefined with its own command");
                    item.content = args["params"].clone();
                    Value::Null
                }
                "timeline.rename" => {
                    assert!(!self.timeline.iter().any(|i| i.name == name), "another feature is called {name}");
                    self.item(args["feature"].as_u64().unwrap()).name = name;
                    Value::Null
                }
                "body.rename" => {
                    let body = self.bodies.iter_mut().find(|(n, _)| args["body"] == json!(n)).expect("the body");
                    body.0 = name;
                    Value::Null
                }
                "timeline.roll_to" => {
                    self.marker = args["position"].as_u64().unwrap() as usize;
                    Value::Null
                }
                "timeline.roll_to_end" => {
                    self.marker = self.timeline.len();
                    Value::Null
                }
                _ => Value::Null,
            })
        }
        fn progress(&mut self, _: f32, _: &str) {}
        fn cancelled(&mut self) -> bool {
            false
        }
        fn open_form(&mut self, entry: &str, params: &Value) -> Result<(), Failure> {
            self.forms.push((entry.into(), params.clone()));
            Ok(())
        }
    }

    fn merge(target: &mut Value, patch: &Value) {
        match patch.as_object() {
            Some(fields) => {
                if !target.is_object() {
                    *target = json!({});
                }
                for (k, v) in fields {
                    if v.is_null() {
                        target.as_object_mut().unwrap().remove(k);
                    } else {
                        merge(target.as_object_mut().unwrap().entry(k.clone()).or_insert(Value::Null), v);
                    }
                }
            }
            None => *target = patch.clone(),
        }
    }

    fn ids(d: &Design) -> Vec<u64> {
        d.timeline.iter().map(|i| i.id).collect()
    }

    #[test]
    fn a_new_gear_is_recorded() {
        let mut d = Design::default();
        let out = execute(&mut d, "spur", &json!({"teeth": 20, "module": 2})).unwrap();
        assert_eq!(out["record"], json!("1"));
        let record = &d.document["records"]["1"];
        assert_eq!(record["entry"], json!("spur"));
        assert_eq!(record["params"], json!({"teeth": 20, "module": 2}));
        assert_eq!(record["steps"], json!([{"sketch": 1}, {"feature": 2, "command": "solid.extrude"}]));
        let second = execute(&mut d, "spur", &json!({"teeth": 30})).unwrap();
        assert_eq!(second["record"], json!("2"), "each gear has its own record");
    }

    #[test]
    fn edit_gear_reopens_the_form_of_the_picked_gear() {
        let mut d = Design::default();
        execute(&mut d, "helical", &json!({"teeth": 18, "helix_angle": 20})).unwrap();
        let body = d.bodies[0].0.clone();
        let out = execute(&mut d, "edit", &json!({"gear": [{"type": "body", "name": body}]})).unwrap();
        assert_eq!(out["entry"], json!("helical"));
        assert_eq!(d.forms, vec![("helical".to_owned(), json!({"teeth": 18, "helix_angle": 20, "op": "1"}))]);
        // A face pick names its body too.
        execute(&mut d, "edit", &json!({"gear": [{"type": "face", "body": body, "index": 3}]})).unwrap();
        assert_eq!(d.forms.len(), 2);
    }

    #[test]
    fn edit_gear_refuses_a_body_it_did_not_make() {
        let mut d = Design::default();
        d.bodies.push(("Box".into(), 7));
        let Err(Failure::Input(field, why)) = execute(&mut d, "edit", &json!({"gear": [{"type": "body", "name": "Box"}]})) else { panic!("refused") };
        assert_eq!(field, "gear");
        assert!(why.contains("no OmiGears inputs"), "{why}");
    }

    #[test]
    fn the_same_steps_change_in_place() {
        let mut d = Design::default();
        execute(&mut d, "spur", &json!({"teeth": 20, "module": 2, "thickness": 10})).unwrap();
        let later = d.insert("solid.extrude", "Later feature", json!({}));
        let before = ids(&d);
        let out = execute(&mut d, "spur", &json!({"teeth": 24, "module": 2, "thickness": 6, "op": "1"})).unwrap();
        assert_eq!(out["edited"], json!("in place"));
        assert_eq!(ids(&d), before, "the timeline keeps its features and their order, and no sketch is left over");
        assert_eq!(*ids(&d).last().unwrap(), later);
        let sketch = d.named("Spur gear z24 m2 profile");
        assert_eq!(sketch.id, 1, "the profile sketch keeps its id and takes the new name");
        let line = &sketch.content[0][1];
        assert_eq!(line["points"].as_array().unwrap().len(), SpurPoints::count(24), "it holds the new outline");
        let extrude = d.named("Spur gear z24 m2");
        assert_eq!(extrude.id, 2);
        assert_eq!(extrude.content["distance"], json!(6.0));
        assert_eq!(d.bodies, vec![("Spur gear z24 m2".to_owned(), 2)], "the body follows the new name");
        assert_eq!(d.document["records"]["1"]["params"], json!({"teeth": 24, "module": 2, "thickness": 6}));
        // The changes are made with the marker just before the gear, so later features rebuild
        // once, when it goes back to the end; the body is renamed once it exists again.
        let at = |c: &str| d.calls.iter().position(|x| x == c).unwrap_or_else(|| panic!("no {c}"));
        assert_eq!(d.calls.iter().filter(|c| *c == "timeline.roll_to").count(), 1);
        assert!(at("timeline.roll_to") < at("sketch.replace"));
        assert!(at("timeline.redefine") < at("timeline.roll_to_end"));
        assert!(at("timeline.roll_to_end") < at("body.rename"));
        assert_eq!(d.marker, d.timeline.len());
    }

    #[test]
    fn an_edited_sketch_moves_to_its_new_plane() {
        // A thicker herringbone: its halves' sketches move up to the new mid-plane.
        let mut d = Design::default();
        execute(&mut d, "herringbone", &json!({"thickness": 20})).unwrap();
        let out = execute(&mut d, "herringbone", &json!({"thickness": 30, "op": "1"})).unwrap();
        assert_eq!(out["edited"], json!("in place"));
        let halves: Vec<Value> = d.timeline.iter().filter(|i| i.name.ends_with("half profile") || i.name.ends_with("upper profile") || i.name.ends_with("lower profile")).map(|i| i.plane.clone()).collect();
        assert_eq!(halves, vec![json!(["XY", 15.0]), json!(["XY", 15.0])]);
        // Another plane: the spur's profile moves to it, on the plane's own side.
        let mut d = Design::default();
        execute(&mut d, "spur", &json!({"teeth": 20})).unwrap();
        execute(&mut d, "spur", &json!({"teeth": 20, "plane": "XZ", "op": "1"})).unwrap();
        assert_eq!(d.item(1).plane, json!(["XZ", 0.0]));
        assert!(d.calls.contains(&"sketch.redefine".to_owned()));
    }

    #[test]
    fn the_marker_goes_back_where_it_was() {
        // Left after the gear and before a later feature: back there after the edit.
        let mut d = Design::default();
        execute(&mut d, "spur", &json!({"teeth": 20})).unwrap();
        d.insert("solid.extrude", "Later feature", json!({}));
        d.marker = 2;
        execute(&mut d, "spur", &json!({"teeth": 24, "op": "1"})).unwrap();
        assert_eq!(d.marker, 2);
        assert!(!d.calls.contains(&"timeline.roll_to_end".to_owned()));
        // Left before the gear: the gear is not built, so nothing needs to wait and nothing moves.
        let mut d = Design::default();
        execute(&mut d, "spur", &json!({"teeth": 20})).unwrap();
        d.marker = 0;
        d.calls.clear();
        execute(&mut d, "spur", &json!({"teeth": 24, "op": "1"})).unwrap();
        assert_eq!(d.marker, 0);
        assert!(!d.calls.iter().any(|c| c.starts_with("timeline.roll")), "{:?}", d.calls);
        assert_eq!(d.named("Spur gear z24 m2").id, 2);
    }

    #[test]
    fn a_sweep_keeps_its_path_and_a_join_finds_its_body() {
        let mut d = Design::default();
        execute(&mut d, "herringbone", &json!({"teeth": 20, "module": 2})).unwrap();
        let before = ids(&d);
        execute(&mut d, "herringbone", &json!({"teeth": 20, "module": 2, "helix_angle": 25, "op": "1"})).unwrap();
        assert_eq!(ids(&d), before);
        let joins: Vec<&Item> = d.timeline.iter().filter(|i| i.content["operation"] == json!("join")).collect();
        assert_eq!(joins.len(), 1);
        assert_eq!(joins[0].content["targets"], json!(["Herringbone gear z20 m2 20deg RH"]), "the join targets the gear's body by its name at the time");
        assert_eq!(d.bodies[0].0, "Herringbone gear z20 m2 25deg RH", "which then follows the new inputs");
    }

    #[test]
    fn other_steps_rebuild_in_place_of_the_old_ones() {
        let mut d = Design::default();
        let first = d.insert("solid.extrude", "Earlier feature", json!({}));
        execute(&mut d, "spur", &json!({"teeth": 20, "module": 2})).unwrap();
        let later = d.insert("solid.extrude", "Later feature", json!({}));
        d.marker = d.timeline.len();
        let out = execute(&mut d, "spur", &json!({"teeth": 20, "module": 2, "crowning": 0.1, "op": "1"})).unwrap();
        assert_eq!(out["edited"], json!("rebuilt"));
        let order = ids(&d);
        assert_eq!(order.first(), Some(&first));
        assert_eq!(order.last(), Some(&later), "the new steps go where the old ones were");
        assert_eq!(d.marker, d.timeline.len(), "the marker goes back to the end");
        let steps = d.document["records"]["1"]["steps"].as_array().unwrap().clone();
        assert_eq!(steps.len(), 8, "seven sections and a loft");
        assert_eq!(steps.last().unwrap()["command"], json!("solid.loft"));
        assert!(!order.contains(&2), "the old extrude is gone");
    }

    #[test]
    fn a_gear_whose_features_are_gone_is_made_again() {
        let mut d = Design::default();
        execute(&mut d, "spur", &json!({"teeth": 20})).unwrap();
        d.run("timeline.delete", json!({"features": [1, 2]})).unwrap();
        let out = execute(&mut d, "spur", &json!({"teeth": 22, "op": "1"})).unwrap();
        assert_eq!(out["record"], json!("1"));
        assert!(out.get("edited").is_none());
        assert_eq!(d.timeline.len(), 2);
    }

    #[test]
    fn a_record_of_another_entry_is_not_edited() {
        let mut d = Design::default();
        execute(&mut d, "spur", &json!({"teeth": 20})).unwrap();
        let out = execute(&mut d, "helical", &json!({"teeth": 20, "op": "1"})).unwrap();
        assert_eq!(out["record"], json!("2"), "a new gear and record");
        assert_eq!(&ids(&d)[..2], [1, 2], "the spur is left as it was");
        assert_eq!(d.document["records"]["1"]["params"], json!({"teeth": 20}));
    }

    /// Points in a spur's closed outline at the default inputs, for the checks above.
    struct SpurPoints;
    impl SpurPoints {
        fn count(teeth: u32) -> usize {
            let mut planner = Planner::default();
            let mut probe = Probe { inner: &mut planner, points: 0 };
            build(&mut probe, Kind::Spur, &json!({"teeth": teeth, "module": 2})).unwrap();
            probe.points
        }
    }
    struct Probe<'a> {
        inner: &'a mut Planner,
        points: usize,
    }
    impl Host for Probe<'_> {
        fn run(&mut self, command: &str, args: Value) -> Result<Value, Failure> {
            if command == "sketch.line" {
                self.points = args["points"].as_array().map_or(0, Vec::len);
            }
            self.inner.run(command, args)
        }
        fn progress(&mut self, _: f32, _: &str) {}
        fn cancelled(&mut self) -> bool {
            false
        }
        fn open_form(&mut self, _: &str, _: &Value) -> Result<(), Failure> {
            Ok(())
        }
    }
}
