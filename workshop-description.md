OmiGears makes gears, gear pairs and whole gearboxes in SolidCraft. You fill in a form; it works
out the profiles and builds them with ordinary SolidCraft sketches and features. Every part is a
component of its own, pairs and gearboxes come in mesh and joined so that they turn together,
and everything is drawn so that it can be 3D printed. Its commands sit behind two buttons in the
Model tab's Plugins group: **Gears** and **Gear drives**.

![OmiGears: all you need is gears](images/omigears-landscape.png)

## What it makes

| Command | What you get |
|---|---|
| Spur, helical, herringbone gear | An involute gear, and its mate in mesh if you ask for one |
| Internal gear | A ring with its teeth on the inside, and the pinion that runs in it |
| Rack and pinion | A straight rack and its spur pinion |
| Bevel gear | A straight bevel pair at 90°: spherical-involute teeth on turned blanks |
| Hypoid gear | One member of a hypoid pair (an approximation) |
| Worm and worm wheel | A coiled thread and the wheel that meshes with it |
| Cycloidal gear | Clock-style cycloidal teeth and their mate |
| Planetary gear set | A sun, its planets and a ring |
| Planetary gearbox | A whole reducer of one to four stages: housing, sun, planets, carriers, output shaft |
| Gear train | A compound spur reducer on two shafts, between two plates |
| Cycloidal drive and reducer | The lobed disc and pin housing, or the whole reducer with its eccentric and output |
| Timing pulley | GT2, HTD, T, MXL and XL belts, with flanges that print without support |
| Chain sprocket | ISO and ANSI roller chains and bicycle chains |
| Ratchet and pawl, Geneva drive | Mechanisms that go with gears |

![A 12/18/48 planetary set](images/planetary.png)

## Made to be printed

Every form has a **Made by** choice. **3D printing**, the default, takes a little off each tooth
and adds a little to each bore, so a printed pair runs and a printed bore takes its shaft;
**Machining** draws the exact size. Bores can be round, D, double D, hexagonal, square or keyed,
with a hub round them: a 5 mm D bore fits a NEMA 17 motor as it is. Gearbox parts all print flat,
and their pins are holes for steel pins or screws.

## Parts that turn together

Each gear turns on a joint, and the joints are coupled with the right ratio: drive one gear and
its mate follows, drive a gearbox's input and every planet, carrier and the output turn as they
would.

![A herringbone pair in mesh](images/herringbone.png)

## Edit gear

Pick anything OmiGears made and **Edit gear** reopens its form, filled in with the inputs it was
made with. Change them and the gear, the pair or the gearbox changes where it is: features you
added after it are rebuilt on the new gear, and a pair you moved stays where you put it.

## Install

Needs SolidCraft 0.50.0 or later. Use **Open in SolidCraft** on this page, or download the zip from
the [GitHub release](https://github.com/omigamedev/omigears/releases/latest) and pick it in
**Preferences › Plugins › Install plugin…**. OmiGears only runs modelling commands on the open
design: it asks for no file or network access. Later versions are offered on the plugin's card in
Preferences › Plugins.

The full manual, with every input and the geometry behind it, is the
[README on GitHub](https://github.com/omigamedev/omigears#readme).

Based on [Gears](https://github.com/bbonsen/solidcraftGearsPlugin) by bbonsen. MIT licensed.
