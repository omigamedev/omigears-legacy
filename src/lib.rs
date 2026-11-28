//! OmiGears, a SolidCraft plugin: gears, gear pairs and gearboxes.
//!
//! Each entry computes its parts' outlines and builds them with native sketches and features, every
//! part in a component of its own, so the result is ordinary, editable CAD.
//!
//! - [`gear`], [`tooth`], [`outline`]: the geometry. Pure math, no host calls, tested natively.
//! - [`sketch`]: a whole sketch as one `timeline.add` command.
//! - [`schema`], [`manifest`]: the forms, declared once; `package/plugin.json` is written from them.
//! - [`model`]: one run's components, placements and joints.
//! - [`bore`]: bores, hubs and fits.
//! - [`entries`]: the commands.
//! - [`edit`]: records of what each run made, and Edit gear.

pub mod bore;
pub mod edit;
pub mod entries;
pub mod gear;
pub mod manifest;
pub mod mech;
pub mod model;
pub mod outline;
pub mod schema;
pub mod sketch;
pub mod tooth;

use serde_json::Value;

/// A failure reported back to the host, mirroring the WIT `plugin-error` cases we use.
#[derive(Debug)]
pub enum Failure {
    Input(&'static str, String),
    Command(String, String),
    Cancelled,
}

/// The host calls the plugin needs. Lets the entries run in native tests with a fake host.
pub trait Host {
    fn run(&mut self, command: &str, args: Value) -> Result<Value, Failure>;
    fn progress(&mut self, fraction: f32, message: &str);
    fn cancelled(&mut self) -> bool;
    /// Asks SolidCraft to open `entry`'s form filled with `params` once this run succeeds.
    fn open_form(&mut self, entry: &str, params: &Value) -> Result<(), Failure>;
}

/// The host commands the plugin may call: the manifest's `runtime.commands`.
pub const COMMANDS: [&str; 31] = [
    "body.rename",
    "browser.visibility",
    "component.activate",
    "component.create",
    "component.delete",
    "component.list",
    "component.rename",
    "document.inspect",
    "joint.as_built",
    "joint.delete",
    "joint.drive",
    "joint.gear",
    "joint.list",
    "joint.rack_pinion",
    "occurrence.copy",
    "occurrence.move",
    "sketch.redefine",
    "sketch.replace",
    "solid.coil",
    "solid.extrude",
    "solid.loft",
    "solid.revolve",
    "solid.sweep",
    "storage.get",
    "storage.patch",
    "timeline.add",
    "timeline.delete",
    "timeline.redefine",
    "timeline.rename",
    "timeline.roll_to",
    "timeline.roll_to_end",
];

/// `package/plugin.json`, written from the entries' declarations.
pub fn plugin_json() -> String {
    let mut entries = entries::all();
    entries.push(edit::entry());
    manifest::manifest(&entries, &COMMANDS, false)
}

#[cfg(target_arch = "wasm32")]
mod component {
    wit_bindgen::generate!({ world: "command-plugin", path: "wit" });

    use super::{Failure, Host};
    use craft::plugin::types::{CommandFailure, FieldFailure, PluginError};
    use craft::plugin::{commands, control, forms, log};
    use serde_json::Value;

    /// Commands whose replies the plugin never reads. An editing command's reply can list
    /// thousands of ids: not worth parsing.
    const UNREAD: [&str; 12] = [
        "browser.visibility",
        "sketch.replace",
        "sketch.redefine",
        "timeline.redefine",
        "timeline.rename",
        "timeline.delete",
        "body.rename",
        "component.rename",
        "component.activate",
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
