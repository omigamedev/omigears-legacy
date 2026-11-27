//! Runs the packaged OmiGears plugin inside SolidCraft's real Wasm runtime with a
//! recording host, so manifest parsing, sandbox limits and host calls are exercised.
use craft_plugin::{CommandSchema, Effect, FileGrant, PluginHost, Result};
use serde_json::{json, Value};
use std::path::Path;

/// Offers the commands the manifest lists and records every call. It answers `{"ok": true}`,
/// with no sketch ids or body names, so the plugin falls back to the names it asked for.
#[derive(Default)]
struct Recorder { commands: Vec<String>, calls: Vec<(String, Value)>, log: Vec<String>, committed: bool, rolled_back: bool }

impl PluginHost for Recorder {
    fn command_catalog(&self) -> Vec<CommandSchema> {
        self.commands
            .iter()
            .map(|n| {
                let effect = if n == "document.inspect" { Effect::Read } else { Effect::Edit };
                CommandSchema { name: n.clone(), input_schema: json!({"type":"object"}), output_schema: json!({}), effect, group: None }
            })
            .collect()
    }
    fn run_command(&mut self, name: &str, args: &Value) -> Result<Value> { self.calls.push((name.into(), args.clone())); Ok(json!({"ok": true})) }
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
    let manifest = craft_plugin::parse_manifest(&manifest_bytes, "omigears").expect("manifest parses");
    let commands: Vec<String> = manifest.runtime.as_ref().expect("runtime").commands.iter().cloned().collect();
    let wasm = std::fs::read(dir.join("omigears.wasm")).expect("component");
    let cases = [
        ("spur", "defaults", json!({})),
        ("spur", "bad: 3 teeth", json!({"teeth": 3})),
        ("helical", "LH 30deg on YZ, bore", json!({"helix_angle": 30, "hand": "left", "plane": "YZ", "bore": 10, "thickness": 20})),
        ("herringbone", "defaults, bore 8", json!({"bore": 8})),
        ("bevel", "20:40, bore 8", json!({"teeth": 20, "mate_teeth": 40, "bore": 8})),
        ("bevel", "bad: face too wide", json!({"face_width": 500})),
        ("worm", "1 start, defaults", json!({})),
        ("worm", "6 starts, LH on XZ, 40 turns", json!({"starts": 6, "hand": "left", "plane": "XZ", "length": 1507.9})),
        ("worm-wheel", "30 teeth for 1-start worm", json!({"teeth": 30})),
        ("rack", "defaults (with 16-tooth pinion)", json!({})),
        ("rack", "500 teeth, pinion bore 8", json!({"teeth": 500, "pinion_teeth": 24, "pinion_bore": 8})),
        ("rack", "bad: pinion bore too big", json!({"pinion_bore": 100})),
        ("hypoid", "gear, bore 12", json!({"member": "gear", "bore": 12})),
        ("hypoid", "pinion", json!({"member": "pinion"})),
        ("hypoid", "bad: offset 40", json!({"offset": 40})),
        ("internal", "60 teeth", json!({})),
        ("internal", "300 teeth", json!({"teeth": 300, "module": 1})),
        ("planetary", "12/18/48 x3, bores", json!({"sun_bore": 5, "planet_bore": 4})),
        ("planetary", "24/12/48 x12? (collide)", json!({"sun_teeth": 24, "planet_teeth": 12, "planets": 12})),
        ("planetary", "30/15/60 x5", json!({"sun_teeth": 30, "planet_teeth": 15, "planets": 5})),
        ("spur", "10 teeth, shift 0.45, fillet 0.38, relief 0.04", json!({"teeth": 10, "profile_shift": 0.45, "root_fillet": 0.38, "tip_relief": 0.04})),
        ("spur", "crowned 0.05, bore 8", json!({"crowning": 0.05, "bore": 8})),
        ("spur", "bad: crowning 1", json!({"crowning": 1})),
        ("helical", "shift 0.3, fillet, relief", json!({"profile_shift": 0.3, "root_fillet": 0.38, "tip_relief": 0.04})),
        ("rack", "pinion 10 shifted 0.5", json!({"pinion_teeth": 10, "profile_shift": 0.5, "root_fillet": 0.3})),
        ("planetary", "filleted and relieved", json!({"root_fillet": 0.38, "tip_relief": 0.05})),
        ("cycloidal", "60:10 pair", json!({})),
        ("cycloidal", "bad: 3 teeth", json!({"mate_teeth": 3})),
        ("cycloidal-drive", "defaults", json!({})),
        ("cycloidal-drive", "bore 10, 6 output holes", json!({"disc_bore": 10, "output_holes": 6, "output_pin_diameter": 4, "output_circle_diameter": 34})),
        ("cycloidal-drive", "bad: eccentricity 10", json!({"eccentricity": 10})),
        // The largest inputs the forms allow: fuel, memory and the 1 MiB a command may carry.
        ("spur", "max: 150 teeth, 40 points, crowned, filleted, relieved", json!({"teeth": 150, "flank_points": 40, "crowning": 0.2, "root_fillet": 0.38, "tip_relief": 0.2, "module": 2})),
        ("internal", "max: 300 teeth, 40 points", json!({"teeth": 300, "module": 1, "flank_points": 40})),
        ("cycloidal", "max: 300:300, 40 points", json!({"teeth": 300, "mate_teeth": 300, "flank_points": 40})),
        ("cycloidal-drive", "max: 60 pins, 200 points per lobe", json!({"pins": 60, "pin_circle_diameter": 600, "pin_diameter": 10, "eccentricity": 2, "lobe_points": 200})),
        ("planetary", "max: 10 planets of 60 round a 150-tooth sun, 40 points", json!({"sun_teeth": 150, "planet_teeth": 60, "planets": 10, "flank_points": 40})),
        ("rack", "max: 500 teeth and a 150-tooth pinion, 40 points", json!({"teeth": 500, "pinion_teeth": 150, "flank_points": 40})),
    ];
    for (entry, label, params) in cases {
        let label = format!("{entry} {label}");
        let host = Recorder { commands: commands.clone(), ..Recorder::default() };
        let (host, result) = craft_plugin_wasm::run(host, &manifest, &wasm, entry, &params);
        let mut summary: Vec<String> = host.calls.iter().map(|(c, a)| match a.get("points") {
            Some(p) => format!("{c}({} pts)", p.as_array().map_or(0, |v| v.len())),
            None if c == "solid.loft" => format!("{c}({} sections)", a["sections"].as_array().map_or(0, |v| v.len())),
            None if c == "solid.sweep" => format!("{c}({} {})", a["operation"], a.get("twist").or(a.get("scale")).unwrap_or(&json!(""))),
            None if c == "solid.coil" => format!("{c}(pitch {} height {} clockwise {})", a["pitch"], a["height"], a["clockwise"]),
            None if c == "solid.extrude" => format!("{c}({})", a["operation"]),
            None => c.clone(),
        }).collect();
        let largest = host.calls.iter().map(|(_, a)| a.to_string().len()).max().unwrap_or(0);
        println!("== {label}: committed={} rolled_back={} largest call {} KiB", host.committed, host.rolled_back, largest / 1024);
        summary.dedup();
        println!("   calls ({}): {}", host.calls.len(), summary.join(" -> "));
        match result {
            Ok(v) => {
                let keep = ["body", "bodies", "ratio_ring_fixed", "ratio", "tip_diameter_mm", "crowning_mm", "warnings", "pitch_diameter_mm", "twist_deg", "twist_each_half_deg", "pitch_angle_deg", "apex_distance_mm", "lead_mm", "turns", "centre_distance_mm", "helix_angle_deg", "hand", "offset_angle_deg"];
                let short: serde_json::Map<String, Value> = v.as_object().unwrap().iter().filter(|(k, _)| keep.contains(&k.as_str())).map(|(k, v)| (k.clone(), v.clone())).collect();
                println!("   result: {}", Value::Object(short));
            }
            Err(e) => println!("   error: {e:?}"),
        }
    }
    let (_, r) = craft_plugin_wasm::run(Recorder { commands, ..Recorder::default() }, &manifest, &wasm, "nope", &json!({}));
    println!("== unknown entry: {:?}", r.err());
}
