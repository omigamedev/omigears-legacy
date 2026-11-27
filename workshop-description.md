OmiGears makes gears in SolidCraft. You fill in a form; it works out the tooth profile and builds it
with ordinary SolidCraft sketches and features, so the gear stays as editable as anything you
modelled yourself. Every command sits behind one **Gears** button in the Model tab's Plugins group.

![OmiGears: all you need is gears](images/omigears-landscape.png)

## What it makes

| Command | What you get |
|---|---|
| Spur gear | An involute gear, extruded, or crowned and lofted |
| Helical gear | The profile swept with a twist, right or left hand |
| Herringbone gear | Two helical halves of opposite hands, joined |
| Internal gear | A ring with its teeth on the inside |
| Planetary gear set | A sun, its planets and a ring, placed in mesh |
| Rack and pinion | A straight rack, and a spur pinion in mesh with it |
| Bevel gear | Straight spherical-involute teeth on a blank with back and front cones |
| Hypoid gear | One member of a hypoid pair (an approximation) |
| Worm and worm wheel | A coiled thread, and the wheel that meshes with it |
| Cycloidal gear | Clock-style cycloidal teeth, and their mate in mesh |
| Cycloidal drive | A reducer's lobed disc and its pin housing |

Spur, helical and herringbone gears and the rack's pinion take profile shift, root fillets and
tip relief; planetary sets take fillets and relief; spur gears can be crowned. Sets come out in
mesh, and each run reports centre distances, ratios and the other numbers you need to place
mating parts.

![A 12/18/48 planetary set](images/planetary.png)

## Edit gear

Pick a gear OmiGears made and **Edit gear** reopens its form, filled in with the inputs it was made
with. Change them and the gear changes where it is in the timeline: features you added after it,
such as a hole or a fillet, are rebuilt on the new gear. This works for gears made with OmiGears
0.50.2 or later.

## Light where it can be

Each gear gets the points per flank it needs: the fewest that keep every flank within 1 % of the
module of its true curve. Large gears get light sketches that build quickly, small ones keep their
detail. You can still set the number yourself.

![A herringbone pair in mesh](images/herringbone.png)

## Install

Needs SolidCraft 0.50.0 or later. Use **Open in SolidCraft** on this page, or download the zip from
the [GitHub release](https://github.com/omigamedev/omigears/releases/latest) and pick it in
**Preferences › Plugins › Install plugin…**. SolidCraft asks for no approvals: OmiGears only runs
modelling commands on the open design. Later versions are offered on the plugin's card in
Preferences › Plugins.

The full manual, with every input and the geometry behind it, is the
[README on GitHub](https://github.com/omigamedev/omigears#readme).

Based on [Gears](https://github.com/bbonsen/solidcraftGearsPlugin) by bbonsen. MIT licensed.
