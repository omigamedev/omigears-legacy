//! Writes `package/plugin.json` from the entries' declarations ([`crate::schema`]).

use crate::schema::{Entry, Field, Ty, DESCRIPTION};
use serde_json::{json, Value};

/// The manifest as text. `entries` in menu order; `commands` the host commands the plugin may
/// call. A field that two entries or more write the same way is defined once, under `$defs`, and
/// referred to; what places it in a form (its heading, its condition) stays with each use.
/// Properties are written one a line, in declared order (SolidCraft draws them in that order),
/// and without indentation: SolidCraft reads at most 64 KiB of manifest.
pub fn manifest(entries: &[Entry], commands: &[&str], hooks: bool) -> String {
    let form = |field: &Field| format!("{} {}", field.key, field.base());
    let mut counts: Vec<(String, usize)> = Vec::new();
    for field in entries.iter().flat_map(|e| &e.fields) {
        let text = form(field);
        match counts.iter_mut().find(|(t, _)| *t == text) {
            Some((_, n)) => *n += 1,
            None => counts.push((text, 1)),
        }
    }
    let mut defs: Vec<(&'static str, Value)> = Vec::new();
    let mut texts = Vec::new();
    for entry in entries {
        let mut props = Vec::new();
        let mut required = Vec::new();
        for field in &entry.fields {
            let base = field.base();
            let often = counts.iter().any(|(t, n)| *n > 1 && *t == form(field));
            // One definition per key: the first form of it that is shared.
            let defined = defs.iter().find(|(k, _)| *k == field.key).map(|(_, d)| *d == base);
            let mut v = if often && defined != Some(false) {
                if defined.is_none() {
                    defs.push((field.key, base));
                }
                json!({"$ref": format!("#/$defs/{}", field.key)})
            } else {
                base
            };
            if let Some(o) = v.as_object_mut() {
                o.extend(field.placing());
            }
            if matches!(field.ty, Ty::Pick { .. }) {
                required.push(field.key);
            }
            props.push(format!("{}: {v}", json!(field.key)));
        }
        let job = if entry.job { ", \"job\": true" } else { "" };
        let effect = if entry.read { "read" } else { "edit" };
        let slots = json!([{"kind": "menu", "name": entry.title}, {"kind": "ribbon", "name": entry.ribbon}]);
        let mut text = format!("{{\"name\": {}, \"effect\": {}{job},\n\"slots\": {slots},\n", json!(entry.name), json!(effect));
        text.push_str(&format!("\"input_schema\": {{\"type\": \"object\", \"x-solidcraft-icon\": {}", json!(entry.icon)));
        if !entry.read {
            // Edit gear's record of the gear being changed travels as `op`, a number in a string.
            let op = json!({"type": "string", "pattern": "^[0-9]+$"});
            text.push_str(&format!(", \"x-solidcraft-field-order\": \"declared\", \"x-solidcraft-sections\": \"collapsible\", \"additionalProperties\": {op}"));
        }
        text.push_str(&format!(",\n\"properties\": {{\n{}\n}}", props.join(",\n")));
        if !required.is_empty() {
            text.push_str(&format!(",\n\"required\": {}", json!(required)));
        }
        text.push_str("}}");
        texts.push(text);
    }
    let mut capabilities = vec!["commands@0.2", "storage@0.1", "forms@0.1"];
    if hooks {
        capabilities.push("dialog@0.1");
    }
    let defs: Vec<String> = defs.iter().map(|(key, def)| format!("{}: {def}", json!(key))).collect();
    let mut out = String::from("{\n");
    for (key, value) in [
        ("id", json!("omigears")),
        ("name", json!("OmiGears")),
        ("version", json!(env!("CARGO_PKG_VERSION"))),
        ("description", json!(DESCRIPTION)),
        ("min_host_version", json!("0.50.0")),
        ("capabilities", json!(capabilities)),
        ("updates", json!({"github": "omigamedev/omigears"})),
    ] {
        out.push_str(&format!("{}: {value},\n", json!(key)));
    }
    out.push_str(&format!("\"$defs\": {{\n{}\n}},\n", defs.join(",\n")));
    out.push_str("\"runtime\": {\n\"module\": \"omigears.wasm\",\n");
    out.push_str(&format!("\"commands\": {},\n", json!(commands)));
    out.push_str("\"data_format\": 1,\n");
    out.push_str("\"limits\": {\"fuel\": 10000000000, \"memory_mib\": 64, \"deadline_ms\": 30000},\n");
    // One ribbon button for each group, its menu listing the group's entries in their order.
    let mut groups: Vec<(&str, Vec<&str>)> = Vec::new();
    for entry in entries {
        match groups.iter_mut().find(|(label, _)| *label == entry.group) {
            Some((_, names)) => names.push(entry.name),
            None => groups.push((entry.group, vec![entry.name])),
        }
    }
    let groups: Vec<String> = groups.iter().map(|(label, names)| json!({"label": label, "icon": group_icon(label), "entries": names}).to_string()).collect();
    out.push_str(&format!("\"ribbon_groups\": [{}],\n", groups.join(",\n")));
    out.push_str(&format!("\"entries\": [\n{}\n]\n}}\n}}\n", texts.join(",\n")));
    out
}

fn group_icon(label: &str) -> &'static str {
    if label == "Gears" {
        "icons/gears.svg"
    } else {
        "icons/drives.svg"
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::schema::{above, choice, flag, int, num, opt, When, FAR};

    fn sample() -> Entry {
        Entry {
            name: "sample",
            title: "Sample gear",
            ribbon: "Sample",
            group: "Gears",
            icon: "icons/spur.svg",
            job: false,
            read: false,
            fields: vec![
                int("teeth", "Teeth", 20, 6, 150),
                num("module", "Module (mm)", 2.0, 0.1, 50.0),
                above("thickness", "Face width (mm)", 10.0, 0.0, FAR),
                num("bore", "Bore (mm, 0 = none)", 0.0, 0.0, FAR),
                choice("bore_shape", "Bore shape", "round", &[opt("round", "Round"), opt("hex", "Hexagon")]).when(When::NonZero("bore")),
                flag("joints", "Joints", true).section("Options"),
            ],
        }
    }

    #[test]
    fn the_manifest_is_json_with_shared_fields_defined_once() {
        let twin = Entry { name: "twin", title: "Twin gear", ribbon: "Twin", group: "Gear drives", job: true, fields: vec![int("teeth", "Teeth", 20, 6, 150), int("mate_teeth", "Mate", 0, 0, 150)], ..sample() };
        let text = manifest(&[sample(), twin], &["solid.extrude", "timeline.add"], false);
        let m: Value = serde_json::from_str(&text).unwrap_or_else(|e| panic!("{e}\n{text}"));
        assert_eq!(m["version"], json!(env!("CARGO_PKG_VERSION")));
        assert_eq!(m["$defs"]["teeth"], json!({"type": "integer", "title": "Teeth", "default": 20, "minimum": 6, "maximum": 150}));
        assert_eq!(m["$defs"].as_object().unwrap().len(), 1, "only what two entries share");
        let entries = m["runtime"]["entries"].as_array().unwrap();
        assert_eq!(entries.len(), 2);
        let (a, b) = (&entries[0], &entries[1]);
        assert_eq!((a["name"].clone(), a.get("job"), b["job"].clone()), (json!("sample"), None, json!(true)));
        assert_eq!(a["slots"], json!([{"kind": "menu", "name": "Sample gear"}, {"kind": "ribbon", "name": "Sample"}]));
        let props = &a["input_schema"]["properties"];
        assert_eq!(props["teeth"], json!({"$ref": "#/$defs/teeth"}));
        assert_eq!(props["thickness"], json!({"type": "number", "title": "Face width (mm)", "default": 10, "exclusiveMinimum": 0, "maximum": 10000}));
        assert_eq!(props["bore_shape"]["x-solidcraft-visible-when"], json!({"not": {"field": "bore", "eq": 0}}));
        assert_eq!(props["joints"]["x-solidcraft-section"], json!("Options"));
        // Declared order is the form's order: the text keeps it.
        let at = |key: &str| text.find(&format!("\n\"{key}\":")).unwrap_or_else(|| panic!("no {key}"));
        let order = ["teeth", "module", "thickness", "bore", "bore_shape", "joints"];
        assert!(order.windows(2).all(|w| at(w[0]) < at(w[1])));
        assert_eq!(m["runtime"]["ribbon_groups"], json!([{"label": "Gears", "icon": "icons/gears.svg", "entries": ["sample"]}, {"label": "Gear drives", "icon": "icons/drives.svg", "entries": ["twin"]}]));
        assert_eq!(m["runtime"]["commands"], json!(["solid.extrude", "timeline.add"]));
        assert_eq!(a["input_schema"]["additionalProperties"]["pattern"], json!("^[0-9]+$"));
    }

    #[test]
    fn a_reading_entry_takes_a_pick_and_nothing_else() {
        let edit = Entry {
            name: "edit",
            title: "Edit gear",
            ribbon: "Edit gear",
            group: "Gears",
            icon: "icons/edit.svg",
            job: false,
            read: true,
            fields: vec![crate::schema::pick("gear", "Gear", &["body", "face"]).help("The gear to change")],
        };
        let m: Value = serde_json::from_str(&manifest(&[edit], &[], true)).unwrap();
        let e = &m["runtime"]["entries"][0];
        assert_eq!(e["effect"], json!("read"));
        assert_eq!(e["input_schema"]["required"], json!(["gear"]));
        assert_eq!(e["input_schema"]["properties"]["gear"]["x-solidcraft-selection"], json!({"version": 1, "accept": ["body", "face"]}));
        assert!(e["input_schema"].get("additionalProperties").is_none());
        assert!(m["capabilities"].as_array().unwrap().contains(&json!("dialog@0.1")));
    }
}
