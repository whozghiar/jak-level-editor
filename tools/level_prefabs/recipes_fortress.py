"""The fortress of Haven, outside and inside: custom_j3_fortress_exterior and custom_j3_fortress_interior.

    python recipes_fortress.py -> .cache/level-prefabs/recipes-fortress.json
    python run_build.py fortress all 1 --headless
    python editor.py start; python fortress_finish.py; python editor.py stop   # the door, the nav meshes

The Krimzon Guard's fortress as Jak 3 shows it from its slums, blue (Jak 3 painted it: its
city-fort-red and citywide-redwall textures are blue there, brown-red in Jak II), at the game's size:
383 x 429 m, its wall 74 m high, its stepped tower 136 m. Both prefabs share one origin, the gate's
threshold (the slums' street, y 10 in the game) under the fortress's middle, the gate (east, towards
the slums) to +z: placed at the same spot, the inside is behind the gate. The gate's door, an object of
the game, made to open when Jak comes (gungame-door: the fortress's own, Jak II's fort-entry-gate), is added in the editor
(fortress_finish.py). --shots is best left out: rendering a prefab this size took Blender 40 minutes.

The outside, of the game's pieces where they stand:
- the slums' side of the lower wall as ctysluma has it (blue panels between columns every 41.3 m, the
  gate between two of them), its three other sides of the same bay, scaled to whole bays, 44 m high;
- the upper wall, 38 m more, set back, as ctywide draws it, its exhaust stacks at the corners;
- the stepped tower on top, ctywide's own: its five tiers, gold bulges, lit windows;
- terraces between: on the lower wall's top, inside the upper wall.
The inside, of Jak II's fortress pieces (fordumpa to c, forresca, forrescb, forexita, prison), its
floors, ceilings and the prison's walls modeled with their textures, all of it lit evenly (LIGHT:
Jak II's own colors are its lamps', black in the game once moved); its walls dressed with bays Jak II
dressed (bay_dressing: the pipes, valves, vents, breakers, panels and lamps hung on one of its bays):
- the gate's passage, 16 m wide, its lamps;
- the entrance hall: arched high-room walls (sealed panels between arch piers), entry columns, guard
  desks, wall lamps, vents, dressed bays, lamps on rods, signs;
- the ammunition dump behind it, 29 m high: fordumpc's racks of crates, stacks of walkable crates,
  ammo cases, eco barrels, a crane rail under its ceiling, hanging chains, a machine, pumps, dressed
  bays, lamps on rods, floor grates, signs;
- the prison off its west side: a hall of cell doors in their frames, ceiling lights, pipes over the
  cells, floor vents;
- the control room off its east side: lab panels, consoles, mainframes, round screens, desks, blue
  windows, pipes under the ceiling, hanging lamps."""
import json, math, os, re
import numpy as np
from engine import *
import tfrag

OX, OY, OZ = 570.5, 10.0, 197.0
LW = R(-90) @ T(-OX, -OY, -OZ)        # the game's world -> the prefab: the gate (east, +x) to +z
UP = np.array([0.0, 1.0, 0.0])

K3 = cached("kit-jak3-fortress-ext", lambda: Kit([("jak3", "ctysluma"), ("jak3", "ctywide")]))
K2 = cached("kit-jak2-fortress", lambda: Kit([("jak2", l) for l in ("fordumpa", "fordumpb", "fordumpc", "forresca",
                                                                    "forrescb", "forexita", "prison")]))


def entry(p, m, game, level, center=None):
    e = [p, np.asarray(m).round(5).tolist(), game, level]
    return e + [np.asarray(center).round(4).tolist()] if center is not None else e


# ================================================================ the outside
ext, ext_slabs = [], []
BAY_REAL = 41.29
# the slums' side of the lower wall and its gate, as ctysluma has them
for p, m, lv in K3.copies:
    if lv == "ctysluma" and "fortress-wall" in p:
        ext.append(entry(p, LW @ m, "jak3", "ctysluma"))
    if lv == "ctywide" and "fortresswall" in p:
        ext.append(entry(p, LW @ m, "jak3", "ctywide"))
chunks = tfrag.tfrag_chunks("jak3", "ctysluma")


def chunk(name, at=None, game="jak3", level="ctysluma", table=None):
    """a tfrag chunk of the level, where it is (or moved by the matrix `at`)"""
    lo, hi, _ = (table or chunks)[name]
    c = (np.asarray(lo) + np.asarray(hi)) / 2
    ext.append(entry(name, LW @ (at if at is not None else np.eye(4)) @ T(*c), game, level, c))


# the lower panel of each bay has a doorway: the game closes it with a plaque (city-fort-yellow), the
# gate's with the fortress's door. The real wall's plaques
for name in ("city-fort-yellow-247", "city-fort-yellow-248", "city-fort-yellow-249", "city-fort-yellow-250"):
    chunk(name)
# the bay at z 330.6-369.4 lost its upper panel, the game patches the hole with plates (city-fort-red-241
# to 246): the upper panel of the bay beside it instead, fitted to its width, so that the facade is whole
top = next(m for p, m, lv in K3.copies if p == "city-slum-fortress-wall-center-top" and abs(m[2, 3] - 310.0) < 1)
c = top[:3, 3]
ext.append(entry("city-slum-fortress-wall-center-top", LW @ T(c[0], c[1], (330.57 + 369.35) / 2)
                 @ S(1, 1, (369.35 - 330.57) / (330.57 - 289.13)) @ T(*-c) @ top, "jak3", "ctysluma"))
# where the slums' houses hide it, the real wall lacks the lower panel of two bays, their plaques and
# two columns' feet: given them, as its other bays have them
for z0, z1 in ((124.41, 165.04), (369.35, 407.46)):
    ext.append(entry("city-slum-fortress-wall-center-bot", LW @ T(754.01, 7.91, (z0 + z1) / 2) @ S(1, 1, (z1 - z0) / BAY_REAL),
                     "jak3", "ctysluma"))
    chunk("city-fort-yellow-250", T(0, 0, (z0 + z1) / 2 - 185.35))
for z in (124.41, 407.46):
    ext.append(entry("city-slum-fortress-wall-column-bot", LW @ T(756.89, 25.93, z), "jak3", "ctysluma"))
# the gate as Jak II has it, whole (Jak 3 broke it: its frame bent, a leaf fallen): the bay's lower
# panel (Jak 3's piece, blue), Jak II's door frame worn with Jak 3's textures of its names, the step
# block before the door; the fortress's door (gungame-door, Jak II's fort-entry-gate) is the
# editor's (fortress_finish.py), where Jak II puts it
J2 = cached("kit-jak2-ctysluma-gate", lambda: Kit([("jak2", "ctysluma")]))
gate_panel = next(m for p, m, lv in J2.copies if p == "city-slum-fortress-wall-center-bot" and abs(m[2, 3] - 227.0) < 3)
ext.append(entry("city-slum-fortress-wall-center-bot", LW @ gate_panel, "jak3", "ctysluma"))
chunk("city-dirtywood-12", game="jak2", table=tfrag.tfrag_chunks("jak2", "ctysluma"))
chunk("city-slumwall-01-8")
GATE_DOOR = LW @ T(756.1398, 11.3982, 227.0381) @ R(90)          # fort-entry-gate-17 of Jak II's ctysluma
# the stepped tower, its rims and the corner stacks (ctywide's tfrag over the fortress)
wide = tfrag.tfrag_chunks("jak3", "ctywide")
for name, (lo, hi, _) in wide.items():
    lo, hi = np.asarray(lo), np.asarray(hi)
    c = (lo + hi) / 2
    if re.match(r"citywide-(redwall|pillar|exhaust-body)-\d+$", name) and 380 < c[0] < 765 and -15 < c[2] < 410 \
            and (hi - lo).max() < 400:
        ext.append(entry(name, LW @ T(*c), "jak3", "ctywide", c))

# the three other sides of the lower wall: the slums' bay (a column, the blue panel, its top, three
# bumps) repeated, scaled to whole bays; a bay's frame: its column at the origin, the wall along +z,
# its outside +x
BAY = 41.29
F = T(756.9, 0.0, 165.04)
template = [(p, np.linalg.inv(F) @ m) for p, m, lv in K3.copies
            if lv == "ctysluma" and "fortress-wall" in p and 164.7 <= m[2, 3] < 206.0]


# the bay's plaque over its doorway (tfrag: placed with its centre)
template_chunk = (np.linalg.inv(F) @ T(*((np.asarray(chunks["city-fort-yellow-250"][0]) + np.asarray(chunks["city-fort-yellow-250"][1])) / 2)),
                  (np.asarray(chunks["city-fort-yellow-250"][0]) + np.asarray(chunks["city-fort-yellow-250"][1])) / 2)


def run(a, n, length, bays):
    """the bay along a side from `a` (x, z), its outside `n`: whole bays over `length`"""
    n = np.asarray(n, float)
    d = np.cross(n, UP)
    rot = np.eye(4)
    rot[:3, 0], rot[:3, 1], rot[:3, 2] = n, UP, d
    g = T(a[0], 0.0, a[1]) @ rot @ S(1.0, 1.0, length / (bays * BAY))
    for k in range(bays):
        for p, m in template:
            ext.append(entry(p, LW @ g @ T(0, 0, k * BAY) @ m, "jak3", "ctysluma"))
        ext.append(entry("city-fort-yellow-250", LW @ g @ T(0, 0, k * BAY) @ template_chunk[0], "jak3", "ctysluma",
                         template_chunk[1]))


X0, X1, Z0, Z1 = 373.7, 756.9, -17.5, 411.3      # the columns' line round the fortress
run((X1, Z0), (1, 0, 0), 124.41 - Z0, 3)          # the slums' side, north of its real wall
run((X1, Z1), (0, 0, 1), X1 - X0, 9)              # south
run((X0, Z1), (-1, 0, 0), Z1 - Z0, 10)            # west
run((X0, Z0), (0, 0, -1), X1 - X0, 9)             # north


def local_poly(pts):
    out = []
    for x, z in pts:
        q = LW @ np.array([x, 0.0, z, 1.0])
        out.append([round(float(q[0]), 3), round(float(q[2]), 3)])
    return out


# the terraces: on the lower wall's top, behind its face; inside the upper wall, under the tower
ext_slabs.append([local_poly([(X0 + 4, Z0 + 4), (X1 - 4, Z0 + 4), (X1 - 4, Z1 - 4), (X0 + 4, Z1 - 4)]),
                  46.0 - OY, 47.5 - OY, "fort-tasphlt01", "jak2", "fordumpa"])
ring = [(415.6, 24.6), (453.2, 24.6), (492.8, 24.6), (532.8, 18.0), (572.4, 11.8), (613.8, 11.8), (653.9, 3.9),
        (691.2, -3.2), (728.9, -3.6), (754.1, 20.1), (754.1, 60.8), (748.6, 102.8), (743.0, 144.1), (743.0, 186.1),
        (743.0, 227.8), (743.0, 269.4), (743.3, 311.1), (743.4, 352.7), (712.8, 397.4), (628.4, 397.4),
        (544.1, 397.4), (459.7, 397.4), (387.6, 366.6), (387.6, 233.6), (387.6, 101.0), (387.6, 56.6)]
ext_slabs.append([local_poly(ring), 78.5 - OY, 80.0 - OY, "fort-tasphlt01", "jak2", "fordumpa"])
# the gate's panel and door frame drawn but not met (the panel's box would close its doorway); what
# Jak meets instead, in the panel's thickness: the doorway's sides and its lintel round the door
# (8 x 8 m, its foot 1.4 m up, on the step block)
gx = GATE_DOOR[:3, 3]
ext_solids = []
for x0, x1, y0, y1 in ((-48.0, gx[0] - 4.05, -2.3, 18.5), (gx[0] + 4.05, -12.0, -2.3, 18.5),
                       (gx[0] - 4.05, gx[0] + 4.05, gx[1] + 8.0, 18.5)):
    ext_solids.append([[x1 - x0, y1 - y0, 2.3], T((x0 + x1) / 2, (y0 + y1) / 2, 187.05).round(5).tolist()])
# the ramp up to the door (city-slumwall-01-8, Jak 3's own, drawn only): its landing at the threshold
# and its slope down to the street, 37 degrees (one box of its bounds made it a 4.7 m wall)
ext_solids.append([[7.0, 4.5, 4.6], T(gx[0], 1.6 - 2.25, 188.2).round(5).tolist()])
ext_solids.append([[7.0, 1.0, 6.92], (T(gx[0], -0.8975, 192.95) @ RX(37.4)).round(5).tolist()])

# ================================================================ the inside (the prefab's axes)
inn, inn_boxes = [], []
# Jak II's fortress is lit by its lamps: its pieces' colors (0.14 to 0.2) were black in the game beside
# the modeled floors (white); all of the inside a neutral gray of this mean (blender_build.lit, paint),
# 0.5 the texture as it is in the game
LIGHT = 0.5


def put(p, m):
    g, l = K2.game_of[p]
    inn.append(entry(p, m, g, l))


def basis(n, at=(0.0, 0.0, 0.0)):
    """x = up x n, y up, z = n (a wall's inside), its origin at `at`"""
    n = np.asarray(n, float)
    m = np.eye(4)
    m[:3, 0], m[:3, 1], m[:3, 2], m[:3, 3] = np.cross(UP, n), UP, n, at
    return m


def slab(x0, x1, z0, z1, y0, y1, tex, game="jak2", level="fordumpa"):
    inn_boxes.append([[x1 - x0, y1 - y0, z1 - z0], T((x0 + x1) / 2, (y0 + y1) / 2, (z0 + z1) / 2).round(5).tolist(),
                      tex, game, level])


HIGH = [("fort-wall-highroom-sealed-16x10-ctr", 0.0), ("fort-wall-highroom-sealed-16x5-ctr", 11.0)]
TALL = [("fort-wall-highroom-sealed-16x10-ctr", 0.0), ("fort-wall-highroom-sealed-16x10-ctr", 11.5),
        ("fort-wall-highroom-sealed-16x5-ctr", 23.0)]


def high_wall(a, n, length, rows, openings=(), piers=(0.0, 11.0)):
    """a high-room wall of Jak II's fortress from `a`, its inside `n`: sealed panels 16 m wide, an
    arch pier at every joint; `openings`: the 16 m bays without their lowest panel (a doorway)"""
    a = np.asarray(a, float)
    x = np.cross(UP, np.asarray(n, float))
    for k in range(int(round(length / 16))):
        end = a + (k + 1) * 16 * x
        for r, (p, y) in enumerate(rows):
            if r == 0 and k in openings:
                continue
            put(p, basis(n, end + UP * y))
        for y in piers:
            put("fort-arch-highroom-arch-pier-right", basis(n, end + UP * y) @ R(90))
            if k == 0:
                put("fort-arch-highroom-arch-pier-right", basis(n, a + UP * y) @ R(90))


def room(x0, x1, z0, z1, rows, doors, piers=(0.0, 11.0)):
    """the four high walls round x0..x1, z0..z1 (doors: {side: [bays]}, sides back z0, front z1,
    west x0, east x1, their bays counted along each wall)"""
    high_wall((x0, 0, z0), (0, 0, 1), x1 - x0, rows, doors.get("back", ()), piers)
    high_wall((x1, 0, z1), (0, 0, -1), x1 - x0, rows, doors.get("front", ()), piers)
    high_wall((x0, 0, z1), (1, 0, 0), z1 - z0, rows, doors.get("west", ()), piers)
    high_wall((x1, 0, z0), (-1, 0, 0), z1 - z0, rows, doors.get("east", ()), piers)


def pipe_run(a, d, length, y, off):
    """a 2 m pipe along a wall: 8 m lengths and their joints"""
    a = np.asarray(a, float) + UP * y
    d = np.asarray(d, float)
    for k in range(int(length // 8)):
        p = a + d * (8 * (k + 1)) + off
        put("fort-pipe-2m-base-8m", _along(d, p))
        put("fort-pipe-2m-joint", _along(d, p))


def _along(d, p):
    """a piece whose length runs along its local z, laid along `d` at p"""
    d = np.asarray(d, float)
    m = np.eye(4)
    m[:3, 2], m[:3, 1] = d, UP
    m[:3, 0] = np.cross(UP, d)
    m[:3, 3] = p
    return m


# ---- the game's own machines, lifted whole: what stands round an anchor piece where the level
# put it (keep: the pieces of the machine, not the room round it), its front +z, its foot at y 0,
# its back at z 0 (a wall's)
def lifted(anchor, at, level, r, keep, upright=True):
    m0 = next(m for p, m, lv in K2.copies if p == anchor and lv == level and np.linalg.norm(m[:3, 3] - np.array(at)) < 0.6)
    frame = T(*m0[:3, 3])
    if upright:                                  # its own turn taken out: its front to +z
        z = m0[:3, 2] / np.linalg.norm(m0[:3, 2])
        frame = frame @ R(math.degrees(math.atan2(z[0], z[2])))
    inv = np.linalg.inv(frame)
    out = [(p, inv @ m) for p, m, lv in K2.copies
           if lv == level and np.linalg.norm(m[:3, 3] - m0[:3, 3]) < r and (p == anchor or re.search(keep, p))]
    lo, hi = K2.box(out)
    return [(p, T(0, -lo[1], -lo[2] if upright else 0) @ m) for p, m in out]


CONTROL = lifted("fort-control-8x2-mainframe", [418.5, 21.3, 31.7], "forrescb", 7.0,
                 r"control|switch|button|crt|light-detail|panel-1x2")   # not its rivets nor its thin cables
# its round screen faces the wall in forrescb (its black back to the room): turned in its place
CONTROL = [(p, rel @ T(0, 0, 0.8) @ R(180) if "crt" in p else rel) for p, rel in CONTROL]
DESK = lifted("fort-desk-4x8-slant", [693.2, 12.8, 213.1], "forresca", 4.5, r"button|switch|panel-1x2|crt")
MACHINE = lifted("fort-mech-cyl-8x16-caped", [709.4, 5.2, 297.2], "fordumpa", 9.0,
                 r"mech|pipe|vent-grill|exhaust", upright=False)


def place(cluster, at, n=(0, 0, 1), scale=1.0):
    """a lifted machine at `at`, its front towards `n` (its back against a wall whose inside is n)"""
    m = T(*at) @ R(math.degrees(math.atan2(n[0], n[2]))) @ S(scale)
    for p, rel in cluster:
        put(p, m @ rel)


# ---- the gate's passage: x -38..-22, z 176..185.9 (the gate panel's back), 13.5 m high; its floor
# at the door's threshold (1.4 m, the step block's top), a step down into the hall
DOOR_X, DOOR_Y = -30.04, 1.4           # the fortress's door (8 x 8 m): recipes' GATE_DOOR, fortress_finish.py
slab(-38, -22, 178, 185.9, -1.0, DOOR_Y, "fort-tasphlt01")
slab(-38, -22, 176, 178, -1.0, DOOR_Y / 2, "fort-tasphlt01")
slab(-38, -22, 176, 185.9, 13.5, 14.5, "fort-tblupanl01")
slab(-39.0, -38.0, 176, 185.9, 0.0, 13.5, "city-fort-grey-trim", "jak3", "ctysluma")   # the wall's own grey
slab(-22.0, -21.0, 176, 185.9, 0.0, 13.5, "city-fort-grey-trim", "jak3", "ctysluma")
slab(-38, -22, 176.2, 176.6, 10.7, 13.5, "city-fort-grey-trim", "jak3", "ctysluma")  # over the hall's doorway
for x0, x1, y0 in ((-38.0, DOOR_X - 4.06, DOOR_Y), (DOOR_X + 4.06, -22.0, DOOR_Y), (DOOR_X - 4.06, DOOR_X + 4.06, DOOR_Y + 8.05)):
    slab(x0, x1, 184.5, 185.9, y0, 13.5, "city-fort-grey-trim", "jak3", "ctysluma")      # the passage's end round the door

# ---- the entrance hall: x -54..10, z 128..176, 17 m
room(-54, 10, 128, 176, HIGH, {"front": [2], "back": [1]})
slab(-54, 10, 128, 176, -1.0, 0.0, "fort-tasphlt01")
slab(-54, 10, 128, 176, 17.0, 18.0, "fort-tblupanl01")
for x in (-42, -18):
    for z in (164, 140):
        put("fort-entry-8m-collumn", T(x, 0, z) @ S(0.7, 0.85, 0.7))
        put("fort-entry-8m-cap", T(x, 16.6, z) @ S(0.7, 1.0, 0.7))
place(DESK, (-6.0, 0, 150), (-1, 0, 0))                   # the guards' post, its consoles by the way in
place(DESK, (-50.0, 0, 150), (1, 0, 0))
place(CONTROL, (9.6, 0, 160), (-1, 0, 0))
place(CONTROL, (-53.6, 0, 140), (1, 0, 0))
for x in (-46, -30, -14, 2):
    for z in (136, 152, 168):
        put("fort-light-hanging", T(x, 17.0, z))
for z in (136, 152, 168):
    put("fort-vent-grill", basis((1, 0, 0), (-53.8, 9.0, z)))
    put("fort-vent-grill", basis((-1, 0, 0), (9.8, 9.0, z)))
    put("fort-light-wall-yellow", basis((1, 0, 0), (-53.7, 6.0, z + 4)))
    put("fort-light-wall-yellow", basis((-1, 0, 0), (9.7, 6.0, z + 4)))

# ---- the ammunition dump: x -86..26, z 48..128, 29 m
room(-86, 26, 48, 128, TALL, {"front": [3], "west": [2], "east": [2]}, piers=(0.0, 11.5))
slab(-86, 26, 48, 128, -1.0, 0.0, "fort-tasphlt01")
slab(-86, 26, 48, 128, 29.0, 30.0, "fort-tblupanl01")
PUMPS = [(-71.0, 116.0), (13.0, 116.0)]     # the dump's pumps (MACHINE: 24 x 16 m round its anchor)


def piles(level, keep, lo, hi, touch=0.15):
    """the level's piles of `keep` pieces (their origins between lo and hi), each whole: what touches
    (boxes within `touch` m), so that no crate is left on a shelf whose frame was not taken"""
    P = [(p, m) for p, m, lv in K2.copies if lv == level and re.search(keep, p)
         and np.all(m[:3, 3] >= lo) and np.all(m[:3, 3] <= hi)]
    B = np.array([[c.min(0), c.max(0)] for c in (K2.corners(p, m) for p, m in P)])
    up = list(range(len(P)))

    def root(i):
        while up[i] != i:
            i = up[i]
        return i
    for i in range(len(P)):
        for j in np.nonzero(np.all((B[:, 0] <= B[i, 1] + touch) & (B[:, 1] >= B[i, 0] - touch), axis=1))[0]:
            up[root(j)] = root(i)
    out = {}
    for i in range(len(P)):
        out.setdefault(root(i), []).append(P[i])
    return [(g, K2.box(g)) for g in out.values()]


# the crates as fordumpc stacks them on its floor, whole piles: two towers of racked crates (20 m) in
# the south blocks, small piles by the pumps, the ways through free: from the hall to the machine (x
# -38..-22), from the prison to the control room (z 80..96). (the pile's corner in fordumpc, where
# its middle goes here, its turn)
PILES = piles("fordumpc", r"fort-box|eco-barrel", (610, 34.8, 315), (675, 56.0, 392))
for (sx, sz), (tx, tz), yaw in (((615.7, 320.9), (-66.0, 61.0), 0), ((641.6, 320.5), (2.0, 61.0), 180),
                                ((637.3, 322.0), (-54.0, 106.0), 90), ((618.4, 369.3), (-50.0, 118.0), 0),
                                ((650.2, 325.2), (-12.0, 112.0), -90), ((655.6, 326.3), (-6.0, 104.0), 0)):
    pile, (lo, hi) = next((g, b) for g, b in PILES if abs(b[0][0] - sx) < 0.3 and abs(b[0][2] - sz) < 0.3)
    m = T(tx, 0, tz) @ R(yaw) @ T(-(lo[0] + hi[0]) / 2, -lo[1], -(lo[2] + hi[2]) / 2)
    for p, rel in pile:
        put(p, m @ rel)
# eco barrels in clusters, square boxes stacked
for cx, cz in ((-46, 110), (-14, 60)):
    for i in range(5):
        a = i * 1.26
        put("fort-eco-barrel", T(cx + 2.4 * math.cos(a), 0, cz + 2.4 * math.sin(a)))
    put("fort-eco-barrel", T(cx, 0, cz))
for cx, cz in ((-60, 74), (8, 104)):
    put("fort-box-sqr-3x3", T(cx, 0, cz))
    put("fort-box-sqr-3x3", T(cx + 3, 0, cz))
    put("fort-box-sqr-3x3", T(cx + 1.5, 3.0, cz) @ R(15))
# a crane rail under the ceiling along the way, chains hanging from it
for k in range(5):
    put("fort-crane-rail-section", T(-28, 26.0, 56 + 17.2 * k))
for z in (64, 92, 116):
    for k in range(3):
        put("fort-chain-link-large", T(-30, 26.0 - 4.3 * k, z) @ R(90 * (k % 2)))
# a big machine at the dump's far end, where the way from the hall leads, its controls beside it;
# the dump's pumps in two corners
put("fort-mech-non-walkable-16x16", T(-36, 13.3, 64.4))
place(CONTROL, (-6.0, 0, 48.4), (0, 0, 1))
for px, pz in PUMPS:
    place(MACHINE, (px, 0, pz))
for x in (-70, -46, -14, 10):
    for z in (64, 88, 112):
        put("fort-light-hanging", T(x, 29.0, z))
pipe_run((-86 + 1.6, 0, 48), (0, 0, 1), 80, 25.0, np.zeros(3))
pipe_run((26 - 1.6, 0, 48), (0, 0, 1), 80, 25.0, np.zeros(3))
for x in (-78, -62, -46, -14, 2, 18):
    put("fort-vent-grill", basis((0, 0, 1), (x, 20.0, 48.2)))

# ---- the prison: a hall of cells off the dump's west side, x -166..-86, z 80..96, 14 m
slab(-166, -86, 80, 96, -1.0, 0.0, "prison-stone-floor-01", "jak2", "prison")
slab(-166, -86, 80, 96, 14.0, 15.0, "prison-tech-walls", "jak2", "prison")
slab(-166, -86, 79.0, 80.0, 0.0, 14.0, "prison-grey-wall", "jak2", "prison")
slab(-166, -86, 96.0, 97.0, 0.0, 14.0, "prison-grey-wall", "jak2", "prison")
slab(-167.0, -166.0, 80, 96, 0.0, 14.0, "prison-grey-wall", "jak2", "prison")
for k in range(10):
    x = -86 - 8 * k
    for n, z in (((0, 0, 1), 80.0), ((0, 0, -1), 96.0)):
        end = np.array([x, 0.0, z]) if n[2] > 0 else np.array([x - 8, 0.0, z])
        put("prison-wall-hall-frame-grey-8m", basis(n, end + np.asarray(n) * 0.0))
        # a cell door in its frame, its bars and the lamp over it
        door = basis(n, np.array([x - 4.0 + 2.0 * (1 if n[2] > 0 else -1), 0.0, z]) + np.asarray(n) * 1.0)
        put("prison-door-frame-b", door)
        put("prison-celldoor1", door @ T(-4, 0, -0.3))
        for bx in (-1, -2, -3):
            put("prison-bar", door @ T(bx, 4, -0.2) @ S(0.89, 0.99, 0.89))
        put("prison-light-base", door @ T(-2, 9.2, 0))
    put("prison-ceiling-light", T(x - 4, 13.3, 88))
put("prison-wall-hall-frame-grey-8m", basis((1, 0, 0), (-165.9, 0, 80)) @ S(2, 1, 1))
place(CONTROL, (-165.6, 0, 88), (1, 0, 0), 0.85)          # the warden's console at the hall's end

# ---- the control room off the dump's east side: x 26..74, z 64..112, 14 m
slab(26, 74, 64, 112, -1.0, 0.0, "fort-tmetfloor04", "jak2", "fordumpc")
slab(26, 74, 64, 112, 14.0, 15.0, "fort-tblupanl01")


def lab_wall(a, n, length, openings=()):
    """forrescb's lab panels, 16 m wide and 14 m high, their trims; a doorway: the bay's lower half
    open (its upper half the low panels)"""
    a = np.asarray(a, float)
    x = np.cross(UP, np.asarray(n, float))
    flip = basis(-np.asarray(n, float))     # the panels face their -z
    for k in range(int(round(length / 16))):
        start = a + k * 16 * x
        m = flip.copy()
        m[:3, 3] = start
        if k in openings:
            put("palshaft-wall-lab-panel-low-16m", T(0, 10.0, 0) @ m)
        else:
            put("palshaft-wall-lab-panel-16m", m)
        put("palshaft-wall-lab-trim-vert", basis(n, start + 0.05 * np.asarray(n)))


lab_wall((26, 0, 112), (1, 0, 0), 48, openings=[1])
lab_wall((74, 0, 64), (-1, 0, 0), 48)
lab_wall((26, 0, 64), (0, 0, 1), 48)
lab_wall((74, 0, 112), (0, 0, -1), 48)
# the game's control machines along the walls (panels, switches, levers, a round screen each),
# desks dressed with their buttons in two rows facing the east wall
for z in (76, 100):
    place(CONTROL, (73.6, 0, z), (-1, 0, 0), 0.9)
for x in (38, 62):
    place(CONTROL, (x, 0, 64.4), (0, 0, 1), 0.9)
place(CONTROL, (50, 0, 111.6), (0, 0, -1), 0.9)
for x in (40, 56):
    for z in (78, 98):
        place(DESK, (x, 0, z), (1, 0, 0))
# blue windows high on the west wall (over the dump), switches and panels
for z in (68, 72, 104, 108):
    put("fort-window-frame-box", T(26.3, 7.0, z) @ R(90))
    put("fort-window-blueglass-4x4", T(26.35, 7.0, z) @ R(-90))
for z in (66, 110):
    put("fort-switch-breaker-box", T(73.6, 3.0, z) @ R(-90))
for x in (34, 50, 66):
    put("fort-light-cone-celing", T(x, 14.0 - 5.6, 88))

# ================================================================ the inside's details, as Jak II dresses its rooms
# ---- a bay of Jak II's high-room walls with what the game hangs on its face (pipes, valves, vents,
# breakers, panels, switches, lamps), taken whole and hung on a bay of ours (the same wall piece);
# its details kept at their size where the game stretched the bay
DETAIL = r"pipe|vent|light|decal|panel|switch|breaker|valve|exhaust|window|button|bunk"
W10, W5 = "fort-wall-highroom-sealed-16x10-ctr", "fort-wall-highroom-sealed-16x5-ctr"


def bay_dressing(mod, at, level):
    m0 = next(m for p, m, lv in K2.copies if p == mod and lv == level and np.linalg.norm(m[:3, 3] - np.array(at)) < 0.6)
    rot0 = m0[:3, :3] / np.linalg.norm(m0[:3, :3], axis=0)
    inv = np.linalg.inv(m0)
    lo, hi = K2.bounds[mod]
    out = []
    for p, m, lv in K2.copies:
        if lv != level or p == mod or not re.search(DETAIL, p):
            continue
        q = (inv @ np.append(m[:3, 3], 1.0))[:3]
        if np.all(q >= lo - 0.5) and np.all(q[:2] <= hi[:2] + 0.5) and 0.0 < q[2] < 1.6:   # on its face
            rel = np.eye(4)
            rel[:3, :3], rel[:3, 3] = rot0.T @ m[:3, :3], q
            out.append((p, rel))
    return out


BAY = {k: bay_dressing(*v) for k, v in {
    "valves": (W10, (635.7, 5.2, 384.8), "fordumpc"),       # mini pipes bent down the wall, valves, vents, breakers
    "switches": (W10, (726.0, 41.1, 384.9), "fordumpc"),    # breaker boxes, panels, rows of switches
    "panel": (W10, (733.0, 48.5, 181.9), "forexita"),       # a tall wall panel, breakers, pipes
    "pipes": (W10, (739.5, 41.3, 339.5), "fordumpc"),       # pipes from the wall, a panel
    "bundle": (W10, (421.0, 23.7, 277.2), "fordumpb"),      # nine thin pipes up the wall
    "windows": (W10, (476.1, 23.7, 340.2), "fordumpb"),     # window frames, pipes
    "vent": (W10, (543.3, 20.3, 349.0), "fordumpa"),        # a vent frame and its grills
    "lamps": (W5, (566.9, 31.0, 273.1), "fordumpa"),        # red wall lamps, a bunk light
}.items()}


def dress(a, n, k, y, kind):
    """bay k of the wall from `a` (inside `n`, as high_wall counts them), its row at height y, dressed"""
    x = np.cross(UP, np.asarray(n, float))
    M = basis(n, np.asarray(a, float) + (k + 1) * 16 * x + UP * y)
    for p, rel in BAY[kind]:
        put(p, M @ rel)


def decal(i, p, n):
    """one of fordumpb's wall signs and stains on a wall (its inside n)"""
    put(f"fort-srb-wall-decal-0{i}", basis(n, np.asarray(p, float) + 0.2 * np.asarray(n, float)))   # on the panel's face


def rod_lamp(x, ceiling, z):
    """fordumpa's hanging lamp: its housing and light grid on a rod 4.2 m under the ceiling"""
    m = T(x, ceiling - 4.2, z)
    put("fort-light-base-rectangular", m)
    put("fort-shrub-lightfixture", m)
    put("fort-pipe-mini-6m", m @ S(1.0, 0.7, 1.0))


# the hall: its front and back walls dressed (not the doorways, the side walls have their lamps and
# vents), red lamps high on its side walls, lamps hung on rods over the way, a sign by the dump's door
for k, kind in ((0, "windows"), (2, "bundle"), (3, "pipes")):
    dress((-54, 0, 128), (0, 0, 1), k, 0.0, kind)
for k, kind in ((0, "bundle"), (1, "panel"), (3, "vent")):
    dress((10, 0, 176), (0, 0, -1), k, 0.0, kind)
dress((-54, 0, 176), (1, 0, 0), 1, 11.0, "lamps")
dress((10, 0, 128), (-1, 0, 0), 1, 11.0, "lamps")
for z in (144, 160):
    rod_lamp(-30, 17.0, z)
decal(1, (-18.0, 6.5, 128.0), (0, 0, 1))
decal(3, (-42.0, 5.0, 128.0), (0, 0, 1))

# the dump: its lower walls dressed, not its doorways nor behind its pumps and console
for k, kind in ((0, "valves"), (1, "bundle"), (2, "vent"), (3, "switches"), (6, "vent")):
    dress((-86, 0, 48), (0, 0, 1), k, 0.0, kind)
for k, kind in ((1, "bundle"), (2, "panel"), (4, "pipes")):
    dress((26, 0, 128), (0, 0, -1), k, 0.0, kind)
for k, kind in ((1, "vent"), (3, "vent"), (4, "bundle")):
    dress((-86, 0, 128), (1, 0, 0), k, 0.0, kind)
for k, kind in ((0, "pipes"), (1, "vent"), (3, "bundle")):
    dress((26, 0, 48), (-1, 0, 0), k, 0.0, kind)
for k in (1, 5):
    dress((26, 0, 128), (0, 0, -1), k, 23.0, "lamps")
for x in (-58, -2):
    for z in (64, 88, 112):
        rod_lamp(x, 29.0, z)
decal(2, (-46.0, 5.5, 128.0), (0, 0, -1))
decal(4, (26.0, 6.0, 104.0), (-1, 0, 0))

# the prison: its ceiling lights' grids, a pipe along each wall over the cells, its fan vents (its
# floor's, in the ceiling here: the bars of a floor vent or grate lie under the floor, hidden by a slab)
for k in range(10):
    put("prison-ceiling-light-grid", T(-86 - 8 * k - 4, 13.3, 88))
for z, d in ((80.6, (-1, 0, 0)), (95.4, (1, 0, 0))):
    a = np.array([-86.0 if d[0] < 0 else -166.0, 12.3, z])
    for k in range(10):
        p = a + np.asarray(d, float) * 8 * (k + 1)
        put("prison-pipe-sm-8m", _along(d, p))
for x in (-100, -122, -144):
    put("prison-fan-vent", T(x + 2, 14.03, 90.01) @ RX(180))

# the control room: round screens between its machines, pipes under the ceiling (forrescb's hoses are
# black lines there), lamps over the desks
for p, n in (((50, 5.0, 64), (0, 0, 1)), ((34, 5.0, 112), (0, 0, -1)), ((66, 5.0, 112), (0, 0, -1)), ((74, 5.0, 88), (-1, 0, 0))):
    put("fort-control-crt-round-lrg", basis(n, p))     # its back (fort-black) on the wall, its screen out
for z, d in ((64.6, (1, 0, 0)), (111.4, (-1, 0, 0))):
    a = np.array([26.0 if d[0] > 0 else 74.0, 13.45, z])           # over the mainframes (13.3 m)
    for k in range(6):
        put("fort-pipe-sm-8m", _along(d, a + np.asarray(d, float) * 8 * (k + 1)))
for x in (38, 62):
    for z in (76, 100):
        put("fort-light-hanging", T(x, 14.0, z))

# the passage: a lamp on each side
put("fort-light-wall-yellow", basis((1, 0, 0), (-37.7, 6.9, 181.0)))
put("fort-light-wall-yellow", basis((-1, 0, 0), (-22.3, 6.9, 181.0)))

# ================================================================ the recipes
meta = dict(kind="fortress", zone="j3-fortress", game="jak3", pivot=[0.0, 0.0, 0.0])
R_ = {
    "custom_j3_fortress_exterior": dict(meta, desc="The Krimzon Guard's fortress of Haven as Jak 3 shows it, blue, at "
        "the game's size (383 x 429 m, 136 m high): its wall on the slums' side and its gate, the same wall round it, "
        "the upper wall and the stepped tower. Place custom_j3_fortress_interior at the same spot: the inside is "
        "behind the gate", pieces=ext, slabs=ext_slabs, solids=ext_solids,
        drawn_only=[["city-slum-fortress-wall-center-bot", *(LW @ gate_panel)[:3, 3].round(4).tolist()], "city-dirtywood-12",
                    "city-slumwall-01-8"],
        retexture={"city-dirtywood-12": ["jak3", "ctysluma"]}, level="ctysluma"),
    "custom_j3_fortress_interior": dict(meta, desc="The fortress's inside after Jak II's (fordump, forresc, prison): the "
        "gate's passage, the entrance hall, the ammunition dump, the prison's cells, the control room. Placed at the "
        "same spot as custom_j3_fortress_exterior, it is behind its gate", pieces=inn, boxes=inn_boxes,
        level="fordumpa", light=LIGHT),
}

if __name__ == "__main__":
    with open(recipes_path("fortress"), "w", encoding="utf-8") as f:
        json.dump(R_, f)
    for k, v in R_.items():
        print(f"{k:32s} {len(v['pieces'])} pieces, {len(v.get('boxes', []))} boxes, {len(v.get('slabs', []))} slabs")
