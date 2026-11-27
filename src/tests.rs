//! The commands each entry sends, checked against a host that answers as SolidCraft does where
//! the plugin reads the answer.

use super::*;

/// Records every command. Answers `document.inspect` with the names so far, `sketch.create` with
/// the new sketch's id, and a feature with the body it made. Like SolidCraft, it refuses a second
/// feature of the same name, and gives a new body named as another a default name (`Body<n>`).
/// A `blind` host leaves the bodies out of `document.inspect`, so that renaming shows.
#[derive(Default)]
struct Fake {
    calls: Vec<(String, Value)>,
    features: Vec<String>,
    bodies: Vec<String>,
    blind: bool,
}

impl Fake {
    fn names(&self) -> Vec<&str> {
        self.calls.iter().map(|(c, _)| c.as_str()).collect()
    }

    fn args(&self, command: &str) -> Vec<&Value> {
        self.calls.iter().filter(|(c, _)| c == command).map(|(_, a)| a).collect()
    }

    /// The commands of one run between reading the names and hiding the sketches.
    fn edits(&self) -> Vec<&str> {
        let names = self.names();
        assert_eq!(names.first(), Some(&"document.inspect"), "a run reads the design's names first");
        assert_eq!(names.last(), Some(&"browser.visibility"), "a run hides its sketches last");
        names[1..names.len() - 1].to_vec()
    }
}

impl Host for Fake {
    fn run(&mut self, command: &str, args: Value) -> Result<Value, Failure> {
        self.calls.push((command.into(), args.clone()));
        let name = args.get("name").and_then(Value::as_str).map(str::to_owned);
        if let Some(n) = &name {
            if self.features.iter().any(|f| f.eq_ignore_ascii_case(n)) {
                return Err(Failure::Command(command.into(), format!("another feature is called `{n}`")));
            }
        }
        Ok(match command {
            "document.inspect" => json!({
                "timeline": self.features.iter().map(|n| json!({"id": 1, "name": n, "type": "Sketch"})).collect::<Vec<_>>(),
                "bodies": if self.blind { vec![] } else { self.bodies.clone() },
            }),
            "sketch.create" => {
                self.features.push(name.unwrap_or_default());
                json!({"sketch": self.features.len(), "name": args["name"], "sketching_view": 1})
            }
            _ => {
                if let Some(n) = name {
                    self.features.push(n);
                }
                match args.get("body_name").and_then(Value::as_str) {
                    Some(wanted) if args["operation"] == json!("new") => {
                        let body = if self.bodies.iter().any(|b| b == wanted) { format!("Body{}", self.bodies.len() + 1) } else { wanted.to_owned() };
                        self.bodies.push(body.clone());
                        json!({"created_bodies": [body]})
                    }
                    _ => json!({"created_bodies": []}),
                }
            }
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

#[test]
fn issues_sketch_then_extrude() {
    let mut h = Fake::default();
    let out = build(&mut h, Kind::Spur, &json!({"teeth": 24, "module": 1.5, "bore": 8, "thickness": 6})).unwrap();
    assert_eq!(h.edits(), ["sketch.create", "sketch.line", "sketch.circle.center", "sketch.finish", "solid.extrude"]);
    assert_eq!(h.calls[2].1["closed"], json!(true));
    assert_eq!(h.args("sketch.create")[0]["name"], json!("Spur gear z24 m1.5 profile"));
    let extrude = h.args("solid.extrude")[0];
    assert_eq!(extrude["sketch"], json!(1), "the sketch the run drew, by id");
    assert_eq!(extrude["distance"], json!(6.0));
    assert_eq!((extrude["name"].clone(), extrude["body_name"].clone()), (json!("Spur gear z24 m1.5"), json!("Spur gear z24 m1.5")));
    assert_eq!(h.args("browser.visibility")[0], &json!({"visible": false, "items": [1]}));
    assert_eq!(out["pitch_diameter_mm"], json!(36.0));
    assert_eq!(out["body"], json!("Spur gear z24 m1.5"));
}

#[test]
fn bad_input_issues_no_commands() {
    for p in [json!({"teeth": 3}), json!({"plane": "QQ"}), json!({"bore": 1000}), json!({"thickness": -1}), json!({"module": "x"}), json!({"teeth": 20.5})] {
        let mut h = Fake::default();
        assert!(build(&mut h, Kind::Spur, &p).is_err(), "{p}");
        assert!(h.calls.is_empty(), "{p}");
    }
}

#[test]
fn whole_numbers_may_be_written_with_a_point() {
    let mut h = Fake::default();
    let out = build(&mut h, Kind::Spur, &json!({"teeth": 24.0})).unwrap();
    assert_eq!(out["teeth"], json!(24));
}

#[test]
fn a_suffix_clears_every_stem_and_the_names_made_from_it() {
    let taken: Vec<String> = ["Spur gear z20 m2 profile", "Spur gear z20 m2 (2)", "Other"].iter().map(|s| s.to_lowercase()).collect();
    assert_eq!(unique_suffix(&taken, &["Spur gear z20 m2".into()]), " (3)");
    assert_eq!(unique_suffix(&taken, &["Spur gear z20 m2.5".into()]), "");
    assert_eq!(unique_suffix(&taken, &["Spur gear z2".into()]), "", "a longer name is not this one");
    assert_eq!(unique_suffix(&taken, &["SPUR GEAR Z20 M2".into()]), " (3)", "names compare without case");
    assert_eq!(unique_suffix(&taken, &["Ring".into(), "Other".into()]), " (2)", "one suffix for every stem");
    assert_eq!(unique_suffix(&["x (2)".into()], &["x".into()]), " (3)");
    assert_eq!(unique_suffix(&[], &["x".into()]), "");
    let design = json!({"timeline": [{"name": "A"}], "sketches": [{"name": "B"}], "bodies": ["C", {"name": "D"}]});
    assert_eq!(names_in(&design), ["a", "b", "c", "d"]);
}

#[test]
fn a_second_run_gets_names_of_its_own() {
    let mut h = Fake::default();
    let first = build(&mut h, Kind::Spur, &json!({})).unwrap();
    let second = build(&mut h, Kind::Spur, &json!({"bore": 5})).unwrap();
    let third = build(&mut h, Kind::Spur, &json!({})).unwrap();
    assert_eq!(first["body"], json!("Spur gear z20 m2"));
    assert_eq!(second["body"], json!("Spur gear z20 m2 (2)"));
    assert_eq!(third["body"], json!("Spur gear z20 m2 (3)"));
    assert_eq!(h.args("sketch.create")[1]["name"], json!("Spur gear z20 m2 (2) profile"));
    // Each extrude uses the sketch its own run drew: ids 1, 3 and 5 (the extrudes are 2 and 4).
    let sketches: Vec<Value> = h.args("solid.extrude").iter().map(|e| e["sketch"].clone()).collect();
    assert_eq!(sketches, [json!(1), json!(3), json!(5)]);
}

#[test]
fn joins_and_cuts_target_the_body_the_run_made() {
    // A body of the same name is already there, unseen: SolidCraft names the new one `Body2`,
    // and the run's join or cut must work on that one, not the old one.
    for (kind, stem) in [(Kind::Herringbone, "Herringbone gear z20 m2 20deg RH"), (Kind::Bevel, "Bevel gear z20:20 m2"), (Kind::Worm, "Worm m2 x1 RH")] {
        let mut h = Fake { bodies: vec![stem.into()], blind: true, ..Fake::default() };
        let out = build(&mut h, kind, &json!({"bore": 6})).unwrap();
        assert_eq!(out["body"], json!("Body2"), "{kind:?}");
        let targets: Vec<&Value> = h.calls.iter().filter_map(|(_, a)| a.get("targets")).collect();
        assert!(!targets.is_empty(), "{kind:?}");
        assert!(targets.iter().all(|t| **t == json!(["Body2"])), "{kind:?}: {targets:?}");
    }
}

#[test]
fn helical_sweeps_along_the_axis_with_twist() {
    let mut h = Fake::default();
    let out = build(&mut h, Kind::Helical, &json!({"teeth": 20, "module": 2, "helix_angle": 30, "thickness": 12})).unwrap();
    assert_eq!(h.edits(), ["sketch.create", "sketch.line", "sketch.finish", "sketch.create", "sketch.line", "sketch.finish", "solid.sweep"]);
    // XY profile: path drawn on XZ, where world +Z is sketch -y.
    assert_eq!(h.args("sketch.create")[1]["plane"], json!("XZ"));
    assert_eq!(h.args("sketch.line")[1]["points"], json!([[0.0, 0.0], [0.0, -12.0]]));
    let sweep = h.args("solid.sweep")[0];
    assert_eq!((sweep["sketch"].clone(), sweep["path_sketch"].clone()), (json!(1), json!(2)));
    let r = 20.0 / 30f64.to_radians().cos();
    let want = (12.0 * 30f64.to_radians().tan() / r).to_degrees();
    assert!((out["twist_deg"].as_f64().unwrap() - want).abs() < 1e-9);
    assert_eq!(sweep["twist"], json!(format!("{want:.6} deg")));
    assert_eq!(h.args("browser.visibility")[0]["items"], json!([1, 2]), "profile and path are hidden");

    let mut h = Fake::default();
    let out = build(&mut h, Kind::Helical, &json!({"hand": "left", "plane": "YZ", "thickness": 12})).unwrap();
    assert!(out["twist_deg"].as_f64().unwrap() < 0.0);
    assert_eq!(h.args("sketch.line")[1]["points"], json!([[0.0, 0.0], [12.0, 0.0]]));
}

#[test]
fn helical_refuses_bad_helix_and_hand() {
    for p in [json!({"helix_angle": 0}), json!({"helix_angle": 50}), json!({"hand": "up"})] {
        let mut h = Fake::default();
        assert!(build(&mut h, Kind::Helical, &p).is_err(), "{p}");
        assert!(h.calls.is_empty());
    }
}

#[test]
fn herringbone_sweeps_both_halves_out_from_the_middle_with_opposite_twists() {
    let mut h = Fake::default();
    let out = build(&mut h, Kind::Herringbone, &json!({"thickness": 20, "helix_angle": 30, "bore": 6})).unwrap();
    assert_eq!(
        h.edits(),
        [
            "sketch.create", "sketch.line", "sketch.circle.center", "sketch.finish",
            "sketch.create", "sketch.line", "sketch.circle.center", "sketch.finish",
            "sketch.create", "sketch.line", "sketch.line", "sketch.finish",
            "solid.sweep", "solid.sweep",
        ]
    );
    let creates = h.args("sketch.create");
    assert_eq!((creates[0]["offset"].clone(), creates[1]["offset"].clone()), (json!(10.0), json!(10.0)));
    let lines = h.args("sketch.line");
    assert_eq!(lines[2]["points"], json!([[0.0, -10.0], [0.0, -20.0]]));
    assert_eq!(lines[3]["points"], json!([[0.0, -10.0], [0.0, 0.0]]));
    let sweeps = h.args("solid.sweep");
    let (up, down) = (sweeps[0], sweeps[1]);
    assert_eq!((up["operation"].clone(), down["operation"].clone()), (json!("new"), json!("join")));
    assert_eq!(down["targets"], json!([out["body"].clone()]));
    assert_ne!(up["sketch"], down["sketch"]);
    let t = out["twist_each_half_deg"].as_f64().unwrap();
    assert_eq!(up["twist"], json!(format!("{t:.6} deg")));
    assert_eq!(down["twist"], json!(format!("{:.6} deg", -t)));
    // Its mate, of the other hand, has a name of its own.
    let mate = build(&mut h, Kind::Herringbone, &json!({"thickness": 20, "helix_angle": 30, "hand": "left"})).unwrap();
    assert_eq!(mate["body"], json!("Herringbone gear z20 m2 30deg LH"));
}

#[test]
fn bevel_teeth_are_lofted_to_the_apex_and_cut_to_a_turned_blank() {
    let mut h = Fake::default();
    let out = build(&mut h, Kind::Bevel, &json!({"teeth": 20, "mate_teeth": 40, "bore": 8})).unwrap();
    // The teeth's section: per tooth a flank, its tip land, the other flank and the root land
    // after it, the lands as arcs about the axis.
    let edits = h.edits();
    let per_tooth = ["sketch.line", "sketch.arc.center_point", "sketch.line", "sketch.arc.center_point"];
    assert_eq!(edits[0], "sketch.create");
    for k in 0..20 {
        assert_eq!(edits[1 + 4 * k..5 + 4 * k], per_tooth, "tooth {k}");
    }
    assert_eq!(
        edits[81..],
        [
            "sketch.finish",
            "sketch.create", "sketch.point", "sketch.finish",
            "solid.loft",
            "sketch.create", "sketch.line", "sketch.finish",
            "solid.revolve",
        ]
    );
    // The section lies half a module below the back face, on the sketch plane, and the loft runs
    // from it to the apex point, apex_distance_mm above.
    let sketches = h.args("sketch.create");
    assert_eq!((sketches[0]["plane"].clone(), sketches[0]["offset"].clone()), (json!("XY"), json!(-1.0)));
    let apex = out["apex_distance_mm"].as_f64().unwrap();
    assert_eq!((sketches[1]["plane"].clone(), sketches[1]["offset"].clone()), (json!("XY"), json!((apex * 1e6).round() / 1e6)));
    assert_eq!(h.args("sketch.point")[0], &json!({"point": [0.0, 0.0], "id": "apex", "connect": false}));
    assert_eq!(h.args("solid.loft")[0]["sections"], json!([{"sketch": 1}, {"sketch": 2, "point": "apex"}]));
    // Each piece starts where the one before it ends, and the last ends where the first starts.
    let lines = h.args("sketch.line");
    let arcs = h.args("sketch.arc.center_point");
    for k in 0..20 {
        let (left, right) = (&lines[2 * k]["points"], &lines[2 * k + 1]["points"]);
        let (tip, root) = (arcs[2 * k], arcs[2 * k + 1]);
        assert_eq!(tip["center"], json!([0.0, 0.0]));
        assert_eq!((left.as_array().unwrap().last().unwrap(), &tip["start"]), (&tip["start"], &tip["start"]));
        assert_eq!(&tip["end"], &right[0]);
        assert_eq!(right.as_array().unwrap().last().unwrap(), &root["start"]);
        assert_eq!(&root["end"], &lines[(2 * k + 2) % 40]["points"][0]);
    }
    // The blank is drawn through the axis, on XZ, and turned about Z onto the teeth only; it
    // holds the bore.
    assert_eq!(sketches[2]["plane"], json!("XZ"));
    let blank = &lines[40]["points"];
    assert_eq!((blank[0][0].clone(), blank[5].clone()), (json!(4.0), json!([4.0, 0.0])));
    let revolve = h.args("solid.revolve")[0];
    assert_eq!((revolve["operation"].clone(), revolve["axis"].clone(), revolve["targets"].clone()), (json!("intersect"), json!("Z"), json!([out["body"].clone()])));
    assert_eq!(revolve["name"], out["body"]);
    assert!((out["pitch_angle_deg"].as_f64().unwrap() - 0.5f64.atan().to_degrees()).abs() < 1e-9);
    // The mate is the other half of the 90-degree pair.
    let mate = build(&mut h, Kind::Bevel, &json!({"teeth": 40, "mate_teeth": 20})).unwrap();
    let sum = out["pitch_angle_deg"].as_f64().unwrap() + mate["pitch_angle_deg"].as_f64().unwrap();
    assert!((sum - 90.0).abs() < 1e-9);
    assert!((out["cone_distance_mm"].as_f64().unwrap() - mate["cone_distance_mm"].as_f64().unwrap()).abs() < 1e-9);
    // A miter pair is two equal gears in one design.
    let mut h = Fake::default();
    let a = build(&mut h, Kind::Bevel, &json!({})).unwrap();
    let b = build(&mut h, Kind::Bevel, &json!({})).unwrap();
    assert_eq!((a["body"].clone(), b["body"].clone()), (json!("Bevel gear z20:20 m2"), json!("Bevel gear z20:20 m2 (2)")));
    // A bore must clear the smaller of the front and back faces.
    assert!(matches!(build(&mut h, Kind::Bevel, &json!({"teeth": 10, "mate_teeth": 30, "bore": 9})), Err(Failure::Input("bore", _))));
}

#[test]
fn a_worm_is_its_axial_section_coiled_round_a_core_and_cut_to_length() {
    let mut h = Fake::default();
    let lead = PI * 2.0;
    let out = build(&mut h, Kind::Worm, &json!({"length": 10.0 * lead, "bore": 4})).unwrap();
    assert_eq!(
        h.edits(),
        [
            "sketch.create", "sketch.circle.center", "sketch.circle.center", "sketch.finish", "solid.extrude",
            "sketch.create", "sketch.line", "sketch.finish", "solid.coil",
            "sketch.create", "sketch.circle.center", "sketch.finish", "solid.extrude",
        ]
    );
    let planes: Vec<Value> = h.args("sketch.create").iter().map(|c| c["plane"].clone()).collect();
    assert_eq!(planes, [json!("XY"), json!("XZ"), json!("XY")]);
    let core = h.args("sketch.circle.center");
    assert_eq!((core[0]["diameter"].clone(), core[1]["diameter"].clone()), (json!(15.0), json!(4.0)), "root circle and bore");
    let coil = h.args("solid.coil")[0];
    assert_eq!((coil["axis"].clone(), coil["clockwise"].clone(), coil["sketch"].clone()), (json!("Z"), json!(false), json!(3)));
    assert!((coil["pitch"].as_f64().unwrap() - lead).abs() < 1e-6);
    assert!((coil["height"].as_f64().unwrap() - 12.0 * lead).abs() < 1e-5);
    assert_eq!(coil["targets"], json!([out["body"].clone()]));
    // The section lies on +X, centred a lead below the worm (an XZ sketch's y is world -Z), from
    // inside the root circle out to the tip.
    let corners: Vec<[f64; 2]> = h.args("sketch.line")[0]["points"]
        .as_array()
        .unwrap()
        .iter()
        .map(|p| [p[0].as_f64().unwrap(), -p[1].as_f64().unwrap()])
        .collect();
    assert!(corners[0][0] < 7.5 && corners[0][0] > 7.0);
    assert!((corners[1][0] - 12.0).abs() < 1e-9);
    assert!(((corners[0][1] + corners[3][1]) / 2.0 + lead).abs() < 1e-5);
    let cut = h.args("solid.extrude")[1];
    assert_eq!((cut["operation"].clone(), cut["distance"].clone()), (json!("intersect"), json!(round(10.0 * lead))));
    assert_eq!(cut["targets"], json!([out["body"].clone()]));
    assert!((out["turns"].as_f64().unwrap() - 10.0).abs() < 1e-12);

    // Two starts: two coils, the second section one axial pitch on; a left hand winds clockwise.
    let mut h = Fake::default();
    let out = build(&mut h, Kind::Worm, &json!({"starts": 2, "hand": "left", "plane": "YZ"})).unwrap();
    assert_eq!(out["body"], json!("Worm m2 x2 LH"));
    let coils = h.args("solid.coil");
    assert_eq!(coils.len(), 2);
    assert!(coils.iter().all(|c| c["clockwise"] == json!(true) && c["axis"] == json!("X")));
    assert_ne!(coils[0]["name"], coils[1]["name"]);
    // On YZ the section is drawn on XY, with +X along the axis and +Y outwards.
    let lines = h.args("sketch.line");
    let mid = |v: &Value| (v["points"][0][0].as_f64().unwrap() + v["points"][3][0].as_f64().unwrap()) / 2.0;
    assert!((mid(lines[1]) - mid(lines[0]) - lead).abs() < 1e-5);
    assert!(lines[0]["points"].as_array().unwrap().iter().all(|p| p[1].as_f64().unwrap() > 0.0));

    // Too long is refused before anything is built.
    let mut h = Fake::default();
    assert!(build(&mut h, Kind::Worm, &json!({"length": 41.0 * lead})).is_err());
    assert!(h.calls.is_empty());
}

#[test]
fn worm_wheel_is_a_helical_gear_at_the_worm_lead_angle() {
    let mut h = Fake::default();
    let out = build(&mut h, Kind::WormWheel, &json!({"teeth": 30, "starts": 2, "diameter_factor": 10})).unwrap();
    assert_eq!(h.edits().last(), Some(&"solid.sweep"));
    assert!((out["helix_angle_deg"].as_f64().unwrap() - 0.2f64.atan().to_degrees()).abs() < 1e-9);
    assert!((out["pitch_diameter_mm"].as_f64().unwrap() - 60.0).abs() < 1e-9);
    assert!((out["centre_distance_mm"].as_f64().unwrap() - 40.0).abs() < 1e-9);
    assert_eq!(out["ratio"], json!(15.0));
}

#[test]
fn rack_builds_the_bar_and_a_meshing_pinion() {
    let mut h = Fake::default();
    let out = build(&mut h, Kind::Rack, &json!({"teeth": 12, "pinion_teeth": 18, "pinion_bore": 6, "thickness": 8})).unwrap();
    assert_eq!(
        h.edits(),
        [
            "sketch.create", "sketch.line", "sketch.finish", "solid.extrude",
            "sketch.create", "sketch.line", "sketch.circle.center", "sketch.finish", "solid.extrude",
        ]
    );
    let extrudes = h.args("solid.extrude");
    assert_eq!(extrudes[0]["body_name"], out["body"]);
    assert_eq!(extrudes[1]["body_name"], out["pinion"]["body"]);
    assert_eq!(extrudes[1]["operation"], json!("new"));
    // The pinion sits over rack tooth 6, its centre one pitch radius above the pitch line.
    let centre = [6.5 * 2.0 * PI, 18.0];
    assert_eq!(h.args("sketch.circle.center")[0]["center"], json!([round(centre[0]), round(centre[1])]));
    assert!((out["pinion"]["rack_travel_per_turn_mm"].as_f64().unwrap() - 36.0 * PI).abs() < 1e-9);

    let mut h = Fake::default();
    let out = build(&mut h, Kind::Rack, &json!({"pinion_teeth": 0})).unwrap();
    assert_eq!(h.edits(), ["sketch.create", "sketch.line", "sketch.finish", "solid.extrude"]);
    assert!(out.get("pinion").is_none());
}

#[test]
fn rack_refuses_bad_input_before_any_command() {
    for p in [json!({"teeth": 0}), json!({"pinion_teeth": 3}), json!({"pinion_bore": 100}), json!({"back": -1})] {
        let mut h = Fake::default();
        assert!(build(&mut h, Kind::Rack, &p).is_err(), "{p}");
        assert!(h.calls.is_empty(), "{p}");
    }
    // A pinion that cannot be made is the pinion's fault, not the rack's tooth count's.
    let mut h = Fake::default();
    match build(&mut h, Kind::Rack, &json!({"pinion_teeth": 3})) {
        Err(Failure::Input(field, why)) => assert_eq!(field, "pinion_teeth", "{why}"),
        other => panic!("{other:?}"),
    }
    assert!(matches!(build(&mut h, Kind::Rack, &json!({"pinion_bore": 100})), Err(Failure::Input("pinion_bore", _))));
}

#[test]
fn hypoid_members_are_twisted_cone_sweeps_of_opposite_hand() {
    let mut hg = Fake::default();
    let g = build(&mut hg, Kind::Hypoid, &json!({"member": "gear", "bore": 10})).unwrap();
    let mut hp = Fake::default();
    let p = build(&mut hp, Kind::Hypoid, &json!({"member": "pinion"})).unwrap();
    for h in [&hg, &hp] {
        let sweep = h.args("solid.sweep")[0];
        assert!(sweep.get("scale").is_some() && sweep.get("twist").is_some());
    }
    assert_eq!((g["hand"].clone(), p["hand"].clone()), (json!("right"), json!("left")));
    assert!(g["twist_deg"].as_f64().unwrap() > 0.0 && p["twist_deg"].as_f64().unwrap() < 0.0);
    assert_eq!(g["pinion"], p["pinion"]);
    assert_eq!(hg.edits().last(), Some(&"solid.revolve"), "cut to the blank, bore and all");
    assert!(p["pinion"]["spiral_angle_deg"].as_f64().unwrap() > p["gear"]["spiral_angle_deg"].as_f64().unwrap());

    let mut h = Fake::default();
    assert!(build(&mut h, Kind::Hypoid, &json!({"member": "both"})).is_err());
    assert!(build(&mut h, Kind::Hypoid, &json!({"offset": 50})).is_err());
    assert!(h.calls.is_empty());
}

#[test]
fn internal_is_a_ring_sketch_extruded() {
    let mut h = Fake::default();
    let out = build(&mut h, Kind::Internal, &json!({"teeth": 60, "pinion_teeth": 50})).unwrap();
    assert_eq!(h.edits(), ["sketch.create", "sketch.line", "sketch.circle.center", "sketch.finish", "solid.extrude"]);
    assert_eq!(h.args("sketch.circle.center")[0]["diameter"], json!(2.0 * (62.5 + 6.0)));
    assert_eq!(out["inner_diameter_mm"], json!(116.0));
    assert_eq!(out["warnings"].as_array().unwrap().len(), 1, "50 in 60 is too close");
    let mut h = Fake::default();
    assert!(build(&mut h, Kind::Internal, &json!({"teeth": 6})).is_err());
    assert!(h.calls.is_empty());
}

#[test]
fn planetary_builds_sun_planets_and_ring_as_separate_bodies() {
    let mut h = Fake::default();
    let out = build(&mut h, Kind::Planetary, &json!({"sun_teeth": 12, "planet_teeth": 18, "planets": 3, "planet_bore": 5})).unwrap();
    let extrudes = h.args("solid.extrude");
    assert_eq!(extrudes.len(), 5);
    assert!(extrudes.iter().all(|e| e["operation"] == json!("new")));
    assert_eq!(out["ring_teeth"], json!(48));
    assert_eq!(out["ratio_ring_fixed"], json!(5.0));
    assert_eq!(
        out["bodies"],
        json!(["Sun z12/18/48 m2", "Planet 1 z12/18/48 m2", "Planet 2 z12/18/48 m2", "Planet 3 z12/18/48 m2", "Ring z12/18/48 m2"])
    );
    // Each planet's bore sits at its centre.
    let bores = h.args("sketch.circle.center");
    assert_eq!(bores.len(), 4, "three planet bores and the ring's outer circle");
    assert_eq!(bores[0]["center"], json!([30.0, 0.0]));
    assert_eq!(out["planet_centres_mm"][0], json!([30.0, 0.0]));
    // A second set in the same design: every part gets the same new suffix.
    let again = build(&mut h, Kind::Planetary, &json!({})).unwrap();
    assert!(again["bodies"].as_array().unwrap().iter().all(|b| b.as_str().unwrap().ends_with(" (2)")), "{again}");

    let mut h = Fake::default();
    assert!(build(&mut h, Kind::Planetary, &json!({"planets": 7})).is_err());
    assert!(matches!(build(&mut h, Kind::Planetary, &json!({"module": 0})), Err(Failure::Input("module", _))));
    assert!(matches!(build(&mut h, Kind::Planetary, &json!({"sun_bore": 100})), Err(Failure::Input("sun_bore", _))));
    assert!(h.calls.is_empty());
}

#[test]
fn cycloidal_builds_a_placed_pair() {
    let mut h = Fake::default();
    let out = build(&mut h, Kind::Cycloidal, &json!({"teeth": 60, "mate_teeth": 10, "module": 1, "mate_bore": 2})).unwrap();
    assert_eq!(out["bodies"].as_array().unwrap().len(), 2);
    assert_eq!(out["centre_distance_mm"], json!(35.0));
    assert_eq!(h.args("sketch.circle.center")[0]["center"], json!([35.0, 0.0]));
    let mut h = Fake::default();
    let out = build(&mut h, Kind::Cycloidal, &json!({"build": "gear"})).unwrap();
    assert_eq!(out["bodies"].as_array().unwrap().len(), 1);
    // Equal gears get distinct body names.
    let mut h = Fake::default();
    let out = build(&mut h, Kind::Cycloidal, &json!({"teeth": 20, "mate_teeth": 20})).unwrap();
    assert_ne!(out["bodies"][0], out["bodies"][1]);
}

#[test]
fn cycloidal_drive_builds_disc_with_holes_and_housing() {
    let mut h = Fake::default();
    let params = json!({"disc_bore": 10, "output_holes": 6, "output_pin_diameter": 4, "output_circle_diameter": 34});
    let out = build(&mut h, Kind::CycloidalDrive, &params).unwrap();
    assert_eq!(out["ratio"], json!(11.0));
    let holes: Vec<&Value> = h.args("sketch.circle.center").into_iter().filter(|a| a["diameter"] == json!(7.0)).collect();
    assert_eq!(holes.len(), 6);
    assert_eq!(holes[0]["center"], json!([18.5, 0.0]), "on the disc's centre, which is offset by e");
    assert_eq!(h.args("solid.extrude").len(), 2);
    // Holes that cannot fit are refused before anything is built.
    let mut h = Fake::default();
    assert!(build(&mut h, Kind::CycloidalDrive, &json!({"output_holes": 20, "output_circle_diameter": 34})).is_err());
    assert!(build(&mut h, Kind::CycloidalDrive, &json!({"eccentricity": 10})).is_err());
    assert!(h.calls.is_empty());
    // One output hole needs no room beside another.
    let mut h = Fake::default();
    assert!(build(&mut h, Kind::CycloidalDrive, &json!({"output_holes": 1, "output_pin_diameter": 4, "output_circle_diameter": 34})).is_ok());
}

#[test]
fn a_small_cycloid_disc_without_room_for_a_bore_is_still_built_without_one() {
    let small = json!({"pins": 4, "pin_circle_diameter": 10, "pin_diameter": 5.5, "eccentricity": 0.5});
    let d = CycloidalDrive { pins: 4, pin_circle: 5.0, pin_radius: 2.75, eccentricity: 0.5, lobe_points: 60 };
    let inner = d.disc().unwrap().iter().map(|p| p[0].hypot(p[1])).fold(f64::MAX, f64::min);
    assert!(inner < 2.0, "the case needs a disc too small for a bore: {inner}");
    let mut h = Fake::default();
    assert!(build(&mut h, Kind::CycloidalDrive, &small).is_ok());
    let mut h = Fake::default();
    let mut bored = small.clone();
    bored["disc_bore"] = json!(1);
    match build(&mut h, Kind::CycloidalDrive, &bored) {
        Err(Failure::Input("disc_bore", why)) => assert!(why.contains("no room"), "{why}"),
        other => panic!("{other:?}"),
    }
}

#[test]
fn a_ring_too_fine_for_the_kernel_is_refused_with_the_number_that_fits() {
    // 300 teeth at 8 points per flank: 6000 segments inside the ring's outer circle.
    let mut h = Fake::default();
    match build(&mut h, Kind::Internal, &json!({"teeth": 300, "module": 1, "flank_points": 8})) {
        Err(Failure::Input("flank_points", why)) => assert!(why.contains("6000 segments") && why.contains("use 6 or fewer"), "{why}"),
        other => panic!("{other:?}"),
    }
    assert!(h.calls.is_empty());
    // Automatic chooses few enough for so many flat flanks.
    let mut h = Fake::default();
    let auto = build(&mut h, Kind::Internal, &json!({"teeth": 300, "module": 1})).unwrap();
    assert!(auto["profile_points"].as_u64().unwrap() <= 5000, "{auto}");
    // At the number it gives, the ring is built.
    let mut h = Fake::default();
    assert!(build(&mut h, Kind::Internal, &json!({"teeth": 300, "module": 1, "flank_points": 6})).is_ok());
    // An outline with no hole has no such limit; a bore makes one.
    let big = json!({"teeth": 150, "flank_points": 40});
    let mut h = Fake::default();
    assert!(build(&mut h, Kind::Spur, &big).is_ok());
    let mut bored = big.clone();
    bored["bore"] = json!(20);
    assert!(matches!(build(&mut h, Kind::Spur, &bored), Err(Failure::Input("flank_points", _))));
    // The drive's housing is always a ring, of its pins' points.
    assert!(matches!(
        build(&mut h, Kind::CycloidalDrive, &json!({"pins": 60, "pin_circle_diameter": 600, "pin_diameter": 10, "eccentricity": 2, "lobe_points": 200})),
        Err(Failure::Input("lobe_points", _))
    ));
}

#[test]
fn crowned_spur_is_a_loft_of_thinner_end_sections() {
    let mut h = Fake::default();
    let out = build(&mut h, Kind::Spur, &json!({"teeth": 20, "thickness": 12, "crowning": 0.05, "root_fillet": 0.38})).unwrap();
    let loft = h.args("solid.loft")[0];
    let sections: Vec<Value> = loft["sections"].as_array().unwrap().iter().map(|s| s["sketch"].clone()).collect();
    assert_eq!(sections, (1..=7).map(|i| json!(i)).collect::<Vec<_>>(), "the seven sketches, by id");
    assert!(h.calls.iter().all(|(c, _)| c != "solid.extrude"));
    // Sections sit at even heights through the face width.
    let creates = h.args("sketch.create");
    let offsets: Vec<f64> = creates.iter().map(|a| a["offset"].as_f64().unwrap_or(0.0)).collect();
    assert_eq!(offsets, [0.0, 2.0, 4.0, 6.0, 8.0, 10.0, 12.0]);
    assert_eq!(creates[6]["name"], json!("Spur gear z20 m2 section 7"));
    assert_eq!(h.args("browser.visibility")[0]["items"], json!([1, 2, 3, 4, 5, 6, 7]), "a loft leaves its sections shown");
    // The end sections' teeth are thinner than the middle's: compare a tooth flank point.
    let lines = h.args("sketch.line");
    let angle = |v: &Value, i: usize| v["points"][i][1].as_f64().unwrap().atan2(v["points"][i][0].as_f64().unwrap());
    let i = 10;
    // Tooth 0's first flank lies at negative angles; a thinner tooth brings it closer to 0.
    assert!(angle(lines[0], i) < 0.0);
    assert!(angle(lines[0], i) > angle(lines[3], i) + 1e-4, "end tooth is thinner than the middle");
    assert!((angle(lines[0], i) - angle(lines[6], i)).abs() < 1e-9, "both ends match");
    assert_eq!(out["crowning_mm"], json!(0.05));
    assert_eq!(out["root_fillet_mm"], json!(0.76));
    // Too much crowning is refused, by name, before anything is built.
    let mut h = Fake::default();
    assert!(matches!(build(&mut h, Kind::Spur, &json!({"crowning": 1.0})), Err(Failure::Input("crowning", _))));
    assert!(h.calls.is_empty());
}

#[test]
fn shift_and_undercut_advice_reach_the_reply() {
    let mut h = Fake::default();
    let out = build(&mut h, Kind::Spur, &json!({"teeth": 10})).unwrap();
    let w = out["warnings"][0].as_str().unwrap();
    assert!(w.contains("profile shift of 0.415"), "{w}");
    let mut h = Fake::default();
    let out = build(&mut h, Kind::Spur, &json!({"teeth": 10, "profile_shift": 0.45})).unwrap();
    assert!(out["warnings"].as_array().unwrap().is_empty());
    assert!(out["centre_distance_note"].as_str().unwrap().contains("x2 = -x1"));
    assert_eq!(out["tip_diameter_mm"], json!(2.0 * (10.0 + 2.0 * 1.45)));
    // Helical takes the shift in the normal plane.
    let mut h = Fake::default();
    assert!(build(&mut h, Kind::Helical, &json!({"profile_shift": 0.3, "tip_relief": 0.04})).is_ok());
    // A planetary set takes a fillet, and ignores a shift.
    let mut h = Fake::default();
    assert!(build(&mut h, Kind::Planetary, &json!({"root_fillet": 0.38})).is_ok());
    let mut h = Fake::default();
    let out = build(&mut h, Kind::Planetary, &json!({"profile_shift": 0.3, "root_fillet": 0.38})).unwrap();
    assert_eq!(out["ring_teeth"], json!(48), "shift is ignored for planetary sets");
    // The rack's pinion moves out with its shift.
    let mut h = Fake::default();
    let out = build(&mut h, Kind::Rack, &json!({"pinion_teeth": 10, "profile_shift": 0.5})).unwrap();
    assert!((out["pinion"]["centre_in_sketch_mm"][1].as_f64().unwrap() - 11.0).abs() < 1e-9);
}
