"""Haven's industrial zone (ctyinda, ctyindb, Jak 3): 40 prefabs of the level's facade stacks.

    python recipes_ind.py -> .cache/level-prefabs/recipes-ind.json

The zone's buildings are stacks: a ground-floor module (facade-BOT-<w>w-25h), the upper module the
level puts on it (facade-TOP), and everything the game hangs on both (pipes, buttresses, lit slots,
ladders). A stack is taken whole from the level (stack()), then:
- facades: one stack, front only;
- blocks: four stacks turned out around a footprint, their ends meeting, the street's plating as
  their flat roof (the level has no roof pieces: its roofs are never seen from the street);
- slabs: two stacks back to back; rows and corners: two or more stacks side by side;
- walls of the level's 32 x 16 m panels, back to back; street pieces and catwalk sections lifted
  where the level made them."""
from engine import *
from tfrag import tie_tris

# ---------------------------------------------------------------- the level as it builds itself
# Haven's industrial zone (ctyinda, ctyindb) as the level builds it: stacks (a ground-floor module,
# the upper module the level puts on it, every detail the game hangs on both), joints, and helpers to
# turn whole stacks around a footprint. Game axes, Y up, meters; indices into K.copies.
K = cached("ind", lambda: Kit([("jak3", "ctyinda"), ("jak3", "ctyindb")]))

MOD = re.compile(r"facade-(BOT|TOP)-\d+w-25h-0\d(-BLASTED)?$|joint-(BOT|TOP)-0\d$")
BOT = re.compile(r"facade-BOT-\d+w-25h-0\d(-BLASTED)?$")
# what no facade carries: the streets, catwalks, gap fillers, the fallen palace's wreck
SKIP = re.compile(r"ground-|seamcover|catwalk|wall-32w|fallen-palace|huge-cable|metalbeam-small|wire-bent")


def _assign():
    mods = [i for i, (p, m, l) in enumerate(K.copies) if MOD.search(p)]
    inv = {i: np.linalg.inv(K.copies[i][1]) for i in mods}
    bag = {i: [] for i in mods}
    for lv in {l for _, _, l in K.copies}:
        ms = [i for i in mods if K.copies[i][2] == lv]
        det = [j for j, (p, m, l) in enumerate(K.copies) if l == lv and not MOD.search(p) and not SKIP.search(p) and not GROUND.search(p)]
        P = np.array([np.append(K.copies[j][1][:3, 3], 1.0) for j in det])
        best = np.full(len(det), -1); bd = np.full(len(det), 1e9)
        for i in ms:
            p, m, _ = K.copies[i]
            lo, hi = K.bounds[p]
            sc = scale_of(m)
            mg = 1.5 / sc
            q = (inv[i] @ P.T).T[:, :3]
            ok = np.all((q >= lo - mg) & (q <= hi + mg), axis=1)
            d = np.linalg.norm((q - (lo + hi) / 2) * sc, axis=1)
            take = ok & (d < bd)
            best[take] = i; bd[take] = d[take]
        for j, b in zip(det, best):
            if b >= 0:
                bag[b].append(j)
    return bag


BAG = cached("ind-bag", _assign)


def _parapets():
    """each module's main top (local y): the highest row of vertices spanning most of its width (a
    narrow tower above it, a ladder housing, does not count)"""
    out = {}
    for game, level in K.levels:
        j, binc = P.read_glb(os.path.join(LIB, game, level, "decor", f"{level}-background.glb"))
        for n, _ in P.world_nodes(j):
            p = P.piece_name(n.get("name", ""))
            if p in out or not MOD.search(p):
                continue
            pts = []
            for prim in j["meshes"][n["mesh"]]["primitives"]:
                a = j["accessors"][prim["attributes"]["POSITION"]]
                bv = j["bufferViews"][a["bufferView"]]
                st = bv.get("byteStride", 12)
                off = bv.get("byteOffset", 0) + a.get("byteOffset", 0)
                raw = np.frombuffer(binc, dtype=np.uint8, count=st * (a["count"] - 1) + 12, offset=off)
                pts.append(np.lib.stride_tricks.as_strided(raw[:12].view("<f4"), shape=(a["count"], 3), strides=(st, 4)).copy())
            pts = np.vstack(pts)
            w = pts[:, 2].max() - pts[:, 2].min()
            ys = np.unique(np.round(pts[:, 1], 1))[::-1]
            out[p] = float(next((y for y in ys if np.ptp(pts[np.abs(pts[:, 1] - y) < 1.0, 2]) >= 0.6 * w), ys[0]))
    return out


PARAPET = cached("ind-parapet", _parapets)


def roof_y(i):
    """the height of stack i's main top above its base"""
    t = top_of(i)
    k = t if t is not None else i
    p, m, _ = K.copies[k]
    return float((m @ np.array([0, PARAPET[p], 0, 1.0]))[1] - K.copies[i][1][1, 3])


def thin(p):
    lo, hi = K.bounds[p]
    return 0 if (hi[0] - lo[0]) < (hi[2] - lo[2]) else 2


def front(i):
    """the horizontal direction module i shows its details to (its front)"""
    # every module shows its local +x (the tall bays too: their raised floor and leaning top are on
    # +x, their -x a plain rear wall). Measured on the meshes and the details' votes
    p, m, _ = K.copies[i]
    ax = np.array([1.0, 0, 0])
    f = m[:3, :3] @ ax
    f[1] = 0
    return f / np.linalg.norm(f)


def top_of(i):
    pb, mb, lv = K.copies[i]
    best = None
    for j, (pt, mt, l) in enumerate(K.copies):
        if l == lv and "facade-TOP-" in pt:
            d = mt[:3, 3] - mb[:3, 3]
            h = np.hypot(d[0], d[2])
            if h < 12 and 0 < d[1] < 50 and (best is None or h < best[0]):
                best = (h, j)
    return best[1] if best else None


def stack(i, drop=None, front_only=False):
    """BOT copy i, the TOP on it, their details: [indices], the BOT first; front_only: without the
    details on its back face (a bay's plain wall, hidden inside a block)"""
    t = top_of(i)
    mods = [i] + ([t] if t is not None else [])
    out = list(mods)
    a, f, d = anchor(i), front(i), depth(i)
    for k in mods:
        out += [j for j in BAG[k] if not (drop and re.search(drop, K.copies[j][0]))
                # the bays carry no windows: lit windows near their top are a neighbour's, floating
                and not ("-40w-" in K.copies[i][0] and "litwindow" in K.copies[j][0])
                and not (front_only and np.dot(K.copies[j][1][:3, 3] - a, f) < -(d - 1.5))]
    return out


def bots(rx, level=None):
    return [i for i, (p, m, l) in enumerate(K.copies) if BOT.search(p) and re.search(rx, p) and (level is None or l == level)]


def width(i):
    p, m, _ = K.copies[i]
    wi = 2 - thin(p)
    lo, hi = K.bounds[p]
    return (hi[wi] - lo[wi]) * scale_of(m)[wi]


def depth(i):
    p, m, _ = K.copies[i]
    fi = thin(p)
    lo, hi = K.bounds[p]
    return (hi[fi] - lo[fi]) * scale_of(m)[fi]


def anchor(i):
    """the middle of BOT copy i's front face, at its base (world)"""
    p, m, _ = K.copies[i]
    fi, wi = thin(p), 2 - thin(p)
    lo, hi = K.bounds[p]
    f = front(i)
    inv = np.linalg.inv(m)
    loc_f = (inv[:3, :3] @ f)[fi]
    q = np.zeros(3)
    q[wi] = (lo[wi] + hi[wi]) / 2
    q[fi] = hi[fi] if loc_f > 0 else lo[fi]
    q[1] = lo[1]
    return (m @ np.append(q, 1.0))[:3]


def moved(idx, M):
    return [(K.copies[j][0], M @ K.copies[j][1]) for j in idx]


def put(idx, i, X, F, along=0.0):
    """the pieces idx (a stack of BOT i) turned so i's front faces F, its anchor at X (+ along its width)"""
    F = np.asarray(F, float); F = F / np.linalg.norm(F)
    dy = hyaw(F) - hyaw(front(i))
    a = anchor(i)
    W = np.cross([0, 1.0, 0], F)
    return moved(idx, T(*(np.asarray(X, float) + W * along)) @ R(dy) @ T(*-a))


def box(pieces):
    return K.box(pieces)


def to_ground(pieces, at=(0.0, 0.0)):
    """centred on (x, z) = at, the lowest point at y 0"""
    lo, hi = K.box(pieces)
    c = (lo + hi) / 2
    M = T(at[0] - c[0], -lo[1], at[1] - c[2])
    return [(p, M @ m) for p, m in pieces]


# ---------------------------------------------------------------- the prefabs

R_ = {}


def idx_of(p):
    return [i for i, (q, m, l) in enumerate(K.copies) if q == p]


# ---------------------------------------------------------------- facades: one stack, front only
def facade(i, drop=None):
    s = stack(i, drop)
    return to_ground(put(s, i, (0, 0, 0), (0, 0, 1)))


FAC = {
    "ctyind-facade-red": (4, "A facade of the industrial zone, 72 m: red ground floor, dark plated upper floor, buttresses and pipes. Front only"),
    "ctyind-facade-drum": (6094, "An industrial facade, 72 m, with a huge drum-shaped duct on its upper floor. Front only"),
    "ctyind-facade-pipes": (6096, "An industrial facade, 72 m, its upper floor ribbed with pipes. Front only"),
    "ctyind-facade-ochre": (6359, "A tall industrial facade, 74 m: ochre upper floor with a ladder tower and lit slots, big doors below. Front only"),
    "ctyind-facade-lit": (6043, "An industrial facade, 58 m: a long band of lit windows, pipes, red lights. Front only"),
    "ctyind-facade-bay": (5715, "A tall bay of the industrial zone, 36 m wide and 44 m high: a recess full of pipes over a raised floor. Front only"),
    "ctyind-facade-red-ruined": (6529, "A red industrial facade blasted open, panels torn off. Front only"),
    "ctyind-facade-pipes-ruined": (6553, "An industrial facade with pipes, blasted, broken pipes hanging. Front only"),
    "ctyind-facade-bay-ruined": (6525, "A tall industrial bay blasted open. Front only"),
}
for name, (i, desc) in FAC.items():
    R_[name] = dict(kind="wall", desc=desc, pieces=facade(i))


# ---------------------------------------------------------------- buildings: four stacks around a footprint
JOINT = (6050, None)  # a joint pair: joint-BOT-01 and the joint-TOP-01 above it
JB = 6050
JT = [j for j, (p, m, l) in enumerate(K.copies) if p == "city-ind-joint-TOP-01" and l == K.copies[JB][2]
      and np.hypot(*(m[[0, 2], 3] - K.copies[JB][1][[0, 2], 3])) < 2][0]


def block(F, Rt, B, L, e=1.0, roof=True, joints=True, drop=None):
    """stacks F (front, +z), Rt (+x), B (-z), L (-x) turned out around a footprint, their ends meeting"""
    wf = max(width(F), width(B)); ws = max(width(Rt), width(L))
    hz, hx = ws / 2 + e, wf / 2 + e
    out = []
    for i, X, Fd in ((F, (0, 0, hz), (0, 0, 1)), (Rt, (hx, 0, 0), (1, 0, 0)), (B, (0, 0, -hz), (0, 0, -1)), (L, (-hx, 0, 0), (-1, 0, 0))):
        out += put(stack(i, drop, front_only=True), i, X, Fd)
    if roof:
        y = min(roof_y(i) for i in (F, Rt, B, L)) - 1.5
        out.append(("city-ind-ground-64x64", T(0, y, 0) @ S((2 * hx - 4) / 64.0, 1.0, (2 * hz - 4) / 64.0)))
    return to_ground(out)


BLK = {
    "ctyind-block-red": ((4, 1, 2, 0), "A closed block of the industrial zone, 74 x 74 m: four red facades, a flat plated roof"),
    "ctyind-block-pipes": ((6096, 14229, 14231, 6097), "A closed industrial block, four facades ribbed with pipes, 74 x 74 m"),
    "ctyind-block-long-red": ((4, 5714, 2, 5720), "A long industrial block, 74 x 38 m: red facades on its long sides, tall bays at its ends"),
    "ctyind-block-long-pipes": ((6096, 12790, 14231, 5713), "A long industrial block, 74 x 38 m: pipe-ribbed facades, tall bays at its ends"),
    "ctyind-tower": ((5714, 5720, 12790, 5713), "A square industrial tower, 38 x 38 m and 45 m high: a tall bay on each side"),
    "ctyind-block-red-pipes": ((4, 6096, 2, 14229), "A closed industrial block, 74 x 74 m: red facades front and back, pipe facades on the sides"),
    "ctyind-block-drum": ((6094, 12794, 6096, 5714), "A long industrial block with the drum-shaped duct on its front, tall bays at its ends"),
    "ctyind-block-ruined": ((6529, 6525, 2, 14437), "A ruined industrial block: a blasted red facade, blasted bays at its ends"),
}
BLK.update({
    "ctyind-block-square-mixed": ((4, 6094, 2, 14229), "A closed industrial block, 74 x 74 m: red facades front and back, the drum facade on one side, a pipe facade on the other"),
    "ctyind-block-ochre": ((6359, 5714, 6096, 5720), "A long industrial block: the tall ochre facade with its ladder tower in front, pipe facade behind, bays at its ends"),
    "ctyind-block-lit": ((6044, 12790, 6097, 5713), "An industrial block: a facade of lit windows in front, a pipe facade behind, bays at its ends"),
})
for name, ((f, r, b, l), desc) in BLK.items():
    R_[name] = dict(kind="building", desc=desc, pieces=block(f, r, b, l))


# ---------------------------------------------------------------- slabs: two stacks back to back (closed, roofed)
def slab(i, j, roof=True):
    out = put(stack(i, front_only=True), i, (0, 0, depth(i) - 0.5), (0, 0, 1)) + put(stack(j, front_only=True), j, (0, 0, -(depth(j) - 0.5)), (0, 0, -1))
    if roof:
        w = min(width(i), width(j)) - 4
        dd = 2 * min(depth(i), depth(j)) - 3
        out.append(("city-ind-ground-64x64", T(0, min(roof_y(i), roof_y(j)) - 1.5, 0) @ S(w / 64.0, 1.0, dd / 64.0)))
    return to_ground(out)


SLAB = {
    "ctyind-slab-red": ((4, 1), "A thin industrial block: two red facades back to back, 72 m long, closed and roofed"),
    "ctyind-slab-pipes": ((6096, 14229), "A thin industrial block: two pipe-ribbed facades back to back, 72 m long"),
    "ctyind-slab-ochre": ((6359, 13692), "A thin tall industrial block: two ochre facades with their ladder towers back to back"),
    "ctyind-slab-red-pipes": ((2, 14231), "A thin industrial block: a red facade and a pipe facade back to back"),
}
for name, ((i, j), desc) in SLAB.items():
    R_[name] = dict(kind="building", desc=desc, pieces=slab(i, j))


# ---------------------------------------------------------------- fronts: two stacks in a row, or turning a corner
def row(i, j):
    return to_ground(put(stack(i), i, (-width(i) / 2, 0, 0), (0, 0, 1)) + put(stack(j), j, (width(j) / 2, 0, 0), (0, 0, 1)))


def corner(i, j, e=1.0):
    hz, hx = width(j) / 2 + e, width(i) / 2 + e
    return to_ground(put(stack(i), i, (0, 0, hz), (0, 0, 1)) + put(stack(j), j, (hx, 0, 0), (1, 0, 0)))


R_["ctyind-facade-row-red-pipes"] = dict(kind="wall", desc="A street front of the industrial zone, 145 m: a red facade and a pipe facade side by side. Front only", pieces=row(4, 6096))
R_["ctyind-facade-row-bays"] = dict(kind="wall", desc="Two tall industrial bays side by side, 70 m. Front only", pieces=row(5715, 5728))
def row_n(ids):
    x, out = -sum(width(i) for i in ids) / 2, []
    for i in ids:
        out += put(stack(i), i, (x + width(i) / 2, 0, 0), (0, 0, 1))
        x += width(i)
    return to_ground(out)


R_["ctyind-facade-row-bays-3"] = dict(kind="wall", desc="Three tall industrial bays in a row, 105 m, as the zone lines its streets with them. Front only", pieces=row_n([5722, 5726, 5719]))
R_["ctyind-front-corner-bays"] = dict(kind="wall", desc="A street corner of two tall industrial bays meeting at a right angle. Front only, open behind", pieces=corner(5718, 5724))
R_["ctyind-front-corner-red"] = dict(kind="wall", desc="A street corner of the industrial zone: two red facades meeting at a right angle. Front only, open behind", pieces=corner(2, 4))
R_["ctyind-front-corner-pipes-bay"] = dict(kind="wall", desc="A street corner: a pipe facade turning onto a tall bay. Front only, open behind", pieces=corner(6096, 5715))


# ---------------------------------------------------------------- walls of the level's 32 x 16 m panels, back to back
PANEL = "city-ind-facade-wall-32w-16h-01"


def panels(nx, ny):
    out = []
    for ix in range(nx):
        for iy in range(ny):
            at = T((ix - (nx - 1) / 2) * 31.9, 8 + iy * 15.9, 0)
            out += [(PANEL, at @ T(0, 0, 0.03)), (PANEL, at @ T(0, 0, -0.03) @ R(180))]
    return out


R_["ctyind-wall-panels"] = dict(kind="wall", desc="A plated wall of the industrial zone, 32 x 16 m, plated on both faces", pieces=panels(1, 1))
R_["ctyind-wall-panels-long"] = dict(kind="wall", desc="A long plated industrial wall, 64 x 16 m", pieces=panels(2, 1))
R_["ctyind-wall-panels-high"] = dict(kind="wall", desc="A high plated industrial wall, 32 x 32 m", pieces=panels(1, 2))
R_["ctyind-wall-panels-huge"] = dict(kind="wall", desc="A huge plated industrial wall, 64 x 48 m, as the zone closes its far ends", pieces=panels(2, 3))


# ---------------------------------------------------------------- street pieces lifted where the level made them
def lifted(lv, c, r, keep, height=60.0, below=20.0):
    return to_ground(lift(K, c, r, keep=keep, height=height, below=below, level=lv))


DEC = {
    "ctyind-twin-stacks": (("ctyinda", (1074.5, 8.1, 1165.2), 13, r"bigpipe|smallpipe"), "Two huge exhaust stacks of the industrial zone with their pipes, 27 m high"),
    "ctyind-twin-stacks-b": (("ctyinda", (956.7, 8.1, 1160.3), 13, r"bigpipe|smallpipe"), "Two other exhaust stacks with their pipes"),
}
DEC.update({
    "ctyind-wall-lamp": (("ctyindb", (1080.0, 38.5, 617.0), 9, r"lamp|beam-metal-lowres-capped"), "A lamp of the industrial zone on its arm, to hang on a wall"),
})
for name, ((lv, c, r, keep), desc) in DEC.items():
    R_[name] = dict(kind="decor", desc=desc, pieces=lifted(lv, c, r, keep, *((8.0, 6.0) if "lamp" in name else ())))

# ---------------------------------------------------------------- catwalks: sections of the level's network, its pillars under them
def lift_box(lv, lo, hi, keep):
    lo, hi = np.array(lo, float), np.array(hi, float)
    return to_ground([(p, m) for p, m, l in K.copies if l == lv and re.search(keep, p)
                      and np.all(m[:3, 3] >= lo) and np.all(m[:3, 3] <= hi)])


CAT = {
    "ctyind-catwalk-straight": (((930, 4, 945), (955, 27, 1025)), "A straight catwalk of the industrial zone, 80 m, its deck 16 m up on two red pillars"),
    "ctyind-catwalk-ramp-corner": (((1005, 4, 1070), (1092, 27, 1152)), "A catwalk turning two corners on its pillars, a ramp climbing to it from the street"),
    "ctyind-catwalk-junction": (((930, 4, 858), (1000, 27, 925)), "A catwalk junction: a corner on its pillar, a ramp coming up from the street"),
}
for name, ((lo, hi), desc) in CAT.items():
    R_[name] = dict(kind="decor", desc=desc, pieces=lift_box("ctyinda", lo, hi, r"catwalk"))


# ---------------------------------------------------------------- fifth round: low halls, larger and L-shaped blocks, yards
def bot_only(i, front_only=True):
    """BOT copy i without the upper floor the level puts on it (as its lone low halls, 14228 and
    14279, stand): the details it carries up to its own top"""
    p, m, _ = K.copies[i]
    top = (m @ np.array([0, K.bounds[p][1][1], 0, 1.0]))[1] + 1.0
    a, f, d = anchor(i), front(i), depth(i)
    return [i] + [j for j in BAG[i] if K.corners(*K.copies[j][:2])[:, 1].max() <= top
                  and not (front_only and np.dot(K.copies[j][1][:3, 3] - a, f) < -(d - 1.5))]


def bot_roof(i):
    p, m, _ = K.copies[i]
    return float((m @ np.array([0, PARAPET[p], 0, 1.0]))[1] - m[1, 3])


DIRS = {"f": (0, 1), "r": (1, 0), "b": (0, -1), "l": (-1, 0)}


def cells(plan, low=False, roof=True, w=None, ground=True):
    """a building over square cells of side w: plan {(cx, cz): {side: BOT copy}} with a stack (or a
    BOT alone when low) on each side that has no neighbour cell, facing out. w is a little under the
    stacks' width, so that their ends overlap where two sides meet (outer and inner corners closed)"""
    ids = [i for c in plan.values() for i in c.values()]
    w = w or min(width(i) for i in ids) - 0.6
    out = []
    for (cx, cz), sides in plan.items():
        for s, i in sides.items():
            dx, dz = DIRS[s]
            X = (cx * w + dx * w / 2, 0, cz * w + dz * w / 2)
            out += put(bot_only(i) if low else stack(i, front_only=True), i, X, (dx, 0, dz))
    if roof:
        y = min(bot_roof(i) if low else roof_y(i) for i in ids) - 1.5
        for cx, cz in plan:
            out.append(("city-ind-ground-64x64", T(cx * w, y, cz * w) @ S((w - 3) / 64.0, 1.0, (w - 3) / 64.0)))
    return to_ground(out) if ground else out


def yard(sides):
    """stacks facing in around a yard of side w, open on its +z side: front only, open behind"""
    w = min(width(i) for i in sides.values()) - 0.6
    out = []
    for s, i in sides.items():
        dx, dz = DIRS[s]
        out += put(stack(i), i, (dx * w / 2, 0, dz * w / 2), (-dx, 0, -dz))
    return to_ground(out)


NEW = {
    "ctyind-hall-low": ("building", "A low hall of the industrial zone, 74 x 74 m and 17 m high: four red ground floors without the floor above, a flat plated roof",
                        cells({(0, 0): {"f": 4, "r": 1, "b": 2, "l": 0}}, low=True)),
    "ctyind-hall-low-long": ("building", "A long low industrial hall, 145 x 74 m and 17 m high: red and piped ground floors with their big doors, a flat plated roof",
                             cells({(0, 0): {"f": 4, "b": 6096, "l": 0}, (1, 0): {"f": 14231, "b": 2, "r": 14229}}, low=True)),
    "ctyind-hall-low-60": ("building", "A low square industrial hall, 56 x 56 m and 18 m high: the narrower ground floors with their lit bands, a flat plated roof",
                           cells({(0, 0): {"f": 6039, "r": 6040, "b": 14274, "l": 14278}}, low=True)),
    "ctyind-hall-low-ruined": ("building", "A blasted low industrial hall, 74 x 74 m: three ground floors torn open by the war, one whole",
                               cells({(0, 0): {"f": 6529, "r": 6553, "b": 14551, "l": 4}}, low=True)),
    "ctyind-block-double": ("building", "A long industrial block, 145 x 74 m and 44 m high: two red facades on each long side, pipe facades at its ends, a flat plated roof",
                            cells({(0, 0): {"f": 4, "b": 1, "l": 6096}, (1, 0): {"f": 2, "b": 14134, "r": 14229}})),
    "ctyind-block-l": ("building", "An L-shaped industrial block, 145 x 145 m and 44 m high: eight red and piped facades around an inner corner, a flat plated roof",
                       cells({(0, 0): {"f": 4, "b": 1, "l": 0}, (1, 0): {"b": 2, "r": 6096}, (1, 1): {"f": 14134, "l": 14229, "r": 14231}})),
    "ctyind-front-yard": ("wall", "A loading yard of the industrial zone: three facades facing in around a 71 m court, open on one side. Front only, open behind",
                          yard({"b": 4, "l": 6096, "r": 14229})),
    "ctyind-front-inner-corner": ("wall", "An inner corner of the industrial zone: two red facades meeting at a right angle, facing in. Front only, open behind",
                                  yard({"b": 4, "l": 2})),
    "ctyind-hall-low-l": ("building", "An L-shaped low industrial hall, 143 x 143 m and 17 m high: six ground floors without the floor above around an inner corner, a flat plated roof",
                          cells({(0, 0): {"f": 4, "b": 1, "l": 0}, (1, 0): {"b": 2, "r": 6096}, (1, 1): {"f": 14134, "l": 14229, "r": 14231}}, low=True)),
}
for name, (kind, desc, pieces) in NEW.items():
    R_[name] = dict(kind=kind, desc=desc, pieces=pieces)
# a block with a low hall against one side: the block's stack on that side shows its upper floor above the hall's roof
R_["ctyind-block-stepped"] = dict(kind="building", desc="A stepped industrial block, 145 x 74 m: a 44 m block of red and piped facades with a 17 m low hall against one side, flat plated roofs",
                                  pieces=to_ground(cells({(0, 0): {"f": 4, "r": 6096, "b": 2, "l": 0}}, w=71.3, ground=False)
                                                   + cells({(1, 0): {"f": 14231, "b": 1, "r": 14229}}, low=True, w=71.3, ground=False)))

if __name__ == "__main__":
    save_set(R_, K, recipes_path("ind"))
    tri = {**tie_tris("jak3", "ctyinda"), **tie_tris("jak3", "ctyindb")}
    for k, v in R_.items():
        lo, hi = K.box(v["pieces"])
        print(f"{k:30s} {v['kind']:9s} {len(v['pieces']):4d} pieces size {(hi - lo).round(1)} tris {sum(tri[p] for p, _ in v['pieces'])}")
    print(len(R_), "prefabs")
