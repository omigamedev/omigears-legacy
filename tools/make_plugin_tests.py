#!/usr/bin/env python3
"""Writes plugin-tests/*.json, and the designs the edit cases start from, from what the built plugin
makes in a headless SolidCraft: each case's body count and volume are measured here and become what
`solidcraft-cli plugin test` expects. Run it after ./build.sh when a profile or a default changes,
and read the diff: a volume that moved is a gear that changed.
usage: python3 tools/make_plugin_tests.py [case ...]   (all cases, and the designs, when none is named)
Needs solidcraft-cli on the PATH or named by SOLIDCRAFT_CLI."""
import json
import os
import shutil
import subprocess
import sys
import tempfile
from pathlib import Path

REPO = Path(__file__).resolve().parent.parent
OUT = REPO / "plugin-tests"
CLI = os.environ.get("SOLIDCRAFT_CLI") or shutil.which("solidcraft-cli") or r"C:\Program Files\SolidCraft\solidcraft-cli.exe"
WORK = Path(tempfile.mkdtemp(prefix="omigears-tests-"))
PLUGINS = WORK / "plugins"


class Failed(Exception):
    pass


def run(steps, design_in=None, save=None):
    """Runs a list of commands in a new headless design (or `design_in`) and returns their results."""
    script, results = WORK / "steps.json", WORK / "results.json"
    script.write_text(json.dumps(steps), encoding="utf-8")
    results.unlink(missing_ok=True)
    args = [CLI, "run", str(script), "--results", "--json-out", str(results), "--quiet", "--plugins-dir", str(PLUGINS)]
    if design_in:
        args += ["--in", str(design_in)]
    if save:
        args += ["--save", str(save)]
    done = subprocess.run(args, capture_output=True, text=True)
    if done.returncode:
        raise Failed((done.stderr or "").strip()[:800])
    data = json.loads(results.read_text(encoding="utf-8"))
    return data["results"] if isinstance(data, dict) else data


def cmd(command_id, params_=None, /, **params):
    return {"command": command_id, "params": params_ if params_ is not None else params}


def install():
    version = json.loads((REPO / "package" / "plugin.json").read_text(encoding="utf-8"))["version"]
    PLUGINS.mkdir(parents=True)
    reply = run([cmd("plugin.install", path=str(REPO / f"omigears-{version}.zip"))])[0]
    return reply["approval"]


APPROVAL = install()


def gear(entry, params):
    return cmd("plugin.run", path=str(PLUGINS / "omigears"), approval=APPROVAL, entry=entry, params=params)


T = [0, -1, 0, 0, 1, 0, 0, 0, 0, 0, 1, 100]  # a quarter turn about Z, then 100 up

# The designs edit cases start from: (file, steps).
fixtures = {
    "recorded-spur.sc": [gear("spur", {})],
    "recorded-herringbone.sc": [gear("herringbone", {})],
    "recorded-bevel.sc": [gear("bevel", {})],
    "recorded-pair-moved.sc": [gear("spur", {"mate_teeth": 30, "joints": False}), cmd("occurrence.move", occurrence=2, matrix=T), cmd("occurrence.move", occurrence=6, matrix=T)],
    "recorded-gearbox.sc": [gear("planetary-gearbox", {}), cmd("joint.drive", joint="Gearbox sun z12/18/48 m1.5 axis", value=100)],
}

# (file, entry, description, params, design, expected reply values, expected error)
cases = [
    ("spur", "spur", "Defaults: 20 teeth, module 2, drawn for printing", {}, None, None, None),
    ("spur-exact", "spur", "Drawn at its nominal size: no backlash, no bore clearance", {"fit": "exact"}, None, None, None),
    ("spur-pair", "spur", "A 20-tooth gear and its 30-tooth mate, in mesh, each a component, joined to turn together", {"mate_teeth": 30}, None, None, None),
    ("spur-modified", "spur", "Profile shift, a larger root fillet and tip relief", {"teeth": 12, "profile_shift": 0.3, "root_fillet": 0.4, "tip_relief": 0.05}, None, None, None),
    ("spur-crowned", "spur", "Crowned teeth: lofted through seven sections", {"crowning": 0.2, "bore": 6}, None, None, None),
    ("spur-hex-hub", "spur", "A hexagonal bore with a hub round it", {"bore": 8, "bore_shape": "hex", "hub": 6}, None, None, None),
    ("spur-d-bore", "spur", "A 5 mm D bore, its flat 4.5 mm from the far side as a NEMA 17 shaft has it", {"bore": 5, "bore_shape": "d", "hub": 5}, None, None, None),
    ("spur-keyway", "spur", "A 12 mm bore with a DIN 6885 keyway", {"teeth": 40, "bore": 12, "bore_shape": "keyway"}, None, None, None),
    ("spur-again", "spur", "A design that already has a feature and a body named Spur gear z20 m2 (a 10 mm box)", {}, "taken-names.sc", None, None),
    ("spur-refused", "spur", "Too few teeth is refused before anything is built", {"teeth": 3}, None, None, "invalid_input"),
    ("spur-edit-in-place", "spur", "The recorded spur (record 1, z20) changed to 24 teeth: the same component, sketch and extrude", {"teeth": 24, "op": "1"}, "recorded-spur.sc", {"edited": "in place", "record": "1"}, None),
    ("spur-edit-rebuilt", "spur", "The recorded spur given a bore and a hub: other steps, built again in the same component", {"bore": 6, "hub": 5, "op": "1"}, "recorded-spur.sc", {"edited": "rebuilt", "record": "1"}, None),
    ("spur-edit-mate", "spur", "The recorded spur given a mating gear: a second component, in mesh and joined", {"mate_teeth": 30, "op": "1"}, "recorded-spur.sc", {"edited": "rebuilt", "record": "1"}, None),
    ("spur-edit-old-record", "spur", "A spur recorded by OmiGears 0.50.2, which drew gears in the design itself: rebuilt as a component", {"teeth": 24, "op": "1"}, "recorded-spur-0.50.2.sc", {"edited": "rebuilt", "record": "1"}, None),
    ("spur-edit-unknown-record", "spur", "An op that names no gear of the design is refused", {"op": "7"}, "recorded-spur.sc", None, "invalid_input"),
    ("pair-edit-moved", "spur", "A pair the user moved (a quarter turn and 100 mm up): the mate changes to 40 teeth and stays in mesh where the pair is", {"mate_teeth": 40, "op": "1"}, "recorded-pair-moved.sc", {"edited": "in place", "record": "1"}, None),
    ("edit-gear", "edit", "Edit gear finds the picked spur's record and asks for the spur's form; outside the app SolidCraft answers that the form needs it", {"gear": [{"type": "body", "name": "Spur gear z20 m2"}]}, "recorded-spur.sc", None, "interactive_required"),
    ("helical", "helical", "Defaults: 20 teeth, 20 degree helix, right hand", {}, None, None, None),
    ("helical-pair", "helical", "A left-hand gear and its right-hand mate", {"hand": "left", "mate_teeth": 30, "helix_angle": 30, "thickness": 15}, None, None, None),
    ("herringbone", "herringbone", "Defaults: two half sweeps joined at mid-width", {}, None, None, None),
    ("herringbone-edit", "herringbone", "The recorded herringbone changed to 16 teeth, in place", {"teeth": 16, "op": "1"}, "recorded-herringbone.sc", {"edited": "in place", "record": "1"}, None),
    ("herringbone-edit-thickness", "herringbone", "The recorded herringbone made 30 mm wide: its sketches move to the new mid-width", {"thickness": 30, "op": "1"}, "recorded-herringbone.sc", {"edited": "in place", "record": "1"}, None),
    ("internal", "internal", "Defaults: a 60-tooth ring", {}, None, None, None),
    ("internal-pinion", "internal", "A ring with a 20-tooth pinion in mesh inside it", {"pinion_teeth": 20, "bore": 6}, None, None, None),
    ("rack", "rack", "Defaults: a rack and its 16-tooth pinion", {}, None, None, None),
    ("rack-only", "rack", "A rack alone", {"pinion_teeth": 0, "teeth": 12}, None, None, None),
    ("bevel", "bevel", "Defaults: two 20-tooth mitre gears in mesh at 90 degrees", {}, None, None, None),
    ("bevel-single", "bevel", "One bevel gear, for a 40-tooth mate that is not built", {"mate": False, "mate_teeth": 40}, None, None, None),
    ("bevel-flat", "bevel", "A 30-tooth gear and its 10-tooth pinion: full-depth teeth on a flat cone", {"teeth": 30, "mate_teeth": 10}, None, None, None),
    ("bevel-edit", "bevel", "The recorded bevel pair changed to 30 and 15 teeth, in place", {"teeth": 30, "mate_teeth": 15, "op": "1"}, "recorded-bevel.sc", {"edited": "in place", "record": "1"}, None),
    ("bevel-edit-bore", "bevel", "The recorded bevel pair given a 6 mm bore: the bore is part of the blank, so the edit is in place", {"bore": 6, "op": "1"}, "recorded-bevel.sc", {"edited": "in place", "record": "1"}, None),
    ("hypoid-gear", "hypoid", "Defaults: the gear of a hypoid pair", {}, None, None, None),
    ("hypoid-pinion", "hypoid", "The pinion of the same pair", {"member": "pinion"}, None, None, None),
    ("worm", "worm", "Defaults: a single-start worm", {}, None, None, None),
    ("worm-two-starts", "worm", "Two starts, left hand", {"starts": 2, "hand": "left"}, None, None, None),
    ("worm-with-wheel", "worm", "A worm and its 30-tooth wheel in mesh", {"wheel_teeth": 30}, None, None, None),
    ("worm-wheel", "worm-wheel", "Defaults: a 30-tooth wheel for a single-start worm", {}, None, None, None),
    ("cycloidal", "cycloidal", "Defaults: a 60-tooth wheel and its 10-leaf pinion", {}, None, None, None),
    ("planetary", "planetary", "Defaults: sun 12, three planets of 18 (placements of one component), ring 48", {}, None, None, None),
    ("planetary-gearbox", "planetary-gearbox", "Defaults: one stage, 5:1, ring housing, sun, three planets and the output carrier", {}, None, None, None),
    ("planetary-gearbox-two-stages", "planetary-gearbox", "Two stages in one ring, 25:1, a D bore for a motor and a hexagonal output shaft", {"stages": 2, "bore": 5, "bore_shape": "d", "output_shape": "hex"}, None, None, None),
    ("planetary-gearbox-edit", "planetary-gearbox", "The recorded gearbox, its sun turned 100 degrees, given a second stage: the output stays the same component", {"stages": 2, "op": "1"}, "recorded-gearbox.sc", {"edited": "rebuilt", "record": "1"}, None),
    ("gear-train", "gear-train", "Defaults: two stages of 12:36, 9:1, between two plates", {}, None, None, None),
    ("gear-train-four-stages", "gear-train", "Four stages of 10:30, 81:1, without plates", {"stages": 4, "pinion_teeth": 10, "gear_teeth": 30, "module": 1.5, "frame": False}, None, None, None),
    ("cycloidal-drive", "cycloidal-drive", "Defaults: an 11-lobe disc in a 12-pin housing", {}, None, None, None),
    ("cycloidal-reducer", "cycloidal-reducer", "Defaults: 11:1, housing, disc, eccentric and output plate", {}, None, None, None),
    ("cycloidal-reducer-refused", "cycloidal-reducer", "An input bore too large for the journal is refused", {"bore": 12}, None, None, "invalid_input"),
    ("pulley", "pulley", "Defaults: GT2 2 mm, 20 teeth, both flanges, the upper one sloped to print without support", {}, None, None, None),
    ("pulley-htd", "pulley", "HTD 5M, 24 teeth, no flanges, an 8 mm bore", {"belt": "htd_5m", "teeth": 24, "belt_width": 15, "flanges": "none", "bore": 8}, None, None, None),
    ("pulley-t5", "pulley", "T5, 20 teeth, lower flange only, a hexagonal bore", {"belt": "t5", "belt_width": 10, "flanges": "bottom", "bore": 6, "bore_shape": "hex"}, None, None, None),
    ("sprocket", "sprocket", "Defaults: 18 teeth for an 08B (1/2 in) chain", {}, None, None, None),
    ("sprocket-bicycle", "sprocket", "A 32-tooth chainring for a 3/32 in bicycle chain", {"chain": "bike_3_32", "teeth": 32}, None, None, None),
    ("ratchet", "ratchet", "Defaults: 16 teeth and a pawl on its pivot", {}, None, None, None),
    ("ratchet-clockwise", "ratchet", "Turning freely clockwise, 30 teeth, no pawl", {"teeth": 30, "direction": "cw", "pawl": False, "diameter": 80, "bore": 8}, None, None, None),
    ("geneva", "geneva", "Defaults: six slots, 40 mm between the axes", {}, None, None, None),
    ("geneva-four-slots", "geneva", "Four slots, both parts bored", {"slots": 4, "centre_distance": 50, "bore": 5, "driver_bore": 4}, None, None, None),
]

only = sys.argv[1:]
if not only:
    for stale in OUT.glob("*.json"):
        stale.unlink()
    for name, steps in fixtures.items():
        run(steps, save=OUT / name)
        print("design", name)
for name, entry, description, params, design, reply, error in cases:
    if only and name not in only:
        continue
    case = {"entry": entry, "description": description, "params": params}
    if design:
        case["design"] = design
    if error:
        case["expect"] = {"error": error}
    else:
        steps = [gear(entry, params), cmd("inspect.measure", summary=True), cmd("document.inspect", measure=False, timeline="summary", bodies=False)]
        try:
            res = run(steps, design_in=(OUT / design) if design else None)
        except Failed as e:
            print(name, "FAILED", e)
            continue
        got = res[0].get("result", res[0])
        failing = [f["name"] for f in res[2]["timeline"] if f.get("error")]
        assert not failing, (name, failing)
        expect = {}
        if reply:
            for key, value in reply.items():
                assert got.get(key) == value, (name, key, got.get(key))
            expect["reply"] = {"result": reply}
        expect["model"] = {"body_count": res[1]["body_count"], "total": {"volume_mm3": float(f"{res[1]['total']['volume_mm3']:.7g}")}}
        expect["tolerance"] = 0.001
        case["expect"] = expect
        print(name, expect["model"])
    (OUT / f"{name}.json").write_text(json.dumps(case, indent=2, ensure_ascii=False) + "\n", encoding="utf-8")
shutil.rmtree(WORK, ignore_errors=True)
