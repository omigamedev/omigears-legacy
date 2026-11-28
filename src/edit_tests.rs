//! Edit gear, against the model design of `crate::tests`.

use super::*;
use crate::tests::{Fake, Feat};
use serde_json::json;
use std::f64::consts::FRAC_PI_2;

fn run(h: &mut Fake, entry: &str, params: Value) -> Value {
    execute(h, entry, &params).unwrap_or_else(|e| panic!("{entry} {params}: {e:?}"))
}

fn refused(h: &mut Fake, entry: &str, params: Value) -> &'static str {
    match execute(h, entry, &params) {
        Err(Failure::Input(field, _)) => field,
        other => panic!("{entry} {params}: {other:?}"),
    }
}

fn near(a: [f64; 3], b: [f64; 3]) {
    assert!((0..3).all(|i| (a[i] - b[i]).abs() < 1e-9), "{a:?} is not {b:?}");
}

#[test]
fn a_gear_is_recorded_and_edit_gear_reopens_its_form() {
    let mut h = Fake::default();
    let out = run(&mut h, "spur", json!({"teeth": 24, "bore": 5}));
    assert_eq!(out["record"], json!("1"));
    let record = &h.storage["records"]["1"];
    assert_eq!((record["entry"].clone(), record["v"].clone()), (json!("spur"), json!(2)));
    assert_eq!(record["params"], json!({"teeth": 24, "bore": 5}));
    assert_eq!(record["steps"], json!([{"part": 1, "occurrence": 2}, {"sketch": 3}, {"feature": 4, "command": "solid.extrude", "body": "Spur gear z24 m2"}]));
    // A second gear gets the next key.
    assert_eq!(run(&mut h, "spur", json!({}))["record"], json!("2"));
    // Edit gear, on the first one's body or one of its faces.
    for pick in [json!({"type": "body", "name": "Spur gear z24 m2"}), json!({"type": "face", "body": "Spur gear z24 m2", "index": 3})] {
        h.forms.clear();
        let out = run(&mut h, "edit", json!({"gear": [pick]}));
        assert_eq!(out, json!({"gear": "Spur gear z24 m2", "entry": "spur", "record": "1"}));
        assert_eq!(h.forms, vec![("spur".to_string(), json!({"teeth": 24, "bore": 5, "op": "1"}))]);
    }
    // A body OmiGears did not make has nothing to edit, and Edit gear needs a pick.
    h.add_later("Bracket");
    assert_eq!(refused(&mut h, "edit", json!({"gear": [{"type": "body", "name": "Bracket"}]})), "gear");
    assert_eq!(refused(&mut h, "edit", json!({})), "gear");
}

#[test]
fn an_edit_changes_the_gear_in_place() {
    let mut h = Fake::default();
    run(&mut h, "spur", json!({"teeth": 20, "bore": 5, "fit": "exact"}));
    let later = h.add_later("Bracket");
    h.forget_calls();
    // A script gives only what changes: the rest is as recorded.
    let out = run(&mut h, "spur", json!({"teeth": 24, "op": "1"}));
    assert_eq!((out["edited"].clone(), out["record"].clone()), (json!("in place"), json!("1")));
    assert_eq!(out["body"], json!("Spur gear z24 m2"));
    assert_eq!(out["bore"]["size_mm"], json!(5.0));
    assert!(out.get("failing").is_none());
    // Nothing new: the component, the sketch and the extrude are the ones there were.
    assert!(h.args("component.create").is_empty() && h.args("component.activate").is_empty());
    assert_eq!(h.features(), ["Spur gear z24 m2 profile", "Spur gear z24 m2", "Bracket"]);
    assert_eq!(h.timeline.iter().map(|f| f.id).collect::<Vec<_>>(), [3, 4, later]);
    assert_eq!(h.comps[0].name, "Spur gear z24 m2");
    assert_eq!(h.bodies()[0], ("Spur gear z24 m2".to_string(), 4));
    // The sketch took a fresh one's contents, and the extrude its new inputs under the old name.
    let replace = h.args("sketch.replace")[0];
    assert_eq!((replace["sketch"].clone(), replace["keep_ids"].clone()), (json!(3), json!(true)));
    assert_eq!(h.args("timeline.delete")[0], &json!({"feature": replace["from"]}));
    assert_eq!(h.args("sketch.redefine")[0], &json!({"sketch": 3, "flip": false, "author_path": [2], "plane": "XY", "offset": 0.0}));
    let splines = h.timeline[0].args["sketch"]["curves"].as_array().unwrap().iter().filter(|c| c["type"] == json!("spline")).count();
    assert_eq!(splines, 48, "two flanks for each of 24 teeth");
    let redefine = h.args("timeline.redefine")[0];
    assert_eq!((redefine["feature"].clone(), redefine["command"].clone(), redefine["params"]["body_name"].clone()), (json!(4), json!("solid.extrude"), json!("Spur gear z20 m2")));
    assert_eq!(redefine["params"]["sketch"], json!(3));
    // All of it with the history rolled back to before the gear, and forward again once; names
    // change when every body is back.
    let names = h.names();
    let at = |c: &str| names.iter().position(|n| *n == c).unwrap_or_else(|| panic!("no {c}"));
    assert_eq!(h.args("timeline.roll_to"), [&json!({"position": 0})]);
    assert!(at("timeline.roll_to") < at("timeline.add") && at("timeline.redefine") < at("timeline.roll_to_end") && at("timeline.roll_to_end") < at("body.rename"));
    assert_eq!(h.marker, None);
    // The record has the new inputs laid over the old ones, and the same steps.
    let record = &h.storage["records"]["1"];
    assert_eq!(record["params"], json!({"teeth": 24, "bore": 5, "fit": "exact"}));
    assert_eq!(record["steps"], json!([{"part": 1, "occurrence": 2}, {"sketch": 3}, {"feature": 4, "command": "solid.extrude", "body": "Spur gear z24 m2"}]));
}

#[test]
fn an_edit_keeps_the_gear_where_the_user_put_it() {
    let mut h = Fake::default();
    run(&mut h, "spur", json!({"mate_teeth": 30, "joints": false, "fit": "exact"}));
    // The mate (placement 6) was put 50 out. The user moves the pair: a quarter turn about Z,
    // then 100 up.
    let user = Place::about_z(FRAC_PI_2).then(&Place::shift([0.0, 0.0, 100.0]));
    let mate = place_of(&h.placement(6).unwrap());
    near(mate.at, [50.0, 0.0, 0.0]);
    h.put(2, user.matrix());
    h.put(6, mate.then(&user).matrix());
    h.forget_calls();
    run(&mut h, "spur", json!({"mate_teeth": 40, "op": "1"}));
    // The first gear stays; the mate goes to its new place in mesh, moved as the user moved the pair.
    let moves = h.args("occurrence.move");
    assert_eq!(moves.len(), 1);
    assert_eq!(moves[0]["occurrence"], json!(6));
    assert_eq!(h.placement(2), Some(user.matrix()));
    // 60 from the first gear's axis, along what the user's turn made of X.
    near(place_of(&h.placement(6).unwrap()).at, [0.0, 60.0, 100.0]);
    // The record keeps the run's own placement, so the next edit finds the user's again.
    let at = &h.storage["records"]["1"]["steps"][3]["at"];
    assert_eq!((at[3].clone(), at[7].clone(), at[11].clone()), (json!(60.0), json!(0.0), json!(0.0)));
    h.forget_calls();
    run(&mut h, "spur", json!({"mate_teeth": 30, "op": "1"}));
    near(place_of(&h.placement(6).unwrap()).at, [0.0, 50.0, 100.0]);
    // On another plane the gear is laid on it, where the user put it.
    run(&mut h, "spur", json!({"plane": "YZ", "op": "1"}));
    let first = place_of(&h.placement(2).unwrap());
    near(first.at, [0.0, 0.0, 100.0]);
    near(first.z, [0.0, 1.0, 0.0]);
}

#[test]
fn joints_are_made_again_and_turned_as_far_as_they_were() {
    let mut h = Fake::default();
    run(&mut h, "spur", json!({"mate_teeth": 30}));
    assert_eq!(h.joints.iter().map(|j| j.id).collect::<Vec<_>>(), [9, 10]);
    assert_eq!(h.storage["records"]["1"]["steps"].as_array().unwrap()[6..], [json!({"joint": 9}), json!({"joint": 10})]);
    // The user turned the gears: the first by 30 degrees, the second following.
    h.joints[0].value = 30.0;
    h.joints[1].value = -20.0;
    h.forget_calls();
    let out = run(&mut h, "spur", json!({"mate_teeth": 40, "op": "1"}));
    // The parts are read at rest and freed (the model refuses a move a joint holds), then joined
    // and turned again.
    let new: Vec<u64> = h.joints.iter().map(|j| j.id).collect();
    assert_eq!(new.len(), 2);
    assert!(!new.contains(&9) && !new.contains(&10));
    assert_eq!(h.args("joint.drive"), [&json!({"joint": 9, "value": 0}), &json!({"joint": new[0], "value": 30.0})]);
    assert_eq!(h.args("joint.delete"), [&json!({"joint": 9}), &json!({"joint": 10})]);
    assert_eq!(h.links, vec![(new[0], new[1])]);
    let gear = h.args("joint.gear")[0];
    assert_eq!((gear["ra"].clone(), gear["rb"].clone()), (json!(20.0), json!(40.0)));
    assert_eq!(out["joints"], json!(["Spur gear z20 m2 axis", "Spur gear z40 m2 axis"]));
    let names = h.names();
    let at = |c: &str| names.iter().position(|n| *n == c).unwrap();
    assert!(at("joint.delete") < at("occurrence.move") && at("occurrence.move") < at("joint.as_built"));
    let steps = h.storage["records"]["1"]["steps"].as_array().unwrap().clone();
    assert_eq!(steps[6..], [json!({"joint": new[0]}), json!({"joint": new[1]})]);
}

#[test]
fn a_part_that_takes_other_steps_is_rebuilt_in_its_component() {
    let mut h = Fake::default();
    run(&mut h, "spur", json!({"bore": 6}));
    h.add_later("Bracket");
    h.forget_calls();
    // A hub adds a sketch and an extrude.
    let out = run(&mut h, "spur", json!({"hub": 5, "op": "1"}));
    assert_eq!(out["edited"], json!("rebuilt"));
    assert!(h.args("component.create").is_empty(), "the component is kept");
    assert_eq!(h.args("timeline.delete"), [&json!({"features": [3, 4]})]);
    assert_eq!(h.args("component.activate"), [&json!({"component": 1}), &json!({"component": "root"})]);
    assert_eq!(h.features(), ["Spur gear z20 m2 profile", "Spur gear z20 m2", "Spur gear z20 m2 hub profile", "Spur gear z20 m2 hub", "Bracket"]);
    assert!(h.timeline[..4].iter().all(|f| f.component == 1));
    assert_eq!((h.marker, h.active), (None, 0));
    let steps = h.storage["records"]["1"]["steps"].as_array().unwrap().clone();
    assert_eq!(steps.len(), 5);
    assert_eq!(steps[0], json!({"part": 1, "occurrence": 2}));
    assert!(steps[1..].iter().all(|s| s.get("sketch").or_else(|| s.get("feature")).and_then(Value::as_u64).is_some_and(|id| id > 5)), "{steps:?}");
}

#[test]
fn a_mate_left_out_is_deleted_and_one_asked_for_is_made() {
    let mut h = Fake::default();
    run(&mut h, "spur", json!({"mate_teeth": 30}));
    h.forget_calls();
    let out = run(&mut h, "spur", json!({"mate_teeth": 0, "op": "1"}));
    assert_eq!(h.args("component.delete"), [&json!({"component": 5})]);
    assert_eq!((h.comps.len(), h.joints.len(), h.timeline.len()), (1, 0, 2));
    assert_eq!(out["edited"], json!("rebuilt"));
    assert_eq!(out["components"], json!(["Spur gear z20 m2"]));
    // And back: a new component, in mesh and joined.
    h.forget_calls();
    let out = run(&mut h, "spur", json!({"mate_teeth": 30, "op": "1"}));
    assert_eq!(h.args("component.create").len(), 1);
    assert_eq!((h.comps.len(), h.joints.len(), h.timeline.len()), (2, 2, 4));
    assert_eq!(out["components"], json!(["Spur gear z20 m2", "Spur gear z30 m2"]));
    near(place_of(&h.placement(h.comps[1].placed[0].0).unwrap()).at, [50.0, 0.0, 0.0]);
}

#[test]
fn the_history_marker_ends_where_it_was() {
    let mut h = Fake::default();
    run(&mut h, "spur", json!({}));
    h.add_later("Bracket");
    h.add_later("Cover");
    // After the gear and the bracket, before the cover.
    h.marker = Some(3);
    run(&mut h, "spur", json!({"teeth": 30, "op": "1"}));
    assert_eq!(h.marker, Some(3));
    // Rebuilt with two more steps: the marker is past them too.
    run(&mut h, "spur", json!({"hub": 4, "op": "1"}));
    assert_eq!(h.marker, Some(5));
    assert_eq!(h.features()[4..], ["Bracket", "Cover"]);
    // Before the gear: it stays before it. The gear's body is not there to rename, so it keeps
    // its name, by which the hub's join still finds it, until an edit finds it there.
    h.marker = Some(0);
    h.forget_calls();
    let out = run(&mut h, "spur", json!({"teeth": 36, "op": "1"}));
    assert_eq!((h.marker, out["edited"].clone()), (Some(0), json!("in place")));
    assert!(h.args("timeline.roll_to_end").is_empty() && h.args("body.rename").is_empty());
    assert_eq!(h.features()[..4], ["Spur gear z36 m2 profile", "Spur gear z36 m2", "Spur gear z36 m2 hub profile", "Spur gear z36 m2 hub"]);
    assert_eq!(h.timeline[1].body.as_deref(), Some("Spur gear z30 m2"));
    assert_eq!(h.timeline[3].args["targets"], json!(["Spur gear z30 m2"]));
    assert_eq!(h.storage["records"]["1"]["steps"][2]["body"], json!("Spur gear z30 m2"));
    h.marker = None;
    let out = run(&mut h, "spur", json!({"thickness": 12, "op": "1"}));
    assert_eq!(out["body"], json!("Spur gear z36 m2"));
    assert_eq!(h.timeline[1].body.as_deref(), Some("Spur gear z36 m2"));
    // Rebuilt with the marker before it: its new steps are after the marker too.
    h.marker = Some(0);
    run(&mut h, "spur", json!({"hub": 0, "op": "1"}));
    assert_eq!(h.marker, Some(0));
    assert_eq!(h.features(), ["Spur gear z36 m2 profile", "Spur gear z36 m2", "Bracket", "Cover"]);
}

#[test]
fn a_gear_from_before_parts_is_rebuilt_as_a_part() {
    // As 0.50.2 left it: a sketch and an extrude in the design itself, and a record of them.
    let feat = |id: u64, name: &str, kind: &str, body: Option<&str>| Feat { id, name: name.into(), component: 0, kind: kind.into(), body: body.map(str::to_owned), args: Value::Null, error: None };
    let mut h = Fake { next: 2, ..Fake::default() };
    h.timeline.push(feat(1, "Spur gear z20 m2 profile", "sketch", None));
    h.timeline.push(feat(2, "Spur gear z20 m2", "solid.extrude", Some("Spur gear z20 m2")));
    h.storage = json!({"records": {"1": {"entry": "spur", "params": {"teeth": 20, "module": 2, "flank_points": 12, "bore": 6}, "steps": [{"sketch": 1}, {"feature": 2, "command": "solid.extrude"}]}}});
    // The form opens with what the old inputs meant: drawn as given, sharp roots, no joints.
    run(&mut h, "edit", json!({"gear": [{"type": "body", "name": "Spur gear z20 m2"}]}));
    assert_eq!(h.forms[0].1, json!({"teeth": 20, "module": 2, "bore": 6, "fit": "custom", "backlash": 0.0, "clearance": 0.0, "root_fillet": 0.0, "joints": false, "op": "1"}));
    let out = run(&mut h, "spur", json!({"teeth": 22, "op": "1"}));
    assert_eq!(out["edited"], json!("rebuilt"));
    assert_eq!(h.args("timeline.delete"), [&json!({"features": [1, 2]})]);
    assert_eq!(h.comps.len(), 1);
    assert_eq!(h.features(), ["Spur gear z22 m2 profile", "Spur gear z22 m2"]);
    assert_eq!(out["fit"], json!({"made_by": "custom", "backlash_mm": 0.0, "bore_clearance_mm": 0.0}));
    let record = &h.storage["records"]["1"];
    assert_eq!(record["v"], json!(2));
    assert!(record["params"].get("flank_points").is_none());
    assert_eq!(record["steps"][0], json!({"part": 3, "occurrence": 4}));
    // What other entries' old inputs meant.
    let old = |entry: &str, params: Value| merged(&Record { entry: entry.into(), params, steps: Vec::new(), home: 0, format: 1 }, &json!({}));
    assert_eq!(old("bevel", json!({}))["mate"], json!(false));
    assert_eq!(old("cycloidal", json!({"build": "gear"}))["mate"], json!(false));
    assert_eq!(old("cycloidal", json!({}))["mate"], json!(true));
    assert_eq!(old("rack", json!({"pinion_bore": 5}))["bore"], json!(5));
    assert_eq!(old("internal", json!({"pinion_teeth": 20}))["pinion_teeth"], json!(0));
}

#[test]
fn an_op_that_names_no_gear_is_refused_and_newer_data_is_left_alone() {
    let mut h = Fake::default();
    run(&mut h, "spur", json!({}));
    assert_eq!(refused(&mut h, "spur", json!({"op": "7"})), OP);
    assert_eq!(refused(&mut h, "helical", json!({"op": "1"})), OP);
    // A refused input changes nothing: the edit only read the plugin's data, and a new gear
    // not even that.
    h.forget_calls();
    assert_eq!(refused(&mut h, "spur", json!({"teeth": 3, "op": "1"})), "teeth");
    assert_eq!(h.names(), ["storage.get"]);
    h.forget_calls();
    assert_eq!(refused(&mut h, "spur", json!({"teeth": 3})), "teeth");
    assert!(h.calls.is_empty());
    // A newer OmiGears' data: gears are made, nothing is recorded, and none is edited.
    let mut h = Fake { read_only: true, storage: json!({"records": {"1": {"entry": "spur", "params": {}, "steps": [], "v": 9}}}), ..Fake::default() };
    let out = run(&mut h, "spur", json!({}));
    assert!(out.get("record").is_none());
    assert_eq!(refused(&mut h, "spur", json!({"op": "1"})), OP);
}

#[test]
fn names_that_swap_go_through_a_temporary_one() {
    let mut h = Fake::default();
    run(&mut h, "spur", json!({"teeth": 20, "mate_teeth": 30}));
    h.forget_calls();
    let out = run(&mut h, "spur", json!({"teeth": 30, "mate_teeth": 20, "op": "1"}));
    assert_eq!(out["edited"], json!("in place"));
    assert_eq!(h.comps.iter().map(|c| c.name.as_str()).collect::<Vec<_>>(), ["Spur gear z30 m2", "Spur gear z20 m2"]);
    assert_eq!(h.features(), ["Spur gear z30 m2 profile", "Spur gear z30 m2", "Spur gear z20 m2 profile", "Spur gear z20 m2"]);
    assert_eq!(h.bodies().iter().map(|(b, _)| b.as_str()).collect::<Vec<_>>(), ["Spur gear z30 m2", "Spur gear z20 m2"]);
    // The reply and the record name the bodies as they are now.
    assert_eq!(out["bodies"], json!(["Spur gear z30 m2", "Spur gear z20 m2"]));
    assert_eq!(out["components"], json!(["Spur gear z30 m2", "Spur gear z20 m2"]));
    let steps = &h.storage["records"]["1"]["steps"];
    assert_eq!((steps[2]["body"].clone(), steps[5]["body"].clone()), (json!("Spur gear z30 m2"), json!("Spur gear z20 m2")));
}

#[test]
fn the_first_of_two_equal_gears_keeps_its_names() {
    let mut h = Fake::default();
    run(&mut h, "spur", json!({}));
    run(&mut h, "spur", json!({}));
    h.forget_calls();
    let out = run(&mut h, "spur", json!({"thickness": 14, "op": "1"}));
    assert_eq!(out["body"], json!("Spur gear z20 m2"));
    assert!(h.names().iter().all(|c| !c.ends_with(".rename")), "{:?}", h.names());
    let out = run(&mut h, "spur", json!({"thickness": 14, "op": "2"}));
    assert_eq!(out["body"], json!("Spur gear z20 m2 (2)"));
    assert!(h.names().iter().all(|c| !c.ends_with(".rename")));
}

#[test]
fn a_deleted_gear_is_made_anew_under_its_key() {
    let mut h = Fake::default();
    run(&mut h, "spur", json!({"teeth": 30}));
    // The user deletes the gear's component.
    h.run("component.delete", json!({"component": 1})).unwrap();
    h.forget_calls();
    let out = run(&mut h, "spur", json!({"module": 3, "op": "1"}));
    assert_eq!(out["record"], json!("1"));
    assert_eq!(h.features(), ["Spur gear z30 m3 profile", "Spur gear z30 m3"]);
    assert_eq!(h.storage["records"]["1"]["params"], json!({"teeth": 30, "module": 3}));
    assert_eq!(h.storage["records"].as_object().unwrap().len(), 1);
}

#[test]
fn planets_are_placements_of_one_part() {
    let mut h = Fake::default();
    run(&mut h, "planetary", json!({}));
    let planet = h.comps.iter().find(|c| c.placed.len() == 3).expect("three planets share a component").clone();
    let parts = h.comps.len();
    h.forget_calls();
    // Another module: every part changes in place, and the planets' placements are moved, not made.
    let out = run(&mut h, "planetary", json!({"module": 1.5, "op": "1"}));
    assert_eq!(out["edited"], json!("in place"));
    assert!(h.args("occurrence.copy").is_empty() && h.args("component.create").is_empty() && h.args("component.delete").is_empty());
    assert_eq!(h.comps.iter().find(|c| c.id == planet.id).unwrap().placed.len(), 3);
    // Another number of planets: a placement cannot be taken away alone, so that part is made anew.
    h.forget_calls();
    let out = run(&mut h, "planetary", json!({"planets": 2, "op": "1"}));
    assert_eq!(out["edited"], json!("rebuilt"));
    assert_eq!(h.args("component.delete"), [&json!({"component": planet.id})]);
    assert_eq!(h.args("component.create").len(), 1);
    assert_eq!(h.comps.len(), parts);
    assert!(h.comps.iter().any(|c| c.placed.len() == 2));
}

#[test]
fn an_edit_in_another_component_keeps_the_parts_where_they_are() {
    let mut h = Fake::default();
    run(&mut h, "spur", json!({}));
    // The user works in a component of their own when the mate is asked for.
    h.run("component.create", json!({"name": "Fixture", "parent": 0})).unwrap();
    let fixture = h.active;
    h.forget_calls();
    run(&mut h, "spur", json!({"mate_teeth": 30, "op": "1"}));
    // The mate goes beside the gear, in the design, and the user's component is active again.
    assert_eq!(h.args("component.create")[0]["parent"], json!(0));
    assert_eq!(h.active, fixture);
    assert_eq!(h.joints.len(), 2, "parts in the design are joined");
}

#[test]
fn a_step_of_the_gear_that_fails_undoes_the_edit() {
    let mut h = Fake::default();
    run(&mut h, "spur", json!({}));
    let later = h.add_later("Bracket");
    // A later feature that fails after the edit is reported.
    h.timeline.iter_mut().find(|f| f.id == later).unwrap().error = Some("lost its face".into());
    let out = run(&mut h, "spur", json!({"teeth": 22, "op": "1"}));
    assert_eq!(out["failing"], json!([{"feature": "Bracket", "error": "lost its face"}]));
    // One of the gear's own fails the run, which SolidCraft then undoes.
    h.timeline[1].error = Some("the profile is open".into());
    match execute(&mut h, "spur", &json!({"teeth": 24, "op": "1"})) {
        Err(Failure::Command(name, why)) => assert!(name.starts_with("Spur gear") && why.contains("the profile is open"), "{name}: {why}"),
        other => panic!("{other:?}"),
    }
}

#[test]
fn renames_wait_for_each_other_and_leave_what_is_taken() {
    let item = |key: u64, now: &str, to: &str| (key, now.to_string(), to.to_string());
    let mut log = Vec::new();
    let done = settle(
        vec![item(1, "A", "B"), item(2, "B", "A"), item(3, "C", "Taken"), item(4, "D", "E"), item(5, "Same", "Same"), item(6, "case", "Case")],
        ["A", "B", "C", "D", "Same", "Taken", "case"].map(String::from).to_vec(),
        &mut |key, from, to| {
            log.push(format!("{key}: {from} -> {to}"));
            true
        },
    );
    assert_eq!(log, ["4: D -> E", "6: case -> Case", "1: A -> OmiGears edit 1", "2: B -> A", "1: OmiGears edit 1 -> B"]);
    let pair = |a: &str, b: &str| (a.to_string(), b.to_string());
    assert_eq!(done, [pair("D", "E"), pair("case", "Case"), pair("B", "A"), pair("A", "B")]);
    // A rename SolidCraft refuses leaves the name as it is.
    let done = settle(vec![item(1, "A", "B")], vec!["A".to_string()], &mut |_, _, _| false);
    assert!(done.is_empty());
}

#[test]
fn records_read_back_as_written() {
    let steps = vec![
        Step::Part { component: 1, occurrence: 2, at: None },
        Step::Sketch(3),
        Step::Feature { id: 4, command: "solid.extrude".into(), body: Some("Gear".into()) },
        Step::Feature { id: 5, command: "solid.extrude".into(), body: None },
        Step::Part { component: 6, occurrence: 7, at: Some(Place::shift([50.0, 0.0, 0.0]).matrix()) },
        Step::Copy { of: 6, occurrence: 8, at: Some(Place::about_z(1.0).matrix()) },
        Step::Joint(9),
    ];
    let record = Record { entry: "spur".into(), params: json!({"teeth": 20}), steps: steps.clone(), home: 12, format: FORMAT };
    let back = Record::from_json(&record.to_json()).unwrap();
    assert_eq!((back.steps, back.home, back.format, back.entry), (steps, 12, FORMAT, "spur".to_string()));
    // A record from before parts has no format and no home.
    let old = Record::from_json(&json!({"entry": "spur", "params": {}, "steps": [{"sketch": 1}, {"feature": 2, "command": "solid.extrude"}]})).unwrap();
    assert_eq!((old.format, old.home, old.steps.len()), (1, 0, 2));
}
