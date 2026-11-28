> **Archived.** OmiGears now lives in [omigamedev/omigears](https://github.com/omigamedev/omigears),
> built from the shared code in [omigamedev/omi-core](https://github.com/omigamedev/omi-core).
> Install and update from there; SolidCraft looks for new versions there too. This repository
> keeps the code and the releases up to 0.50.3 as they were.

# OmiGears: a SolidCraft plugin

Based on [Gears](https://github.com/bbonsen/solidcraftGearsPlugin) by bbonsen.

Makes gears, gear pairs, gearboxes and the mechanisms that go with them in SolidCraft. Its
twenty commands sit behind two buttons in the Plugins group on the Model tab, **Gears** and
**Gear drives**, and in the Plugins menu. You fill in a form, and the plugin computes the
profiles, then builds them with ordinary SolidCraft commands:

| Entry | What it makes |
|---|---|
| `spur` | A spur gear, extruded; with **Mating gear's teeth**, its mate too, in mesh |
| `helical` | A helical gear, its profile swept along the axis with a twist; optionally its mate |
| `herringbone` | Two helical halves swept outwards from mid-width with opposite twists, joined; optionally its mate |
| `internal` | A ring with teeth on the inside; optionally the pinion that runs in it |
| `rack` | A straight rack and the spur pinion that runs on it |
| `bevel` | A straight bevel gear and its mate at 90°: teeth lofted to the cone apex, cut to a turned blank |
| `hypoid` | One member of a hypoid pair (an approximation, see below) |
| `worm` | A worm: the thread's section coiled round a core; optionally its wheel, in mesh |
| `worm-wheel` | A helical gear sized for a worm |
| `cycloidal` | A gear with cycloidal (clock) teeth and its mate |
| `planetary` | A sun, its planets and a ring, in mesh |
| `planetary-gearbox` | A whole planetary reducer of one to four stages: ring housing, sun, planets, carriers, output shaft |
| `gear-train` | A compound spur reducer of one to six stages on two shafts, between two plates |
| `cycloidal-drive` | A cycloidal drive's lobed disc and its pin housing |
| `cycloidal-reducer` | A whole cycloidal reducer: housing, disc, eccentric input and output plate |
| `pulley` | A timing-belt pulley: GT2, HTD, T, MXL or XL, with or without flanges |
| `sprocket` | A roller-chain sprocket: ISO 606 and ANSI chains, bicycle chains or your own |
| `ratchet` | A ratchet wheel and its pawl |
| `geneva` | A Geneva drive: the slotted wheel and its driver |
| `edit` | **Edit gear**: reopens the form of anything above to change it where it is |

**Every part is a component.** A gear, a pawl, a housing: each is its own component with one
body, drawn about its own origin, and placed in the design by its component's placement. Move,
copy, pattern or join it as any other component. Equal parts are placements of one component: a
planetary set's planets, a gear train's compound gears and its two plates. Parts that work
together are **joined**: each gear turns on a revolute joint and the joints are coupled with the
right ratio, so driving one (Assemble > Drive Joints) turns the rest. A housing is held still.

The result is ordinary editable sketches, extrudes, sweeps, lofts, revolves and coils. The
timeline names each feature after its part ("Spur gear z20 m2", with its sketch "Spur gear z20 m2
profile"). A run is a single undo step. The design also keeps each run's inputs, so **Edit gear**
can reopen its form and change it ([Editing a gear](#editing-a-gear)). The plugin needs no file,
network or settings access.

![OmiGears: all you need is gears](images/omigears-landscape.png)

The pictures here are gears OmiGears made in SolidCraft and put in mesh there, then rendered in
Blender.

## Install

**Requires SolidCraft 0.50.0 or later.** OmiGears' version follows the SolidCraft release it
targets: 0.50.3 is built and tested for SolidCraft 0.50.0.

Download `omigears-0.50.3.zip` from the
[latest release](https://github.com/omigamedev/omigears/releases/latest). In SolidCraft
(desktop), open **Preferences > Plugins > Install plugin…** and pick it. The review lists the
SolidCraft commands it may use (sketches, solids, components, joints, the timeline and its own
data in the design); it asks for no file or network access, and its fuel and memory requests fit
SolidCraft's default limits. You can also install it from a script:

```json
[{"command":"plugin.install","params":{"path":"omigears-0.50.3.zip"}}]
```

OmiGears' plugin id is `omigears`, so its commands are `omigears.spur` and so on. A newer
OmiGears replaces an older one (by script, add `"replace": true`). Remove Gears 0.10.0 and
GearsCraft 0.50.0 (id `gears`) first, or you get two sets of buttons.

**Updates.** SolidCraft looks for newer versions itself, at each start and once a day, among the
releases of [omigamedev/omigears](https://github.com/omigamedev/omigears). A newer one shows
**Update to …** on the plugin's card in **Preferences > Plugins**.

## The two buttons

The Model tab's Plugins group shows **Gears** (single gears, pairs, and Edit gear) and **Gear
drives** (sets, gearboxes, pulleys, sprockets, the ratchet and the Geneva drive). Each opens a
menu of its commands by their titles; the Plugins menu lists them all. A command you pin to the
ribbon keeps its own button.

![The command icons at 96 px and 24 px, in the light and dark themes](icons/contact-sheet.png)

The icons are drawn like SolidCraft's own (`tools/make_icons.py`; `tools/icon_sheet.py` renders
this sheet with Inkscape).

## What every form has

**Made by** (the Fit section) says how the part will be made:

| Made by | Backlash | Bore clearance |
|---|---|---|
| 3D printing (FDM), the default | 0.1 mm off each tooth, 0.04 × module above module 2.5 | 0.2 mm on a bore's diameter or its width across flats |
| Machining (exact size) | 0 | 0 |
| Custom | as given | as given |

A printed tooth comes out a little thick and a printed hole a little small, so a pair drawn exact
binds and a shaft does not go in. The same clearance widens a pulley's grooves and a sprocket's
seats, and sets the running gaps in the gearboxes. A printed gear's reply also says when a 0.4 mm
nozzle will not do its teeth justice: a module under 1, or tips thinner than one printed line.

**Bore** takes a shaft of any of six sections:

| Shape | Size | Notes |
|---|---|---|
| Round | diameter | |
| D (one flat) | diameter | **Across the flat** is from the flat to the far side; automatic is 0.5 mm off the diameter, as motor shafts have: 5 mm gives 4.5 (NEMA 17), 6.35 gives 5.85 (NEMA 23), 3 gives 2.5 (N20) |
| Double D (two flats) | diameter | **Across the flat** is between the flats; automatic is 0.7 of the diameter (a 28BYJ-48 is 5 mm and 3, a TT motor 5.4 and 3.7) |
| Hexagon | across flats | |
| Square | across flats | |
| Round with a keyway | diameter | The key's width and depth from DIN 6885 |

A **hub** is a boss on the top face round the bore, for more grip on the shaft. A mating gear's
bore is a size only: it takes the shape of the gear's own.

**Plane** lays the part on XY, XZ or YZ. **Joints**, where a run makes parts that move together,
makes the joints and couples them; clear it to place the parts only. Joints hold a part to the
design itself, so they are made only when the parts go into the design, not into a component
you are working in.

Fields that only matter for another field's value are hidden until they do, and a hidden field is
not read: a script that gives one is told nothing, it simply has no effect.

**Names.** Every name a run gives gets a suffix when the design already has it: a second
identical spur is "Spur gear z20 m2 (2)".

**Long jobs.** `herringbone`, `worm`, `bevel` and `hypoid` run as long jobs: up to ten minutes,
with a progress row and a cancel button, and no live preview. The others preview as you type and
must finish within 30 s.

## Editing a gear

Each run is recorded in the design: the command, its inputs, the components it made and where it
put them, their sketches and features, and the joints. The record is saved with the design and
follows undo and redo.

**Edit gear** (in the Gears menu) changes a gear, a pair or a whole gearbox after the fact. Pick
any of its bodies, or one of its faces, and Run: its own form opens, filled in with the inputs it
was made with. Change them and Run again.

- **Most changes are made in place**: more teeth, another module, width, bore, fit. A part that
  takes the same kinds of sketches and features as before keeps them: each sketch takes its new
  outline and plane and keeps its id, and each feature is rebuilt with its new inputs. Features
  you added after the gear (a hole, a fillet) are rebuilt on the changed gear.
- **A part that takes other steps is rebuilt in its own component**: crowning or a hub turned on
  or off, another number of worm starts, a pulley's flanges. A later feature that referred to a
  face of the old part may need it picked again: the reply lists the features that fail
  (`failing`).
- **Parts come and go with the inputs**: a mate asked for is made as a new component, one left
  out is deleted, and a gearbox given another stage keeps its ring, sun and output.
- **The gear stays where you put it.** If you moved the gear, a pair or a set, the edit keeps
  it there: the placement its first part has now, against the one its run gave it, is applied to
  every part the edit places. A changed mate lands in mesh with the gear where the gear is.
- **Joints are made again**, since a joint holds its part still, and turned as far as they
  were.
- **Names follow the new inputs**, as a new run's would.
- **If everything of the gear was deleted**, the edit makes it anew.

While it works, the edit rolls the history back to just before the gear, so later features are
rebuilt once, not after each change, and puts the history marker back where it was.

Limits:

- A gear made by OmiGears 0.50.2, which drew gears in the design itself, is rebuilt as a
  component by its first edit. Gears made before 0.50.2 have no record: make them again.
- Edit gear opens a form, so it needs the app. In a script, through MCP or in
  `solidcraft-cli plugin test`, call the gear's command with the inputs to change and `"op"` set
  to the gear's record, which every run's reply gives as `record`: `{"teeth": 24, "op": "1"}`
  changes gear 1 to 24 teeth and keeps its other inputs.
- A design whose OmiGears data a newer version saved is only read: this version makes gears in
  it, but does not record or edit them.

## Spur, helical and herringbone gears

| Field | Default | |
|---|---|---|
| Teeth | 20 | 6 to 150 |
| Module (mm) | 2 | The pitch diameter is module × teeth. Gears mesh only with the same module. For a helical gear this is the normal module |
| Pressure angle (°) | 20 | 25 carries more load and takes fewer teeth without undercut |
| Helix angle (°), Hand | 20, right | `helical` and `herringbone`. A mating gear has the same angle and the other hand |
| Face width (mm) | 10 (herringbone 20) | |
| Bore, Bore shape, Hub | none | See above |
| Mating gear's teeth | 0 (none) | Builds the mate as a component of its own, in mesh, and couples the two |
| Profile shift x | 0 | Moves the teeth out by x × module: a positive shift thickens the root and avoids undercut on few teeth. A shifted pair sits further apart, and both gears' tips are shortened to keep the root clearance |
| Root fillet (× module) | 0.3 | Rounds each tooth's foot. One too large for the tooth space is drawn as large as fits |
| Tip relief (mm), Relief length | 0 | Taken off each flank at the tip, so teeth enter the mesh without a knock |
| Crowning (mm) | 0 | `spur`: thins each flank towards both faces, so the teeth bear at mid-width |

The teeth are standard full depth: addendum 1 × module, dedendum 1.25 × module. Each flank is an
involute of the base circle drawn as one smooth curve through a few points, with true arcs for the
tip, the root and the fillets, so a flank is one face on the body: lighter models, faster
features and smooth printed teeth. Undercut is not modelled: below about 17 teeth at 20° the
reply warns, and says what profile shift avoids it.

A helical gear whose teeth lean across less than half a pitch of its face runs little smoother
than a spur gear; the reply says what face width gives a full pitch. A herringbone gear cancels
the axial thrust a helical pair makes and prints flat without support.

## Internal gears, racks and planetary sets

`internal` makes a ring of 12 to 300 teeth with a rim outside the tooth roots (automatic: 3 ×
module). **Pinion's teeth** also builds the spur pinion in mesh inside it; the ring's tips are
then kept clear of that pinion's flanks.

`rack` makes a rack along X with its pitch line on y = 0, and by default the 16-tooth pinion over
its middle tooth. The pinion turns and the rack slides, coupled as a rack and pinion.

`planetary` makes a sun, its planets and a ring: the ring has sun + 2 × planet teeth, and the
planets space evenly only when sun + ring teeth divide by their number, which the form checks.
The planets are placements of one component.

## Bevel and hypoid gears

`bevel` makes a straight bevel gear for shafts at 90°, and by default its mate, meeting at the
common cone apex. The teeth are spherical involutes of full depth at the heel, lofted to the apex
and cut to a turned blank: back cone, front cone and back face. **Face width** and **Back
thickness** are automatic at 0. A miter pair is 20:20.

`hypoid` makes one member of a hypoid pair, gear or pinion, as a spiral bevel with the shaft
offset: an approximation for models and prints, not a cutting specification.

## Worms and worm wheels

`worm` makes a worm of 1 to 6 starts; its pitch diameter is the diameter factor × module.
**Wheel's teeth** also builds the wheel in mesh, at the standard centre distance, and couples the
two. `worm-wheel` makes the wheel alone: a helical gear whose helix is the worm's lead. Lead
angles over 30° are refused: the wheel's teeth would foul the worm's root.

## Cycloidal gears

`cycloidal` makes clock-style gears: epicycloid tips on hypocycloid flanks, drawn for one mate.
They run correctly only with that tooth count and exactly at the centre distance the reply gives.

## Gearboxes

Every gearbox part prints flat. The pins that planets and output discs turn on are holes for
steel pins or screws, not printed studs.

### Planetary gearbox (`planetary-gearbox`)

A ring housing with the teeth inside it, an input sun with a bore for the motor, and one to four
stages. Each stage's planets turn on pins held by the carrier above them; a carrier bears the
next stage's sun, and the last carrier the output shaft (round, D, hexagonal or square). The
ratio is (1 + ring / sun teeth) to the power of the stages: 5:1, 25:1, 125:1 with the defaults.
The planets of every stage are placements of one part, and so are the carriers between stages.
The sun, the carriers and every planet are joined and coupled: turn the sun and the whole
gearbox turns, the output the same way and ratio times slower.

### Gear train (`gear-train`)

A compound spur reducer: an input pinion, compound gears (a gear with the next stage's pinion on
it) alternating between two shafts, and an output gear; ratio (gear / pinion teeth) to the power
of the stages. The compound gears turn freely on the shafts. **Build the two plates** adds a
plate under and over the gears with the shafts' holes and a hole at each corner for a spacer.

### Cycloidal reducer (`cycloidal-reducer`)

A cycloidal drive made whole: the pin housing, the lobed disc, the eccentric input (a base with
the journal the disc turns on, off-centre by the eccentricity, and the motor's bore on the axis)
and the output plate, whose pins each run round a hole of the disc. The ratio is pins − 1, and the
output turns against the input. The disc is coupled to the eccentric and the output to both, so
driving the eccentric shows the motion. One disc is not balanced: keep the speed low.

`cycloidal-drive` makes the disc and the housing only, for your own eccentric and output.

## Pulleys and sprockets

`pulley` makes a timing pulley for a belt of 11 kinds:

| Belt | Pitch (mm) | Groove |
|---|---|---|
| GT2 2 mm, 3 mm, 5 mm | 2, 3, 5 | The belt tooth's own arcs, from Gates' drawings |
| HTD 3M, 5M, 8M | 3, 5, 8 | A round bottom and straight flanks |
| T2.5, T5, T10 | 2.5, 5, 10 | Trapezoidal, the narrow gap of DIN 7721 |
| MXL, XL | 2.032, 5.08 | Trapezoidal, ISO 5294 |

The outside diameter is the pitch diameter less the belt's pitch-line allowance, so a GT2
20-tooth pulley is 12.22 mm. **Flanges** can be on both sides, below only, or left out (the face
is then wider). The upper flange rises at 45° from the pulley, so it prints without support. A
pulley has up to 150 teeth; above 72 its teeth's corners are drawn sharp, which keeps a large
pulley quick to build and is finer than a printer rounds them anyway.

`sprocket` makes a sprocket with the tooth form of ISO 606 (a seat for the roller, and flanks it
rolls out on) for 04B to 12B, ANSI 25 to 60 and the two bicycle chains, or a custom pitch, roller
and width. The thickness is automatic: 0.93 of the chain's inner width.

## Ratchet and Geneva drive

`ratchet` makes a ratchet wheel that turns freely one way, and its pawl: the pawl's tip fills
the tooth space, one side on a tooth's steep face and the other along the back of the tooth
behind, which lifts it as the wheel turns. Its pivot lies on the tangent at the tooth, so the
load passes through the pivot. The pawl needs a spring, or its weight, to stay in the teeth.

`geneva` makes a Geneva drive of 3 to 24 slots: each turn of the driver moves the wheel one
step and holds it still for the rest of the turn. The driver's pin enters each slot square to it,
and its disc is cut away exactly where the wheel's rim must pass. The step is not a constant
ratio, so the two joints are not coupled.

## Printing gears

- Print gears flat, the axis upright: teeth are strongest along the layers.
- Module 1 or more for a 0.4 mm nozzle; 1.5 to 2 prints best.
- Leave **Made by** on 3D printing. If your printer's holes come out tight, use Custom and raise
  the bore clearance; if a pair still binds, raise the backlash.
- Five or more walls and 35 % infill or more make teeth that last.
- Herringbone gears print without support and stay in line by themselves.
- Turn on your slicer's elephant-foot compensation (0.15 to 0.2 mm): a flared first layer makes a
  gear too wide at its bottom face.
- Grease printed gears, and keep PLA below about 55 °C.

## Build

```bash
rustup target add wasm32-unknown-unknown
cargo install wasm-tools
./build.sh          # tests, builds the component, writes omigears-0.50.3.zip
./build.sh --test   # and runs plugin-tests/ through SolidCraft itself
```

`build.sh` writes `package/plugin.json` from the entries' declarations (`cargo run --example
manifest`; the forms and the checks the plugin makes come from the same code in `src/schema.rs`
and `src/entries/`, so they cannot drift apart), then packs the manifest, the component, the
licence, `THIRD-PARTY-LICENSES.txt` and `icons/*.svg`. It needs Python 3. When it finds
`solidcraft-cli` (on the `PATH`, or named by `SOLIDCRAFT_CLI`; Windows installs it in
`C:\Program Files\SolidCraft`), it checks the package as Install does. SolidCraft reads at most
64 KiB of manifest; a unit test fails when it grows past that.

The source:

| File | What is in it |
|---|---|
| `src/gear.rs`, `src/tooth.rs`, `src/mech.rs` | The geometry: involute, bevel, worm and cycloidal gears; ratchets, Geneva drives, sprockets and pulleys. No SolidCraft in them |
| `src/outline.rs`, `src/sketch.rs` | Outlines as lines, curves, arcs and circles, and the sketch SolidCraft takes in one command |
| `src/schema.rs`, `src/manifest.rs` | The forms' fields, and `plugin.json` written from them |
| `src/bore.rs` | Fits, bores and hubs |
| `src/model.rs` | A run: components, placements, joints and couplings |
| `src/entries/` | Each command: its form and how it builds what the form asks for |
| `src/edit.rs` | The records and Edit gear |

`plugin-tests/` holds cases for `solidcraft-cli plugin test`, which installs the package in a
scratch folder and runs each entry in SolidCraft's own modelling kernel. Each case gives the
bodies and the volume to expect, to 0.1 %: what the entry made in SolidCraft 0.50.0 when the
case was written, so a change to a profile shows. `tools/make_plugin_tests.py` writes the cases
and their designs from the built plugin; run it when a profile or a default changes, and read
the diff. The edit cases start from designs that hold
recorded gears (`recorded-*.sc`): a spur, a herringbone, a bevel pair, a pair the user moved, a
gearbox with its sun turned, and a spur recorded by OmiGears 0.50.2. With `--test`, a case that
fails, or an entry no case covers, fails the build.

`host-check/` runs the packaged component inside SolidCraft's real runtime crate
(`craft-plugin-wasm`) with a host that records each command, and tries the largest inputs the
forms allow, and edits of them, against the fuel, memory and message-size limits. It expects a
SolidCraft checkout next to this repository:

```bash
git clone --depth 1 https://github.com/tangency-labs/solidcraft ../solidcraft
cd host-check && cargo run --release
```

`wit/plugin.wit` is copied unchanged from SolidCraft 0.50.0 (`crates/craft-plugin/wit/plugin.wit`,
MIT OR Apache-2.0): `craft:plugin@0.2.0`.

## Releasing

A release is built and tested on the dev machine and published with the GitHub CLI (`gh`):

1. Set the version in `Cargo.toml` (the manifest takes it from there) and in
   `solidcraft-workshop.json` (its `version` and the package's file name): it follows the
   SolidCraft release OmiGears targets. Write `release-notes/<version>.md`.
2. Run `./build.sh --test`, commit, then tag (`v` and the version) and push both:
   `git tag v0.50.3 && git push origin main v0.50.3`.
3. Publish the release with the zip and the notes:
   `gh release create v0.50.3 omigears-0.50.3.zip --title "OmiGears 0.50.3" --notes-file release-notes/0.50.3.md`.

SolidCraft offers the release to installed copies at their next start or within a day.

**Workshop.** OmiGears is listed at <https://workshop.solidcraft.io/plugin/omi/omigears>.
`solidcraft-workshop.json` describes it: its summary, tags, the release's zip and its pictures
(in `images/`; the first is the cover). The Workshop reads that file from `main` and the files it
names at the tag of its version. After each release, check `omigamedev/omigears` under **List
from GitHub** on the Workshop's publish page. The listing's description is
`workshop-description.md`, pasted into the listing's **Edit** › Description.

## How SolidCraft plugins work

- A plugin is a WebAssembly **component** plus `plugin.json`.
- It runs sandboxed: no WASI, no network, and fuel, memory, host-call and time limits. A command
  entry gets at most 30 s and 256 host calls; an entry marked `"job": true` gets ten minutes and
  runs without a live preview.
- It can only call the SolidCraft commands listed in the manifest's `runtime.commands`, the same
  commands MCP clients use. If a command fails, the run stops and is rolled back, so this plugin
  checks every input before its first command and reads the design's names first.
- `runtime.entries` declares each entry's input schema. SolidCraft draws the form from it and
  calls the component's `execute(entry, params)`. A form previews its entry on a scratch copy of
  the design as you type.
- A plugin can keep its own data in the design (`storage@0.1`) and ask for a form to open, filled
  in, after its run (`forms@0.1`); Edit gear is built from those two.

## Status

Every entry has been run through SolidCraft 0.50.0 with `solidcraft-cli plugin test` (the cases
in `plugin-tests/`). Pairs and sets drawn exact show no overlap in SolidCraft's interference
check beyond hairline contact (under 0.1 mm³), at rest and with their joints driven through
several angles: spur, helical, internal, rack, bevel, worm and cycloidal pairs, the planetary
gearbox of one to three stages, gear trains of one to four stages and the cycloidal reducer. The
Geneva drive was stepped through a whole index with no overlap. Every entry has been edited
through its record.

With default inputs a spur gear takes about a second, a spur pair 3 s, a planetary gearbox 4 s,
a gear train 7 s, a herringbone gear 6 s (a job) and a bevel pair about 20 s (a job).

## License

[MIT](LICENSE): copyright 2026 bbonsen, who wrote Gears (up to 0.10.0), and omigamedev. The zip
also carries `THIRD-PARTY-LICENSES.txt`, the licences of the Rust crates compiled into the plugin.
`wit/plugin.wit` is SolidCraft's plugin interface, copied unchanged and licensed by its authors
under MIT OR Apache-2.0.
