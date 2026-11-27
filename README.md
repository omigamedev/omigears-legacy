# OmiGears: a SolidCraft plugin

Based on [Gears](https://github.com/bbonsen/solidcraftGearsPlugin) by bbonsen.

Makes gears in SolidCraft. Its twelve gear commands, and **Edit gear**, sit behind one **Gears**
button in the Plugins group on the Model tab, and in the Plugins menu. You fill in a form, and the
plugin computes the tooth profile, then builds it with ordinary SolidCraft commands:

| Entry | Builds it as |
|---|---|
| `spur` | The profile (a closed sketch polyline, plus an optional bore circle), extruded |
| `helical` | The profile, swept along a straight line on the gear's axis with a twist |
| `herringbone` | Two helical halves swept outwards from mid-width with opposite twists, joined |
| `bevel` | The section of its teeth, lofted to the cone apex, then cut to a turned blank: back and front cones, back face and bore |
| `worm` | The thread's axial section coiled round a core cylinder, one turn per lead, cut to length |
| `worm-wheel` | A helical gear that meshes with a `worm` |
| `internal` | A ring with teeth on the inside: an outer circle and the toothed inner outline, extruded |
| `planetary` | A sun, its planets and a ring, each extruded as its own body, all placed in mesh |
| `rack` | A straight rack, extruded, plus (optionally) a spur pinion extruded in mesh with it |
| `cycloidal` | A gear with cycloidal (clock-style) teeth, and optionally its mate, extruded in mesh |
| `cycloidal-drive` | A cycloidal reducer's lobed disc and its pin housing, each extruded as its own body |
| `hypoid` | One member of a hypoid pair: the section of its teeth swept towards the apex as it shrinks and twists, then cut to a turned blank (an approximation, see below) |

The result is ordinary editable sketches, extrudes, sweeps, lofts, revolves and coils, so you
can modify it later. The timeline names each feature after its gear ("Spur gear z20 m2", with
its sketch "Spur gear z20 m2 profile"). The whole run is a single undo step. The design also
keeps each gear's inputs, so **Edit gear** can reopen its form and change it where it is
([Editing a gear](#editing-a-gear)). The plugin needs no file, network or settings access.

A run also asks SolidCraft to hide the sketches it drew. Extrude hides its own sketch anyway,
but the sketches of sweeps, lofts and coils stay shown for now: SolidCraft (0.49 to the 0.51
development line) keeps the bodies, placements, folders and joints a plugin hides when it
accepts the run, but not its sketches. Hide them in the browser, or leave them for SolidCraft
to fix.

![OmiGears: all you need is gears](images/omigears-landscape.png)

The pictures here are gears OmiGears made in SolidCraft and put in mesh there, then rendered
in Blender. SolidCraft's interference check finds no overlap between them beyond hairline
contact (under 0.2 mm³).

## Install

**Requires SolidCraft 0.50.0 or later.** Older releases refuse the manifest: it puts the commands
behind one ribbon button (`ribbon_groups`) and names the oldest SolidCraft it runs on
(`min_host_version`), both new in 0.50. What each release adds:

| SolidCraft | What the plugin uses |
|---|---|
| 0.44 | Its own icon on every command, and pictures in the hand dropdowns |
| 0.46 | Fields that only matter for another field's value are hidden until they do |
| 0.48 | Long jobs; data kept in the design and forms reopened filled in, for Edit gear |
| 0.49.1 | Update checks, and the fields in a sensible order instead of alphabetically |
| 0.50 | One **Gears** button for every command, and folding "Tooth modifications" and "Options" sections |

OmiGears' version follows the SolidCraft release it targets: 0.50.3 is built and tested for
SolidCraft 0.50.0, and needs 0.50.0 or later. (OmiGears 0.50.1 still runs on 0.49.1.)

Download `omigears-0.50.3.zip` from the
[latest release](https://github.com/omigamedev/omigears/releases/latest). In SolidCraft
(desktop), open **Preferences > Plugins > Install plugin…** and pick it. It asks for no
permissions, and its fuel and memory requests fit SolidCraft's default limits. You can also
install it from a script:

```json
[{"command":"plugin.install","params":{"path":"omigears-0.50.3.zip"}}]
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

## The Gears button and command names

The Model tab's Plugins group shows one **Gears** button (`ribbon_groups` in the manifest); it
opens a menu of the twelve gears and Edit gear, by their titles. The Plugins menu lists them all
too. A command you pin to the ribbon on its own keeps its own button, with its ribbon label.

Each entry declares two names in its manifest `slots`:

- a `menu` slot whose name is the command's title: in the Gears and Plugins menus, on its dialog
  and in a button's hover text ("OmiGears: Spur gear");
- a `ribbon` slot whose name is the short label under its own ribbon button ("Spur").

That is how SolidCraft reads slot names, from 0.43 to the current 0.51 development line. (Its
`docs/plugins.md` says a `ribbon` slot named other than a Design tab adds a Plugins ribbon tab;
the code, `crates/ui-egui/src/plugin_slots.rs`, adds no such placement, and
`crates/ui-egui/src/plugin_menu.rs` uses the names as the titles and labels.)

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
| `edit` | Edit gear | Edit gear |

## Icons

Every command has its own icon, in the Gears and Plugins menus and in its dialog's header, and the
Gears button has one of two meshing gears (SolidCraft 0.44 and later, through `x-solidcraft-icon`
in each entry's input schema and the group's `icon`; the package ships them in `icons/`):

![The command icons and the Hand pictures at 96 px and 24 px, in the light and dark themes](icons/contact-sheet.png)

They are drawn like SolidCraft's own toolbar icons (its `crates/look/icons/STYLE_GUIDE.md`): one
body in SolidCraft's isometric icon projection, the gear in the blue result colours and a mating
part (pinion, worm, pin housing, ring) in grey, faces shaded by the way they face, and 2.55-unit
outlines centred on the edges. Side faces carry no lines between them, so a toothed rim reads by
its shading instead of a band of outlines. Teeth are few so they survive at toolbar size; parts too
small to keep them are drawn round, so the planetary set is a sun and three planets in a ring.
Edit gear's icon is a spur with a pencil. `tools/make_icons.py` draws them (`python3 tools/make_icons.py`) and `tools/icon_sheet.py` renders
this sheet with Inkscape. They are in SolidCraft's icon SVG subset, which the app checks before
drawing one: `viewBox="0 0 64 64"`, absolute `M L A Z` paths, and only the icon palette's role
colours, which the app maps to the light or dark theme, the accent and the colour-vision setting.
`solidcraft-cli plugin check` reports any icon the app would refuse.

The **Hand** dropdowns (helical, herringbone, worm, worm wheel, hypoid) also show a picture of
each choice, `icons/hand-right.svg` and `icons/hand-left.svg`: a cylinder whose helix strands rise
to the right on its visible side, as an ordinary screw's do, or to the left.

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
- **Long jobs.** `herringbone`, `worm`, `bevel` and `hypoid` run as long jobs: up to ten
  minutes, a progress row with a cancel button, and no live preview in their forms. The others
  preview as you type and must finish within 30 s. In SolidCraft 0.48 to 0.50 that time includes the
  modelling kernel's own work, which grows with the number of segments in a profile (a 5000
  segment ring takes about 20 s to extrude); from 0.51 only the plugin's own code counts.
  Automatic points keep large gears light; if one still runs out of time, set a low **Points per
  flank** (2 is the least).
- **Rings have a size limit.** SolidCraft's extrude (0.49 to 0.51 at least) fails with "SMLib's
  result is not a closed solid" on a profile of more than about 5000 segments around a hole: a
  bore, or a ring gear's outer circle. A plain 6000-segment outline still extrudes. Automatic
  points stay under that (a 300-tooth ring gets 3000 segments). Rather than wait for the failure,
  a run that asks for more points than fit is refused with the most points per flank (or per
  lobe) that do, for example 6 for a 300-tooth ring.

## Editing a gear

Each gear a run makes (OmiGears 0.50.2 and later) is recorded in the design: the command, its
inputs, and the sketches and features it made. The record is saved with the design and follows
undo and redo.

**Edit gear** (in the Gears menu) changes a gear after the fact. Pick its body, or one of its
faces, and Run: the gear's own form opens, filled in with the inputs it was made with. Change
them and Run again. A set made by one run (a planetary set, a rack and its pinion, a cycloidal
pair, a cycloidal drive) is one gear here: pick any of its bodies, and the edit changes the set.
The reopened form starts with Preview off; turned on, it previews the edit.

- **Most changes are made in place**: more teeth, another module, angle, width, bore or number of
  points. The gear makes the same kinds of sketches and features as before, so each one is
  changed where it is in the timeline: a sketch takes its new outline and plane and keeps its
  id (a thicker herringbone's halves meet higher up, a bevel gear's apex moves), and a feature is
  rebuilt with its new inputs. Features you added after the gear (a hole, a fillet, a join) are
  rebuilt on the changed gear.
- **Changes that make other steps rebuild the gear** in place of the old one: crowning turned on
  or off, the rack's pinion or the cycloidal mate added or left out, another number of worm
  starts. The old sketches and features are deleted and the new ones built where they were, and
  the history marker goes back where it was. A later feature that referred to a face or an edge of the old gear may need
  it picked again: the reply lists the features that fail (`failing`).
- **Names follow the new inputs**, as a new run's would ("Spur gear z24 m2"), replacing names
  you gave the gear's sketches, features or bodies.
- **If the gear's features were all deleted**, the edit makes the gear anew.

An edit takes longer than a new gear: SolidCraft builds each changed feature to check it, and
then the features after the gear once more. Most edits take about one and a half times as long
as a new gear; a herringbone gear takes about twice as long, and a bevel gear two to three
times as long (25 to 40 s for the default miter gear). While it makes the changes, the edit
rolls the history back to just before the gear, so later features are rebuilt once, not after
each change.

Limits:

- Gears made before OmiGears 0.50.2 have no record: Edit gear says so. Make them again to edit them.
- A bevel or hypoid gear made by OmiGears 0.50.2 is rebuilt by its first edit, since this version
  builds them with other steps.
- OmiGears 0.50.2 left a changed sketch on its old plane: an edit to a herringbone's thickness
  failed, and one to the Plane input left the gear where it was. This version moves the sketch.
- Edit gear opens a form, so it needs the app. In a script, through MCP or in
  `solidcraft-cli plugin test`, SolidCraft answers `interactive_required`. There, call the gear's
  command with its inputs and `"op"` set to the gear's record, which every run's reply gives as
  `record`: `{"teeth": 24, "op": "1"}` changes gear 1 to 24 teeth.
- A design whose OmiGears data a newer version saved is only read: this version makes gears in
  it, but does not record or edit them.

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
| `flank_points` | 0 | Points per tooth flank: 0 is Automatic (see [Geometry](#geometry)), or 2–40. More points give a smoother tooth but a heavier sketch |

The plugin returns the pitch, tip, root and base diameters. Two gears with the same module
and pressure angle mesh when their centres are **(z1 + z2) × module / 2** apart.

## Tooth modifications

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

![A herringbone pair, 30 and 18 teeth at 25°, in mesh](images/herringbone.png)

Takes the same inputs as `helical`, with a default face width of 20 mm. `hand` is the hand of
the half on the +normal side; the other half has the opposite hand. A mating herringbone gear
needs the same helix angle and the opposite hand. The halves cancel each other's thrust, so the
gear needs no thrust bearing.

## Straight bevel gears (entry `bevel`, shafts at 90°)

![A miter pair of straight bevel gears, 20 teeth each](images/bevel.png)

| Field | Default | Meaning |
|---|---|---|
| `teeth` | 20 | This gear's teeth |
| `mate_teeth` | 20 | The mating gear's teeth (equal teeth make a 45° miter pair) |
| `module` | 2 | Module at the large end (heel) |
| `pressure_angle` | 20 | 14.5, 20 or 25 degrees |
| `face_width` | 0 | Tooth length along the cone in mm. 0 means a third of the cone distance, at most 10 modules; at most half the cone distance |
| `back_thickness` | 0 | How far the gear reaches behind the tooth roots at the heel, along the back cone, to its flat back face, mm. 0 means 1.5 modules (less on a pinion too small for it) |

`bore`, `backlash`, `plane` and `flank_points` work as for `spur`.

The gear stands on its flat back face, on the sketch plane, its teeth facing +normal and the
cone apex `apex_distance_mm` (returned) above. The pitch angle is atan(teeth / mate_teeth), so
the larger gear of a pair is the flatter one: a 30-tooth gear for a 10-tooth mate has its pitch
cone 71.6° from its axis, nearly a crown gear, and its 10-tooth mate a steep one, at 18.4°.

**The teeth** are spherical involutes, full depth at the heel (1 module addendum, 1.25 modules
dedendum) and tapering to nothing at the apex, half the circular pitch thick on the heel's
pitch circle less the backlash. Every tooth surface is a cone through the apex, so every section
square to the axis is the same outline, scaled by its distance from the apex. The plugin draws
that outline once below the back face (the flanks as polylines, the lands as arcs) and lofts it
to the apex point. Each side of the loft is then a plane through the apex.

**The blank** is a section turned about the axis and intersected with the teeth: the back cone
at the heel and the front cone at the toe, each square to the pitch cone; a flat back face
`back_thickness` behind the heel's roots; a flat front face inside the toe's roots; and the bore.
It reaches half a module beyond the tips and keeps its corners off the tooth surfaces, which
would make SolidCraft's boolean fail. A sweep's or a two-section loft's sides fail SolidCraft's
check when cut to these cones on a nearly flat gear; sides lofted to an apex point pass.

To make the mate, swap `teeth` and `mate_teeth`. The two axes meet at 90° at the cone apex, which
is `apex_distance_mm` along each gear's axis from its back face. At zero backlash SolidCraft's
interference check finds no overlap between 30:10, 36:12, 60:15 and 20:20 pairs placed so.

The construction follows ooISHoo's [First Gear
Maker](https://github.com/ooISHoo/solidcraft-first-gear-maker) (MIT): sections of spherical
involutes, cut to a turned blank drawn clear of the tooth surfaces.

A bevel gear takes 5 to 15 s to build (the cut to the blank is most of it), and the largest,
150 teeth, up to two and a half minutes: it runs as a long job.

## Worms (entry `worm`) and worm wheels (entry `worm-wheel`)

![A 30-tooth worm wheel and its single-start worm](images/worm.png)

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

![A 60-tooth internal gear and a 20-tooth pinion inside it](images/internal.png)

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

![A 12/18/48 set with three planets](images/planetary.png)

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

![A 40-tooth cycloidal gear and its 10-tooth mate](images/cycloidal.png)

### Cycloidal teeth (`cycloidal`)

| Field | Default | Meaning |
|---|---|---|
| `teeth` | 60 | This gear's teeth |
| `mate_teeth` | 10 | The mating gear's teeth: cycloidal teeth are drawn for one mate |
| `module` | 1 | Module of both gears |
| `build` | both | `both` builds the mate too, placed in mesh on +x; `gear` builds this gear alone |
| `thickness` | 6 | Face width, mm |
| `bore`, `mate_bore` | 0 | Bore diameters, mm |

`backlash`, `plane` and `flank_points` work as for `spur`.

This is the classic clockmaking layout. Above the pitch circle, each flank is an epicycloid
traced by a circle half the size of the mate's pitch circle. Below it, the flank is a straight
radial line, which is the hypocycloid of a circle half this gear's own pitch size. The addendum is
one module, or less where a small pinion's flanks would meet first. Unlike involute gears,
cycloidal gears run correctly only with the mate they were drawn for and exactly at their centre
distance, (teeth + mate teeth) × module / 2; the reply gives it.

### Cycloidal drives (`cycloidal-drive`)

![A 12-pin cycloidal drive: the lobed disc in its pin housing](images/cycloidal-drive.png)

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
| `lobe_points` | 0 | Points per lobe: 0 is Automatic, or 8–200 |
| `plane` | XY | |

It builds two bodies:

- **Disc:** the exact cycloid offset by the pin radius, from the standard parametric equation for
  the disc's outline. It's placed as it sits with the eccentric pointing along +x, so its centre
  is at (eccentricity, 0) and it touches every pin.
- **Housing:** a ring whose bore is the pin circle with each pin's inner half standing in from
  it. That makes the pins part of the housing, which suits 3D printing; for steel pins or
  rollers, drill the pin holes yourself.

One turn of the input eccentric moves the disc back by one lobe, so the output turns at
1 / (pins − 1) of the input speed, in the opposite direction. Automatic lobe points keep the
outline within 1 % of the eccentricity of a 200-point outline: 0.015 mm for the default drive,
which gets 49 points per lobe.
The entry refuses an eccentricity or pin size that would make the disc's outline fold over
itself, and output holes that do not fit.

## Rack and pinion (entry `rack`)

![A 14-tooth rack and its 16-tooth pinion](images/rack.png)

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
| `back_thickness` | 0 | As for `bevel` |

`bore`, `backlash` (normal), `plane` and `flank_points` work as for `spur`.

How the pair is sized (the usual first-order rules):

- offset angle ε: sin ε = offset / gear pitch radius
- pinion spiral angle = gear spiral angle + ε
- both members share the normal module, so the pinion's heel module is
  module × cos(gear spiral) / cos(pinion spiral): the offset makes the pinion larger
- pitch cone angles as for a bevel pair with the same tooth counts

Each member is built like a `bevel` gear, with spherical involute teeth in the transverse
section through the heel and the same turned blank, but its section is swept towards the apex with
a twist instead of lofted. The twist is chosen so the teeth cross the mean cone at the member's
spiral angle, which makes each tooth a conical spiral. `back_thickness` works as for `bevel`.

**This is not a machine-generated hypoid tooth.** In a real hypoid pair the offset also changes
the pitch cones, and the flanks come from a cutting machine's motion. Here the cones are those
of a bevel pair and the flanks are spiral sweeps. The parts look right and suit visualisation
and 3D-printed prototypes with some backlash; they will not run like a cut automotive hypoid.
Expect to tune backlash and placement. The reply gives both members' pitch angles, cone and apex
distances to place them: the axes cross at 90°, `offset_mm` apart, and each apex is about
`apex_distance_mm` from its member's back face.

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

**Points per flank.** Automatic, the default (0), draws each flank with the fewest points, from 3
to 40, that keep it within 1 % of the module of a 40-point flank, measured over the tooth on +x.
A large gear's flanks are flatter, so it needs fewer: 3 points for a 150-tooth spur, 7 for the
default 20 teeth, 8 for 6 teeth. A planetary set takes the most that any of its parts needs,
and a cycloidal pair the more of the gear's and its mate's. A cycloidal drive's lobes are measured
the same way against a 200-point lobe, to 1 % of the eccentricity, with 8 to 200 points. Any other
number is used as given. A bevel or hypoid gear's flanks are spherical involutes, measured on
the sphere through the heel against a 200-point flank, with their points evenly spaced: 4 for a
30-tooth gear against 10 teeth, 7 for the default miter gear, 7 for a 10-tooth pinion.

## Build

```bash
rustup target add wasm32-unknown-unknown
cargo install wasm-tools
./build.sh          # tests, builds the component, writes omigears-0.50.3.zip
./build.sh --test   # and runs plugin-tests/ through SolidCraft itself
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
moment for a worm, and for a bevel or hypoid gear the teeth's share of each circle, integrated
over the blank's half section), not read back from SolidCraft, to 0.1 %. `spur-again` runs in a
design that already has a feature and a body named "Spur gear z20 m2"; `bevel-flat` is a nearly
flat 60:15 gear. The edit cases start from designs that hold a gear OmiGears recorded
(`recorded-spur.sc`, `recorded-herringbone.sc`, `recorded-bevel.sc`, saved by
`solidcraft-cli run`): `spur-edit-in-place`, `herringbone-edit`, `herringbone-edit-thickness`,
`bevel-edit` and `bevel-edit-bore` change it in place, `spur-edit-rebuilt` crowns the spur, which
rebuilds it, and each expects the volume of a new gear with the same inputs. `edit-gear` picks the recorded spur and expects
`interactive_required`, SolidCraft's answer to a form opened outside the app. With `--test`, a
case that fails, or an entry no case covers, fails the build.

`host-check/` runs the packaged component inside SolidCraft's real runtime crate
(`craft-plugin-wasm`), using a host that records each command call, and tries the largest
inputs the forms allow, with 40 points and with Automatic, and edits of them, against the fuel,
memory and message-size limits. It expects a SolidCraft checkout next to this repository:

```bash
git clone --depth 1 https://github.com/tangency-labs/solidcraft ../solidcraft
cd host-check && cargo run --release
```

`wit/plugin.wit` is copied unchanged from SolidCraft 0.50.0 (`crates/craft-plugin/wit/plugin.wit`,
MIT OR Apache-2.0): `craft:plugin@0.2.0`, the current interface, which declares the `forms` import
Edit gear uses. The bindings come from `wit-bindgen` 0.63, the version SolidCraft's example
plugins use; older ones cannot read this file's names such as `series-1`.

## Releasing

A release is built and tested on the dev machine and published with the GitHub CLI (`gh`):

1. Set the version in `package/plugin.json`, in `solidcraft-workshop.json` (its `version` and the
   package's file name) and in `Cargo.toml`: it follows the SolidCraft release OmiGears targets.
   Write `release-notes/<version>.md`.
2. Run `./build.sh --test`, commit, then tag (`v` and the version) and push both:
   `git tag v0.50.3 && git push origin main v0.50.3`.
3. Publish the release with the zip and the notes:
   `gh release create v0.50.3 omigears-0.50.3.zip --title "OmiGears 0.50.3" --notes-file release-notes/0.50.3.md`.

SolidCraft offers the release to installed copies at their next start or within a day. A
pre-release (`--prerelease`, for a version such as `0.51.0-rc.1`) is skipped by the
latest-release link and by SolidCraft's update check.

**Workshop.** OmiGears is listed at <https://workshop.solidcraft.io/plugin/omi/omigears>.
`solidcraft-workshop.json` describes it: its summary, tags, the release's zip and its pictures
(in `images/`; the first is the cover, and cards crop it to 4:3). The Workshop reads that file
from `main` and the files it names at the tag of its version, so change the pictures together
with a release. After each release, check `omigamedev/omigears` under **List from GitHub** on
the Workshop's publish page: the first time lists OmiGears, later times add the new version.
The listing's description is not imported from GitHub: it is `workshop-description.md`, pasted
into the listing's **Edit** › Description (Markdown). Its pictures are found by file name among
the listing's own.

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
- SolidCraft does not run a plugin again when the design changes. A plugin can keep its own data
  in the design (`storage@0.1`) and ask for a form to open, filled in, after its run
  (`forms@0.1`); Edit gear is built from those two.

## Status

Every entry, editing a spur, a herringbone and a bevel gear in place, and editing a spur by a
rebuild, has been run through SolidCraft 0.50.0 with `solidcraft-cli plugin test`, the cases in
`plugin-tests/`: all build, with the bodies and volumes expected. Bevel gears have also been
built from 6 to 150 teeth, against mates of 6 to 150, on all three planes, and 30:10, 36:12,
60:15 and 20:20 pairs placed by their apex distances show no overlap in SolidCraft's interference
check. Every entry has also been edited in place on 0.50.0
by script, with the same volume as a new gear of the same inputs, and a spur with a hole cut by
hand after it was changed in place and crowned, keeping the hole. With default inputs the slowest
are herringbone (about 11 s, a job; about 22 s to edit), the worm (about 6 s, a job; 8 s with two
starts) and the helical gear (about 6 s). The face-to-face join of the herringbone halves is the
kernel's heaviest step.
Sweeping or extruding a profile of thousands of segments is slow; Automatic points keep large
gears light.

## License

[MIT](LICENSE): copyright 2026 bbonsen, who wrote Gears (up to 0.10.0), and omigamedev. The zip
also carries `THIRD-PARTY-LICENSES.txt`, the licences of the Rust crates compiled into the plugin.
`wit/plugin.wit` is SolidCraft's plugin interface, copied unchanged and licensed by its authors
under MIT OR Apache-2.0.
