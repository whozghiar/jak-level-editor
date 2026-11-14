"""Haven City's slums in Jak II (ctysluma, ctyslumb, ctyslumc): prefabs of the levels' own pieces.

    python recipes_j2slum.py -> .cache/level-prefabs/recipes-j2slum.json

The slums' streets (ctysluma, ctyslumb) are stacks of the city-slum facade modules Jak 3 reused, each
dressed by the game (windows, doors, beams, awnings, stains); the top of a stack carries the slums'
crown of rusty metal plates. Houses are four dressed modules turned out around a footprint, floors
stacked with the offsets measured in the levels; the top floor is a copy the game left on top of its
stack, with its plates (Slum.column). Every module's front is its +z (Kit.measure_fronts is misled by
the deep 48 m modules). ctyslumc's houses stand on stilts over the water: they are lifted whole where
the level made them (island), their stilts cut at the water line (WATER). Walls are modules back to
back and the fortress wall lifted from ctysluma; decor is lifted where the levels made it, or small
assemblies of their beams and props."""
from engine import *

LEVELS = [("jak2", "ctysluma"), ("jak2", "ctyslumb"), ("jak2", "ctyslumc")]
MODS = r"^city-slum-facade-(bottom|mid|cap|side|top)-"
SKIP = r"facade-(bottom|mid|cap|side|top|divider)|roof-woopanel|woodspans|overwater|catwalk|fortress|ditch|cistern"


def _read():
    """the three levels; each street level's modules dressed by the game (a detail goes to the module
    nearest to it, in its own level)"""
    K = Kit(LEVELS)
    D = {}
    for _, lv in LEVELS[:2]:
        for k, v in K.dressings(MODS, skip=SKIP, margin=1.5, level=lv).items():
            D.setdefault(k, []).extend(v)
    return K, D


K, D = cached("j2slum", _read)
for _m in D:
    K._frames[_m] = (2, 1.0, 0)        # every module faces its +z (seen in the levels)
ST = K.stacking(MODS)
M = lambda t: "city-slum-facade-" + t
R_ = {"_level": "ctysluma"}


def add(name, kind, desc, pieces):
    R_[name] = dict(kind=kind, desc=desc, pieces=pieces)


# ---------------------------------------------------------------- dressed modules
def trimmed(margin=1.0):
    """each module's details without what reaches past its ends (a neighbour's), and whether the copy
    is the top of its stack in the level (no module above it): {module: [(matrix, details, top)]}"""
    mods = [(p, m) for p, m, lv in K.copies if re.search(MODS, p) and lv != "ctyslumc"]
    centers = np.array([m @ np.append((K.bounds[p][0] + K.bounds[p][1]) / 2, 1.0) for p, m in mods])[:, :3]
    out = {}
    for mod, insts in D.items():
        lo, hi = K.bounds[mod]
        out[mod] = []
        for mm, det in insts:
            keep = []
            for p, rel in det:
                c = K.corners(p, rel)
                if c[:, 0].min() < lo[0] - margin / scale_of(mm)[0] or c[:, 0].max() > hi[0] + margin / scale_of(mm)[0]:
                    continue
                keep.append((p, rel))
            cen = (mm @ np.append((lo + hi) / 2, 1.0))[:3]
            hw = (hi[0] - lo[0]) / 2 * scale_of(mm)[0]
            d = centers - cen
            above = (np.hypot(d[:, 0], d[:, 2]) < max(0.6 * hw, 5.0)) & (d[:, 1] > 4.0) & (d[:, 1] < 25.0)
            out[mod].append((mm, keep, not above.any()))
    return out


DT = trimmed()


class Slum(Composer):
    """Composer whose top floor is a copy the game left on top of its stack (its crown of plates)"""

    def pick_floor(self, t, sw, top):
        pool = [i for i in DT[t] if i[2] == top] or DT[t]
        wi = self.kit.frame(t)[2]
        if sw is not None:
            best = min(abs(scale_of(m)[wi] - sw) for m, _, _ in pool)
            pool = [i for i in pool if abs(scale_of(i[0])[wi] - sw) <= best + 0.04]
        return self.rng.choice(pool)

    def column(self, t, floors, pos, yaw, sw=None, top=None, drop=None, ups=None):
        pieces, tops, out_total = [], [], 0.0
        pos = np.array(pos, float)
        for f in range(floors):
            last = f + 1 == floors
            mm, det, is_top = self.pick_floor(t, sw, last)
            inst = (mm, det)
            if last and not is_top:
                inst = self.trim(t, inst)
            pieces += self.place(t, inst, pos, yaw, drop)
            tops.append((t, mm, pos.copy()))
            if not last:
                choices = self.ST.get(t) or []
                if ups and f < len(ups) and ups[f]:
                    choices = [c for c in choices if c[0] == ups[f]] or choices
                if top and f + 2 == floors:
                    choices = [c for c in choices if c[0] == top] or choices
                up, k, out, along, _ = choices[0]
                a = math.radians(yaw)
                pos = pos + np.array([math.sin(a) * out, k * scale_of(mm)[1], math.cos(a) * out])
                out_total += out
                t = up
        return pieces, tops, out_total


DROP = r"stickout-sign|joint-bigpipe|clothesline|wire-01"


def house(front, side, floors, seed, at=(0, 0, 0), sw=0.8, sides=None, ups=None):
    C = Slum(K, D, ST, seed=seed)
    return C.house(M(front), M(side), floors, sw, sw, at=at, sides=[M(s) if s else None for s in sides] if sides else None,
                   drop=DROP, ups=[M(u) for u in ups] if ups else None)


def slab(t, floors, seed, gap=-0.5, top=None):
    """two of module t back to back: a wall dressed on both faces"""
    C = Slum(K, D, ST, seed=seed)
    return C.back_to_back(M(t), floors, gap=gap, sw=0.8, top=M(top) if top else None, drop=DROP)[0]


# ---------------------------------------------------------------- ctyslumc's stilt houses
WATER = 0.5
WALK = re.compile(r"catwalk|hanging-rope|wire-01|clothesline")
CC = [(p, m) for p, m, lv in K.copies if lv == "ctyslumc" and float(np.max(K.size(p, m))) < 60]
CPOS = np.array([m[:3, 3] for _, m in CC])
CWALK = np.array([bool(WALK.search(p)) for p, _ in CC])


MODC = re.compile(r"facade-overwater|overwater-floor|cistern-tank")
CMOD = np.array([bool(MODC.search(p)) for p, _ in CC])


def island(seed_xz, r0=10.0, link=14.0, margin=5.0):
    """a stilt house where the level made it: its shacks (the modules linked to the seed), then the
    pieces around them (within `margin` m of the farthest); its wires and washing lines, not the
    walkways leading away (cut, they float)"""
    s = np.array(seed_xz, float)
    xz = CPOS[:, [0, 2]]
    inn = CMOD & (np.linalg.norm(xz - s, axis=1) < r0)
    while True:
        cand = np.where(CMOD & ~inn)[0]
        add_ = [i for i in cand if (np.linalg.norm(xz[inn] - xz[i], axis=1) < link).any()]
        if not add_:
            break
        inn[add_] = True
    c = xz[inn].mean(0)
    r = float(np.linalg.norm(xz[inn] - c, axis=1).max()) + margin
    d = np.linalg.norm(xz - c, axis=1)
    lines = np.array([bool(re.search(r"wire-01|clothesline", p)) for p, _ in CC])
    keep = inn | (~CMOD & ~CWALK & (d < r)) | (lines & (d < r - 4))
    return [CC[i] for i in np.where(keep)[0]]


def cut(pieces, water=WATER):
    """stilts and pilons stopped at the water line (scaled along their length from their top);
    what lies under it dropped"""
    out = []
    for p, m in pieces:
        c = K.corners(p, m)
        yb, yt = c[:, 1].min(), c[:, 1].max()
        if yb >= water - 0.05:
            out.append((p, m))
            continue
        if yt <= water + 0.3:
            continue
        lo, hi = K.bounds[p]
        ax = int(np.argmax(np.abs(m[1, :3]) * (hi - lo)))      # the local axis going most up
        if abs(m[1, ax]) / np.linalg.norm(m[:3, ax]) < 0.7 or (hi - lo)[ax] < 1.0:
            continue                                         # not a post: under water, dropped
        f = (yt - water) / (yt - yb)
        pivot = hi[ax] if m[1, ax] > 0 else lo[ax]
        L = np.eye(4); L[ax, ax] = f; L[ax, 3] = pivot * (1 - f)
        out.append((p, m @ L))
    return out


def stilt(seed_xz, **kw):
    ps = cut(island(seed_xz, **kw))
    lo, hi = K.box(ps)
    return [(p, T(-(lo[0] + hi[0]) / 2, -WATER, -(lo[2] + hi[2]) / 2) @ m) for p, m in ps]


# ---------------------------------------------------------------- lifting
def box_lift(x0, x1, z0, z1, y0=-5, y1=80, level=None, keep=None, drop=r"^$"):
    return [(p, m) for p, m, lv in K.copies if (level is None or lv == level) and x0 < m[0, 3] < x1 and z0 < m[2, 3] < z1
            and y0 < m[1, 3] < y1 and (keep is None or re.search(keep, p)) and not re.search(drop, p)]


def grounded(pieces, y=None):
    lo, hi = K.box(pieces)
    return [(p, T(-(lo[0] + hi[0]) / 2, -(lo[1] if y is None else y), -(lo[2] + hi[2]) / 2) @ m) for p, m in pieces]


def post(x, z, h, lean=(0, 0), y=0.0, yaw=0.0):
    """a wooden beam of the slums standing h m high (its long axis is its z)"""
    return ("city-woodbeam-small-01", T(x, y + h / 2, z) @ R(yaw) @ RZ(lean[0]) @ RX(lean[1] - 90) @ S(2.0, 1.3, h / 8.06))


# ---------------------------------------------------------------- buildings of dressed modules
B12, B24, B36 = "bottom-12w-12h-01", "bottom-24w-12h-01", "bottom-36w-12h-01"
B48A, B48B = "bottom-48w-12h-01", "bottom-48w-12h-02"
add("hut", "building", "A one-floor slum house, about 20 m square, closed on its four sides", house(B12, B12, 1, 1)[0])
add("house", "building", "A two-floor slum house, about 20 m square, its crown of rusty plates", house(B12, B12, 2, 2)[0])
add("tower", "building", "A narrow slum house three floors high", house(B12, B12, 3, 3)[0])
add("block", "building", "A long slum block of the 48 m fronts, two floors, its ends of narrow fronts", house(B48A, B12, 2, 4)[0])

add("tall-tower", "building", "A narrow slum tower four floors high", house(B12, B12, 4, 5)[0])
add("house-wide", "building", "A one-floor slum house of the 24 m fronts and their arched doors, 30 m square", house(B24, B24, 1, 6)[0])
add("townhouse", "building", "A slum house of two floors of the 24 m fronts, the upper one set back", house(B24, B24, 2, 7)[0])
add("townhouse-tall", "building", "A slum house of three floors of the 24 m fronts, each set back", house(B24, B24, 3, 8)[0])
add("big-house", "building", "A wide slum house of the 36 m fronts, two floors, doors on every side", house(B36, B36, 2, 9)[0])
add("long-house", "building", "A long slum house, 36 m fronts and narrow ends, two floors", house(B36, B12, 2, 10)[0])
add("block-tall", "building", "A long slum block of the 48 m fronts, three floors under a cornice", house(B48A, B12, 3, 11, ups=["mid-48w-12h-01", "cap-36w-12h-01"])[0])
add("block-b", "building", "A long slum block of the porched 48 m fronts, two floors, 24 m ends", house(B48B, B24, 2, 12)[0])
add("block-b-tall", "building", "A long porched slum block, three floors under a cornice, 24 m ends", house(B48B, B24, 3, 13, ups=["mid-48w-12h-02", "cap-36w-12h-01"])[0])
row = []
for x, fl, seed in ((-26, 1, 14), (0, 3, 15), (26, 2, 16)):   # side fronts face to face, not into each other
    row += house(B12, B12, fl, seed, at=(x, 0, 0))[0]
add("row-of-houses", "building", "Three slum houses side by side: one, three and two floors", row)
lh, info = house(B24, B24, 2, 17)
lh += house(B12, B12, 1, 18, at=(info["d_side"] + 7.5, 0, -info["d_front"] + 9.45))[0]
add("l-house", "building", "A two-floor slum house with a one-floor wing beside it", lh)
add("big-house-tall", "building", "A wide slum house of the 36 m fronts, three floors, each set back", house(B36, B36, 3, 19)[0])
yard = []
for x, z, fl, seed in ((-22, -22, 1, 31), (22, -22, 2, 32), (22, 22, 1, 33), (-22, 22, 2, 34)):
    yard += house(B12, B12, fl, seed, at=(x, 0, z))[0]
add("hamlet", "building", "Four slum houses of one and two floors around a yard, 70 m across", yard)
row = []
for x, fl, seed in ((-26, 2, 35), (0, 4, 36), (26, 3, 37)):
    row += house(B12, B12, fl, seed, at=(x, 0, 0))[0]
add("row-of-towers", "building", "Three narrow slum houses side by side: two, four and three floors", row)
twin, info = house(B24, B24, 2, 38)
twin += house(B24, B24, 3, 39, at=(2 * (info["d_side"] + K.geom(M(B24), D[M(B24)][0][0])["out"]) + 0.5, 0, 0))[0]
add("twin-houses", "building", "Two slum houses of the 24 m fronts side by side, two and three floors", twin)

# ---------------------------------------------------------------- stilt houses (ctyslumc)
for name, (seed, desc) in {
    "stilt-house": ((754.6, -470), "A stilt house over the water: shacks of metal panels round an L-shaped deck, rusty roofs, water tanks"),
    "stilt-house-b": ((639.5, -570.8), "A stilt house over the water, its L-shaped deck, other shacks and tanks"),
    "stilt-house-tower": ((709.8, -592.9), "A stilt house with a shack built up into a tower, a water tank on its roof"),
    "stilt-house-tower-b": ((489.7, -430.3), "A stilt house with its tower shack, other tanks"),
    "stilt-shack": ((760.4, -562.3), "A stilt shack: four metal-panel walls on a deck over the water, roof plates, two tanks"),
    "stilt-shack-b": ((757.9, -739), "A stilt shack of metal panels on its deck, other roofs"),
    "stilt-hut": ((409, -405.4), "A small hut on a deck raised on stilts, its sheet roof"),
    "stilt-hut-b": ((650.6, -730), "A small hut on stilts, other walls"),
}.items():
    add(name, "building", desc, stilt(seed))

# ---------------------------------------------------------------- walls
add("wall", "wall", "A wall of the slums, 16 m long and 12 m high, dressed on both faces", slab(B12, 1, 21))
add("wall-tall", "wall", "A wall of the slums 16 m long, two floors high, dressed on both faces", slab(B12, 2, 22))
add("wall-arches", "wall", "A wall of the slums 23 m long, its arched doorways on both faces", slab(B24, 1, 23))
add("wall-long", "wall", "A long wall of the slums, 35 m, doors and windows on both faces", slab(B36, 1, 24))
add("facade-front", "wall", "A slum front 45 m long, three floors under a cornice: front only, against a wall or the level's edge",
    Slum(K, D, ST, seed=25).column(M(B48A), 3, (0, 0, 0), 0, sw=0.8, drop=DROP, ups=[M("mid-48w-12h-01"), M("cap-36w-12h-01")])[0])
add("canal-front", "wall", "The slums' canal wall, 55 m: stone sections between ribs, edge stones on top; front only, its back is the ground",
    grounded([(p, R(180) @ m) for p, m in box_lift(797, 852, 344, 354, level="ctysluma", keep="ditch")]))


def fortress(z0, z1):
    """Haven's fortress wall along ctysluma's west edge, columns z0..z1, its slum face to +z"""
    ps = box_lift(735, 780, z0 - 4, z1 + 4, level="ctysluma", keep="fortress")
    ps = [(p, m) for p, m in ps if "column" in p or z0 < m[2, 3] < z1]
    return [(p, R(-90) @ T(-757, -7.9, -(z0 + z1) / 2) @ m) for p, m in ps]


add("fortress-wall", "wall", "One bay of Haven's fortress wall, 42 m long and 44 m high", fortress(289.1, 330.6))
add("fortress-wall-long", "wall", "Three bays of Haven's fortress wall, 125 m long", fortress(206.3, 330.6))

# ---------------------------------------------------------------- decor
def lifted(center, r, keep, height=8.0, below=2.0, level=None, y=None):
    return grounded(lift(K, center, r, keep=keep, height=height, below=below, level=level), y)


# the stilt houses' water tank (its pipe bends down to the ground) raised on four posts and two braces
tank = [("city-slum-cistern-tank-01", T(0, 12.8, 0))]
for i, (x, z) in enumerate(((3.0, 3.0), (-3.0, 3.0), (-3.0, -3.0), (3.0, -3.0))):
    tank.append(post(x, z, 8.9, lean=(-2 * np.sign(x), 2 * np.sign(z)), yaw=i * 9))
for z in (3.3, -3.3):
    tank.append(("city-woodbeam-small-01", T(0, 4.6, z) @ R(90) @ RZ(8 if z > 0 else -6) @ S(2.0, 1.3, 7.4 / 8.06)))
add("water-tower", "decor", "A slum water tank raised on four wooden posts and braces, its pipe down to the ground, 18 m", tank)
add("raised-paving", "decor", "A raised island of the slums' paving, grass at its edges",
    lifted(K.of("raised-ground-chunk-large", "ctysluma")[0][1][:3, 3], 12, r"raised-ground|cattail|pebbles|ditch-edge", 3, 2, "ctysluma"))
walk = cut(box_lift(680, 698, -486, -430, level="ctyslumc", keep="catwalk"), 0.5)
add("catwalk", "decor", "A plank walkway of the stilt houses on its pilons and ropes, 50 m", grounded(walk, 0.5))
barrel = lift(K, K.of("trashcan", "ctysluma")[1][1][:3, 3], 2.6, keep=r"trashcan|beam", level="ctysluma")
junk = []
for x, z, a in ((0, 0, 0), (2.6, 1.2, 140), (-1.4, 2.8, 250)):
    junk += [(p, T(x, 0, z) @ R(a) @ m) for p, m in barrel]
add("barrels", "decor", "Three of the slums' barrels with planks in them", junk)
lamp = [post(0, 0, 8.0, lean=(2, 0)), ("city-slum-lamp-01", T(0.25, 7.2, 0) @ R(180))]
add("lamp-post", "decor", "A slum lamp hung from a leaning wooden post, 8 m", lamp)
add("lamp-posts", "decor", "Three slum lamps on leaning posts, 12 m apart",
    [(p, T(i * 12.0, 0, 0) @ R(i * 7) @ m) for i in range(3) for p, m in lamp])
stall = [post(-4.5, -2, 4.5, (2, 0)), post(4.5, -2, 4.6, (-2, 1)), post(-4.5, 2.2, 3.4, (1, 0)), post(4.5, 2.2, 3.4, (0, -2)),
         ("city-slum-awning-rustymetal-01", T(0, 4.1, -2.4) @ RX(-14) @ S(0.8, 0.55, 0.75)),
         ("city-slum-trashcan-01", T(-3.2, 0, 0.6)), ("city-slum-roof-woodslats-01", T(0, 1.2, -2.2) @ S(0.8, 0.3, 0.35))]
add("market-stall", "decor", "A market stall: four posts, a rusty sheet roof, a plank counter", stall)
gantry = [post(-6, 0, 9.0, (1, 0)), post(6, 0, 9.0, (-1, 0)),
          ("city-woodbeam-small-01", T(0, 8.6, 0) @ R(90) @ S(2.0, 1.3, 1.65)),
          ("city-slum-hangsign-01", T(-2.5, 8.3, 0) @ S(1.24)), ("city-slum-hangsign-03", T(3.2, 8.3, 0) @ S(1.25, 1.6, 1.25))]
add("sign-gantry", "decor", "Two posts and a beam across a street, signs hanging from it", gantry)
add("clothesline", "decor", "Washing hung between two posts, 14 m",
    [post(-7, 0, 7.0, (2, 0)), post(7, 0, 7.0, (-2, 1)), ("city-slum-clothesline-01", T(0, 3.2, 0) @ S(0.95, 0.75, 1.0))])

if __name__ == "__main__":
    NAMES = [k for k in R_ if not k.startswith("_")]
    save_set({k: R_[k] for k in NAMES}, K, recipes_path("j2slum"))
    for k in NAMES:
        lo, hi = K.box(R_[k]["pieces"])
        print(f"{k:28s} {R_[k]['kind']:9s} {len(R_[k]['pieces']):4d} pieces size {(hi - lo).round(1)}")
    print(len(NAMES), "prefabs")
