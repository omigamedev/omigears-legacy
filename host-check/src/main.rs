//! Runs the packaged OmiGears plugin inside SolidCraft's real Wasm runtime with a
//! recording host, so manifest parsing, sandbox limits and host calls are exercised.
use craft_plugin::{CommandSchema, Effect, FileGrant, PluginHost, Result};
use serde_json::{json, Value};
use std::path::Path;

/// Offers the commands the manifest lists and records every call. It answers as SolidCraft does
/// where the plugin needs the answer: a new component and its placement, a copy's placement, a
/// sketch's or a feature's id and a joint's, all from one counter; no names, so the plugin keeps
/// the ones it asked for. Given a `record`, `storage.get` holds it as record 1, so a run with
/// `"op": "1"` plans the edit and then, finding none of the record's features in the design,
/// builds the gear: two builds, as an edit's.
#[derive(Default)]
struct Recorder { commands: Vec<String>, calls: Vec<(String, Value)>, log: Vec<String>, committed: bool, rolled_back: bool, record: Option<Value>, next: u64 }

impl Recorder {
    fn id(&mut self) -> u64 {
        self.next += 1;
        self.next
    }
}

impl PluginHost for Recorder {
    fn command_catalog(&self) -> Vec<CommandSchema> {
        self.commands
            .iter()
            .map(|n| {
                let reads = ["document.inspect", "component.list", "joint.list", "storage.get"].contains(&n.as_str());
                let effect = if reads { Effect::Read } else { Effect::Edit };
                CommandSchema { name: n.clone(), input_schema: json!({"type":"object"}), output_schema: json!({}), effect, group: None }
            })
            .collect()
    }
    fn run_command(&mut self, name: &str, args: &Value) -> Result<Value> {
        self.calls.push((name.into(), args.clone()));
        Ok(match (name, &self.record) {
            ("storage.get", Some(record)) => json!({"document": {"records": {"1": record}}, "read_only": false}),
            ("component.create", _) => json!({"component": self.id(), "occurrence": self.id()}),
            ("occurrence.copy", _) => json!({"occurrence": self.id()}),
            ("component.list", _) => json!({"active": 0, "components": []}),
            ("timeline.add", _) => json!({"feature": self.id(), "error": null}),
            ("joint.as_built", _) => json!({"joint": self.id()}),
            (c, _) if c.starts_with("solid.") => json!({"feature": self.id()}),
            _ => json!({"ok": true}),
        })
    }
    fn begin_transaction(&mut self) -> Result<()> { Ok(()) }
    fn commit_transaction(&mut self) -> Result<()> { self.committed = true; Ok(()) }
    fn rollback_transaction(&mut self) -> Result<()> { self.rolled_back = true; Ok(()) }
    fn granted_folders(&self) -> Vec<FileGrant> { vec![] }
    fn log(&mut self, m: &str) { self.log.push(m.into()) }
    fn progress(&mut self, _: f32, _: &str) {}
}

fn main() {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("../package");
    let manifest_bytes = std::fs::read(dir.join("plugin.json")).expect("manifest");
    println!("manifest: {} bytes of the 65536 SolidCraft reads", manifest_bytes.len());
    let manifest = craft_plugin::parse_manifest(&manifest_bytes, "omigears").expect("manifest parses");
    let commands: Vec<String> = manifest.runtime.as_ref().expect("runtime").commands.iter().cloned().collect();
    let wasm = std::fs::read(dir.join("omigears.wasm")).expect("component");
    let cases = [
        ("spur", "defaults", json!({})),
        ("spur", "bad: 3 teeth", json!({"teeth": 3})),
        ("spur", "pair, hex bore, hub", json!({"mate_teeth": 30, "bore": 8, "bore_shape": "hex", "hub": 6, "mate_bore": 8})),
        ("helical", "LH 30deg on YZ, bore", json!({"helix_angle": 30, "hand": "left", "plane": "YZ", "bore": 10, "thickness": 20})),
        ("herringbone", "defaults, bore 8", json!({"bore": 8})),
        ("bevel", "20:40 pair, bore 8", json!({"teeth": 20, "mate_teeth": 40, "bore": 8})),
        ("bevel", "bad: face too wide", json!({"face_width": 500})),
        ("worm", "1 start, defaults", json!({})),
        ("worm", "6 starts, LH on XZ, with its wheel", json!({"starts": 6, "hand": "left", "plane": "XZ", "diameter_factor": 14, "wheel_teeth": 60})),
        ("worm-wheel", "30 teeth for 1-start worm", json!({"teeth": 30})),
        ("rack", "defaults (with 16-tooth pinion)", json!({})),
        ("rack", "bad: pinion bore too big", json!({"bore": 100})),
        ("hypoid", "gear, bore 12", json!({"member": "gear", "bore": 12})),
        ("hypoid", "pinion", json!({"member": "pinion"})),
        ("hypoid", "bad: offset 40", json!({"offset": 40})),
        ("internal", "60 teeth with a 20-tooth pinion", json!({"pinion_teeth": 20})),
        ("planetary", "12/18/48 x3, bores", json!({"sun_bore": 5, "planet_bore": 4})),
        ("planetary", "24/12/48 x12? (collide)", json!({"sun_teeth": 24, "planet_teeth": 12, "planets": 12})),
        ("spur", "10 teeth, shift 0.45, fillet 0.38, relief 0.04", json!({"teeth": 10, "profile_shift": 0.45, "root_fillet": 0.38, "tip_relief": 0.04})),
        ("spur", "bad: crowning 1", json!({"crowning": 1})),
        ("cycloidal", "60:10 pair", json!({})),
        ("cycloidal", "bad: 3 teeth", json!({"mate_teeth": 3})),
        ("cycloidal-drive", "bore 10, 6 output holes", json!({"disc_bore": 10, "output_holes": 6, "output_pin_diameter": 4, "output_circle_diameter": 34})),
        ("cycloidal-drive", "bad: eccentricity 10", json!({"eccentricity": 10})),
        ("planetary-gearbox", "defaults", json!({})),
        ("gear-train", "defaults", json!({})),
        ("cycloidal-reducer", "defaults", json!({})),
        ("pulley", "defaults", json!({})),
        ("sprocket", "defaults", json!({})),
        ("ratchet", "defaults", json!({})),
        ("geneva", "defaults", json!({})),
        // The largest inputs the forms allow: fuel, memory and the 1 MiB a command may carry.
        ("spur", "max: 150 teeth and a 150-tooth mate, crowned, filleted, relieved", json!({"teeth": 150, "mate_teeth": 150, "crowning": 0.2, "root_fillet": 0.38, "tip_relief": 0.2, "module": 2})),
        ("herringbone", "max: 150:150", json!({"teeth": 150, "mate_teeth": 150, "thickness": 60})),
        ("internal", "max: 300 teeth and a 150-tooth pinion", json!({"teeth": 300, "module": 1, "pinion_teeth": 150})),
        ("cycloidal", "max: 300:300", json!({"teeth": 300, "mate_teeth": 300})),
        ("cycloidal-drive", "max: 60 pins", json!({"pins": 60, "pin_circle_diameter": 600, "pin_diameter": 10, "eccentricity": 2})),
        ("planetary", "max: 10 planets of 60 round a 150-tooth sun", json!({"sun_teeth": 150, "planet_teeth": 60, "planets": 10})),
        ("rack", "max: 500 teeth and a 150-tooth pinion", json!({"teeth": 500, "pinion_teeth": 150})),
        ("bevel", "max: 150:150", json!({"teeth": 150, "mate_teeth": 150})),
        ("bevel", "max: 150:6, bore 20", json!({"teeth": 150, "mate_teeth": 6, "bore": 20})),
        ("hypoid", "max: 150:30 gear", json!({"member": "gear", "gear_teeth": 150, "pinion_teeth": 30})),
        ("planetary-gearbox", "max: 4 stages, 10 planets of 60 round a 150-tooth sun", json!({"sun_teeth": 150, "planet_teeth": 60, "planets": 10, "stages": 4, "module": 1})),
        ("gear-train", "max: 6 stages of 150:150", json!({"pinion_teeth": 150, "gear_teeth": 150, "stages": 6})),
        ("cycloidal-reducer", "max: 60 pins, 24 output pins", json!({"pins": 60, "pin_circle_diameter": 600, "pin_diameter": 10, "eccentricity": 2, "journal": 200, "output_pins": 24})),
        ("pulley", "max: 150 teeth of T2.5", json!({"belt": "t2_5", "teeth": 150})),
        ("sprocket", "max: 200 teeth", json!({"teeth": 200})),
        ("ratchet", "max: 200 teeth", json!({"teeth": 200, "diameter": 300})),
        ("geneva", "max: 24 slots", json!({"slots": 24, "centre_distance": 200})),
        ("spur", "small: 6 teeth", json!({"teeth": 6})),
        ("cycloidal-drive", "small: 4 pins", json!({"pins": 4, "eccentricity": 1})),
    ];
    // Edits of the largest gears: the run plans the edit, then builds (see Recorder).
    let record = |entry: &str| json!({"entry": entry, "params": {}, "steps": [{"sketch": 1}, {"command": "solid.extrude", "feature": 2}]});
    let edits = [
        ("spur", "edit max: 150:150, crowned, filleted, relieved", json!({"teeth": 150, "mate_teeth": 150, "crowning": 0.2, "root_fillet": 0.38, "tip_relief": 0.2, "module": 2, "op": "1"})),
        ("internal", "edit max: 300 teeth", json!({"teeth": 300, "module": 1, "op": "1"})),
        ("cycloidal", "edit max: 300:300", json!({"teeth": 300, "mate_teeth": 300, "op": "1"})),
        ("planetary", "edit max: 10 planets of 60 round a 150-tooth sun", json!({"sun_teeth": 150, "planet_teeth": 60, "planets": 10, "op": "1"})),
        ("rack", "edit max: 500 teeth and a 150-tooth pinion", json!({"teeth": 500, "pinion_teeth": 150, "op": "1"})),
        ("bevel", "edit max: 150:150", json!({"teeth": 150, "mate_teeth": 150, "mate": true, "op": "1"})),
        ("planetary-gearbox", "edit max: 4 stages", json!({"sun_teeth": 150, "planet_teeth": 60, "planets": 10, "stages": 4, "module": 1, "op": "1"})),
    ];
    let runs = cases.into_iter().map(|(e, l, p)| (e, l, p, None)).chain(edits.into_iter().map(|(e, l, p)| (e, l, p, Some(record(e)))));
    let mut worst = (0.0_f64, 0_usize, 0_usize);
    for (entry, label, params, record) in runs {
        let label = format!("{entry} {label}");
        let host = Recorder { commands: commands.clone(), record, ..Recorder::default() };
        let start = std::time::Instant::now();
        let (host, result) = craft_plugin_wasm::run(host, &manifest, &wasm, entry, &params);
        let seconds = start.elapsed().as_secs_f64();
        let mut summary: Vec<String> = host.calls.iter().map(|(c, a)| match c.as_str() {
            "timeline.add" => format!("{c}({} curves)", a["feature"]["sketch"]["curves"].as_array().map_or(0, |v| v.len())),
            "solid.loft" => format!("{c}({} sections)", a["sections"].as_array().map_or(0, |v| v.len())),
            "solid.sweep" => format!("{c}({} {})", a["operation"], a.get("twist").or(a.get("scale")).unwrap_or(&json!(""))),
            "solid.coil" => format!("{c}(pitch {} height {} clockwise {})", a["pitch"], a["height"], a["clockwise"]),
            "solid.extrude" => format!("{c}({})", a["operation"]),
            _ => c.clone(),
        }).collect();
        let largest = host.calls.iter().map(|(_, a)| a.to_string().len()).max().unwrap_or(0);
        worst = (worst.0.max(seconds), worst.1.max(largest), worst.2.max(host.calls.len()));
        println!("== {label}: committed={} rolled_back={} largest call {} KiB, {} calls, {seconds:.2} s", host.committed, host.rolled_back, largest / 1024, host.calls.len());
        summary.dedup();
        let text = summary.join(" -> ");
        println!("   calls: {}", if text.len() > 600 { format!("{}...", &text[..600]) } else { text });
        match result {
            Ok(v) => {
                let keep = ["record", "edited", "body", "components", "ratio", "tip_diameter_mm", "warnings", "pitch_diameter_mm", "centre_distance_mm"];
                let short: serde_json::Map<String, Value> = v.as_object().unwrap().iter().filter(|(k, _)| keep.contains(&k.as_str())).map(|(k, v)| (k.clone(), v.clone())).collect();
                let text = Value::Object(short).to_string();
                println!("   result: {}", if text.len() > 500 { format!("{}...", &text[..500]) } else { text });
            }
            Err(e) => println!("   error: {e:?}"),
        }
    }
    println!("== worst: {:.2} s in the plugin, {} KiB in one call (1024 allowed), {} calls", worst.0, worst.1 / 1024, worst.2);
    let (_, r) = craft_plugin_wasm::run(Recorder { commands, ..Recorder::default() }, &manifest, &wasm, "nope", &json!({}));
    println!("== unknown entry: {:?}", r.err());
}
