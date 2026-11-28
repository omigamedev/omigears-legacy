#!/usr/bin/env python3
"""Draws OmiGears' icons (icons/*.svg) in SolidCraft's toolbar style, as SolidCraft's icon style guide
(crates/look/icons/STYLE_GUIDE.md) asks of a modelling feature: one isometric volume, the result in the
blue roles and other parts in the grey ones, faces shaded by the way they face (top, screen-left,
screen-right), 2.55 ink outlines with round joins, in the icon SVG subset (absolute M L Z paths, palette
colours only). Every drawing is fitted to the same size and centred on (32, 32).
usage: python3 tools/make_icons.py"""
import math
from pathlib import Path

OUT = Path(__file__).resolve().parent.parent / "icons"
INK = "#34465b"
ACTIVE = ("#b9ddf8", "#328bd3", "#236ead")   # top, screen-left (+y) and screen-right (+x) faces
PASSIVE = ("#e2e8ef", "#b8c3cf", "#8e9faf")
STROKE = 2.55
EXTENT = 52.0      # the drawing's larger dimension; its outline adds 2.55, inside the guide's 58
C30 = math.sqrt(3) / 2
# Right-handed frames (u, v, w) for a body along w = z, y or x.
FRAMES = {"z": ((1, 0, 0), (0, 1, 0), (0, 0, 1)), "y": ((0, 0, 1), (1, 0, 0), (0, 1, 0)),
          "x": ((0, 1, 0), (0, 0, 1), (1, 0, 0))}


# ---- projection, faces and output ----------------------------------------------------------------

def iso(p):
    """SolidCraft's icon projection: x right and down, y left and down, z up, 30 degree diagonals."""
    x, y, z = p
    return ((x - y) * C30, (x + y) / 2 - z)


def newell(pts):
    nx = ny = nz = 0.0
    for (x1, y1, z1), (x2, y2, z2) in zip(pts, pts[1:] + pts[:1]):
        nx += (y1 - y2) * (z1 + z2)
        ny += (z1 - z2) * (x1 + x2)
        nz += (x1 - x2) * (y1 + y2)
    return nx, ny, nz


def visible(n):
    return n[0] + n[1] + n[2] > 1e-9


def shade(n, roles):
    """A face's colour by the way it faces: up, screen-left (+y) or screen-right (+x)."""
    nx, ny, nz = n
    if nz >= max(nx, ny):
        return roles[0]
    return roles[1] if ny >= nx else roles[2]


def depth(pts):
    return sum(x + y + z for x, y, z in pts) / len(pts)


def to3d(axis, origin, u, v, w):
    eu, ev, ew = FRAMES[axis]
    return tuple(origin[i] + u * eu[i] + v * ev[i] + w * ew[i] for i in range(3))


class Arc:
    """An arc of the circle of radius r round `centre` across `axis`, from angle a to b, written as SVG
    elliptical arcs (the style guide's analytic curves, and far smaller than a polyline)."""
    def __init__(self, axis, centre, r, a, b):
        self.axis, self.centre, self.r, self.a, self.b = axis, centre, r, a, b

    def point(self, phi):
        return to3d(self.axis, self.centre, self.r * math.cos(phi), self.r * math.sin(phi), 0)

    def samples(self):
        n = max(2, int(abs(self.b - self.a) / math.radians(10)) + 1)
        return [self.point(self.a + (self.b - self.a) * i / n) for i in range(n + 1)]

    def ellipse(self, k):
        """The projected circle's radii and rotation at scale k, and whether rising angle is SVG's
        positive sweep."""
        eu, ev, _ = FRAMES[self.axis]
        (ax, ay), (bx, by) = (tuple(k * self.r * c for c in iso(e)) for e in (eu, ev))
        s11, s22, s12 = ax * ax + bx * bx, ay * ay + by * by, ax * ay + bx * by
        mean, diff = (s11 + s22) / 2, math.hypot((s11 - s22) / 2, s12)
        rotation = math.degrees(0.5 * math.atan2(2 * s12, s11 - s22))
        return math.sqrt(mean + diff), math.sqrt(max(mean - diff, 0.0)), rotation, ax * by - ay * bx > 0


def points_of(ring):
    for item in ring:
        yield from (item.samples() if isinstance(item, Arc) else [item])


class Drawing:
    def __init__(self, title):
        self.title, self.ops = title, []   # (fill, stroke width or 0, [rings of 3-D points], closed, evenodd)

    def face(self, rings, fill, stroke=True, evenodd=False):
        self.ops.append((fill, STROKE if stroke else 0, rings, True, evenodd))

    def line(self, pts):
        self.ops.append((None, STROKE, [pts], False, False))

    def underlay(self, rings):
        """The outer half of a body's silhouette line, drawn under its faces: the faces cover its inner
        half, so it draws nothing between faces. The cap's outline and the foot line drawn over the
        faces add the inner half, making every line 2.55 centred on its edge, as SolidCraft's are."""
        self.ops.append((None, STROKE, rings, True, False))

    def svg(self):
        flat = [iso(p) for _, _, rings, _, _ in self.ops for ring in rings for p in points_of(ring)]
        xs, ys = [x for x, _ in flat], [y for _, y in flat]
        k = EXTENT / max(max(xs) - min(xs), max(ys) - min(ys))
        ox, oy = 32 - k * (max(xs) + min(xs)) / 2, 32 - k * (max(ys) + min(ys)) / 2

        def num(v):
            s = f"{v:.2f}".rstrip("0").rstrip(".")
            return "0" if s in ("-0", "") else s

        def at(p):
            x, y = iso(p)
            return f"{num(ox + k * x)} {num(oy + k * y)}"

        out = ['<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 64 64">', f"  <title>{self.title}</title>"]
        for fill, width, rings, closed, evenodd in self.ops:
            d = ""
            for ring in rings:
                cmds, prev = [], None
                for item in ring:
                    if isinstance(item, Arc):
                        start = at(item.point(item.a))
                        if start != prev:
                            cmds.append(("L" if cmds else "M") + start)
                        rx, ry, rot, positive = item.ellipse(k)
                        pieces = max(1, math.ceil(abs(item.b - item.a) / math.pi - 1e-9))
                        for i in range(1, pieces + 1):
                            end = at(item.point(item.a + (item.b - item.a) * i / pieces))
                            sweep = int((item.b > item.a) == positive)
                            cmds.append(f"A{num(rx)} {num(ry)} {num(rot)} 0 {sweep} {end}")
                            prev = end
                    else:
                        p = at(item)
                        if p != prev:
                            cmds.append(("L" if cmds else "M") + p)
                        prev = p
                d += "".join(cmds) + ("Z" if closed else "")
            attrs = f'd="{d}" fill="{fill or "none"}"'
            if width:
                attrs += f' stroke="{INK}" stroke-width="{num(width)}" stroke-linejoin="round" stroke-linecap="round"'
            if evenodd:
                attrs += ' fill-rule="evenodd"'
            out.append(f"  <path {attrs}/>")
        out.append("</svg>")
        return "\n".join(out) + "\n"


# ---- outlines (2-D) ------------------------------------------------------------------------------

def polar(r, a, c=(0.0, 0.0)):
    return (c[0] + r * math.cos(a), c[1] + r * math.sin(a))


def gear(teeth, tip_r, root_r, tip=0.34, root=0.56, phase=0.0, round_tips=False, c=(0.0, 0.0)):
    """A toothed outline: straight flanks from the root circle to a flat or round tip. With
    tip_r < root_r the teeth point inwards, as an internal gear's do."""
    pitch, pts = 2 * math.pi / teeth, []
    for i in range(teeth):
        a = phase + i * pitch
        pts.append(polar(root_r, a - root * pitch / 2, c))
        if round_tips:
            w = tip_r * math.sin(tip * pitch / 2)
            out = 1 if tip_r > root_r else -1
            centre = polar(tip_r - out * w, a, c)
            ux, uy = math.cos(a), math.sin(a)
            for j in range(9):
                t = -math.pi / 2 + math.pi * j / 8
                pts.append((centre[0] + w * (out * math.cos(t) * ux - math.sin(t) * uy),
                            centre[1] + w * (out * math.cos(t) * uy + math.sin(t) * ux)))
        else:
            pts.append(polar(tip_r, a - tip * pitch / 2, c))
            pts.append(polar(tip_r, a + tip * pitch / 2, c))
        pts.append(polar(root_r, a + root * pitch / 2, c))
    return pts


def lobes(n, r, e, samples=10, c=(0.0, 0.0)):
    """A cycloidal disc: n rounded lobes around radius r."""
    return [polar(r + e * math.cos(n * a), a, c) for a in (2 * math.pi * i / (n * samples) for i in range(n * samples))]


def pin_ring(pins, r, pin_r, samples=12):
    """A pin housing's inner outline: a circle of radius r with round pins standing into it."""
    pts = []
    for i in range(pins * samples):
        a = 2 * math.pi * i / (pins * samples)
        k = round(a / (2 * math.pi / pins))
        centre = polar(r, k * 2 * math.pi / pins)
        # The circle, pushed in where a pin of radius pin_r centred on it reaches.
        px, py = polar(r, a)
        dx, dy = px - centre[0], py - centre[1]
        d = math.hypot(dx, dy)
        rr = r
        if d < pin_r:
            rr = r - math.sqrt(pin_r ** 2 - d ** 2)
        pts.append(polar(rr, a))
    return pts


def turned(pts, angle, scale=1.0, c=(0.0, 0.0)):
    ca, sa = math.cos(angle), math.sin(angle)
    return [(c[0] + scale * ((x - c[0]) * ca - (y - c[1]) * sa), c[1] + scale * ((x - c[0]) * sa + (y - c[1]) * ca))
            for x, y in pts]


def ccw(pts):
    area = sum(x1 * y2 - x2 * y1 for (x1, y1), (x2, y2) in zip(pts, pts[1:] + pts[:1]))
    return pts if area > 0 else pts[::-1]


# ---- bodies --------------------------------------------------------------------------------------

def walls(levels, roles, axis="z", origin=(0, 0, 0), inward=False):
    """The visible side faces between consecutive (w, outline) levels, far ones first."""
    quads = []
    for (w0, p0), (w1, p1) in zip(levels, levels[1:]):
        for i in range(len(p0)):
            j = (i + 1) % len(p0)
            q = [to3d(axis, origin, *p0[i], w0), to3d(axis, origin, *p0[j], w0),
                 to3d(axis, origin, *p1[j], w1), to3d(axis, origin, *p1[i], w1)]
            if inward:
                q.reverse()
            n = newell(q)
            if visible(n):
                quads.append((depth(q), q, shade(n, roles), w0))
    return [(q, colour, w0) for _, q, colour, w0 in sorted(quads, key=lambda t: t[0])]


def cap_colour(axis, roles):
    return shade(to3d(axis, (0, 0, 0), 0, 0, 1), roles)


def prism(dw, levels, roles, axis="z", origin=(0, 0, 0), bore=None):
    """A toothed body: (w, outline) levels from the far end to the cap, with as many points each; a
    twisted or scaled level makes helical or bevel teeth. A bore is drawn on the cap as a dark
    ellipse, as SolidCraft's own gear icon draws one."""
    levels = [(w, ccw(p)) for w, p in levels]
    sides = walls(levels, roles, axis, origin)
    w_cap, outline = levels[-1]
    cap = [to3d(axis, origin, u, v, w_cap) for u, v in outline]
    dw.underlay([q for q, _, _ in sides] + [cap])
    for q, colour, w0 in sides:
        dw.face([q], colour, stroke=False)
        # A face's edge on the body's foot is part of its silhouette: drawn now, in depth order, so
        # nearer faces still cover it where they pass in front.
        if w0 == levels[0][0]:
            dw.line([q[0], q[1]])
    dw.face([cap], cap_colour(axis, roles))
    if bore:
        r, c = bore if isinstance(bore, tuple) else (bore, (0.0, 0.0))
        dw.face([[Arc(axis, to3d(axis, origin, c[0], c[1], w_cap), r, 0, 2 * math.pi)]], roles[2])


def cylinder(dw, axis, origin, r, w0, w1, roles, cap=True):
    """A smooth cylinder: its visible side in two shades (split like SolidCraft's cylinder icon), its
    outline, then its cap at the +w end."""
    lo, hi = math.radians(-45), math.radians(135)
    split = math.radians(24.5 if axis == "z" else 45)
    near, far = to3d(axis, origin, 0, 0, w1), to3d(axis, origin, 0, 0, w0)

    def band(a, b):
        return [Arc(axis, far, r, a, b), Arc(axis, near, r, b, a)]

    for a, b in ((lo, split), (split, hi)):
        m = (a + b) / 2
        dw.face([band(a, b)], shade(to3d(axis, (0, 0, 0), math.cos(m), math.sin(m), 0), roles), stroke=False)
    dw.face([band(lo, hi)], None)
    if cap:
        dw.face([[Arc(axis, near, r, 0, 2 * math.pi)]], cap_colour(axis, roles))


def ring(dw, outer_r, inner, h, roles, inside=lambda: None):
    """A ring with a toothed, pinned or (a radius) round inside: the far inner walls, what sits inside
    it, the outer wall, then the cap over them."""
    if isinstance(inner, (int, float)):
        r = inner
        hole = [Arc("z", (0, 0, h), r, 0, 2 * math.pi)]
        # A round hole's far wall in two shades, like a cylinder's side seen from within.
        lo, split, hi = math.radians(135), math.radians(225), math.radians(315)
        for a, b in ((lo, split), (split, hi)):
            m = (a + b) / 2
            band = [Arc("z", (0, 0, 0), r, a, b), Arc("z", (0, 0, h), r, b, a)]
            dw.face([band], shade((-math.cos(m), -math.sin(m), 0.0), roles), stroke=False)
        dw.line([Arc("z", (0, 0, 0), r, lo, hi)])
    else:
        inner = ccw(inner)
        hole = [(u, v, h) for u, v in inner]
        far = walls([(0, inner), (h, inner)], roles, inward=True)
        for q, colour, _ in far:
            dw.face([q], colour, stroke=False)
        # Seen through the hole, the far walls end in one line along their foot (their top is the cap's edge).
        dw.ops.append((None, STROKE, [[q[2], q[3]] for q, _, _ in far], False, False))
    inside()
    cylinder(dw, "z", (0, 0, 0), outer_r, 0, h, roles, cap=False)
    dw.face([[Arc("z", (0, 0, h), outer_r, 0, 2 * math.pi)], hole], roles[0], evenodd=True)


def worm_body(dw, axis, origin, length, shaft, core, crest, crests, width, roles):
    """A worm along `axis`: a shaft with a threaded middle, its crests as rings, drawn from the far
    end to the near one."""
    thread = crests * width * 2 - width
    start = (length - thread) / 2
    segments = [(0.0, start - width / 2, shaft), (start - width / 2, start, core)]
    for i in range(crests):
        a = start + 2 * i * width
        segments.append((a, a + width, crest))
        segments.append((a + width, a + 2 * width if i < crests - 1 else a + 1.5 * width, core))
    segments.append((segments[-1][1], length, shaft))
    for w0, w1, r in segments:
        cylinder(dw, axis, origin, r, w0, w1, roles)


def helix_lines(dw, r, h, turns, right_hand, strands=3):
    """Helix strands on the visible side of a cylinder along z: a right-hand strand rises to the right."""
    lo, hi = math.radians(-45), math.radians(135)
    for s in range(strands):
        start = h * (s + 0.5) / strands
        pts = []
        for i in range(61):
            phi = lo + (hi - lo) * i / 60
            # Increasing phi moves left on screen; a right-hand strand falls as it moves left.
            w = start + (-1 if right_hand else 1) * (phi - math.radians(45)) * turns * h / (2 * math.pi)
            if 0.06 * h <= w <= 0.94 * h:
                pts.append((r * math.cos(phi), r * math.sin(phi), w))
        if len(pts) > 1:
            dw.line(pts)


# ---- the icons -----------------------------------------------------------------------------------

SPUR = gear(12, 1.0, 0.8)
RH = -1   # twist sign that makes teeth rise to the right on the near side


def spur():
    dw = Drawing("Spur gear")
    prism(dw, [(0, SPUR), (0.3, SPUR)], ACTIVE, bore=0.22)
    return dw


def helical():
    dw = Drawing("Helical gear")
    prism(dw, [(0, SPUR), (0.46, turned(SPUR, RH * math.radians(18)))], ACTIVE, bore=0.22)
    return dw


def herringbone():
    dw = Drawing("Herringbone gear")
    prism(dw, [(0, SPUR), (0.25, turned(SPUR, math.radians(15))), (0.5, SPUR)], ACTIVE, bore=0.22)
    return dw


def bevel():
    dw = Drawing("Bevel gear")
    p = gear(14, 1.0, 0.82)
    prism(dw, [(0, p), (0.08, p), (0.45, turned(p, 0, 0.6))], ACTIVE, bore=0.17)
    return dw


def hypoid():
    dw = Drawing("Hypoid gear")
    p = gear(14, 1.0, 0.82)
    prism(dw, [(0, p), (0.08, p), (0.45, turned(p, RH * math.radians(26), 0.6))], ACTIVE, bore=0.17)
    return dw


def worm():
    dw = Drawing("Worm")
    worm_body(dw, "x", (0, 0, 0), 2.6, 0.2, 0.34, 0.5, 4, 0.17, ACTIVE)
    return dw


def worm_wheel():
    dw = Drawing("Worm wheel")
    # The worm behind the wheel, in mesh with its far side: the wheel, the result, stays whole.
    worm_body(dw, "x", (-1.05, -1.22, 0.16), 2.7, 0.12, 0.2, 0.3, 5, 0.13, PASSIVE)
    p = gear(16, 1.0, 0.84)
    prism(dw, [(0, p), (0.32, turned(p, RH * math.radians(10)))], ACTIVE, bore=0.2)
    return dw


def internal():
    dw = Drawing("Internal gear")
    ring(dw, 1.0, gear(18, 0.7, 0.84, tip=0.38, root=0.6), 0.3, ACTIVE)
    return dw


def planetary():
    dw = Drawing("Planetary gear set")
    # A sun and three planets standing in a ring, all touching. At icon size teeth on parts this small
    # vanish under the 2.55 outline (and small gaps between parts fill with two), so the set is drawn
    # as the planetary symbol: round wheels in a wide ring.
    h, r = 0.26, 0.27
    first = math.radians(-15)
    centres = [(0.0, 0.0)] + [polar(2 * r, first + k * 2 * math.pi / 3) for k in range(3)]

    def inside():
        for c in sorted(centres, key=lambda c: c[0] + c[1]):
            cylinder(dw, "z", (c[0], c[1], 0), r, 0, h + 0.1, ACTIVE)

    ring(dw, 1.08, 3 * r, h, PASSIVE, inside)
    return dw


def rack():
    dw = Drawing("Rack and pinion")
    teeth, pitch, base, tooth_h = 7, 0.34, 0.3, 0.2
    left = -teeth * pitch / 2
    outline = [(left, 0.0)]
    for i in range(teeth):
        x = left + i * pitch
        outline += [(x + f * pitch, base + (tooth_h if 0.3 < f < 0.7 else 0)) for f in (0.14, 0.36, 0.64, 0.86)]
    outline += [(left + teeth * pitch, base), (left + teeth * pitch, 0.0)]
    # The rack's profile is in (x, z), extruded along y, whose frame takes (u, v) = (z, x).
    profile = [(z, x) for x, z in outline]
    prism(dw, [(0, profile), (0.5, profile)], ACTIVE, axis="y")
    # A pinion of the same pitch, standing over the middle tooth with a gap round it.
    r = 8 * pitch / (2 * math.pi)
    centre = (base + tooth_h / 2 + r, 0.0)
    pinion = gear(8, r + 0.1, r - 0.12, phase=math.pi + math.pi / 8, c=centre)
    prism(dw, [(0.12, pinion), (0.5, pinion)], PASSIVE, axis="y", bore=(0.1, centre))
    return dw


def cycloidal():
    dw = Drawing("Cycloidal gear")
    pin_c = polar(1.32, math.radians(-45))
    pinion = gear(7, 0.5, 0.37, tip=0.44, root=0.5, round_tips=True, c=pin_c, phase=math.radians(-45))
    prism(dw, [(0, pinion), (0.28, pinion)], PASSIVE, bore=(0.1, pin_c))
    wheel = gear(12, 1.0, 0.82, tip=0.44, root=0.5, round_tips=True)
    prism(dw, [(0, wheel), (0.28, wheel)], ACTIVE, bore=0.2)
    return dw


def cycloidal_drive():
    dw = Drawing("Cycloidal drive")
    # Twelve lobes seated between twelve pins, touching them, for the same reason as the planetary set.
    h, n = 0.22, 12
    disc = turned(lobes(n, 0.62, 0.07), math.pi / n)
    ring(dw, 0.92, pin_ring(n, 0.7, 0.14), h, PASSIVE,
         lambda: prism(dw, [(0, disc), (h, disc)], ACTIVE, bore=0.17))
    return dw


def hand(right):
    dw = Drawing("Right-hand helix" if right else "Left-hand helix")
    cylinder(dw, "z", (0, 0, 0), 0.62, 0, 1.5, ACTIVE)
    helix_lines(dw, 0.62, 1.5, 1.0, right)
    return dw


def gears():
    """The ribbon group's button: two gears in mesh, both made by the group's entries."""
    dw = Drawing("Gears")
    small_c = polar(1.24, math.radians(-45))
    small = gear(8, 0.56, 0.42, tip=0.4, root=0.56, phase=math.radians(-45) + math.pi / 8, c=small_c)
    prism(dw, [(0, small), (0.3, small)], ACTIVE, bore=(0.13, small_c))
    prism(dw, [(0, SPUR), (0.3, SPUR)], ACTIVE, bore=0.22)
    return dw


def flat(sx, sy):
    """A point the projection draws at (sx, sy): for shapes drawn on the screen, like a pencil."""
    return (sx / (2 * C30), -sx / (2 * C30), -sy)


def pencil(dw, tip, length, width, angle_deg):
    """SolidCraft's edit pencil, drawn on the screen: lead and wood at `tip`, a body in three blue
    stripes (lit, middle, shaded) and a grey ferrule, pointing down-left from its end."""
    a = math.radians(angle_deg)
    ux, uy = math.cos(a), -math.sin(a)          # along the pencil, from the tip
    vx, vy = math.sin(a), math.cos(a)           # across it, from the lit side to the shaded one

    def at(u, v):
        return flat(tip[0] + u * ux + v * vx, tip[1] + u * uy + v * vy)

    w, cone, ferrule = width / 2, width * 1.25, width * 0.85
    body_end = length - ferrule
    for lo, hi, colour in ((-w, -w / 3, ACTIVE[0]), (-w / 3, w / 3, ACTIVE[1]), (w / 3, w, ACTIVE[2])):
        dw.face([[at(cone, lo), at(body_end, lo), at(body_end, hi), at(cone, hi)]], colour, stroke=False)
    dw.face([[at(body_end, -w), at(length, -w), at(length, w), at(body_end, w)]], PASSIVE[1], stroke=False)
    dw.face([[at(0, 0), at(cone, -w), at(cone, w)]], PASSIVE[0], stroke=False)
    lead = cone * 0.36
    dw.face([[at(0, 0), at(lead, -w * lead / cone), at(lead, w * lead / cone)]], INK, stroke=False)
    dw.face([[at(0, 0), at(cone, -w), at(length, -w), at(length, w), at(cone, w)]], None)
    dw.line([at(cone, -w), at(cone, w)])
    dw.line([at(body_end, -w), at(body_end, w)])


def edit():
    """Edit gear: a gear already made, in grey, and SolidCraft's edit pencil over it."""
    dw = Drawing("Edit gear")
    prism(dw, [(0, SPUR), (0.3, SPUR)], PASSIVE, bore=0.22)
    pencil(dw, (-0.15, 0.95), 1.95, 0.5, 45)
    return dw


def saw(teeth, tip_r, root_r, phase=0.0, c=(0.0, 0.0)):
    """A ratchet's outline: each tooth a steep face and a long back."""
    pitch, pts = 2 * math.pi / teeth, []
    for i in range(teeth):
        a = phase + i * pitch
        pts += [polar(root_r, a, c), polar(tip_r, a - 0.04 * pitch, c), polar(tip_r, a + 0.16 * pitch, c)]
    return pts


def notched(slots, r, slot_w, slot_floor, hollow_r, hollow_c, phase=0.0):
    """A Geneva wheel's outline: radial slots, and between them hollows that are arcs about points
    hollow_c from the centre."""
    pitch, pts = 2 * math.pi / slots, []
    half = math.asin(slot_w / (2 * r))
    open_ = math.acos((r * r + hollow_c * hollow_c - hollow_r * hollow_r) / (2 * r * hollow_c))
    for i in range(slots):
        a = phase + i * pitch
        ca, sa = math.cos(a), math.sin(a)

        def at(x, y):
            return (x * ca - y * sa, x * sa + y * ca)

        pts += [at(r * math.cos(half), -slot_w / 2), at(slot_floor, -slot_w / 2), at(slot_floor - slot_w / 2, 0), at(slot_floor, slot_w / 2), at(r * math.cos(half), slot_w / 2)]
        mid = a + pitch / 2
        centre = polar(hollow_c, mid)
        first = math.atan2(r * math.sin(mid - open_) - centre[1], r * math.cos(mid - open_) - centre[0])
        last = math.atan2(r * math.sin(mid + open_) - centre[1], r * math.cos(mid + open_) - centre[0])
        span = (first - last) % (2 * math.pi)
        pts += [polar(hollow_r, first - span * j / 6, centre) for j in range(7)]
    return pts


def sprocket():
    dw = Drawing("Chain sprocket")
    p = gear(11, 1.0, 0.74, tip=0.14, root=0.42)
    prism(dw, [(0, p), (0.14, p)], ACTIVE, bore=0.24)
    return dw


def ratchet():
    dw = Drawing("Ratchet and pawl")
    # The pawl behind the wheel, its tip in the teeth on the far side.
    pawl_c = polar(1.5, math.radians(-150))
    pawl = [polar(0.2, math.radians(a), pawl_c) for a in (150, 210, 270)] + [polar(0.86, math.radians(-112)), polar(0.98, math.radians(-135))]
    prism(dw, [(0, pawl), (0.26, pawl)], PASSIVE)
    p = saw(10, 1.0, 0.72)
    prism(dw, [(0, p), (0.26, p)], ACTIVE, bore=0.22)
    return dw


def geneva():
    dw = Drawing("Geneva drive")
    # The driver behind, its disc in a hollow of the wheel; the wheel, the result, in front.
    c = 1.62
    driver_c = polar(c, math.radians(-135))
    cylinder(dw, "z", (driver_c[0], driver_c[1], 0), 0.62, 0, 0.3, PASSIVE)
    wheel = notched(4, 1.0, 0.24, 0.5, 0.64, c, phase=math.radians(-90))
    prism(dw, [(0, wheel), (0.26, wheel)], ACTIVE, bore=0.16)
    return dw


def pulley():
    dw = Drawing("Timing pulley")
    p = gear(18, 0.78, 0.68, tip=0.5, root=0.4)
    cylinder(dw, "z", (0, 0, 0), 1.0, 0, 0.1, ACTIVE)
    prism(dw, [(0.1, p), (0.62, p)], ACTIVE)
    cylinder(dw, "z", (0, 0, 0), 1.0, 0.62, 0.72, ACTIVE)
    dw.face([[Arc("z", (0, 0, 0.72), 0.24, 0, 2 * math.pi)]], ACTIVE[2])
    return dw


def planetary_gearbox():
    dw = Drawing("Planetary gearbox")
    # A round housing with its output shaft standing out of it.
    cylinder(dw, "z", (0, 0, 0), 1.0, 0, 0.62, PASSIVE)
    cylinder(dw, "z", (0, 0, 0), 0.5, 0.62, 0.74, PASSIVE)
    cylinder(dw, "z", (0, 0, 0), 0.24, 0.74, 1.3, ACTIVE)
    return dw


def gear_train():
    dw = Drawing("Gear train")
    # Two steps: a pinion on a wheel, the wheel driven by a pinion beside it.
    small_c = polar(1.34, math.radians(-135))
    small = gear(8, 0.42, 0.3, tip=0.4, root=0.56, c=small_c, phase=math.radians(45) + math.pi / 8)
    prism(dw, [(0, small), (0.26, small)], PASSIVE, bore=(0.1, small_c))
    prism(dw, [(0, SPUR), (0.26, SPUR)], ACTIVE)
    top = gear(8, 0.42, 0.3, tip=0.4, root=0.56)
    prism(dw, [(0.26, top), (0.56, top)], ACTIVE, bore=0.12)
    return dw


def cycloidal_reducer():
    dw = Drawing("Cycloidal reducer")
    h, n = 0.22, 12
    disc = turned(lobes(n, 0.62, 0.07), math.pi / n)

    def inside():
        prism(dw, [(0, disc), (h, disc)], ACTIVE)
        cylinder(dw, "z", (0, 0, 0), 0.2, h, h + 0.5, ACTIVE)

    ring(dw, 0.92, pin_ring(n, 0.7, 0.14), h, PASSIVE, inside)
    return dw


def drives():
    """The second ribbon button: a gearbox, a gear on its shaft."""
    dw = Drawing("Gear drives")
    cylinder(dw, "z", (0, 0, 0), 1.0, 0, 0.5, PASSIVE)
    cylinder(dw, "z", (0, 0, 0), 0.2, 0.5, 0.72, ACTIVE)
    p = gear(9, 0.62, 0.46, tip=0.4, root=0.56)
    prism(dw, [(0.72, p), (0.98, p)], ACTIVE, bore=0.14)
    return dw


ICONS = {
    "spur": spur, "helical": helical, "herringbone": herringbone, "bevel": bevel, "hypoid": hypoid,
    "worm": worm, "worm-wheel": worm_wheel, "internal": internal, "planetary": planetary, "rack": rack,
    "cycloidal": cycloidal, "cycloidal-drive": cycloidal_drive,
    "hand-right": lambda: hand(True), "hand-left": lambda: hand(False),
    "gears": gears, "edit": edit,
    "sprocket": sprocket, "ratchet": ratchet, "geneva": geneva, "pulley": pulley,
    "planetary-gearbox": planetary_gearbox, "gear-train": gear_train, "cycloidal-reducer": cycloidal_reducer,
    "drives": drives,
}


def main() -> None:
    OUT.mkdir(exist_ok=True)
    for name, make in ICONS.items():
        (OUT / f"{name}.svg").write_text(make().svg(), encoding="utf-8")
    print(f"wrote {len(ICONS)} icons to {OUT}")


if __name__ == "__main__":
    main()
