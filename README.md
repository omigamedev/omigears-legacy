# OmiGears: a SolidCraft plugin

Based on [Gears](https://github.com/bbonsen/solidcraftGearsPlugin) by bbonsen.

Makes gears in SolidCraft. It adds twelve commands to the Plugins group on the Model tab and to the
Plugins menu. You fill in a
form, and the plugin computes the tooth profile, then builds it with ordinary SolidCraft
commands:

| Entry | Builds it as |
|---|---|
| `spur` | The profile (a closed sketch polyline, plus an optional bore circle), extruded |
| `helical` | The profile, swept along a straight line on the gear's axis with a twist |
| `herringbone` | Two helical halves swept outwards from mid-width with opposite twists, joined |
| `bevel` | The heel profile, swept towards the cone apex while it shrinks; the bore is cut after |
| `worm` | The thread's axial section coiled round a core cylinder, one turn per lead, cut to length |
| `worm-wheel` | A helical gear that meshes with a `worm` |
| `internal` | A ring with teeth on the inside: an outer circle and the toothed inner outline, extruded |
| `planetary` | A sun, its planets and a ring, each extruded as its own body, all placed in mesh |
| `rack` | A straight rack, extruded, plus (optionally) a spur pinion extruded in mesh with it |
| `cycloidal` | A gear with cycloidal (clock-style) teeth, and optionally its mate, extruded in mesh |
| `cycloidal-drive` | A cycloidal reducer's lobed disc and its pin housing, each extruded as its own body |
| `hypoid` | One member of a hypoid pair: the heel profile swept towards the apex while it shrinks and twists (an approximation, see below) |

The result is ordinary editable sketches, extrudes, sweeps, lofts and coils, so you can modify it
later. The timeline names each feature after its gear ("Spur gear z20 m2", with its sketch
"Spur gear z20 m2 profile"). The whole run is a single undo step. The plugin needs no file,
network or settings access.

A run also asks SolidCraft to hide the sketches it drew. Extrude hides its own sketch anyway,
but the sketches of sweeps, lofts and coils stay shown for now: SolidCraft (0.49 to the 0.51
development line) keeps the bodies, placements, folders and joints a plugin hides when it
accepts the run, but not its sketches. Hide them in the browser, or leave them for SolidCraft
to fix.

![Two meshing profiles](preview.png)

## Install

**Requires SolidCraft 0.49.1 or later; 0.50.0 or later shows the forms best.** Older releases
refuse the manifest: it names the repository its updates come from (`updates`, new in 0.49.1)
and marks the slowest entries as long jobs (`"job": true`, new in 0.48). What each release adds:

| SolidCraft | What the plugin uses |
|---|---|
| 0.44 | Its own icon on every command, and pictures in the hand dropdowns |
| 0.46 | Fields that only matter for another field's value are hidden until they do |
| 0.48 | Long jobs (required) |
| 0.49.1 | Update checks (required), and the fields in a sensible order instead of alphabetically |
| 0.50 | Folding "Tooth modifications" and "Options" sections |

OmiGears' version follows the SolidCraft release it targets: 0.50.1 is built and tested for
SolidCraft 0.50.0, and runs on 0.49.1 and later.

Download `omigears-0.50.1.zip` from the
[latest release](https://github.com/omigamedev/omigears/releases/latest). In SolidCraft
(desktop), open **Preferences > Plugins > Install plugin…** and pick it. It asks for no
permissions, and its fuel and memory requests fit SolidCraft's default limits. You can also
install it from a script:

```json
[{"command":"plugin.install","params":{"path":"omigears-0.50.1.zip"}}]
```

OmiGears' plugin id is `omigears`, so its commands are `omigears.spur` and so on. It installs
beside Gears rather than over it: remove Gears 0.10.0 first (and GearsCraft 0.50.0, this plugin's
first release, under the id `gears`), or you get two sets of buttons. A newer OmiGears replaces
an older one: the review says "This replaces the installed OmiGears …" and Install replaces it.
By script, add `"replace": true`.

**Updates.** Once OmiGears is installed, SolidCraft looks for newer versions itself: at each
start, and once a day while it stays open, it asks GitHub for the latest release of
[omigamedev/omigears](https://github.com/omigamedev/omigears). A newer one shows **Update to
…** on the plugin's card in **Preferences > Plugins**; it is downloaded, checked against the
checksum GitHub lists for it, and installed after the same review as Install, with no restart.
Pre-releases are never offered, and SolidCraft's **Check at start and once a day** setting turns
the checks off. Only the first install is by hand.

## Command names

Each entry declares two names in its manifest `slots`:

- a `menu` slot whose name is the command's title: in the Plugins menu, on its dialog and in the
  ribbon button's hover text ("OmiGears: Spur gear");
- a `ribbon` slot whose name is the short label under its ribbon button ("Spur").

That is how SolidCraft reads slot names, from 0.43 to the current 0.51 development line. (Its
`docs/plugins.md` says a `ribbon` slot named other than a Design tab adds a Plugins ribbon tab;
the code, `crates/ui-egui/src/plugin_slots.rs`, adds no such placement and uses the name as the
label of the button in the Model tab's Plugins group.)

| Entry | Title | Ribbon label |
|---|---|---|
| `spur` | Spur gear | Spur |
| `helical` | Helical gear | Helical |
| `herringbone` | Herringbone gear | Herringbone |
| `internal` | Internal gear | Internal |
| `planetary` | Planetary gear set | Planetary |
| `rack` | Rack and pinion | Rack |
| `bevel` | Bevel gear | Bevel |
| `hypoid` | Hypoid gear | Hypoid |
| `worm` | Worm | Worm |
| `worm-wheel` | Worm wheel | Worm wheel |
| `cycloidal` | Cycloidal gear | Cycloidal |
| `cycloidal-drive` | Cycloidal drive | Cyclo drive |

## Icons

Every command has its own icon, on its ribbon button, in the Plugins menu and in its dialog's
header (SolidCraft 0.44 and later, through `x-solidcraft-icon` in each entry's input schema; the
package ships them in `icons/`):

![The twelve command icons at 96 px and at 24 px in light and dark themes](icons/contact-sheet.png)

They are drawn from the plugin's own geometry code (`cargo run --example icons` rewrites them):
the real tooth outlines for spur, internal, planetary, rack and pinion, worm wheel and both
cycloidal entries, and side views from the same formulas for helical, herringbone, bevel,
hypoid and worm (tooth lines turning at the helix angle, running to the cone apex, following the
thread). Teeth are few so they stay legible at toolbar size, and mating parts are drawn slightly
apart. They are in SolidCraft's icon SVG subset, which the app checks before drawing one:
`viewBox="0 0 64 64"` with no fixed size, absolute path commands only, artwork centred inside
5…59, 2.55-unit lines, and only `currentColor`, so they follow the light and dark themes.
`solidcraft-cli plugin check` reports any icon the app would refuse.

The **Hand** dropdowns (helical, herringbone, worm, worm wheel, hypoid) also show a picture of
each choice, `icons/hand-right.svg` and `icons/hand-left.svg`: a helix whose visible side rises to
the right, as an ordinary screw's does, or to the left.

## Forms, repeated runs and long runs

- **Fields in order.** Each form lists its fields as this README does: the gear first, then
  **Tooth modifications** where it has them (the rack's **Pinion**, the drive's **Output
  holes**), then **Options** (backlash, plane, points per flank). SolidCraft 0.49.1 and later
  keep that order (`x-solidcraft-field-order`); earlier ones sort fields by their keys. From
  0.50 the headings fold.
- **Fields that depend on others.** Relief length shows once tip relief is set, the rack's
  pinion fields while it has a pinion, the cycloidal mate's bore while the mate is built, and
  the cycloidal drive's output pin and circle while it has output holes (SolidCraft 0.46 and
  later). A hidden field is left out of the run.
- **Run it again.** Every name a run gives (sketches, features, bodies) gets a suffix when the
  design already has it: a second identical spur is "Spur gear z20 m2 (2)", all of a second
  planetary set's parts "… (2)". Joins and cuts work on the body their own run made, whatever
  name SolidCraft gave it. (Gears 0.10.0 failed on a second run with "another feature is called …",
  which also stopped the mate of a miter bevel pair and of a herringbone gear.)
- **Long jobs.** `herringbone`, `worm` and `hypoid` run as long jobs: up to ten minutes, a
  progress row with a cancel button, and no live preview in their forms. The others preview as
  you type and must finish within 30 s. In SolidCraft 0.48 to 0.50 that time includes the
  modelling kernel's own work, which grows with the number of segments in a profile (a 5000
  segment ring takes about 20 s to extrude); from 0.51 only the plugin's own code counts. If a
  very large gear runs out of time, lower **Points per flank**.
- **Rings have a size limit.** SolidCraft's extrude (0.49 to 0.51 at least) fails with "SMLib's
  result is not a closed solid" on a profile of more than about 5000 segments around a hole: a
  bore, or a ring gear's outer circle. A plain 6000-segment outline still extrudes. Rather than
  wait for that failure, a run whose outline around a hole is over 5000 segments is refused
  with the most points per flank (or per lobe) that fit, for example 6 for a 300-tooth ring.

## Inputs (entry `spur`)

| Field | Default | Meaning |
|---|---|---|
| `teeth` | 20 | 6–150 |
| `module` | 2 | Tooth size in mm. Pitch diameter = module × teeth |
| `pressure_angle` | 20 | 14.5, 20 or 25 degrees |
| `thickness` | 10 | Face width (extrude distance) in mm |
| `bore` | 0 | Centre hole diameter in mm. 0 means no hole |
| `backlash` | 0 | Thins each tooth by this much at the pitch circle, in mm |
| `plane` | XY | XY, XZ or YZ |
| `flank_points` | 8 | Points per tooth flank (2–40). More points give a smoother tooth but a heavier sketch |

The plugin returns the pitch, tip, root and base diameters. Two gears with the same module
and pressure angle mesh when their centres are **(z1 + z2) × module / 2** apart.

## Tooth modifications

![Profile shift, root fillet and tip relief against the standard tooth (dashed)](preview-mods.png)

| Field | Default | Meaning | Entries |
|---|---|---|---|
| `profile_shift` | 0 | Profile shift coefficient x, −0.6 to 1.2 | `spur`, `helical`, `herringbone`, `rack` (pinion) |
| `root_fillet` | 0 | Root fillet radius as a multiple of the module, 0–0.6; 0.38 is the standard rack's | those, and `planetary` (sun and planets) |
| `tip_relief` | 0 | Material removed from each flank at the tip, mm, up to 0.2 × module | same as `root_fillet` |
| `relief_length` | 0.5 | Where the relief starts, as a fraction of the addendum down from the tip. On the forms once tip relief is set | same as `root_fillet` |
| `crowning` | 0 | Material removed from each flank at both faces, mm, up to 0.1 × module | `spur` |

- **Profile shift** moves the tooth outward by x × module. Tip and root move out by that much,
  and the tooth thickens at the pitch circle by 2·x·module·tan α. A positive shift strengthens
  a small pinion's root and avoids undercut: when a gear has too few teeth, the reply's warning
  gives the shift that cures it (about 0.41 for 10 teeth at 20°). On helical gears the shift is
  in the normal plane. A mate shifted the opposite way (x2 = −x1) keeps the standard centre
  distance. Otherwise the gears sit further apart, at the operating distance from
  inv αw = inv α + 2·tan α·(x1 + x2)/(z1 + z2); the reply gives the formula. The `rack` entry
  moves a shifted pinion out by x × module so it stays in mesh. Planetary sets have no shift
  input, because placing the planets relies on standard centre distances.
- **Root fillet** replaces the sharp corner where the flank meets the root circle with an arc of
  that radius, tangent to both. It is refused if it does not fit the tooth space.
- **Tip relief** thins each flank linearly, from nothing at the start radius to `tip_relief` at
  the tip, so the teeth go in and out of mesh more smoothly under load.
- **Crowning** thins each tooth toward both faces along a parabola, to nothing at mid-width, so
  a slightly misaligned pair still bears in the middle. The tooth then varies along the face, so
  a crowned spur is a loft through 7 sections (`solid.loft`) instead of an extrude. Crowning is
  only available on straight-toothed spur gears.

Internal, bevel, hypoid, worm and cycloidal entries do not take these modifications.

## Extra inputs (entry `helical`)

`helical` takes every input above, plus:

| Field | Default | Meaning |
|---|---|---|
| `helix_angle` | 20 | Helix angle β, more than 0 and up to 45 degrees |
| `hand` | right | `right` or `left` |

For a helical gear, `module`, `pressure_angle` and `backlash` are **normal** values, as a
catalogue or hob gives them. The plugin draws the profile in the transverse plane:

- transverse module = module / cos β
- transverse pressure angle = atan(tan α / cos β)
- pitch diameter = teeth × module / cos β
- addendum and dedendum stay 1 and 1.25 normal modules

The sweep twists the profile by face width × tan β / pitch radius. A right-hand gear twists
right-handed about its axis as it advances along it. The plugin also returns the transverse
module and pressure angle, the twist and the lead.

Two helical gears on parallel shafts mesh when they have the same normal module, pressure angle
and helix angle, and **opposite hands**. Their centres sit (z1 + z2) × transverse module / 2
apart.

## Herringbone (entry `herringbone`)

Takes the same inputs as `helical`, with a default face width of 20 mm. `hand` is the hand of
the half on the +normal side; the other half has the opposite hand. A mating herringbone gear
needs the same helix angle and the opposite hand. The halves cancel each other's thrust, so the
gear needs no thrust bearing.

## Straight bevel gears (entry `bevel`, shafts at 90°)

| Field | Default | Meaning |
|---|---|---|
| `teeth` | 20 | This gear's teeth |
| `mate_teeth` | 20 | The mating gear's teeth (equal teeth make a 45° miter pair) |
| `module` | 2 | Module at the large end (heel) |
| `pressure_angle` | 20 | 14.5, 20 or 25 degrees |
| `face_width` | 0 | Tooth length along the cone in mm. 0 means a third of the cone distance; at most half |

`bore`, `backlash`, `plane` and `flank_points` work as for `spur`.

The heel lies on the sketch plane, and the teeth run along +normal towards the apex. The pitch
angle is atan(teeth / mate_teeth). The heel profile uses Tredgold's approximation, the usual way
straight bevel teeth are drawn: it is the profile of a spur gear with teeth / cos(pitch angle)
teeth on the back cone, laid into the plane square to the axis. A scaled sweep then takes every
point of it straight towards the cone apex.

To make the mate, swap `teeth` and `mate_teeth`. The two axes meet at 90° at the cone apex, which
is `apex_distance_mm` (returned) along each gear's axis from its heel plane.

## Worms (entry `worm`) and worm wheels (entry `worm-wheel`)

| Field | Default | Meaning |
|---|---|---|
| `module` | 2 | Axial module: the thread's axial pitch is π × module |
| `starts` | 1 | Thread starts, 1–6. Gear ratio = wheel teeth / starts |
| `diameter_factor` | 10 | q, 5–30: worm pitch diameter = q × module |
| `pressure_angle` | 20 | Axial pressure angle, 10–30 degrees |
| `hand` | right | `right` or `left` |
| `length` | 6 axial pitches | Worm length in mm (`worm` only; at most 40 turns of the thread) |
| `teeth` | 30 | Wheel teeth (`worm-wheel` only) |
| `thickness` | 10 | Wheel face width in mm (`worm-wheel` only) |

`bore`, `backlash` and `plane` work as for `spur`, and `flank_points` for the wheel.

The worm has a straight-sided axial profile (type ZA, Archimedean), with addendum 1 × module and
dedendum 1.25 × module. Swept along a helix, one turn per lead, that axial section is the exact
thread. The plugin extrudes a core cylinder at the root diameter, draws each start's axial
section in a plane through the axis (a trapezoid reaching a little into the core, so the two
overlap rather than touch), coils it round the core with SolidCraft's Coil and joins it, then
cuts the worm to length so the thread runs out square at both ends. Each start is its own coil,
one axial pitch on from the last.

Up to Gears 0.10.0 the worm was its section square to the axis swept with a twist of a full turn per
lead. That is the same solid, but SolidCraft took minutes over it: with the default inputs it
ran out of time and the worm was never built. The coil takes seconds.

The wheel is a helical gear with the same transverse module and pressure angle as the worm's
axial ones, and a helix angle equal to the worm's lead angle, with the same hand. Its axis
crosses the worm's at 90°, `centre_distance_mm` (returned) away. A real worm wheel is throated:
its rim curves to wrap around the worm. This one is not, so the teeth touch at points rather
than along lines. That is fine for light loads and 3D printing.

## Internal gears (entry `internal`)

| Field | Default | Meaning |
|---|---|---|
| `teeth` | 60 | 12–300 |
| `module` | 2 | |
| `pressure_angle` | 20 | 14.5, 20 or 25 degrees |
| `thickness` | 10 | Face width, mm |
| `rim` | 3 × module | Solid rim outside the tooth roots, mm |
| `pinion_teeth` | 0 | Optional: the pinion you plan to run inside, to warn about tip interference |

`backlash`, `plane` and `flank_points` work as for `spur`.

The ring's teeth point inwards: their tips are at pitch − module and their roots at
pitch + 1.25 × module. A ring's tooth spaces have the shape of an external gear's teeth, so the
inner outline is built as one, and a tooth is centred on +x. Any spur gear with the same module
and pressure angle meshes inside, its centre (ring teeth − pinion teeth) × module / 2 from the
ring's centre. Keep the ring at least 12 teeth larger than the pinion (15 below 20°), or the tips
interfere. Below about 34 teeth at 20°, the ring's tips lie inside the base circle, so their
innermost part is radial rather than involute; the reply warns.

## Planetary gear sets (entry `planetary`)

![A 12/18/48 set with three planets](preview-planetary.png)

| Field | Default | Meaning |
|---|---|---|
| `sun_teeth` | 12 | |
| `planet_teeth` | 18 | |
| `planets` | 3 | 2–12 planets, evenly spaced |
| `module` | 2 | Shared by all parts |
| `pressure_angle` | 20 | 14.5, 20 or 25 degrees |
| `thickness` | 10 | Face width of every part, mm |
| `rim` | 3 × module | The ring's rim outside its tooth roots, mm |
| `sun_bore`, `planet_bore` | 0 | Bore diameters, mm |

`backlash`, `plane` and `flank_points` work as for `spur`.

The ring has sun + 2 × planet teeth. Every part is its own body, centred on the sketch origin
(sun and ring) or on the carrier circle (planets, the first on +x). Each planet is turned so it
meshes with both the sun and the ring.

Planets can only be spaced evenly when (sun teeth + ring teeth) divides by the number of planets,
and neighbouring planets must not touch; the entry refuses a set that breaks either rule and says
which. With the ring held, the sun drives the carrier at 1 + ring/sun teeth : 1 (5 : 1 for the
default set). The reply also gives the carrier radius and each planet's centre for building a
carrier.

## Cycloidal gears (entries `cycloidal` and `cycloidal-drive`)

![Cycloidal teeth in mesh, and a cycloidal drive](preview-cycloidal.png)

### Cycloidal teeth (`cycloidal`)

| Field | Default | Meaning |
|---|---|---|
| `teeth` | 60 | This gear's teeth |
| `mate_teeth` | 10 | The mating gear's teeth: cycloidal teeth are drawn for one mate |
| `module` | 1 | Module of both gears |
| `build` | both | `both` builds the mate too, placed in mesh on +x; `gear` builds this gear alone |
| `thickness` | 6 | Face width, mm |
| `bore`, `mate_bore` | 0 | Bore diameters, mm |

`backlash`, `plane` and `flank_points` (default 12) work as for `spur`.

This is the classic clockmaking layout. Above the pitch circle, each flank is an epicycloid
traced by a circle half the size of the mate's pitch circle. Below it, the flank is a straight
radial line, which is the hypocycloid of a circle half this gear's own pitch size. The addendum is
one module, or less where a small pinion's flanks would meet first. Unlike involute gears,
cycloidal gears run correctly only with the mate they were drawn for and exactly at their centre
distance, (teeth + mate teeth) × module / 2; the reply gives it.

### Cycloidal drives (`cycloidal-drive`)

| Field | Default | Meaning |
|---|---|---|
| `pins` | 12 | Pins in the housing, 4–60. The disc has one lobe fewer; ratio = pins − 1 |
| `pin_circle_diameter` | 60 | Diameter of the circle through the pin centres, mm |
| `pin_diameter` | 6 | mm |
| `eccentricity` | 1.5 | Offset of the disc on the input eccentric, mm; less than pin circle radius / pins |
| `thickness` | 8 | Disc and housing thickness, mm |
| `housing_wall` | 5 | Housing wall outside the pin circle, mm |
| `disc_bore` | 0 | Bore for the eccentric's bearing, mm |
| `output_holes` | 0 | Holes for output pins, on a circle about the disc's centre |
| `output_pin_diameter` | 5 | The holes are this + 2 × eccentricity, so the pins can orbit inside them |
| `output_circle_diameter` | between bore and lobes | Circle the output holes sit on, mm |
| `lobe_points` | 60 | Points per lobe |
| `plane` | XY | |

It builds two bodies:

- **Disc:** the exact cycloid offset by the pin radius, from the standard parametric equation for
  the disc's outline. It's placed as it sits with the eccentric pointing along +x, so its centre
  is at (eccentricity, 0) and it touches every pin.
- **Housing:** a ring whose bore is the pin circle with each pin's inner half standing in from
  it. That makes the pins part of the housing, which suits 3D printing; for steel pins or
  rollers, drill the pin holes yourself.

One turn of the input eccentric moves the disc back by one lobe, so the output turns at
1 / (pins − 1) of the input speed, in the opposite direction. With the default 60 points per
lobe, the outline's straight segments sit within about 0.008 mm of the true curve.
The entry refuses an eccentricity or pin size that would make the disc's outline fold over
itself, and output holes that do not fit.

## Rack and pinion (entry `rack`)

| Field | Default | Meaning |
|---|---|---|
| `teeth` | 20 | Rack teeth, 1–500. Rack length = teeth × π × module |
| `module` | 2 | Module of the rack and pinion |
| `pressure_angle` | 20 | 14.5, 20 or 25 degrees |
| `thickness` | 10 | Face width of both parts, mm |
| `back` | 2.5 × module | Depth of solid bar below the tooth roots, mm |
| `pinion_teeth` | 16 | Teeth of the matching spur pinion. 0 builds the rack alone |
| `pinion_bore` | 0 | Pinion bore diameter, mm |

`backlash`, `plane` and `flank_points` work as for `spur`. Backlash thins the teeth of both parts.

The rack's teeth have straight flanks at the pressure angle, so its outline is exact. In the
sketch plane, the rack runs along +x from x = 0 and its pitch line is y = 0. The tips are at
y = module and the roots at y = −1.25 × module. The pinion is placed over the middle rack tooth,
with its pitch circle touching the pitch line, and turned so one of its tooth gaps straddles that
tooth. Each part is its own body. One pinion turn moves the rack π × module × pinion teeth.
Any spur gear from the `spur` entry with the same module and pressure angle meshes with the rack.

## Hypoid gears (entry `hypoid`, an approximation)

A hypoid pair is a spiral bevel pair whose pinion axis is offset from the gear's, so the shafts
cross without meeting. This entry builds one member per run; run it twice, with `member` set
to `gear` and then `pinion` and the other inputs unchanged.

| Field | Default | Meaning |
|---|---|---|
| `member` | gear | `gear` (the ring gear) or `pinion` |
| `gear_teeth` | 37 | Ring gear teeth |
| `pinion_teeth` | 11 | Pinion teeth (not more than the gear's) |
| `module` | 2 | The gear's module at the heel |
| `pressure_angle` | 20 | Normal pressure angle |
| `spiral_angle` | 30 | The gear's spiral angle, 0–45 degrees |
| `offset` | 8 | Distance between the axes, mm, up to a quarter of the gear's pitch diameter. 0 gives a spiral bevel pair |
| `hand` | left | The pinion's hand; the gear takes the other |
| `face_width` | 0 | Tooth length along the cone, mm. 0 means 0.3 × the gear's cone distance |

`bore`, `backlash` (normal), `plane` and `flank_points` work as for `spur`.

How the pair is sized (the usual first-order rules):

- offset angle ε: sin ε = offset / gear pitch radius
- pinion spiral angle = gear spiral angle + ε
- both members share the normal module, so the pinion's heel module is
  module × cos(gear spiral) / cos(pinion spiral): the offset makes the pinion larger
- pitch cone angles as for a bevel pair with the same tooth counts

Each member is built like a `bevel` gear, from a Tredgold heel profile in the transverse plane,
but the sweep also twists. The twist is chosen so the teeth cross the mean cone at the member's
spiral angle, which makes each tooth a conical spiral.

**This is not a machine-generated hypoid tooth.** In a real hypoid pair the offset also changes
the pitch cones, and the flanks come from a cutting machine's motion. Here the cones are those
of a bevel pair and the flanks are spiral sweeps. The parts look right and suit visualisation
and 3D-printed prototypes with some backlash; they will not run like a cut automotive hypoid.
Expect to tune backlash and placement. The reply gives both members' pitch angles, cone and apex
distances to place them: the axes cross at 90°, `offset_mm` apart.

## Geometry

Spur, helical and herringbone gears have standard full-depth teeth:

- addendum = 1 × module
- dedendum = 1.25 × module
- no profile shift, unless you give one (see Tooth modifications)

Each flank is an involute of the base circle, approximated by a polyline. When the root
circle lies inside the base circle, the flank continues to the root as a straight radial
line. Root and tip lands are short polyline arcs. Undercut is not modelled: below about 17
teeth at 20° (fewer for a helical gear), the plugin returns a warning, and a real cut gear
would differ near the root.

## Build

```bash
rustup target add wasm32-unknown-unknown
cargo install wasm-tools
./build.sh           # tests, builds the component, writes omigears-0.50.1.zip
./build.sh --test    # and runs plugin-tests/ through SolidCraft itself
./build.sh --no-test # only builds the zip, without the unit tests (GitHub's build)
```

`build.sh` reads the id and version from `package/plugin.json` and packs the manifest, the
component, the licence, `THIRD-PARTY-LICENSES.txt` (written by `tools/third_party_licenses.py`
from Cargo's records of the crates compiled in) and `icons/*.svg`. It needs Python 3 (`python3`, `python` or `py`; on Windows the
Microsoft Store's `python3` placeholder is skipped). When it finds `solidcraft-cli` (on the
`PATH`, or named by `SOLIDCRAFT_CLI`; Windows installs it in `C:\Program Files\SolidCraft`), it
checks the package as Install does, icons included.

`plugin-tests/` holds cases for `solidcraft-cli plugin test`, which installs the package in a
scratch folder and runs each entry in SolidCraft's own modelling kernel. Each case gives the
bodies and the volume to expect, worked out from the profiles the entry draws (shoelace areas,
the frustum rule for a scaled sweep, Simpson's rule for the crowned loft, the coil's first
moment for a worm), not read back from SolidCraft, to 0.1 %. `spur-again` runs in a design that
already has a feature and a body named "Spur gear z20 m2". With `--test`, a case that fails, or
an entry no case covers, fails the build.

`host-check/` runs the packaged component inside SolidCraft's real runtime crate
(`craft-plugin-wasm`), using a host that records each command call, and tries the largest
inputs the forms allow against the fuel, memory and message-size limits. It expects a
SolidCraft checkout next to this repository:

```bash
git clone --depth 1 https://github.com/tangency-labs/solidcraft ../solidcraft
cd host-check && cargo run --release
```

`wit/plugin.wit` is copied unchanged from SolidCraft (`crates/craft-plugin/wit-0.1/plugin.wit`,
MIT OR Apache-2.0): `craft:plugin@0.1.0`, which SolidCraft keeps frozen and still runs. The
current interface is `craft:plugin@0.2.0`; the plugin uses nothing that needs it.

## Releasing

GitHub Actions (`.github/workflows/build.yml`) builds the zip with `./build.sh --no-test` on every
push to `main` and every pull request, and keeps it with the run (under Artifacts). It runs no
tests: they run on the dev machine before a release.

To release a version:

1. Set the version in `package/plugin.json`, in `solidcraft-workshop.json` (its `version` and the
   package's file name) and in `Cargo.toml`: it follows the SolidCraft release OmiGears targets.
   Write `release-notes/<version>.md`.
2. Run `./build.sh --test`, commit, then tag and push both:
   `git tag v0.50.1 && git push origin main v0.50.1`.

The tag must be `v` and the version in `plugin.json`, and `solidcraft-workshop.json` must name the
same version and zip, or the build fails. The workflow then publishes the GitHub release
"OmiGears <version>" with `omigears-<version>.zip` and those notes (GitHub's generated notes if the
file is missing), and SolidCraft offers it to installed copies at their next start or within a
day. A version with a suffix, such as `0.51.0-rc.1`, becomes a pre-release, which the
latest-release link and SolidCraft's update check skip.

**Workshop.** `solidcraft-workshop.json` describes OmiGears for the
[SolidCraft Workshop](https://workshop.solidcraft.io/): its summary, tags, the release's zip and
its pictures (the first is the cover). After each release, check `omigamedev/omigears` under
**List from GitHub** on the Workshop's publish page: the first time lists OmiGears, later times
add the new version.

When GitHub Actions can't run, publish from the dev machine with the GitHub CLI, after
`./build.sh --test` and pushing the tag: `gh release create v<version> omigears-<version>.zip
--title "OmiGears <version>" --notes-file release-notes/<version>.md`.

## How SolidCraft plugins work (experimental)

- A plugin is a WebAssembly **component** (not a plain core module) plus `plugin.json`.
- It runs sandboxed: no WASI, no network, and fuel, memory, host-call and time limits. A
  command entry gets at most 30 s and 256 host calls; an entry marked `"job": true` gets ten
  minutes and runs without a live preview.
- It can only call the SolidCraft commands listed in the manifest's `runtime.commands`.
  These are the same commands MCP clients use. It gets JSON results back. If any command
  fails, the run stops: the plugin cannot catch the failure and try again, so this one reads
  the design's names first (`document.inspect`) and picks names nothing has yet.
- `runtime.entries` declares each entry's input schema. SolidCraft draws the form from that
  schema (icons, pictures, order, sections and conditions are `x-solidcraft-*` annotations) and
  calls the component's `execute(entry, params)` export. A form previews its entry on a scratch
  copy of the design as you type.
- A successful call is committed as one undo step. Any error rolls back the whole call.
- There is no parametric re-run: changing the gear means running the plugin again. Newer
  capabilities (`storage@0.1` to keep data in the design, `forms@0.1` to reopen a filled-in
  form, `ui@0.1` for panels) could make that possible.

## Status

Every entry has been run through SolidCraft 0.49.1 and 0.50.0 (the releases) and the 0.51
development line with `solidcraft-cli plugin test`, the cases in `plugin-tests/`: all build, with
the bodies and volumes expected. On 0.49.1 and 0.50.0, with default inputs, the slowest are
herringbone (about 15 s, a job) and the hypoid gear (about 10 s, a job); the worm takes about 5 s. The face-to-face join of the
herringbone halves is the kernel's heaviest step. Sweeping or extruding a profile of thousands of
segments is slow; if a large gear runs out of time, lower **Points per flank**.

## License

[MIT](LICENSE): copyright 2026 bbonsen, who wrote Gears (up to 0.10.0), and omigamedev. The zip
also carries `THIRD-PARTY-LICENSES.txt`, the licences of the Rust crates compiled into the plugin.
`wit/plugin.wit` is SolidCraft's plugin interface, copied unchanged and licensed by its authors
under MIT OR Apache-2.0.
