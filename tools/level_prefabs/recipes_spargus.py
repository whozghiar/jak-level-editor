"""Spargus, the desert city of Jak 3 (wascitya, wascityb): 41 prefabs of the city's own pieces, arranged
as the city arranges them.

    python recipes_spargus.py -> .cache/level-prefabs/recipes-spargus.json

Spargus' houses are whole shells (one mesh a floor or a house), dressed by the game with plank skirts,
spikes, doors, windows, beams and roofs. Closed buildings come from the city's own closed groups
(two 16h-32w shells back to back, three 16h-24w shells in a triangle, four wall16h around a square,
the round tower's drums) with their upper floors swapped, added or removed; the tall shells of the
ring (open behind) are closed by putting two back to back."""
from engine import *

# ---------------------------------------------------------------- Spargus' structural pieces (modules) with what the game hangs on each, cached
MOD = r"wascitya-facade-(?!.*-side$)|wascity-wall-8h-24w|wascity-wall-outer-01|wascity-wall-outer-joint"
SKIP = MOD + r"|grass-orange|ground-dirt|rocks-small|road-rocks|ground-rocks|ocean-shore|palm-|stain-satellite"


def _read():
    K = Kit([("jak3", "wascitya"), ("jak3", "wascityb")])
    D = {}
    for lv in ("wascitya", "wascityb"):
        for p, insts in K.dressings(MOD, skip=SKIP, margin=1.5, level=lv).items():
            D.setdefault(p, []).extend((m, det, lv) for m, det in insts)
    return K, D


K, D = cached("spargus", _read)

# every module copy: (piece, matrix, details, level)
UNITS = [(p, m, det, lv) for p, insts in D.items() for m, det, lv in insts]


def short(p):
    return p.replace("wascitya-facade-", "").replace("wascity-", "")


def near(center, r=30.0, dy=(-5, 80), rx=".", level=None):
    c = np.asarray(center, float)
    return [u for u in UNITS if re.search(rx, u[0]) and (level is None or u[3] == level)
            and np.hypot(*(u[1][[0, 2], 3] - c[[0, 2]])) <= r and dy[0] <= u[1][1, 3] - c[1] <= dy[1]]


def unit_at(u, M, drop=None, top=None):
    """module copy u (its details) moved so that the module's matrix becomes M; top: drop the details
    that reach more than `top` m above the module's top (what leans against a floor above)"""
    p, m0, det, _ = u
    out = [(p, M)]
    lim = None if top is None else K.bounds[p][1][1] + top / scale_of(m0)[1]
    for q, rel in det:
        if drop and re.search(drop, q):
            continue
        if lim is not None and K.corners(q, rel)[:, 1].max() > lim:
            continue
        out.append((q, M @ rel))
    return out


def as_is(units, origin, drop=None, tops=()):
    """units where the level has them, moved so that `origin` (a point) is at 0; tops: indices trimmed"""
    T0 = T(*(-np.asarray(origin, float)))
    out = []
    for i, u in enumerate(units):
        out += unit_at(u, T0 @ u[1], drop, 1.5 if i in tops else None)
    return out


def ground(pieces):
    """the pieces moved so that their lowest module point is at y 0 and centered in x z"""
    lo, hi = K.box(pieces)
    c = (lo + hi) / 2
    mods = [(p, m) for p, m in pieces if re.search(MOD, p)]
    y0 = K.box(mods)[0][1] if mods else lo[1]
    return [(p, T(-c[0], -y0, -c[2]) @ m) for p, m in pieces]


# ---------------------------------------------------------------- details hanging in the air
STRUCT = MOD + r"|airlock-frame|wasteland-spacer"
_SAMPLES = {}
_GLB = {}


def samples(piece):
    """points spread over piece's triangles (its own axes)"""
    if piece in _SAMPLES:
        return _SAMPLES[piece]
    game, level = K.game_of[piece]
    if level not in _GLB:
        _GLB[level] = P.read_glb(os.path.join(LIB, game, level, "decor", f"{level}-background.glb"))
    j, b = _GLB[level]
    pts = []
    for n in j["nodes"]:
        if "mesh" in n and P.piece_name(n.get("name", "")) == piece:
            for prim in j["meshes"][n["mesh"]]["primitives"]:
                v = np.asarray(P.accessor(j, b, prim["attributes"]["POSITION"]), float).reshape(-1, 3)
                idx = np.asarray(P.accessor(j, b, prim["indices"]), int).reshape(-1, 3)
                a, bb, c = v[idx[:, 0]], v[idx[:, 1]], v[idx[:, 2]]
                for u in np.linspace(0, 1, 9):
                    for w in np.linspace(0, 1 - u, max(2, int(9 * (1 - u)))):
                        pts.append(a + u * (bb - a) + w * (c - a))
            break
    _SAMPLES[piece] = np.vstack(pts)
    return _SAMPLES[piece]


def attached(pieces, dist=1.5):
    """the pieces without the details that touch none of the structure (farther than dist m from its
    surfaces): what came from a neighbour in the level"""
    mods = [(p, m) for p, m in pieces if re.search(STRUCT, p)]
    if not mods:
        return pieces
    pts = np.vstack([(m @ np.c_[samples(p), np.ones(len(samples(p)))].T).T[:, :3] for p, m in mods])
    keep = []
    for i, (p, m) in enumerate(pieces):
        if re.search(STRUCT, p):
            keep.append(i)
            continue
        lo, hi = K.box([(p, m)])
        if np.linalg.norm(np.maximum(0, np.maximum(lo - pts, pts - hi)), axis=1).min() <= dist:
            keep.append(i)
    # what stands on a kept detail (a chimney on a roof slab) stays too
    boxes = {i: K.box([pieces[i]]) for i in range(len(pieces))}
    for _ in range(2):
        kb = [boxes[i] for i in keep]
        for i in range(len(pieces)):
            if i not in keep and re.search(r"chimney|roof-panel|pole|rung|cactus|satellite", pieces[i][0]) and any(np.all(boxes[i][0] <= b[1] + 0.3) and np.all(boxes[i][1] >= b[0] - 0.3) for b in kb):
                keep.append(i)
    return [pieces[i] for i in sorted(keep)]


# ---------------------------------------------------------------- the prefabs

R_ = {}


def U(c, rx, r=32, dy=(-5, 90), level=None):
    """the module copies of rx in the cluster around c, lowest first"""
    return sorted(near(c, r, dy, rx, level), key=lambda u: u[1][1, 3])


def add(name, kind, desc, pieces):
    R_[name] = dict(kind=kind, desc=desc, pieces=ground(attached(pieces)))


def moved(units, A, drop=None, tops=()):
    """units moved by matrix A (their details along)"""
    out = []
    for i, u in enumerate(units):
        out += unit_at(u, A @ u[1], drop, 1.5 if i in tops else None)
    return out


def top_of(u):
    return float(K.corners(u[0], u[1])[:, 1].max())


def o(us):
    return us[0][1][:3, 3]


def onto(u, x, y_bottom, z, yaw=None):
    """the move putting module u's origin at (x, z), its lowest point at y_bottom, turned to yaw"""
    lo = K.bounds[u[0]][0][1] * scale_of(u[1])[1]
    M = turned(u[1], (x, y_bottom - lo, z), 0 if yaw is None else yaw - yaw_of(u[1]))
    return M @ np.linalg.inv(u[1])


# ================================================================ block houses: two 16h-32w shells back to back
BLK = {"a": (2288, 4, -146), "b": (2348, 9, -198), "c": (2424, 26, -135), "d": (1600, 57, -205)}
PAIR, MID, CAP = r"facade-16h-32w-01$", r"facade-mid-16h-32w-01$", r"facade-cap-8h-16w-01$"
DOME, MIN8 = r"facade-cap-round-8h-16w-02$", r"facade-minaret-16h-8w-01$"


def pair(k):
    return U(BLK[k], PAIR, 6)


def mid(k):
    return U(BLK[k], MID, 12)


def cap(k):
    return U(BLK[k], CAP, 14, (20, 45))


A_, B_, C_, D_ = pair("a"), pair("b"), pair("c"), pair("d")

add("spargus-block-house", "building",
    "A one-floor house of Spargus: two shells back to back, its plank skirt, spikes and doors all around",
    as_is(A_, o(A_), tops=(0, 1)))
add("spargus-block-house-b", "building", "Another one-floor block house of Spargus, other doors and spikes",
    as_is(D_, o(D_), tops=(0, 1)))
add("spargus-block-house-two-floors", "building",
    "A two-floor house of Spargus: the block and its upper floor, a terrace around it",
    as_is(B_ + mid("b"), o(B_), tops=(2,)))
add("spargus-block-house-two-floors-b", "building", "Another two-floor block house of Spargus, the upper floor in the middle",
    as_is(C_ + mid("c"), o(C_), tops=(2,)))
# the cap room straight on the block (the upper floor taken away): lowered by the upper floor's height
dmid = top_of(mid("c")[0]) - top_of(C_[0])
add("spargus-block-house-with-a-cap", "building",
    "A block house of Spargus with a small upper room at one end, on its roof terrace",
    as_is(C_, o(C_), tops=(0, 1)) + moved(cap("c"), T(0, -dmid, 0) @ T(*(-o(C_))), tops=(0,)))
# a dome (the round cap the city puts on its tall houses) on the upper floor instead of the cap room
dome = U((2288, 46, -33), DOME, 4, (-3, 3))
cp = cap("a")[0][1][:3, 3] - o(A_)
add("spargus-block-house-with-a-dome", "building", "A two-floor block house of Spargus crowned with a dome at one end",
    as_is(A_ + mid("a"), o(A_), tops=(2,)) +
    moved(dome, onto(dome[0], cp[0], top_of(mid("a")[0]) - o(A_)[1] - 1.5, cp[2], yaw_of(cap("a")[0][1])), drop=r"window-shade|roof-square", tops=(0,)))
add("spargus-block-house-three-floors", "building",
    "A three-floor block house of Spargus: block, upper floor and cap room, ladders and spikes",
    as_is(D_ + mid("d") + cap("d"), o(D_), tops=(3,)))

# ================================================================ triangle houses: three 16h-24w shells at 120 degrees
TRI = {"a": (2237, 2, -179), "b": (2450, 26, -136), "c": (1597, 58, -179)}
BASE, WALL, STEPS2 = r"facade-16h-24w-01$", r"facade-wall16h-16w-01$", r"facade-16h-steps-updown$"


def tri(k):
    c = TRI[k]
    base = U(c, BASE, 16, (-3, 3)) + U(c, STEPS2, 24, (-3, 3))
    return base, U(c, WALL, 16, (15, 25)), np.mean([u[1][:3, 3] for u in base[:3]], 0)


def roof_tri(k):
    c = TRI[k]
    return [(p, m) for p, m in K.of("roof-tri") if np.hypot(*(m[[0, 2], 3] - np.array([c[0], c[2]]))) < 16]


# one floor: the upper floor taken away, its roof lowered onto the base shells
for name, k, desc in [("spargus-triangle-house-low", "b", "A low triangular house of Spargus: three shells around, their stairs, a three-sided roof"),
                      ("spargus-triangle-house-low-b", "a", "Another low triangular house of Spargus, other doors and spikes")]:
    base, walls, c = tri(k)
    h = top_of(walls[0]) - top_of(base[0])
    add(name, "building", desc, as_is(base, c, tops=range(len(base))) + [(p, T(*(-c)) @ T(0, -h, 0) @ m) for p, m in roof_tri(k)])
# three floors: the upper floor stacked twice (as the city stacks its wall16h, 12 m apart), the roof on top
H_WALL = 12.0
base, walls, c = tri("c")
add("spargus-triangle-house-tall", "building", "A tall triangular house of Spargus: three shells around, two upper floors set back, a three-sided roof",
    as_is(base, c) + as_is(walls, c) + moved(walls, T(0, H_WALL, 0) @ T(*(-c)), tops=range(3)) +
    [(p, T(*(-c)) @ T(0, H_WALL, 0) @ m) for p, m in roof_tri("c")])

# ================================================================ square houses: four wall16h around, a cap for a roof
SQ = (1597, 65, -345)
sq_walls = U(SQ, WALL, 14, (-3, 3))
sq_cap = U(SQ, CAP, 4, (5, 20))
sq_c = np.mean([u[1][:3, 3] for u in sq_walls], 0)
add("spargus-square-house-two-floors", "building",
    "A square house of Spargus two floors high: four walls around, four more above, a low cap room for a roof",
    as_is(sq_walls, sq_c, drop=r"roof-|wood") + moved(sq_walls, T(0, H_WALL, 0) @ T(*(-sq_c)), tops=range(4)) +
    moved(sq_cap, T(0, H_WALL, 0) @ T(*(-sq_c))))
add("spargus-square-house-with-a-dome", "building",
    "A square house of Spargus: four walls around, a dome for a roof",
    as_is(sq_walls, sq_c, drop=r"roof-|wood") + moved(dome, onto(dome[0], 0, max(top_of(u) for u in sq_walls) - sq_c[1] - 1.5, 0), drop=r"window-shade|roof-square", tops=(0,)))
add("spargus-square-tower-with-a-dome", "building",
    "A square tower of Spargus: two floors of four walls, a dome on top",
    as_is(sq_walls, sq_c, drop=r"roof-|wood") + moved(sq_walls, T(0, H_WALL, 0) @ T(*(-sq_c)), drop=r"roof-|wood", tops=range(4)) +
    moved(dome, onto(dome[0], 0, max(top_of(u) for u in sq_walls) - sq_c[1] + H_WALL - 1.5, 0), drop=r"window-shade|roof-square", tops=(0,)))

# ================================================================ tall houses of the ring: two shells back to back


def shell(rx, at):
    return near(at, 3, (-3, 3), "facade-" + rx)[0]


def steps_of(u, r=24):
    """the stairs the city sets against shell u (same street level, beside or in front of it)"""
    inv = np.linalg.inv(u[1])
    hi = K.bounds[u[0]][1]
    return [v for v in near(u[1][:3, 3], r, (-2, 2), r"facade-16h-steps-up") if (inv @ v[1])[2, 3] < hi[2] - 2]


def uppers(u, mg=2.0):
    """the cap rooms, domes and minarets the city sets on shell u"""
    inv = np.linalg.inv(u[1])
    lo, hi = K.bounds[u[0]]
    out = []
    for v in UNITS:
        q = (inv @ v[1])[:3, 3]
        if v[3] == u[3] and re.search(r"cap-|minaret", v[0]) and 12 < v[1][1, 3] - u[1][1, 3] < 60                 and lo[0] - mg < q[0] < hi[0] + mg and lo[2] - mg < q[2] < hi[2] + mg:
            out.append(v)
    return out


def back_to_back(ua, ub, steps=(True, True), gap=0.6):
    """shell ua facing +z, shell ub facing -z behind it (a shell's front is its local -z), each with
    the stairs and the rooms the city sets on it"""
    out = []
    for u, face, st in ((ua, 0.0, steps[0]), (ub, 180.0, steps[1])):
        lo, hi = K.bounds[u[0]]
        M = turned(u[1], (0, 0, 0), face - (yaw_of(u[1]) + 180))
        p = (M @ np.array([(lo[0] + hi[0]) / 2, 0, hi[2], 1.0]))[:3]      # the middle of its back
        M = T(-p[0], -M[1, 3], -p[2] + (-gap / 2 if face == 0 else gap / 2)) @ M
        out += moved([u] + uppers(u) + (steps_of(u) if st else []), M @ np.linalg.inv(u[1]))
    return out


TALLS = {
    "spargus-tall-house": ("24h-24w-01$", (2389, 16, 19), "24h-24w-01$", (2412, 16, -260),
                           "A tall house of Spargus closed all around: two of the ring's shells back to back, flat roofs, doors on both faces"),
    "spargus-tall-house-b": ("24h-24w-02$", (2287, 19, 14), "24h-24w-01$", (2532, 34, -138),
                             "A tall house of Spargus: a stepped shell and a flat one back to back, stairs up to the terrace"),
    "spargus-tall-house-c": ("24h-24w-02$", (2345, 9, -18), "24h-24w-02$", (1597, 26, -361),
                             "A tall house of Spargus: two stepped shells back to back"),
    "spargus-tall-house-with-domes": ("24h-24w-03$", (2523, 30, -178), "24h-24w-03$", (2225, 28, 99),
                                      "A tall rounded house of Spargus with its domes, two shells back to back"),
    "spargus-narrow-house": ("24h-16w-02$", (2363, 12, 8), "24h-16w-02$", (2231, 10, -255),
                             "A narrow tall house of Spargus with a red roof edge, two shells back to back, stairs on its side"),
    "spargus-narrow-house-b": ("24h-12w-01$", (2325, 9, -39), "24h-12w-01$", (2380, 8, -270),
                               "A narrow tall house of Spargus, two thin shells back to back, stairs up its side"),
    "spargus-narrow-house-c": ("24h-16w-02$", (2538, 30, -108), "24h-16w-02$", (1598, 34, -289),
                               "Another narrow tall house of Spargus, red roof edges, two shells back to back"),
    "spargus-tall-house-with-a-cap": ("24h-24w-02$", (2448, 21, 21), "24h-24w-01$", (2189, 20, -19),
                                      "A tall house of Spargus with a cap room and two thin minarets on its roofs, two shells back to back"),
}
for name, (ra, ca, rb, cb, desc) in TALLS.items():
    add(name, "building", desc, back_to_back(shell(ra, ca), shell(rb, cb)))

# ================================================================ round towers: the drums of the city's round towers
RT = {"a": (2288, 11, -214), "b": (2442, 21, -94), "c": (1692, 38, -291)}
DRUM, TOWER, TOP = r"facade-round-16h-8w-01$", r"facade-cap-round-32h-16w-01$", r"facade-cap-round-8h-16w-01$"


def rt(k, rx):
    return U(RT[k], rx, 4, (-3, 80))


drum, top = rt("b", DRUM), rt("a", TOP)
add("spargus-round-house", "building", "A round house of Spargus: the tower's drum with its plank skirt, the round top right on it",
    as_is(drum, o(drum), tops=(0,)) + moved(top, onto(top[0], 0, top_of(drum[0]) - o(drum)[1] - 1.0, 0)))
tw = rt("c", DRUM) + rt("c", TOWER)
add("spargus-round-tower-with-a-dome", "building", "A round tower of Spargus, its drum and tall body crowned with a dome",
    as_is(tw, o(tw), tops=(1,)) + moved(dome, onto(dome[0], 0, top_of(tw[1]) - o(tw)[1] - 1.5, 0), drop=r"window-shade|roof-square", tops=(0,)))
mn = U((2332, 35, -206), MIN8, 4, (-3, 3))
tw2 = rt("b", DRUM) + rt("b", TOWER)
add("spargus-round-tower-with-a-minaret", "building", "A round tower of Spargus with a minaret on its top",
    as_is(tw2, o(tw2), tops=(1,)) + moved(mn, onto(mn[0], 0, top_of(tw2[1]) - o(tw2)[1] - 1.5, 0), drop=r"beam|window-shade", tops=(0,)))

# ================================================================ walls: wall16h back to back


def wall_b2b(ua, ub, x=0.0, gap=0.3):
    """two of the city's walls back to back, both faces dressed (a wall16h's front is its local +z)"""
    out = []
    for u, face in ((ua, 0.0), (ub, 180.0)):
        lo, hi = K.bounds[u[0]]
        M = turned(u[1], (0, 0, 0), face - yaw_of(u[1]))
        p = (M @ np.array([(lo[0] + hi[0]) / 2, lo[1], lo[2], 1.0]))[:3]
        M = T(x - p[0], -p[1], -p[2] + (gap if face == 0 else -gap)) @ M
        out += unit_at(u, M, top=1.5)
    return out


def w16(at):
    return near(at, 3, (-3, 3), WALL)[0]


add("spargus-wall", "wall", "A plaster wall of Spargus, 21 m, dressed on both faces (two of the city's walls back to back)",
    wall_b2b(w16((2272, 32, -274)), w16((2185, 35, -47))))
add("spargus-wall-long", "wall", "A long plaster wall of Spargus, 40 m, dressed on both faces",
    wall_b2b(w16((2272, 32, -274)), w16((2278, 32, -292)), -9.5) + wall_b2b(w16((2185, 35, -66)), w16((2185, 35, -47)), 9.5))

# ================================================================ the rampart: its plates, joints and lattice towers (front only)
OUT, JOINT = r"wall-outer-01$", r"wall-outer-joint-01$"
js = [u for u in UNITS if re.search(JOINT, u[0])]


def wall_at(x, z):
    return [u for u in UNITS if re.search(OUT, u[0]) and np.linalg.norm(u[1][[0, 2], 3] - np.array([x, z])) < 3]


def rampart(w_units):
    """the walls and the joints between and beside them, turned so that their front faces +z"""
    J = [j for j in js if min(np.linalg.norm(j[1][[0, 2], 3] - w[1][[0, 2], 3]) for w in w_units) < 26]
    c = np.mean([w[1][:3, 3] for w in w_units], 0)
    return moved(w_units + J, R(-yaw_of(w_units[0][1])) @ T(*(-c)))


w1, w2, w3 = wall_at(2558, -196), wall_at(2553, -235), wall_at(2545, -275)
add("spargus-rampart-front", "wall", "A stretch of Spargus' rampart: a plated wall and its two lattice joints, 45 m. Front only: its back against a cliff or the level's edge",
    rampart(w1))
add("spargus-rampart-front-long", "wall", "Three stretches of Spargus' rampart and their joints, 130 m. Front only",
    rampart(w1 + w2 + w3))
w4 = wall_at(2520, -302)
J4 = [j for j in js if np.linalg.norm(j[1][[0, 2], 3] - np.array([2536, -291])) < 3]
c4 = np.mean([u[1][:3, 3] for u in w3 + w4], 0)
f4 = np.sum([[math.sin(math.radians(yaw_of(u[1]))), math.cos(math.radians(yaw_of(u[1])))] for u in w3 + w4], 0)
add("spargus-rampart-corner-front", "wall", "A bend of Spargus' rampart: two plated walls turning 45 degrees around a lattice joint, 85 m. Front only (the inside of the bend)",
    moved(w3 + w4 + J4, R(-math.degrees(math.atan2(f4[0], f4[1]))) @ T(*(-c4))))
jt = [u for u in js if np.linalg.norm(u[1][[0, 2], 3] - np.array([2554, -215])) < 3]
add("spargus-rampart-tower", "wall", "A lattice joint of Spargus' rampart standing alone, 43 m high, its plates and spikes",
    as_is(jt, o(jt)))

# ================================================================ street fronts: the ring's tall shells side by side, as the city sets them (front only)


def row(spec):
    us = [shell(rx, c) for rx, c in spec]
    seen = {id(u) for u in us}
    for u in list(us):
        for v in steps_of(u):
            if id(v) not in seen:
                seen.add(id(v)); us.append(v)
    c = np.mean([u[1][:3, 3] for u in us[:len(spec)]], 0)
    f = np.sum([[math.sin(math.radians(yaw_of(u[1]) + 180)), math.cos(math.radians(yaw_of(u[1]) + 180))] for u in us[:len(spec)]], 0)
    return moved(us, R(-math.degrees(math.atan2(f[0], f[1]))) @ T(*(-c)))


ROWS = {
    "spargus-street-front": ([("24h-16w-02$", (2517, 31, -250)), ("24h-24w-02$", (2522, 31, -218)), ("24h-24w-03$", (2523, 30, -178))],
                             "A street of Spargus' ring: three tall houses side by side, their stairs and doors, 110 m. Front only: their backs against a cliff or the rampart"),
    "spargus-street-front-b": ([("24h-12w-01$", (2518, 25, -50)), ("24h-24w-01$", (2531, 31, -74)), ("24h-16w-02$", (2538, 30, -108))],
                               "Another street of Spargus' ring, three tall houses side by side. Front only"),
    "spargus-street-front-c": ([("24h-16w-02$", (1572, 81, -81)), ("24h-24w-02$", (1603, 87, -77)), ("24h-24w-03$", (1643, 87, -78))],
                               "A climbing street of Spargus' upper town, three tall houses stepping up. Front only"),
    "spargus-street-front-d": ([("24h-12w-01$", (1574, 33, -296)), ("24h-16w-02$", (1598, 34, -289)), ("24h-24w-01$", (1631, 30, -294))],
                               "A street of Spargus by the shore, three tall houses side by side. Front only"),
}
for name, (spec, desc) in ROWS.items():
    add(name, "wall", desc, row(spec))

# ================================================================ low walls: the thick plaster walls that edge Spargus' terraces (front only)
lw = [u for u in UNITS if re.search(r"wall-8h-24w", u[0]) and np.linalg.norm(u[1][[0, 2], 3] - np.array([2290, -319])) < 3]
lc = lw[0][1][:3, 3]
add("spargus-low-wall-front", "wall", "A thick low wall of Spargus' terraces, its plank skirt, spikes and beams, 37 m. Front only (the street side)",
    moved(lw, R(-(yaw_of(lw[0][1]) + 90)) @ T(*(-lc)), drop=r"-side$"))

# ================================================================ terrace house fronts: a long low shell, its double stairs, an upper floor set back (front only)
for name, c, desc in [("spargus-terrace-house-front", (2276, 11, -283), "A terrace house of Spargus: a long low front, its double stairs up to the terrace, an upper floor set back. Front only")]:
    us = near(c, 28, (-4, 45), r"facade-(16h-24w-01|16h-steps-updown|wall16h-16w-01)$")
    sh = [u for u in us if re.search(BASE, u[0])][0]
    add(name, "wall", desc, moved(us, R(-yaw_of(sh[1])) @ T(*(-sh[1][:3, 3])), tops=range(len(us))))

# ================================================================ decor
# the arena's two torch pillars, as they flank its stairs (without their chains)
add("spargus-torch-pillars", "decor", "The two brass torch pillars that flank the arena's stairs, 17 m high, 25 m apart",
    lift(K, (2326, 9, -276), 16, keep=r"stadium-torch-support", height=10, below=3))
lad = K.of("pole-wood-ladder", "wascityb")[0][1][:3, 3]
add("spargus-ladder", "decor", "A ladder of wooden poles and rungs, as Spargus leans them against its upper floors",
    lift(K, lad, 3, keep=r"pole-wood-ladder|ladder-rung", height=20, below=8))

# ================================================================ the city gate and its courtyard (wasdoors)
K3 = cached("spargus-doors", lambda: Kit([("jak3", "wasdoors")]))
for p, b in K3.bounds.items():
    K.bounds.setdefault(p, b)
    K.game_of.setdefault(p, ("jak3", "wasdoors"))
cw = [(p, m) for p, m in K3.of("wall-8h") if m[0, 3] > 2300]
cc = np.mean([m[:3, 3] for p, m in cw], 0)
court = [(p, m) for p, m in lift(K3, cc, 40, drop=GROUND.pattern + r"|grass|wall-outer|outer-joint|airlock|wasteland", height=20, below=4)]
add("spargus-courtyard-wall-front", "wall", "The curved wall of the gate's courtyard: three low walls of plaster, their plank skirts and spikes, 75 m. Front only (its inside)",
    [(p, R(90) @ m) for p, m in court])

# ================================================================ added: the city gate (wasdoors), the arena (wasstada), Damas' palace (waspala), ruins
def kit_of(name, level):
    """another level of Spargus, its pieces known to K (the export reads their game and level)"""
    k = cached(name, lambda: Kit([("jak3", level)]))
    for p, b in k.bounds.items():
        K.bounds.setdefault(p, b)
        K.game_of.setdefault(p, ("jak3", level))
    return k


KS, KP = kit_of("spargus-stad", "wasstada"), kit_of("spargus-pala", "waspala")


def boxed(kit, x0, x1, z0, z1, y0, y1, keep=None, drop=r"^$"):
    return [(p, m) for p, m, lv in kit.copies if x0 < m[0, 3] < x1 and z0 < m[2, 3] < z1 and y0 < m[1, 3] < y1
            and (keep is None or re.search(keep, p)) and not re.search(drop, p)]


# the city gate: the airlock's frame between its two spacers, their plates, spikes and torches; its city side to +z
GATE_DROP = GROUND.pattern + r"|grass|wall-outer-01|outer-joint|wall-8h|stain"
gate = boxed(K3, 2205, 2322, 214, 245, 25, 100, drop=GATE_DROP)
# the level has one half of the frame (the doors, an actor, hang in the other): its copy turned round closes the arch
gate += [(p, T(2265, 0, 229) @ R(180) @ T(-2265, 0, -229) @ m) for p, m in gate if p == "wascity-airlock-frame-01"]
add("spargus-city-gate", "wall", "Spargus' gate: the great airlock frame between its two spacer towers, armor plates, spikes and torches, 105 m wide, 48 m high",
    [(p, R(180) @ T(-2264, 0, -230) @ m) for p, m in gate])
ring = [(p, m) for p, m in K3.of(r"wall-outer-01$|outer-joint-01$")
        if min(np.hypot(m[0, 3] - x, m[2, 3] - z) for x, z in ((2328, 219.5), (2200, 220.6), (2344.4, 203.8), (2184.6, 208.0))) < 2]
ring_det = [(p, m) for p, m, lv in K3.copies if re.search(r"outer-panel|armor-plate|spike|beam-metal", p)
            and any(np.hypot(m[0, 3] - q[0, 3], m[2, 3] - q[2, 3]) < 18 and m[1, 3] > 40 for _, q in ring) and not (2205 < m[0, 3] < 2322 and m[2, 3] > 214)]
add("spargus-city-gate-rampart", "wall", "Spargus' gate in its rampart: the airlock between its spacers, a stretch of the plated wall and a lattice joint each side, 170 m. Front only",
    [(p, R(180) @ T(-2264, 0, -230) @ m) for p, m in gate + ring + ring_det])

# the arena: the royal box over the pit, a section of its stands, the colonnade under them, rocks of the pit
box_ = lift(KS, (2326, 44, -395), 22, drop=r"rock-|cave-dirt|^wstd-wall|table|flag", height=42, below=8)
add("spargus-arena-royal-box-front", "wall", "Damas' box over the arena: its round balcony on posts, spears and pennants, braziers, metal gate and plated backdrop, 45 m high. Front only",
    [(p, R(180) @ m) for p, m in box_])
stands = boxed(KS, 2435, 2485, -512, -478, 25, 95, keep=r"stands|torch-big|spike", drop=r"flag|stands-floor")
add("spargus-arena-stands-front", "wall", "A straight section of the arena's stands: rows of seats stepping up, stairs, rails and a brazier, 60 m high. Front only (the pit side)",
    [(p, R(90) @ T(-2460, 0, -495) @ m) for p, m in stands])
add("spargus-arena-colonnade", "wall", "The colonnade under the arena's stands: an arch of short columns, dressed on both faces, 22 m",
    lift(KS, (2325, 13, -380), 16, keep=r"entrance-lower", height=20, below=5))
add("spargus-arena-rocks", "decor", "Rocks of the arena's pit, as it scatters them: a large one and smaller ones around, 36 m",
    lift(KS, (2205, 8, -487), 20, keep=r"rock-islands", height=20, below=5))

# ruins of houses: a broken shell, its fallen bits, rebar and beams sticking out
RUIN_DROP = r"grass-orange|ground-small|ground-med|ground-large|road-rocks|ground-rocks-0"
for name, c, desc in [("spargus-ruined-house", (2428, 11, -27), "A ruined house of Spargus: broken plaster walls, exposed rebar and beams, rubble at its foot, 16 m high"),
                      ("spargus-ruined-house-b", (2394, 5, -24), "Another ruined house of Spargus, its walls broken lower, rubble and rebar"),
                      ("spargus-ruined-house-c", (2488, 19, -196), "A ruined house of Spargus by the rampart, broken walls and fallen beams")]:
    add(name, "decor", desc, lift(K, c, 10, drop=RUIN_DROP, height=20, below=3, level="wascitya"))

# Damas' palace: potted palms as the throne room sets them
add("spargus-palace-palm-pots", "decor", "Three potted palms of Damas' palace, as they stand together in the throne room",
    lift(KP, (2065.3, 242.1, -428.9), 5, drop=r"groundrocks|wall|cliff|ocean|step|fire|chain", height=10, below=2))
add("spargus-palace-palm-pots-b", "decor", "Three potted palms of Damas' palace by its windows, a tall one between two short ones",
    lift(KP, (1972.9, 243.9, -517.9), 5, drop=r"groundrocks|wall|cliff|ocean|step|fire|chain|buttress", height=10, below=2))


def extras(kit, box, moved):
    """compositions of the set's own houses, added once the first ones were seen in the editor"""
    return {
        "spargus-hamlet": {"kind": "building", "desc": "Three Spargus houses around a yard: a block house, a triangle house, a domed square house",
                           "pieces": moved("spargus-block-house", T(0, 0, 0)) + moved("spargus-triangle-house-low", T(52, 0, 6) @ R(25))
                           + moved("spargus-square-house-with-a-dome", T(24, 0, -48) @ R(10))},
        "spargus-domed-corner": {"kind": "building", "desc": "A domed round tower beside a tall house with its domes",
                                 "pieces": moved("spargus-round-tower-with-a-dome", T(0, 0, 0)) + moved("spargus-tall-house-with-domes", T(44, 0, 4))},
    }


if __name__ == "__main__":
    save_set(R_, K, recipes_path("spargus"))
    for k, v in R_.items():
        lo, hi = K.box(v["pieces"])
        print(f"{k:40s} {v['kind']:9s} {len(v['pieces']):4d} pieces size {(hi - lo).round(1)}")
    print(len(R_) + len(compose_saved(recipes_path("spargus"), extras)), "prefabs")
