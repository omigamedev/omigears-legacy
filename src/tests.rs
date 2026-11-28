//! The commands each entry sends, checked against a host that keeps a small model of a SolidCraft
//! design and answers from it where the plugin reads the answer.

use super::*;
use serde_json::json;

/// A sketch or feature of the model's timeline.
#[derive(Clone, Debug)]
pub(crate) struct Feat {
    pub id: u64,
    pub name: String,
    pub component: u64,
    /// "sketch", or the command that made it.
    pub kind: String,
    /// The body it made.
    pub body: Option<String>,
    /// What it was made or last redefined with.
    pub args: Value,
    pub error: Option<String>,
}

#[derive(Clone, Debug)]
pub(crate) struct Comp {
    pub id: u64,
    pub name: String,
    pub parent: u64,
    /// Each placement: its occurrence and its matrix (none: where it was made).
    pub placed: Vec<(u64, Option<Vec<f64>>)>,
}

#[derive(Clone, Debug)]
pub(crate) struct Joined {
    pub id: u64,
    pub name: String,
    /// The occurrence it holds to the design.
    pub b: u64,
    pub value: f64,
}

/// Records every command and keeps the design it would make: components and their placements,
/// the timeline with its history marker, bodies, joints and the plugin's stored data. Ids count
/// up from 1 through components, occurrences, features and joints alike, as SolidCraft's do.
#[derive(Default)]
pub(crate) struct Fake {
    pub calls: Vec<(String, Value)>,
    pub timeline: Vec<Feat>,
    pub comps: Vec<Comp>,
    pub joints: Vec<Joined>,
    /// Couplings: the driving joint and the one that follows it.
    pub links: Vec<(u64, u64)>,
    pub storage: Value,
    pub read_only: bool,
    /// The number of features before the history marker (none: all of them).
    pub marker: Option<usize>,
    pub next: u64,
    pub active: u64,
    /// The forms the plugin opened.
    pub forms: Vec<(String, Value)>,
}

impl Fake {
    pub fn names(&self) -> Vec<&str> {
        self.calls.iter().map(|(c, _)| c.as_str()).collect()
    }

    pub fn args(&self, command: &str) -> Vec<&Value> {
        self.calls.iter().filter(|(c, _)| c == command).map(|(_, a)| a).collect()
    }

    /// The sketches added, as features.
    pub fn sketches(&self) -> Vec<&Value> {
        self.args("timeline.add").into_iter().map(|a| &a["feature"]).collect()
    }

    /// The timeline's names, in order.
    pub fn features(&self) -> Vec<&str> {
        self.timeline.iter().map(|f| f.name.as_str()).collect()
    }

    /// The bodies there are (those whose feature is before the marker), with their features.
    pub fn bodies(&self) -> Vec<(String, u64)> {
        let shown = self.marker.unwrap_or(self.timeline.len());
        self.timeline.iter().take(shown).filter_map(|f| f.body.clone().map(|b| (b, f.id))).collect()
    }

    pub fn placement(&self, occurrence: u64) -> Option<Vec<f64>> {
        self.comps.iter().flat_map(|c| c.placed.iter()).find(|(id, _)| *id == occurrence).and_then(|(_, m)| m.clone())
    }

    /// Puts `occurrence` at `matrix`, as the user would by dragging it.
    pub fn put(&mut self, occurrence: u64, matrix: Vec<f64>) {
        for (id, at) in self.comps.iter_mut().flat_map(|c| c.placed.iter_mut()) {
            if *id == occurrence {
                *at = Some(matrix.clone());
            }
        }
    }

    /// A feature of the user's own, after everything there is.
    pub fn add_later(&mut self, name: &str) -> u64 {
        let id = self.id();
        self.timeline.push(Feat { id, name: name.into(), component: 0, kind: "solid.box".into(), body: Some(name.into()), args: Value::Null, error: None });
        id
    }

    pub fn forget_calls(&mut self) {
        self.calls.clear();
    }

    fn id(&mut self) -> u64 {
        self.next += 1;
        self.next
    }

    fn feat(&mut self, key: &Value) -> Option<&mut Feat> {
        self.timeline.iter_mut().find(|f| key.as_u64() == Some(f.id) || key.as_str() == Some(f.name.as_str()))
    }

    fn insert(&mut self, feat: Feat) {
        match self.marker {
            Some(m) => {
                self.timeline.insert(m, feat);
                self.marker = Some(m + 1);
            }
            None => self.timeline.push(feat),
        }
    }

    fn delete(&mut self, id: u64) {
        if let Some(i) = self.timeline.iter().position(|f| f.id == id) {
            self.timeline.remove(i);
            if let Some(m) = self.marker {
                if i < m {
                    self.marker = Some(m - 1);
                }
            }
        }
    }

    fn joint(&self, key: &Value) -> Option<usize> {
        self.joints.iter().position(|j| key.as_u64() == Some(j.id) || key.as_str() == Some(j.name.as_str()))
    }
}

/// JSON merge patch: objects merge, `null` deletes, anything else replaces.
fn merge_patch(into: &mut Value, patch: &Value) {
    match patch {
        Value::Object(p) => {
            if !into.is_object() {
                *into = json!({});
            }
            let map = into.as_object_mut().unwrap();
            for (k, v) in p {
                if v.is_null() {
                    map.remove(k);
                } else {
                    merge_patch(map.entry(k.clone()).or_insert(Value::Null), v);
                }
            }
        }
        other => *into = other.clone(),
    }
}

impl Host for Fake {
    fn run(&mut self, command: &str, args: Value) -> Result<Value, Failure> {
        assert!(COMMANDS.contains(&command), "{command} is not in the manifest's commands");
        self.calls.push((command.into(), args.clone()));
        let name = args.get("name").and_then(Value::as_str).map(str::to_owned);
        let fail = |why: String| Err(Failure::Command(command.to_owned(), why));
        Ok(match command {
            "document.inspect" => {
                let mut out = json!({
                    "timeline": self.timeline.iter().map(|f| json!({"id": f.id, "name": f.name, "error": f.error})).collect::<Vec<_>>(),
                    "marker": self.marker.unwrap_or(self.timeline.len()),
                });
                if args["bodies"] == json!("names") {
                    out["bodies"] = json!(self.bodies().into_iter().map(|(b, _)| b).collect::<Vec<_>>());
                } else if args["bodies"] == json!(true) {
                    out["bodies"] = json!(self.bodies().into_iter().map(|(b, f)| json!({"name": b, "feature": f})).collect::<Vec<_>>());
                }
                out
            }
            "component.list" => {
                let mut components = vec![json!({"id": 0, "name": "Untitled", "parent": null, "occurrences": []})];
                for c in &self.comps {
                    let placed: Vec<Value> = c
                        .placed
                        .iter()
                        .map(|(id, at)| {
                            let mut o = json!({"id": id, "name": format!("{}:1", c.name), "parent": c.parent, "grounded": false});
                            if let Some(m) = at {
                                // Rows: the images of X, Y and Z, then the origin's.
                                o["transform"] = json!([[m[0], m[4], m[8], 0.0], [m[1], m[5], m[9], 0.0], [m[2], m[6], m[10], 0.0], [m[3], m[7], m[11], 1.0]]);
                            }
                            o
                        })
                        .collect();
                    components.push(json!({"id": c.id, "name": c.name, "parent": c.parent, "occurrences": placed}));
                }
                json!({"active": self.active, "components": components})
            }
            "component.create" => {
                let name = name.unwrap_or_default();
                assert!(!self.comps.iter().any(|c| c.name.eq_ignore_ascii_case(&name)), "another component is called `{name}`");
                let component = self.id();
                let occurrence = self.id();
                let parent = args["parent"].as_u64().expect("a part names the component it goes into");
                self.comps.push(Comp { id: component, name: name.clone(), parent, placed: vec![(occurrence, None)] });
                self.active = component;
                json!({"component": component, "occurrence": occurrence, "name": name, "grounded": false})
            }
            "component.activate" => {
                self.active = args["component"].as_u64().unwrap_or(0);
                Value::Null
            }
            "component.rename" => {
                let (id, name) = (args["component"].as_u64().unwrap(), name.unwrap());
                if self.comps.iter().any(|c| c.id != id && c.name.eq_ignore_ascii_case(&name)) {
                    return fail(format!("another component is called `{name}`"));
                }
                self.comps.iter_mut().filter(|c| c.id == id).for_each(|c| c.name = name.clone());
                Value::Null
            }
            "component.delete" => {
                let id = args["component"].as_u64().unwrap();
                let Some(i) = self.comps.iter().position(|c| c.id == id) else { return fail("no such component".into()) };
                let gone = self.comps.remove(i);
                let features: Vec<u64> = self.timeline.iter().filter(|f| f.component == id).map(|f| f.id).collect();
                features.iter().for_each(|f| self.delete(*f));
                let held: Vec<u64> = self.joints.iter().filter(|j| gone.placed.iter().any(|(o, _)| *o == j.b)).map(|j| j.id).collect();
                self.joints.retain(|j| !held.contains(&j.id));
                self.links.retain(|(a, b)| !held.contains(a) && !held.contains(b));
                json!({"deleted": [id], "features": features})
            }
            "occurrence.copy" => {
                let (component, occurrence) = (args["component"].as_u64().unwrap(), self.id());
                self.comps.iter_mut().find(|c| c.id == component).expect("a copy of a component there is").placed.push((occurrence, None));
                json!({"component": component, "occurrence": occurrence})
            }
            "occurrence.move" => {
                let occurrence = args["occurrence"].as_u64().unwrap();
                assert!(!self.joints.iter().any(|j| j.b == occurrence), "occurrence {occurrence} was moved while a joint holds it: SolidCraft puts it back");
                let matrix: Vec<f64> = args["to_matrix"].as_array().unwrap().iter().map(|v| v.as_f64().unwrap()).collect();
                assert_eq!(matrix.len(), 12);
                assert!(self.placement_slot(occurrence), "occurrence {occurrence} is gone");
                self.put(occurrence, matrix);
                Value::Null
            }
            "timeline.add" => {
                let name = args["feature"]["name"].as_str().unwrap_or_default().to_owned();
                assert!(!self.timeline.iter().any(|f| f.name.eq_ignore_ascii_case(&name)), "another feature is called `{name}`");
                let component = args["feature"]["component"].as_u64().expect("a sketch names its component");
                assert!(component == 0 || self.comps.iter().any(|c| c.id == component), "the sketch `{name}` belongs to an unknown component");
                let id = self.id();
                self.insert(Feat { id, name: name.clone(), component, kind: "sketch".into(), body: None, args: args["feature"].clone(), error: None });
                json!({"feature": id, "name": name, "error": null, "warning": null})
            }
            c if c.starts_with("solid.") => {
                if let Some(n) = &name {
                    if self.timeline.iter().any(|f| f.name.eq_ignore_ascii_case(n)) {
                        return fail(format!("another feature is called `{n}`"));
                    }
                }
                if let Some(unknown) = self.unknown_target(&args) {
                    return fail(format!("unknown body `{unknown}`"));
                }
                let id = self.id();
                let body = match args.get("body_name").and_then(Value::as_str) {
                    Some(wanted) if args["operation"] == json!("new") => Some(if self.timeline.iter().any(|f| f.body.as_deref() == Some(wanted)) { format!("Body{id}") } else { wanted.to_owned() }),
                    _ => None,
                };
                self.insert(Feat { id, name: name.unwrap_or_else(|| format!("Feature{id}")), component: self.active, kind: c.to_owned(), body: body.clone(), args: args.clone(), error: None });
                json!({"feature": id, "created_bodies": body.into_iter().collect::<Vec<_>>()})
            }
            "timeline.redefine" => {
                let shown = self.marker.unwrap_or(self.timeline.len());
                let Some(i) = self.timeline.iter().position(|f| args["feature"].as_u64() == Some(f.id)) else { return fail("no such feature".into()) };
                let feat = &mut self.timeline[i];
                assert_eq!(json!(feat.kind), args["command"], "a feature keeps its kind when it is redefined");
                // A redefined feature's body keeps its name, whatever `body_name` says.
                let _ = shown;
                feat.args = args["params"].clone();
                if let Some(unknown) = self.unknown_target(&args["params"]) {
                    return fail(format!("unknown body `{unknown}`"));
                }
                Value::Null
            }
            "timeline.delete" => {
                let ids: Vec<u64> = args.get("features").and_then(Value::as_array).map_or_else(|| vec![args["feature"].as_u64().unwrap()], |a| a.iter().map(|v| v.as_u64().unwrap()).collect());
                for id in ids {
                    assert!(self.timeline.iter().any(|f| f.id == id), "feature {id} is not there to delete");
                    self.delete(id);
                }
                Value::Null
            }
            "timeline.rename" => {
                let name = name.unwrap();
                let id = args["feature"].as_u64().unwrap();
                if self.timeline.iter().any(|f| f.id != id && f.name.eq_ignore_ascii_case(&name)) {
                    return fail(format!("another feature is called `{name}`"));
                }
                self.timeline.iter_mut().filter(|f| f.id == id).for_each(|f| f.name = name.clone());
                Value::Null
            }
            "timeline.roll_to" => {
                let position = args["position"].as_u64().unwrap() as usize;
                assert!(position <= self.timeline.len());
                self.marker = Some(position).filter(|p| *p < self.timeline.len());
                Value::Null
            }
            "timeline.roll_to_end" => {
                self.marker = None;
                Value::Null
            }
            "body.rename" => {
                let (from, to) = (args["body"].as_str().unwrap().to_owned(), name.unwrap());
                if !self.bodies().iter().any(|(b, _)| *b == from) {
                    return fail(format!("there is no body called `{from}`"));
                }
                if self.bodies().iter().any(|(b, _)| *b != from && b.eq_ignore_ascii_case(&to)) {
                    return fail(format!("another body is called `{to}`"));
                }
                self.timeline.iter_mut().filter(|f| f.body.as_deref() == Some(from.as_str())).for_each(|f| f.body = Some(to.clone()));
                Value::Null
            }
            "sketch.replace" => {
                assert_eq!(args["keep_ids"], json!(true));
                let from = self.feat(&args["from"]).expect("the sketch to copy from").args["sketch"].clone();
                self.feat(&args["sketch"]).expect("the sketch to replace").args["sketch"] = from;
                Value::Null
            }
            "sketch.redefine" => {
                let plane = json!({"plane": args["plane"], "offset": args["offset"], "frame": args["frame"]});
                self.feat(&args["sketch"]).expect("the sketch to move").args["moved_to"] = plane;
                json!({"sketch": args["sketch"], "attachment": "fixed"})
            }
            "joint.as_built" => {
                let id = self.id();
                self.joints.push(Joined { id, name: name.clone().unwrap_or_default(), b: args["b"].as_u64().unwrap(), value: 0.0 });
                json!({"joint": id, "name": name})
            }
            "joint.gear" | "joint.rack_pinion" => {
                let (a, b) = (self.joint(&args["a"]).expect("the driving joint"), self.joint(&args["b"]).expect("the driven joint"));
                self.links.push((self.joints[a].id, self.joints[b].id));
                json!({"link": self.links.len() - 1})
            }
            "joint.list" => json!({
                "joints": self.joints.iter().map(|j| json!({"id": j.id, "name": j.name, "a": 0, "b": j.b, "type": "revolute", "values": [{"name": "angle", "value": j.value, "unit": "deg"}]})).collect::<Vec<_>>(),
                "links": self.links.iter().map(|(a, b)| json!({"a": a, "b": b})).collect::<Vec<_>>(),
            }),
            "joint.drive" => {
                let Some(i) = self.joint(&args["joint"]) else { return fail("no such joint".into()) };
                self.joints[i].value = args["value"].as_f64().unwrap();
                json!({"joint": self.joints[i].id, "moved": true})
            }
            "joint.delete" => {
                let Some(i) = self.joint(&args["joint"]) else { return fail("no such joint".into()) };
                let id = self.joints.remove(i).id;
                self.links.retain(|(a, b)| *a != id && *b != id);
                json!({"deleted": id})
            }
            "storage.get" => json!({"document": self.storage, "read_only": self.read_only}),
            "storage.patch" => {
                assert!(!self.read_only, "a newer version's data is not written");
                merge_patch(&mut self.storage, &args["patch"]);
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

impl Fake {
    /// A body among a feature's `targets` that no feature of the timeline makes.
    fn unknown_target(&self, params: &Value) -> Option<String> {
        let targets = params.get("targets").and_then(Value::as_array)?;
        targets.iter().filter_map(Value::as_str).find(|t| !self.timeline.iter().any(|f| f.body.as_deref() == Some(*t))).map(str::to_owned)
    }

    fn placement_slot(&self, occurrence: u64) -> bool {
        self.comps.iter().flat_map(|c| c.placed.iter()).any(|(id, _)| *id == occurrence)
    }
}

fn build(h: &mut Fake, entry: &str, params: Value) -> Result<Value, Failure> {
    entries::build(h, entry, &params)
}

#[test]
fn the_manifest_is_written_from_the_entries() {
    let text = plugin_json();
    let m: Value = serde_json::from_str(&text).unwrap();
    let names: Vec<&str> = m["runtime"]["entries"].as_array().unwrap().iter().map(|e| e["name"].as_str().unwrap()).collect();
    assert_eq!(names.last(), Some(&"edit"));
    assert!(text.len() < 64 * 1024, "plugin.json is {} bytes; SolidCraft reads at most 64 KiB", text.len());
    // The file in the package is this text: `cargo run --example manifest > package/plugin.json`.
    let packaged = std::fs::read_to_string(concat!(env!("CARGO_MANIFEST_DIR"), "/package/plugin.json")).unwrap();
    assert_eq!(packaged.replace("\r\n", "\n"), text, "package/plugin.json is out of date: run `cargo run --example manifest > package/plugin.json`");
    // Every entry builds with its defaults.
    for entry in entries::all() {
        let mut h = Fake::default();
        let out = build(&mut h, entry.name, json!({})).unwrap_or_else(|e| panic!("{}: {e:?}", entry.name));
        assert!(out["components"].as_array().is_some_and(|c| !c.is_empty()), "{}", entry.name);
    }
}

#[test]
fn a_spur_gear_is_a_component_with_one_sketch_and_one_extrude() {
    let mut h = Fake::default();
    let out = build(&mut h, "spur", json!({"teeth": 24, "module": 1.5, "thickness": 8, "bore": 5, "fit": "exact"})).unwrap();
    assert_eq!(h.names(), ["document.inspect", "component.list", "component.create", "timeline.add", "solid.extrude", "component.activate", "browser.visibility"]);
    assert_eq!(h.args("component.create")[0], &json!({"name": "Spur gear z24 m1.5", "parent": 0, "grounded": false}));
    let sketch = h.sketches()[0];
    assert_eq!((sketch["name"].clone(), sketch["component"].clone(), sketch["plane"].clone()), (json!("Spur gear z24 m1.5 profile"), json!(1), json!({"type": "origin", "name": "XY"})));
    // Per tooth: two flanks, each a straight foot, a fillet and a curve, and two lands; then the bore.
    let curves = sketch["sketch"]["curves"].as_array().unwrap();
    let count = |kind: &str| curves.iter().filter(|c| c["type"] == json!(kind)).count();
    assert_eq!((count("spline"), count("circle")), (48, 1));
    assert_eq!(count("arc"), 24 * 4, "tip land, root land and two fillets a tooth");
    assert!(curves.iter().all(|c| c["fixed"] == json!(true)));
    let extrude = h.args("solid.extrude")[0];
    assert_eq!(extrude, &json!({"sketch": 3, "distance": 8.0, "operation": "new", "name": "Spur gear z24 m1.5", "body_name": "Spur gear z24 m1.5"}));
    assert_eq!(h.args("component.activate")[0], &json!({"component": "root"}));
    assert_eq!(out["body"], json!("Spur gear z24 m1.5"));
    assert_eq!(out["components"], json!(["Spur gear z24 m1.5"]));
    assert_eq!(out["pitch_diameter_mm"], json!(36.0));
    assert_eq!(out["fit"]["backlash_mm"], json!(0.0));
    // Nothing is placed or joined: one gear on XY stays where it is drawn.
    assert!(h.args("occurrence.move").is_empty() && h.args("joint.as_built").is_empty());
}

#[test]
fn a_mating_gear_is_placed_in_mesh_and_geared_to_the_first() {
    let mut h = Fake::default();
    let out = build(&mut h, "spur", json!({"teeth": 20, "mate_teeth": 30, "plane": "XZ"})).unwrap();
    assert_eq!(out["components"], json!(["Spur gear z20 m2", "Spur gear z30 m2"]));
    assert_eq!(out["centre_distance_mm"], json!(50.0));
    assert_eq!(out["ratio"], json!(1.5));
    // Printing is the default fit: 0.1 mm off every tooth.
    assert_eq!(out["fit"], json!({"made_by": "print", "backlash_mm": 0.1, "bore_clearance_mm": 0.2}));
    let moves = h.args("occurrence.move");
    assert_eq!(moves.len(), 2, "both parts are laid on XZ, the mate also moved out");
    // On XZ the axis is along Y, the set's x along X: the mate sits 50 out on X.
    let m: Vec<f64> = moves[1]["to_matrix"].as_array().unwrap().iter().map(|v| v.as_f64().unwrap()).collect();
    assert_eq!((m[3], m[7], m[11]), (50.0, 0.0, 0.0));
    assert_eq!((m[2], m[6], m[10]), (0.0, 1.0, 0.0), "its axis along Y");
    let joints = h.args("joint.as_built");
    assert_eq!(joints.len(), 2);
    assert_eq!(joints[0]["type"], json!("revolute"));
    assert_eq!((joints[0]["a"].clone(), joints[0]["b"].clone()), (json!(0), json!(2)), "from the design to the gear's placement");
    let gear = h.args("joint.gear")[0];
    assert_eq!((gear["a"].clone(), gear["b"].clone()), (json!("Spur gear z20 m2 axis"), json!("Spur gear z30 m2 axis")));
    assert_eq!((gear["ra"].clone(), gear["rb"].clone()), (json!(20.0), json!(30.0)));
    assert_eq!(out["joints"], json!(["Spur gear z20 m2 axis", "Spur gear z30 m2 axis"]));
    // Without joints the parts are only placed.
    let mut h = Fake::default();
    build(&mut h, "spur", json!({"mate_teeth": 30, "joints": false})).unwrap();
    assert!(h.args("joint.as_built").is_empty() && h.args("joint.gear").is_empty());
    // Two gears of the same teeth have names of their own.
    let mut h = Fake::default();
    let out = build(&mut h, "spur", json!({"mate_teeth": 20})).unwrap();
    assert_eq!(out["components"], json!(["Spur gear z20 m2", "Spur gear z20 m2 mate"]));
    // Both parts go into the design, not the second into the first, which is active by then.
    assert!(h.args("component.create").iter().all(|c| c["parent"] == json!(0)));
}

#[test]
fn helical_and_herringbone_gears_are_swept_with_a_twist() {
    let mut h = Fake::default();
    let out = build(&mut h, "helical", json!({"helix_angle": 30, "hand": "left", "thickness": 20, "mate_teeth": 40})).unwrap();
    let sweeps = h.args("solid.sweep");
    assert_eq!(sweeps.len(), 2);
    let t = out["lead_mm"].as_f64().unwrap();
    assert!(t > 0.0);
    assert!(sweeps[0]["twist"].as_str().unwrap().starts_with('-'), "left hand twists the other way");
    assert!(!sweeps[1]["twist"].as_str().unwrap().starts_with('-'), "the mate has the other hand");
    assert_eq!(sweeps[0]["path"], json!(["axis"]));
    assert_eq!(out["components"], json!(["Helical gear z20 m2 LH30", "Helical gear z40 m2 RH30"]));
    // The path is drawn through the axis: sketch y is the height.
    let path = h.sketches()[1];
    assert_eq!(path["plane"]["plane"]["y_dir"], json!([0.0, 0.0, 1.0]));
    assert_eq!(path["sketch"]["curves"][0]["id"], json!("axis"));

    let mut h = Fake::default();
    let out = build(&mut h, "herringbone", json!({"thickness": 20, "bore": 8, "bore_shape": "hex", "hub": 6})).unwrap();
    let sweeps = h.args("solid.sweep");
    assert_eq!(sweeps.len(), 2);
    assert_eq!((sweeps[0]["operation"].clone(), sweeps[1]["operation"].clone()), (json!("new"), json!("join")));
    assert_eq!(sweeps[1]["targets"], json!([out["body"].clone()]));
    assert_eq!((sweeps[0]["path"].clone(), sweeps[1]["path"].clone()), (json!(["up"]), json!(["down"])));
    // Both halves start at mid-width.
    assert_eq!(h.sketches()[0]["plane"]["distance"], json!("10"));
    // The hub is joined on the top face, round the hexagonal bore.
    let hub = h.args("solid.extrude")[0];
    assert_eq!((hub["operation"].clone(), hub["distance"].clone()), (json!("join"), json!(6.0)));
    let hub_sketch = h.sketches()[3];
    assert_eq!(hub_sketch["plane"]["distance"], json!("20"));
    assert_eq!(out["bore"]["shape"], json!("hex"));
    assert_eq!(out["bore"]["drawn_mm"], json!(8.2), "0.2 mm of room for a printed hole");
}

#[test]
fn inputs_are_refused_before_any_command() {
    for (entry, params, field) in [
        ("spur", json!({"teeth": 3}), "teeth"),
        ("spur", json!({"bore": 100}), "bore"),
        ("spur", json!({"mate_teeth": 3}), "mate_teeth"),
        ("spur", json!({"mate_teeth": 30, "mate_bore": 100}), "mate_bore"),
        ("spur", json!({"crowning": 1}), "crowning"),
        ("spur", json!({"bore": 5, "bore_shape": "d", "bore_flat": 9}), "bore_flat"),
        ("spur", json!({"hub": 5, "hub_diameter": 500}), "hub_diameter"),
        ("helical", json!({"helix_angle": 0}), "helix_angle"),
        ("helical", json!({"hand": "up"}), "hand"),
        ("worm-wheel", json!({"starts": 9}), "starts"),
        ("spur", json!({"fit": "custom", "backlash": 3}), "backlash"),
    ] {
        let mut h = Fake::default();
        match build(&mut h, entry, params.clone()) {
            Err(Failure::Input(f, _)) => assert_eq!(f, field, "{entry} {params}"),
            other => panic!("{entry} {params}: {other:?}"),
        }
        assert!(h.calls.is_empty(), "{entry} {params}: nothing ran");
    }
}

#[test]
fn a_shifted_pair_keeps_its_root_clearance_and_advice_can_be_followed() {
    // x = 0.8 on 20 teeth against 20: the centre distance grows by less than 0.8 modules, and
    // both gears' tips come down by the rest.
    let mut h = Fake::default();
    let out = build(&mut h, "spur", json!({"profile_shift": 0.8, "mate_teeth": 20, "fit": "exact"})).unwrap();
    let grown = out["centre_distance_mm"].as_f64().unwrap() - 40.0;
    let cut = out["tip_shortening_mm"].as_f64().unwrap();
    assert!(grown > 1.2 && grown < 1.6, "{grown}");
    assert!((cut - (1.6 - grown)).abs() < 1e-9);
    assert_eq!(out["mate"]["tip_shortening_mm"], out["tip_shortening_mm"]);
    assert!((out["tip_diameter_mm"].as_f64().unwrap() - (2.0 * (20.0 + 2.0 * 1.8) - 2.0 * cut)).abs() < 1e-9);
    // No shift, no shortening.
    let mut h = Fake::default();
    assert!(build(&mut h, "spur", json!({"mate_teeth": 20})).unwrap().get("tip_shortening_mm").is_none());
    // Six teeth: the shift that would avoid undercut points the teeth, so less is advised.
    let mut h = Fake::default();
    let out = build(&mut h, "spur", json!({"teeth": 6})).unwrap();
    let warning = out["warnings"][0].as_str().unwrap();
    assert!(warning.contains("reduces it") || warning.contains("use more teeth"), "{warning}");
    let mut h = Fake::default();
    let out = build(&mut h, "spur", json!({"teeth": 14})).unwrap();
    assert!(out["warnings"][0].as_str().unwrap().contains("A profile shift of 0.181 avoids it"), "{}", out["warnings"][0]);
}

#[test]
fn what_solidcraft_or_the_mesh_cannot_take_is_refused_by_its_own_input() {
    for (entry, params, field) in [
        // 6 teeth of module 1 at 45 degrees over 110 mm: more than four turns of twist.
        ("helical", json!({"teeth": 6, "module": 1, "helix_angle": 45, "thickness": 110}), "thickness"),
        // Five starts on q = 5: a 45 degree lead.
        ("worm-wheel", json!({"starts": 5, "diameter_factor": 5}), "starts"),
    ] {
        let mut h = Fake::default();
        match build(&mut h, entry, params.clone()) {
            Err(Failure::Input(f, _)) => assert_eq!(f, field, "{entry} {params}"),
            other => panic!("{entry} {params}: {other:?}"),
        }
        assert!(h.calls.is_empty());
    }
}

#[test]
fn a_second_gear_of_the_same_inputs_gets_names_of_its_own() {
    let mut h = Fake::default();
    let a = build(&mut h, "spur", json!({})).unwrap();
    let b = build(&mut h, "spur", json!({})).unwrap();
    assert_eq!((a["body"].clone(), b["body"].clone()), (json!("Spur gear z20 m2"), json!("Spur gear z20 m2 (2)")));
    assert_eq!(b["components"], json!(["Spur gear z20 m2 (2)"]));
}

#[test]
fn a_printed_gear_is_told_what_a_nozzle_makes_of_it() {
    // Module 0.5: finer than a 0.4 mm nozzle prints well, and its tips are thinner than a line.
    let mut h = Fake::default();
    let out = build(&mut h, "spur", json!({"module": 0.5})).unwrap();
    let warnings: Vec<&str> = out["warnings"].as_array().unwrap().iter().map(|w| w.as_str().unwrap()).collect();
    assert!(warnings.iter().any(|w| w.contains("small for a 0.4 mm nozzle")), "{warnings:?}");
    assert!(warnings.iter().any(|w| w.contains("less than one printed line")), "{warnings:?}");
    // A machined one is not.
    let mut h = Fake::default();
    assert_eq!(build(&mut h, "spur", json!({"module": 0.5, "fit": "exact"})).unwrap()["warnings"], json!([]));
    // Module 2 prints as it is.
    let mut h = Fake::default();
    assert_eq!(build(&mut h, "spur", json!({})).unwrap()["warnings"], json!([]));
    // A helical gear too narrow for its teeth to overlap along the face says so, whatever the fit.
    let mut h = Fake::default();
    let out = build(&mut h, "helical", json!({"thickness": 5, "fit": "exact"})).unwrap();
    assert!(out["warnings"][0].as_str().unwrap().contains("18.4 mm"), "{}", out["warnings"]);
    let mut h = Fake::default();
    assert_eq!(build(&mut h, "helical", json!({"fit": "exact"})).unwrap()["warnings"], json!([]));
    let mut h = Fake::default();
    assert_eq!(build(&mut h, "worm-wheel", json!({"fit": "exact"})).unwrap()["warnings"], json!([]), "a worm wheel's lean is its worm's lead");
}

#[test]
fn a_d_bore_has_the_flat_motor_shafts_have() {
    for (size, flat) in [(3.0, 2.5), (4.0, 3.5), (5.0, 4.5), (6.35, 5.85), (8.0, 7.5), (1.0, 0.75), (20.0, 19.0)] {
        let mut h = Fake::default();
        let out = build(&mut h, "spur", json!({"teeth": 60, "bore": size, "bore_shape": "d", "fit": "exact"})).unwrap();
        assert!((out["bore"]["across_flat_mm"].as_f64().unwrap() - flat).abs() < 1e-9, "{size}: {}", out["bore"]);
    }
    // One given is kept.
    let mut h = Fake::default();
    let out = build(&mut h, "spur", json!({"bore": 5, "bore_shape": "double_d", "bore_flat": 3, "fit": "exact"})).unwrap();
    assert_eq!(out["bore"]["across_flat_mm"], json!(3.0));
}

#[test]
fn a_pulley_is_a_stack_of_solids() {
    let mut h = Fake::default();
    let out = build(&mut h, "pulley", json!({"bore": 5, "fit": "exact"})).unwrap();
    // GT2, 20 teeth: 12.73 pitch and 12.22 outside; a 6 mm belt between two flanges.
    assert!((out["pitch_diameter_mm"].as_f64().unwrap() - 12.732395).abs() < 1e-6);
    assert!((out["outside_diameter_mm"].as_f64().unwrap() - 12.224395).abs() < 1e-6);
    assert_eq!((out["face_width_mm"].clone(), out["height_mm"].clone()), (json!(7.0), json!(10.5)));
    // The plain parts first (lower flange, core, the upper flange's slope and rim), the teeth last.
    assert_eq!(h.features(), [
        "Pulley GT2 2 mm z20 lower flange profile", "Pulley GT2 2 mm z20 lower flange", "Pulley GT2 2 mm z20 core profile", "Pulley GT2 2 mm z20 core",
        "Pulley GT2 2 mm z20 upper flange foot", "Pulley GT2 2 mm z20 upper flange top", "Pulley GT2 2 mm z20 upper flange slope",
        "Pulley GT2 2 mm z20 upper flange profile", "Pulley GT2 2 mm z20 upper flange", "Pulley GT2 2 mm z20 teeth profile", "Pulley GT2 2 mm z20 teeth",
    ]);
    let kinds: Vec<&str> = h.timeline.iter().filter(|f| f.kind != "sketch").map(|f| f.kind.as_str()).collect();
    assert_eq!(kinds, ["solid.extrude", "solid.extrude", "solid.loft", "solid.extrude", "solid.extrude"]);
    assert_eq!(h.bodies().len(), 1, "one body, which the later solids join");
    // The core and the teeth start on the lower flange, and the slope rises as far as it stands
    // out: 45 degrees.
    let plane = |i: usize| h.timeline[i].args["plane"]["distance"].clone();
    assert_eq!((plane(2), plane(9)), (json!("1"), json!("1")));
    assert_eq!((plane(4), plane(5), plane(7)), (json!("8"), json!("9.5"), json!("9.5")));
    // Twenty grooves in the teeth's profile, a ring round the core; the bore is in the core.
    let curves = h.timeline[9].args["sketch"]["curves"].as_array().unwrap();
    assert_eq!(curves.iter().filter(|c| c["type"] == json!("circle")).count(), 1);
    assert_eq!(curves.len() - 1, 20 * 6, "a bottom, two flanks, two roundings and a land for each groove");
    assert_eq!(h.timeline[2].args["sketch"]["curves"].as_array().unwrap().len(), 2, "the core's circle and the bore");
    // A pulley of many teeth has sharp ones: four curves a groove.
    let mut big = Fake::default();
    build(&mut big, "pulley", json!({"teeth": 100, "flanges": "none"})).unwrap();
    assert_eq!(big.timeline[0].args["sketch"]["curves"].as_array().unwrap().len(), 100 * 4);
    let mut big = Fake::default();
    assert!(matches!(build(&mut big, "pulley", json!({"teeth": 151})), Err(Failure::Input("teeth", _))));
    // Without flanges it is one extrude, wider to keep the belt on.
    let mut h = Fake::default();
    let out = build(&mut h, "pulley", json!({"flanges": "none", "belt": "htd_5m", "belt_width": 15})).unwrap();
    assert_eq!(h.features(), ["Pulley HTD 5M z20 profile", "Pulley HTD 5M z20"]);
    assert_eq!((out["face_width_mm"].clone(), out["flange_diameter_mm"].clone()), (json!(20.0), Value::Null));
    // Too few teeth for the belt to bend round.
    let mut h = Fake::default();
    assert!(matches!(build(&mut h, "pulley", json!({"teeth": 9})), Err(Failure::Input("teeth", _))));
    assert!(h.calls.is_empty());
}

#[test]
fn mechanisms_are_parts_in_their_places() {
    // A ratchet and its pawl, each turning on its own axis.
    let mut h = Fake::default();
    let out = build(&mut h, "ratchet", json!({})).unwrap();
    assert_eq!(out["components"], json!(["Ratchet z16 d50", "Pawl z16 d50"]));
    let pivot: Vec<f64> = out["pawl"]["pivot_mm"].as_array().unwrap().iter().map(|v| v.as_f64().unwrap()).collect();
    let m = h.placement(h.comps[1].placed[0].0).unwrap();
    assert!((m[3] - pivot[0]).abs() < 1e-6 && (m[7] - pivot[1]).abs() < 1e-6, "the pawl is drawn about its pivot and put there");
    assert!(pivot[0].hypot(pivot[1]) > 25.0 + 4.0, "outside the teeth");
    assert_eq!(h.joints.len(), 2);
    assert!(h.links.is_empty(), "a pawl is not geared to its wheel");
    // A Geneva drive: the wheel a centre distance away, over the driver's base.
    let mut h = Fake::default();
    let out = build(&mut h, "geneva", json!({"fit": "exact"})).unwrap();
    assert_eq!((out["crank_radius_mm"].clone(), out["pin_diameter_mm"].clone(), out["step_deg"].clone()), (json!(20.0), json!(4.0), json!(60.0)));
    let m = h.placement(h.comps[1].placed[0].0).unwrap();
    assert_eq!((m[3], m[7]), (40.0, 0.0));
    assert!((m[11] - 3.1).abs() < 1e-9, "the base and a gap under the wheel");
    assert_eq!(h.features(), ["Geneva driver 6 slots c40 base profile", "Geneva driver 6 slots c40 base", "Geneva driver 6 slots c40 pin profile", "Geneva driver 6 slots c40 pin and disc", "Geneva wheel 6 slots c40 profile", "Geneva wheel 6 slots c40"]);
    // A sprocket for a half-inch chain.
    let mut h = Fake::default();
    let out = build(&mut h, "sprocket", json!({"fit": "exact"})).unwrap();
    assert!((out["pitch_diameter_mm"].as_f64().unwrap() - 73.136385).abs() < 1e-5);
    assert_eq!(out["thickness_mm"], json!(7.2075));
    for (entry, params, field) in [
        ("ratchet", json!({"tooth_height": 20}), "tooth_height"),
        ("geneva", json!({"pin_diameter": 9}), "pin_diameter"),
        ("geneva", json!({"driver_bore": 12}), "driver_bore"),
        ("sprocket", json!({"chain": "custom", "roller_diameter": 12}), "roller_diameter"),
        ("sprocket", json!({"thickness": 9}), "thickness"),
    ] {
        let mut h = Fake::default();
        match build(&mut h, entry, params.clone()) {
            Err(Failure::Input(f, _)) => assert_eq!(f, field, "{entry} {params}"),
            other => panic!("{entry} {params}: {other:?}"),
        }
        assert!(h.calls.is_empty(), "{entry} {params}");
    }
}

#[test]
fn a_planetary_gearbox_turns_its_planets_on_their_carriers() {
    let mut h = Fake::default();
    let out = build(&mut h, "planetary-gearbox", json!({"stages": 2})).unwrap();
    assert_eq!((out["ratio_per_stage"].clone(), out["ratio"].clone()), (json!(5.0), json!(25.0)));
    assert_eq!(out["components"], json!(["Gearbox ring z12/18/48 m1.5", "Gearbox sun z12/18/48 m1.5", "Gearbox planet z12/18/48 m1.5", "Gearbox output z12/18/48 m1.5", "Gearbox carrier z12/18/48 m1.5"]));
    // One planet part placed six times: three in each stage.
    let placed: Vec<usize> = h.comps.iter().map(|c| c.placed.len()).collect();
    assert_eq!(placed, [1, 1, 6, 1, 1]);
    // The ring is held; the sun and both carriers turn in the design; each planet turns on the
    // carrier of its stage.
    let joints = h.args("joint.as_built");
    assert_eq!(joints.len(), 1 + 1 + 2 + 6);
    assert_eq!((joints[0]["type"].clone(), joints[0]["a"].clone()), (json!("rigid"), json!(0)));
    let carrier = |stage: usize| if stage == 0 { h.comps[4].placed[0].0 } else { h.comps[3].placed[0].0 };
    let on: Vec<u64> = joints.iter().filter(|j| j["a"] != json!(0)).map(|j| j["a"].as_u64().unwrap()).collect();
    assert_eq!(on, [carrier(0), carrier(0), carrier(0), carrier(1), carrier(1), carrier(1)]);
    // A carrier follows its sun the same way, 12 / 60 as far; a planet turns back 12 x 48 / (18 x 60).
    let links = h.args("joint.gear");
    assert_eq!(links.len(), 2 + 6);
    assert_eq!((links[0]["ra"].clone(), links[0]["rb"].clone(), links[0]["internal"].clone()), (json!(12.0), json!(60.0), json!(true)));
    assert_eq!((links[1]["ra"].clone(), links[1]["rb"].clone(), links[1]["internal"].clone()), (json!(576.0), json!(1080.0), json!(false)));
    // The second stage is driven by the first carrier, which bears its sun.
    assert_eq!(links[4]["a"], links[0]["b"]);
    // The carrier is a plate with a hole for each planet's pin and the next sun on it; the stages
    // are a face, a gap, a plate and a gap apart.
    let plate = h.timeline.iter().find(|f| f.name == "Gearbox carrier z12/18/48 m1.5 plate profile").unwrap();
    assert_eq!(plate.args["sketch"]["curves"].as_array().unwrap().len(), 4);
    let second_stage_planet = h.placement(h.comps[2].placed[3].0).unwrap();
    assert!((second_stage_planet[11] - (8.0 + 0.3 + 4.0 + 0.3)).abs() < 1e-9);
    // Pins too thick for a planet are refused.
    let mut h = Fake::default();
    assert!(matches!(build(&mut h, "planetary-gearbox", json!({"planet_pin": 30})), Err(Failure::Input("planet_pin", _))));
    assert!(h.calls.is_empty());
}

#[test]
fn a_gear_train_alternates_compound_gears_between_two_shafts() {
    let mut h = Fake::default();
    let out = build(&mut h, "gear-train", json!({"stages": 3, "fit": "exact"})).unwrap();
    assert_eq!(out["ratio"], json!(27.0));
    assert_eq!(out["components"], json!(["Train pinion z12 m2", "Train output gear z36 m2", "Train compound gear z36/12 m2", "Train plate z12/36 m2"]));
    assert_eq!(h.comps.iter().map(|c| c.placed.len()).collect::<Vec<_>>(), [1, 1, 2, 2]);
    // The compound gears: on the second shaft at the bottom, then on the first a level up; the
    // output gear on the second, another level up.
    let at = |component: usize, placement: usize| h.placement(h.comps[component].placed[placement].0).unwrap();
    let level = 10.0 + 0.2;
    assert_eq!((at(2, 0)[3], at(2, 0)[11]), (48.0, 0.0));
    assert!((at(2, 1)[3]).abs() < 1e-9 && (at(2, 1)[11] - level).abs() < 1e-9);
    assert!((at(1, 0)[3] - 48.0).abs() < 1e-9 && (at(1, 0)[11] - 2.0 * level).abs() < 1e-9);
    // Each is geared to the one before it, 12 to 36.
    let links = h.args("joint.gear");
    assert_eq!(links.len(), 3);
    assert!(links.iter().all(|l| l["ra"] == json!(12.0) && l["rb"] == json!(36.0) && l["internal"] == json!(false)));
    assert_eq!(h.args("joint.as_built").iter().filter(|j| j["type"] == json!("rigid")).count(), 2, "the two plates are held");
    // The plates: under the gears and over them.
    assert!((at(3, 0)[11] + 4.2).abs() < 1e-9 && (at(3, 1)[11] - (3.0 * 10.0 + 2.0 * 0.2 + 0.2)).abs() < 1e-9);
    // One stage is a pair; no compound gear is made.
    let mut h = Fake::default();
    let out = build(&mut h, "gear-train", json!({"stages": 1, "frame": false})).unwrap();
    assert_eq!(out["components"], json!(["Train pinion z12 m2", "Train output gear z36 m2"]));
}

#[test]
fn a_cycloidal_reducer_turns_its_disc_on_the_eccentric() {
    let mut h = Fake::default();
    let out = build(&mut h, "cycloidal-reducer", json!({"bore": 5})).unwrap();
    assert_eq!(out["ratio"], json!(11.0));
    assert_eq!(out["components"], json!(["Reducer housing 12 pins", "Reducer disc 12 pins", "Reducer eccentric 12 pins", "Reducer output 12 pins"]));
    let occurrence = |i: usize| h.comps[i].placed[0].0;
    // The disc sits off the axis by the eccentricity, on the journal.
    assert_eq!(h.placement(occurrence(1)).unwrap()[3], 1.5);
    let joints = h.args("joint.as_built");
    assert_eq!(joints.iter().map(|j| (j["type"].as_str().unwrap(), j["a"].as_u64().unwrap(), j["b"].as_u64().unwrap())).collect::<Vec<_>>(), [
        ("rigid", 0, occurrence(0)),
        ("revolute", 0, occurrence(2)),
        ("revolute", occurrence(2), occurrence(1)),
        ("revolute", 0, occurrence(3)),
    ]);
    // On the journal the disc turns back 12 / 11 of the eccentric's turn; the output 1 / 11.
    let links = h.args("joint.gear");
    assert_eq!((links[0]["ra"].clone(), links[0]["rb"].clone()), (json!(12.0), json!(11.0)));
    assert_eq!((links[1]["ra"].clone(), links[1]["rb"].clone()), (json!(1.0), json!(11.0)));
    // Each output pin's hole is the pin and twice the eccentricity, with the fit's clearance.
    assert_eq!(out["output"]["hole_diameter_mm"], json!(8.2));
    for (params, field) in [(json!({"bore": 12}), "bore"), (json!({"output_pins": 20}), "output_pins"), (json!({"output_diameter": 90}), "output_diameter"), (json!({"eccentricity": 4}), "eccentricity")] {
        let mut h = Fake::default();
        match build(&mut h, "cycloidal-reducer", params.clone()) {
            Err(Failure::Input(f, _)) => assert_eq!(f, field, "{params}"),
            other => panic!("{params}: {other:?}"),
        }
        assert!(h.calls.is_empty(), "{params}");
    }
}

/// Other values for a field than its default: every choice, the other state of a flag, and for a
/// number a few that turn options on (a bore, a mate, a hub) or stay near the default.
fn other_values(field: &schema::Field) -> Vec<Value> {
    match &field.ty {
        schema::Ty::Choice { options, .. } => options.iter().map(|o| json!(o.value)).collect(),
        schema::Ty::Flag { default } => vec![json!(!default)],
        schema::Ty::Int { default, min, max } => [*min, default + 1, 20, 30].iter().filter(|v| (*min..=*max).contains(v) && *v != default).map(|v| json!(v)).collect(),
        schema::Ty::Num { default, min, max, open } => [0.0, 0.05, 0.3, 3.0, 5.0, 8.0, default * 1.5, default * 0.5]
            .iter()
            .filter(|v| **v <= *max && (if *open { **v > *min } else { **v >= *min }) && **v != *default)
            .map(|v| json!(v))
            .collect(),
        schema::Ty::Pick { .. } => Vec::new(),
    }
}

#[test]
fn every_input_of_every_entry_can_change_without_the_plugin_failing() {
    // An entry reads only inputs it declares (reading another is a bug that stops the plugin),
    // whatever branch the inputs take: each input alone, and with everything optional turned on.
    // An input may be refused; nothing may panic, and a refusal sends no command.
    let mut runs = 0;
    for entry in entries::all() {
        let mut everything = serde_json::Map::new();
        for field in &entry.fields {
            let on = match &field.ty {
                schema::Ty::Num { default, max, .. } if *default == 0.0 && *max >= 5.0 => Some(json!(5.0)),
                schema::Ty::Int { default: 0, max, .. } if *max >= 20 => Some(json!(20)),
                schema::Ty::Flag { .. } => Some(json!(true)),
                _ => None,
            };
            if let Some(value) = on {
                everything.insert(field.key.to_owned(), value);
            }
        }
        let mut bases = vec![json!({}), Value::Object(everything)];
        // With a bore, so that its shape and flat show.
        for key in ["bore", "sun_bore"] {
            if entry.field(key).is_some() {
                bases.push(json!({key: 6.0, "teeth": 40}));
            }
        }
        for base in bases {
            let base = if entry.field("teeth").is_none() { base.as_object().map(|m| m.iter().filter(|(k, _)| *k != "teeth").map(|(k, v)| (k.clone(), v.clone())).collect::<serde_json::Map<_, _>>()).map_or(base.clone(), Value::Object) } else { base };
            for field in &entry.fields {
                for value in other_values(field) {
                    let mut params = base.clone();
                    params[field.key] = value;
                    let mut h = Fake::default();
                    match build(&mut h, entry.name, params.clone()) {
                        Ok(out) => assert!(out["components"].as_array().is_some_and(|c| !c.is_empty()), "{} {params}", entry.name),
                        Err(Failure::Input(..)) => assert!(h.calls.is_empty(), "{} {params}: refused after {:?}", entry.name, h.names()),
                        Err(other) => panic!("{} {params}: {other:?}", entry.name),
                    }
                    runs += 1;
                }
            }
        }
    }
    assert!(runs > 900, "{runs}");
}
