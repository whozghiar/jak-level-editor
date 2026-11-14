"""Haven's industrial zone in Jak II (ctyinda, ctyindb): prefabs of the level's facade stacks.

    python recipes_j2ind.py -> .cache/level-prefabs/recipes-j2ind.json

Jak II's zone is built as Jak 3's (recipes_ind.py, whose method this follows): a ground-floor module
(facade-BOT-<w>w-25h), the upper module the level puts on it (facade-TOP), and everything the game
hangs on both (pipes, buttresses, lit slots, ladders, red lights). A stack is taken whole from the
level (stack()), then:
- blocks: four stacks turned out around a footprint, their ends meeting, the street's plating as
  their flat roof (the level has no roof pieces: its roofs are never seen from the street);
- slabs: two stacks back to back; fronts and corners: stacks side by side, front only;
- walls of the level's 32 x 16 m panels, back to back; street pieces, vents, catwalk sections and
  pipe stacks lifted where the level made them."""
import sys
from engine import *
from tfrag import tie_tris

K = cached("j2ind", lambda: Kit([("jak2", "ctyinda"), ("jak2", "ctyindb")]))

MOD = re.compile(r"facade-(BOT|TOP)-\d+w-25h-0\d$|joint-(BOT|TOP)-0\d$")
BOT = re.compile(r"facade-BOT-\d+w-25h-0\d$")
# what no facade carries: the streets, catwalks, gap fillers, the street's vents
SKIP = re.compile(r"ground-|seamcover|catwalk|wall-32w|huge-cable|metalbeam-small|wire-bent")


def _assign():
    """each detail given to the module whose box (1.5 m around) holds it, the nearest"""
    mods = [i for i, (p, m, l) in enumerate(K.copies) if MOD.search(p)]
    inv = {i: np.linalg.inv(K.copies[i][1]) for i in mods}
    bag = {i: [] for i in mods}
    for lv in {l for _, _, l in K.copies}:
        ms = [i for i in mods if K.copies[i][2] == lv]
        det = [j for j, (p, m, l) in enumerate(K.copies) if l == lv and not MOD.search(p) and not SKIP.search(p) and not GROUND.search(p)]
        Pt = np.array([np.append(K.copies[j][1][:3, 3], 1.0) for j in det])
        best = np.full(len(det), -1); bd = np.full(len(det), 1e9)
        for i in ms:
            p, m, _ = K.copies[i]
            lo, hi = K.bounds[p]
            sc = scale_of(m)
            mg = 1.5 / sc
            q = (inv[i] @ Pt.T).T[:, :3]
            ok = np.all((q >= lo - mg) & (q <= hi + mg), axis=1)
            d = np.linalg.norm((q - (lo + hi) / 2) * sc, axis=1)
            take = ok & (d < bd)
            best[take] = i; bd[take] = d[take]
        for j, b in zip(det, best):
            if b >= 0:
                bag[b].append(j)
    return bag


BAG = cached("j2ind-bag", _assign)


def _verts():
    """each module's mesh vertices (local)"""
    out = {}
    for game, level in K.levels:
        j, binc = P.read_glb(os.path.join(LIB, game, level, "decor", f"{level}-background.glb"))
        for n, _ in P.world_nodes(j):
            p = P.piece_name(n.get("name", ""))
            if p not in out and MOD.search(p):
                out[p] = np.vstack([P.accessor(j, binc, prim["attributes"]["POSITION"]) for prim in j["meshes"][n["mesh"]]["primitives"]])
    return out


VERTS = cached("j2ind-verts", _verts)


def _parapet(pts):
    """a module's main top (local y): the highest row of vertices spanning most of its width"""
    w = pts[:, 2].max() - pts[:, 2].min()
    ys = np.unique(np.round(pts[:, 1], 1))[::-1]
    return float(next((y for y in ys if np.ptp(pts[np.abs(pts[:, 1] - y) < 1.0, 2]) >= 0.6 * w), ys[0]))


PARAPET = {p: _parapet(v) for p, v in VERTS.items()}


def thin(p):
    lo, hi = K.bounds[p]
    return 0 if (hi[0] - lo[0]) < (hi[2] - lo[2]) else 2


def front(i):
    """the horizontal direction module i shows its details to: its local +x (as in Jak 3)"""
    p, m, _ = K.copies[i]
    f = m[:3, :3] @ np.array([1.0, 0, 0])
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


def roof_y(i):
    """the height of stack i's main top above its base"""
    t = top_of(i)
    k = t if t is not None else i
    p, m, _ = K.copies[k]
    return float((m @ np.array([0, PARAPET[p], 0, 1.0]))[1] - K.copies[i][1][1, 3])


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
    loc_f = (np.linalg.inv(m)[:3, :3] @ f)[fi]
    q = np.zeros(3)
    q[wi] = (lo[wi] + hi[wi]) / 2
    q[fi] = hi[fi] if loc_f > 0 else lo[fi]
    q[1] = lo[1]
    return (m @ np.append(q, 1.0))[:3]


ARM = re.compile(r"beam-metal-lowres-capped|stickout-sign")


def stack(i, drop=None, front_only=False, top=True):
    """BOT copy i, the TOP on it (top), their details: [indices], the BOT first; front_only: without the
    details on its back face (hidden inside a block)"""
    t = top_of(i) if top else None
    mods = [i] + ([t] if t is not None else [])
    out = list(mods)
    a, f, d = anchor(i), front(i), depth(i)
    W, hw = np.cross([0, 1.0, 0], f), width(i) / 2
    for k in mods:
        out += [j for j in BAG[k] if not (drop and re.search(drop, K.copies[j][0]))
                # the tall bays carry no windows: lit windows near their top are a neighbour's
                and not ("-40w-" in K.copies[i][0] and "litwindow" in K.copies[j][0])
                and not (front_only and np.dot(K.copies[j][1][:3, 3] - a, f) < -(d - 1.5))
                # past the module's ends: a neighbour's (rings of its pipe, bulges of the joint between them)
                and abs(np.dot(K.corners(*K.copies[j][:2]).mean(0) - a, W)) <= hw + 0.3
                # a sign's arms without their sign (it hangs from a neighbour)
                and not (ARM.search(K.copies[j][0]) and np.ptp(K.corners(*K.copies[j][:2])[:, 1]) < 3)]
    return out


def moved(idx, M):
    return [(K.copies[j][0], M @ K.copies[j][1]) for j in idx]


def put(idx, i, X, F, along=0.0):
    """the pieces idx (a stack of BOT i) turned so i's front faces F, its anchor at X (+ along its width)"""
    F = np.asarray(F, float); F = F / np.linalg.norm(F)
    dy = hyaw(F) - hyaw(front(i))
    a = anchor(i)
    W = np.cross([0, 1.0, 0], F)
    return moved(idx, T(*(np.asarray(X, float) + W * along)) @ R(dy) @ T(*-a))


def to_ground(pieces, at=(0.0, 0.0)):
    """centred on (x, z) = at, the lowest point at y 0"""
    lo, hi = K.box(pieces)
    c = (lo + hi) / 2
    M = T(at[0] - c[0], -lo[1], at[1] - c[2])
    return [(p, M @ m) for p, m in pieces]


R_ = {}

# the stacks used, by the look of their upper floor (BOT copy indices, picked where the level has them)
RED = [0, 1, 3, 4, 6, 7, 8, 9]                      # BOT-80w-01 + TOP-80w-01: red ground floor, dark plates above
OCHRE = [33, 36, 34, 37, 38, 39, 20064, 20065]      # BOT-80w-03 + TOP-80w-03: ochre upper floor, ladder tower
DRUM = [8448, 8449, 8450, 8451, 8458]               # BOT-80w-02 + TOP-80w-02: the drum-shaped duct overhanging
PIPES = [8453, 8455, 8456, 20680, 20683, 20684]     # BOT-80w-02 + TOP-80w-04: upper floor ribbed with pipes
LIT = [8626, 8627, 8628, 8629, 20786, 20788]        # BOT-60w-01 + TOP-60w-04: band of lit windows
BAY = [8328, 8327, 8334, 18877, 8333, 8330, 18874, 18885, 8342, 8337]   # BOT-40w-01: tall bays, a recess of pipes
LIGHT_BAY = [8327, 8334, 18877, 8341, 18891, 18892]  # bays with their exhaust stacks and fewer small pipes (5,300 triangles)


# ---------------------------------------------------------------- facades: one stack, front only
def facade(i, drop=None):
    return to_ground(put(stack(i, drop), i, (0, 0, 0), (0, 0, 1)))


FAC = {
    "facade-red": (RED[0], "A facade of Jak II's industrial zone, 72 m: red ground floor, dark plated upper floor, buttresses and pipes. Front only"),
    "facade-drum": (DRUM[0], "An industrial facade, 72 m, a huge drum-shaped duct overhanging the street from its upper floor. Front only"),
    "facade-pipes": (PIPES[0], "An industrial facade, 72 m, its upper floor ribbed with pipes. Front only"),
    "facade-ochre": (OCHRE[0], "A tall industrial facade, 74 m: ochre upper floor with a ladder tower and lit slots, big doors below. Front only"),
    "facade-lit": (LIT[0], "An industrial facade, 58 m: a long band of lit windows, pipes and red lights, an overhanging upper floor. Front only"),
    "facade-bay": (BAY[0], "A tall bay of the industrial zone, 36 m wide and 43 m high: a recess full of pipes over a raised floor. Front only"),
}
for name, (i, desc) in FAC.items():
    R_[name] = dict(kind="wall", desc=desc, pieces=facade(i))


# ---------------------------------------------------------------- buildings: four stacks around a footprint
def inset(i, y):
    """how far behind BOT i's front its stack's wall stands at height y above its base (the bays and
    the pipe floors lean back toward their tops)"""
    a, f = anchor(i), front(i)
    t = top_of(i)
    best = None
    for k in [i] + ([t] if t is not None else []):
        p, m, _ = K.copies[k]
        w = (m @ np.c_[VERTS[p], np.ones(len(VERTS[p]))].T).T[:, :3]
        h = w[:, 1] - a[1]
        sel = (h > y - 1.0) & (h < y + 2.5)
        if sel.any():
            o = float(((w[sel] - a) @ f).max())
            best = o if best is None else max(best, o)
    return max(0.0, -best) if best is not None else 0.0


def plate(y, zf, xr, zb, xl):
    """the street's plating as a flat roof at height y, its edges at z zf (front), x xr, z zb, x xl"""
    if zf - zb < 4 or xr - xl < 4:
        return []      # the tops close it themselves
    return [("city-ind-ground-64x64", T((xr + xl) / 2, y, (zf + zb) / 2) @ S((xr - xl) / 64.0, 1.0, (zf - zb) / 64.0))]


def block(F, Rt, B, L, e=1.0, roof=True, drop=None):
    """stacks F (front, +z), Rt (+x), B (-z), L (-x) turned out around a footprint, their ends meeting,
    the street's plating as a flat roof under their tops, inside the walls at that height"""
    wf = max(width(F), width(B)); ws = max(width(Rt), width(L))
    hz, hx = ws / 2 + e, wf / 2 + e
    out = []
    for i, X, Fd in ((F, (0, 0, hz), (0, 0, 1)), (Rt, (hx, 0, 0), (1, 0, 0)), (B, (0, 0, -hz), (0, 0, -1)), (L, (-hx, 0, 0), (-1, 0, 0))):
        out += put(stack(i, drop, front_only=True), i, X, Fd)
    if roof:
        y = min(roof_y(i) for i in (F, Rt, B, L)) - 1.5
        out += plate(y, hz - inset(F, y) - 2, hx - inset(Rt, y) - 2, -(hz - inset(B, y) - 2), -(hx - inset(L, y) - 2))
    return to_ground(out)


BLK = {
    "block-red": ((RED[0], RED[1], RED[2], RED[3]), "A closed block of Jak II's industrial zone, 74 x 74 m: four red facades, a flat plated roof"),
    "block-pipes": ((PIPES[0], PIPES[3], PIPES[4], PIPES[1]), "A closed industrial block, 74 x 74 m: four facades ribbed with pipes"),
    "block-long-red": ((RED[0], LIGHT_BAY[0], RED[2], LIGHT_BAY[1]), "A long industrial block, 74 x 38 m: red facades on its long sides, tall bays at its ends"),
    "block-long-pipes": ((PIPES[0], LIGHT_BAY[2], PIPES[3], LIGHT_BAY[3]), "A long industrial block, 74 x 38 m: pipe-ribbed facades, tall bays at its ends"),
    "block-long-drum": ((DRUM[0], 18884, RED[0], 18889), "A long industrial block, 74 x 34 m: the drum-shaped duct overhanging its front, red behind, tall bays at its ends"),
    "block-long-ochre": ((OCHRE[4], 18884, RED[0], 18889), "A long industrial block, 80 x 34 m: the ochre facade with its ladder tower in front, red behind, tall bays at its ends"),
    "block-red-pipes": ((RED[0], PIPES[0], RED[2], PIPES[3]), "A closed industrial block, 74 x 74 m: red facades front and back, pipe facades on the sides"),
    "block-drum": ((DRUM[0], RED[3], RED[1], RED[2]), "A closed industrial block, 74 x 74 m: the drum-shaped duct overhanging its front, red facades on its other sides"),
    "block-ochre": ((OCHRE[0], RED[1], OCHRE[4], RED[3]), "A closed industrial block, 80 x 74 m: ochre facades with ladder towers front and back, red facades on the sides"),
    "block-mixed": ((RED[0], PIPES[1], DRUM[1], PIPES[3]), "A closed industrial block, 74 x 74 m: red in front, the drum duct behind, pipe facades on the sides"),
}
for name, ((f, r, b, l), desc) in BLK.items():
    R_[name] = dict(kind="building", desc=desc, pieces=block(f, r, b, l))
# four bays weigh 21,000 triangles: without the rings of their small pipes
R_["tower"] = dict(kind="building", desc="A square industrial tower, 38 x 38 m and 43 m high: a tall bay with its exhaust stacks on each side",
                   pieces=block(*LIGHT_BAY[:4], drop=r"smallpipe-ring"))
R_["tower-b"] = dict(kind="building", desc="A square industrial tower, 38 x 38 m, other bays: pipes, lamps and red lights in their recesses",
                     pieces=block(BAY[4], BAY[5], BAY[6], BAY[7], drop=r"smallpipe-ring"))


# ---------------------------------------------------------------- slabs: two stacks back to back (closed, roofed)
def slab(i, j, roof=True):
    zi, zj = depth(i) - 0.5, depth(j) - 0.5
    out = put(stack(i, front_only=True), i, (0, 0, zi), (0, 0, 1)) + put(stack(j, front_only=True), j, (0, 0, -zj), (0, 0, -1))
    if roof:
        y = min(roof_y(i), roof_y(j)) - 1.5
        hw = min(width(i), width(j)) / 2 - 2
        out += plate(y, zi - inset(i, y) - 1.5, hw, -(zj - inset(j, y) - 1.5), -hw)
    return to_ground(out)


SLAB = {
    "slab-red": ((RED[0], RED[1]), "A thin industrial block: two red facades back to back, 72 m long, closed and roofed"),
    "slab-pipes": ((PIPES[0], PIPES[3]), "A thin industrial block: two pipe-ribbed facades back to back, 72 m long"),
    "slab-ochre": ((OCHRE[0], OCHRE[1]), "A thin tall industrial block: two ochre facades with their ladder towers back to back"),
    "slab-lit": ((8630, 20780), "A thin industrial block: two facades of lit windows back to back, 58 m long"),
    "slab-red-pipes": ((RED[2], PIPES[1]), "A thin industrial block: a red facade and a pipe facade back to back"),
    "slab-bays": ((BAY[0], BAY[2]), "A thin industrial tower: two tall bays back to back, 36 m wide, 43 m high"),
    "slab-drum": ((DRUM[0], DRUM[1]), "A thin industrial block: two facades with their drum-shaped ducts back to back, 72 m long"),
    "slab-ochre-red": ((OCHRE[5], RED[4]), "A thin industrial block: an ochre facade with its ladder tower and a red facade back to back"),
}
for name, ((i, j), desc) in SLAB.items():
    R_[name] = dict(kind="building", desc=desc, pieces=slab(i, j))


# ---------------------------------------------------------------- fronts: stacks in a row, or turning a corner
def row_n(ids):
    x, out = -sum(width(i) for i in ids) / 2, []
    for i in ids:
        out += put(stack(i), i, (x + width(i) / 2, 0, 0), (0, 0, 1))
        x += width(i)
    return to_ground(out)


def corner(i, j, e=1.0):
    hz, hx = width(j) / 2 + e, width(i) / 2 + e
    return to_ground(put(stack(i), i, (0, 0, hz), (0, 0, 1)) + put(stack(j), j, (hx, 0, 0), (1, 0, 0)))


R_["facade-row-red-pipes"] = dict(kind="wall", desc="A street front of the industrial zone, 145 m: a red facade and a pipe facade side by side. Front only", pieces=row_n([RED[0], PIPES[0]]))
R_["facade-row-bays"] = dict(kind="wall", desc="Three tall industrial bays in a row, 105 m, as the zone lines its streets with them. Front only", pieces=row_n([BAY[4], BAY[5], BAY[8]]))
R_["front-corner-bays"] = dict(kind="wall", desc="A street corner of two tall industrial bays meeting at a right angle. Front only, open behind", pieces=corner(BAY[0], BAY[6]))
R_["front-corner-red"] = dict(kind="wall", desc="A street corner of the industrial zone: two red facades meeting at a right angle. Front only, open behind", pieces=corner(RED[2], RED[0]))


# ---------------------------------------------------------------- walls of the level's 32 x 16 m panels, back to back
PANEL = "city-ind-facade-wall-32w-16h-01"


def panels(nx, ny):
    out = []
    for ix in range(nx):
        for iy in range(ny):
            a = T((ix - (nx - 1) / 2) * 31.9, 8 + iy * 15.9, 0)
            out += [(PANEL, a @ T(0, 0, 0.03)), (PANEL, a @ T(0, 0, -0.03) @ R(180))]
    return out


R_["wall-panels"] = dict(kind="wall", desc="A plated wall of the industrial zone, 32 x 16 m, plated on both faces", pieces=panels(1, 1))
R_["wall-panels-long"] = dict(kind="wall", desc="A long plated industrial wall, 64 x 16 m", pieces=panels(2, 1))
R_["wall-panels-high"] = dict(kind="wall", desc="A high plated industrial wall, 32 x 32 m", pieces=panels(1, 2))
R_["wall-panels-huge"] = dict(kind="wall", desc="A huge plated industrial wall, 64 x 48 m, as the zone closes its far ends", pieces=panels(2, 3))


# ---------------------------------------------------------------- street pieces lifted where the level made them
def lifted(lv, c, r, keep, height=60.0, below=20.0):
    return to_ground(lift(K, c, r, keep=keep, height=height, below=below, level=lv))


DEC = {
    "twin-stacks": (("ctyinda", (1074.5, 8.1, 1165.2), 13, r"bigpipe|smallpipe"), "Two huge exhaust stacks of the industrial zone with their pipes, 27 m high"),
    "twin-stacks-b": (("ctyinda", (781.3, 8.1, 1056.5), 13, r"bigpipe|smallpipe", 30.0), "Two other exhaust stacks with their pipes"),
    "bent-vent": (("ctyinda", (976.4, 8.0, 1022.9), 9, r"bent-vent"), "A bent exhaust vent rising from the street, 12 m, its grille and red light"),
    "bent-vents-pair": (("ctyinda", (732.8, 8.0, 1183.3), 9, r"bent-vent|smallpipe|decal"), "Two bent exhaust vents side by side, with their small pipes"),
}
for name, ((lv, c, r, keep, *h), desc) in DEC.items():
    R_[name] = dict(kind="decor", desc=desc, pieces=lifted(lv, c, r, keep, *h))


# ---------------------------------------------------------------- catwalks: sections of the level's network, its pillars under them
def lift_box(lv, lo, hi, keep):
    lo, hi = np.array(lo, float), np.array(hi, float)
    return to_ground([(p, m) for p, m, l in K.copies if l == lv and re.search(keep, p)
                      and np.all(m[:3, 3] >= lo) and np.all(m[:3, 3] <= hi)])


CAT = {
    "catwalk-straight": (((960, 4, 1058), (975, 27, 1150)), "A straight catwalk of the industrial zone, 80 m, its deck 16 m up on three red pillars, a corner at each end"),
    "catwalk-ramp-corner": (((1010, 4, 1072), (1088, 27, 1152)), "A catwalk turning two corners on its pillars, a ramp climbing to it from the street"),
    "catwalk-ramp-long": (((770, 4, 868), (782, 27, 1040)), "A long catwalk: a ramp climbing from the street, a straight run on its pillars, a corner at its end"),
    "catwalk-junction": (((930, 4, 890), (990, 27, 918)), "Two T junctions of the catwalk network on their pillars, 48 m"),
}
for name, ((lo, hi), desc) in CAT.items():
    R_[name] = dict(kind="decor", desc=desc, pieces=lift_box("ctyinda", lo, hi, r"catwalk"))


if __name__ == "__main__" and len(sys.argv) > 1 and sys.argv[1] == "study":
    for i, (p, m, l) in enumerate(K.copies):
        if BOT.search(p):
            t = top_of(i)
            print(i, l, p[14:], m[[0, 2], 3].round(1), "w %.1f d %.1f roof %.1f" % (width(i), depth(i), roof_y(i)),
                  "top", K.copies[t][0][14:] if t else None, "det", len(BAG[i]) + (len(BAG[t]) if t else 0))
elif __name__ == "__main__":
    save_set(R_, K, recipes_path("j2ind"))
    tri = {**tie_tris("jak2", "ctyinda"), **tie_tris("jak2", "ctyindb")}
    for k, v in R_.items():
        lo, hi = K.box(v["pieces"])
        print(f"{k:24s} {v['kind']:9s} {len(v['pieces']):4d} pieces size {(hi - lo).round(1)} tris {sum(tri[p] for p, _ in v['pieces'])}")
    print(len(R_), "prefabs")
