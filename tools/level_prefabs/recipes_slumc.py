"""Haven's rebuilt slums of Jak 3 (ctyslumc, ctyslumb): 41 prefabs of the level's bays, corners and streets.

    python recipes_slumc.py -> .cache/level-prefabs/recipes-slumc.json

The rebuilt slums' facades repeat a bay of 23.5 m, each with one cornice beam (ctyslumc-wall-beam),
and turn at corner pieces (ctyslumc-wall-corner). Bays gathers each bay's column of pieces and each
corner's, from one street level (the anchors at about 16 m); ring(nx, nz) closes a building of nx x
nz bays with its four corners. Facades are bays in a row with a corner at each end. Street pieces
(fountains, trees in planters, round towers, an elevator, lamps, signs, stairs, balcony gardens) are
lifted where the level made them. As in the game,
the buildings stand on the dark stilts of their water foundations."""
from engine import *


def _read():
    K = Kit([("jak3", "ctyslumc"), ("jak3", "ctyslumb")])
    B = Bays(K, r"^ctyslumc-wall-beam$", r"^ctyslumc-wall-corner$", 23.5,
             skip=r"road-|decal-stain-floor|grass|^ctyslumc-wall-flat$|ctywide-", below=12, above=31)
    return K, B


K, B = cached("slumc", _read)
# one street level: the bays and corners whose anchor is at about 16 m (the others stand 29 m higher)
B.cols = [c for c in B.cols if 14 < c[1][1, 3] < 18]
B.corners = [c for c in B.corners if 14 < c["m"][1, 3] < 18]
B.ref = 15.86
DROP = r"bridge|elevator|sign04"
BIG = 60.0


def lifted(center, r, keep, height=8.0, below=2.0):
    out = lift(K, center, r, keep=keep, height=height, below=below)
    return [(p, m) for p, m in out if float(np.max(K.size(p, m))) < BIG]


def first(rx, k=0):
    return K.of(rx)[k][1][:3, 3]


R_ = {"_level": "ctyslumc"}
# ---------------------------------------------------------------- buildings: closed, bays and corners
for name, (nx, nz, seed, desc) in {
    "slumc-block-small": (1, 1, 1, "A small block of the rebuilt slums: rounded glass corners, one bay a side"),
    "slumc-block-small-b": (1, 1, 7, "A small block of the rebuilt slums, other bays"),
    "slumc-block": (2, 1, 2, "A block of the rebuilt slums, two bays by one"),
    "slumc-block-b": (2, 1, 8, "A block of the rebuilt slums, two bays by one, other bays"),
    "slumc-block-square": (2, 2, 3, "A square block of the rebuilt slums, two bays a side"),
    "slumc-block-square-b": (2, 2, 9, "A square block of the rebuilt slums, other bays"),
    "slumc-block-long": (3, 1, 4, "A long block of the rebuilt slums, three bays by one"),
    "slumc-block-large": (3, 2, 5, "A large block of the rebuilt slums, three bays by two"),
    "slumc-block-very-long": (4, 1, 6, "A very long block of the rebuilt slums, four bays by one"),
    "slumc-block-huge": (3, 3, 10, "A huge block of the rebuilt slums, three bays a side"),
    "slumc-slab": (2, 0, 11, "A thin block of the rebuilt slums: two facades back to back, its four corners"),
    "slumc-slab-long": (3, 0, 12, "A thin long block of the rebuilt slums, three bays"),
}.items():
    p, _ = B.ring(nx, nz, random.Random(seed), drop=DROP)
    R_[name] = dict(kind="building", desc=desc, pieces=p)


# ---------------------------------------------------------------- facades and walls
def facade(n, seed, corners=True):
    """n bays in a row facing +z, a corner turning back at each end"""
    rng = random.Random(seed)
    out = []
    hx = (n - 1) / 2 * B.w + B.e
    for i in range(n):
        out += B.column(rng.choice(B.cols), ((i - (n - 1) / 2) * B.w, 0, 0), np.array([0, 0, 1.0]), DROP)
    if corners:
        for sx in (1, -1):
            out += B.corner(rng.choice(B.corners), (sx * hx, 0, 0), np.array([sx, 0, 1]) / math.sqrt(2), DROP)
    return out


for name, (n, seed, c, desc) in {
    "slumc-facade-1-bay": (1, 21, False, "One bay of a rebuilt slums facade, 23.5 m: front only, put it against a wall"),
    "slumc-facade-2-bays": (2, 22, False, "Two bays of a rebuilt slums facade, 47 m: front only"),
    "slumc-facade-3-bays": (3, 23, False, "Three bays of a rebuilt slums facade, 70 m: front only"),
    "slumc-front-2-bays": (2, 24, True, "A rebuilt slums front of two bays with its two rounded corners"),
    "slumc-front-4-bays": (4, 25, True, "A rebuilt slums front of four bays with its two rounded corners"),
}.items():
    R_[name] = dict(kind="wall", desc=desc, pieces=facade(n, seed, c))

rail = []
for i in range(8):
    rail.append(("ctyslumc-road-railing", T(i * 3.2, 0, 0) @ R(90)))
R_["slumc-walkway-railing"] = dict(kind="wall", desc="The walkways' low railing, 26 m", pieces=rail)

# ---------------------------------------------------------------- the streets: lifted where the level made them
DEC = {
    "slumc-fountain-plaza": ((558, 2, -556), 42, r"road-fountain|road-round-big|road-grass-big|road-stair|road-tree|road-bush|light-stand|road-railing|road-boarder", 30, 30,
                             "The round plaza of the rebuilt slums: its fountain, lawn, stairs and walkway ring"),
    "slumc-fountain": ((558, 2, -556), 14, r"road-fountain", 20, 5, "The plaza's fountain alone"),
    "slumc-tree-planter": (first("^ctyslumc-road-tree$", 0), 9, r"road-tree|grass|boarder", 20, 3, "A tree in its planter"),
    "slumc-tree-planter-b": (first("^ctyslumc-road-tree$", 2), 9, r"road-tree|grass|boarder", 20, 3, "Another tree in its planter"),
    "slumc-grass-pod": (first("^ctyslumc-road-round-grasspod$", 0), 17, r"grasspod|podborder|bush|grass", 12, 12, "A round lawn on its pillar, as the walkways have them"),
    "slumc-bush-pod": ((671, 2, -246), 17, r"grasspod|podborder|bush|grass", 12, 12, "A round lawn with a bush, on its pillar"),
    "slumc-round-tower": (first("^ctyslumc-tower-round-lower$", 0), 26, r"tower-round", 110, 25, "A round tower of the rebuilt slums, glass rings stacked"),
    "slumc-round-tower-b": (first("^ctyslumc-tower-round-lower$", 2), 26, r"tower-round", 110, 25, "Another round tower of the rebuilt slums"),
    "slumc-bridge": (first("^ctyslumc-bridge-middle$", 0), 26, r"bridge|road-railing|light", 14, 14, "A covered bridge between two buildings, 47 m"),
    "slumc-bridge-b": (first("^ctyslumc-bridge-middle$", 1), 26, r"bridge|road-railing|light", 14, 14, "Another covered bridge"),
    "slumc-elevator": ((653, 25, -550), 10, r"elevator", 60, 25, "A glass elevator shaft with its beams"),
    "slumc-walkway-entrance": (first("^ctyslumc-road-entrance$", 0), 22, r"road-entrance|road-railing|road-boarder|road-vent|light-single", 6, 25,
                               "A walkway's entrance on its pillars (the deck 22 m up)"),
    "slumc-walkway-round": (first("^ctyslumc-road--round-single$", 0), 16, r"road--round|road-railing|road-boarder|road-vent", 6, 25,
                            "A rounded walkway on its pillars"),
    "slumc-walkway-straight": (first("^ctyslumc-road-long$", 0), 12, r"road-long|road-railing|road-boarder|road-vent", 6, 25,
                               "A straight walkway on its pillars"),
    "slumc-lamp-post": (first("^ctyslumc-light-stand$", 0), 2.5, r"light-stand", 6, 25, "The walkways' lamp post on its tall stand"),
    "slumc-street-lamp": (first("^ctyslumc-light-single-stand$", 0), 3, r"light-single", 15, 3, "A street lamp of the rebuilt slums, 13 m"),
    "slumc-sign-tall": (first("^ctyslumc-sign03$", 0), 6, r"sign", 20, 2, "A tall sign of the rebuilt slums, 16 m"),
    "slumc-sign": (first("^ctyslumc-sign01$", 0), 6, r"sign", 12, 2, "A hanging sign of the rebuilt slums"),
    "slumc-stairs": (first("^ctyslumc-road-stair$", 0), 7, r"road-stair|road-railing", 4, 4, "Stairs of the plaza's walkway"),
}
for name, (c, r, keep, h, b, desc) in DEC.items():
    # the round towers are buildings: closed over their ring like the rest
    R_[name] = dict(kind="building" if "round-tower" in name else "decor", desc=desc, pieces=lifted(c, r, keep, h, b))

# pipes and boxes against a wall, as the level puts them by its doors
junk = lifted(first("^ctyslumc-box$", 0), 6, r"box|pipe-big|door-junk|road-pipes|vent")
R_["slumc-pipes-and-boxes"] = dict(kind="decor", desc="Pipes and crates by a door of the rebuilt slums", pieces=junk)

R_["slumc-balcony-garden"] = dict(kind="decor", desc="A balcony garden of the rebuilt slums, its planter and vines",
                                 pieces=lifted(first("^ctyslumc-window-garden$", 0), 6, r"window-garden|grass|hangvines|road-boarder", 6, 3))
R_["slumc-hanging-vines"] = dict(kind="decor", desc="Vines hanging from a walkway's edge",
                                 pieces=lifted(first("^ctyslumc-road-hangvines$", 0), 5, r"hangvines", 3, 9))
lamp = [p for p in R_["slumc-street-lamp"]["pieces"]]
row = []
for i in range(3):
    row += [(p, T(i * 14.0, 0, 0) @ m) for p, m in lamp]
R_["slumc-street-lamps"] = dict(kind="decor", desc="Three street lamps of the rebuilt slums, 14 m apart", pieces=row)

# dropped after looking at them: fragments, or the walkways' pillars standing alone
for k in ["slumc-facade-1-bay", "slumc-facade-2-bays", "slumc-facade-3-bays", "slumc-walkway-railing", "slumc-bridge", "slumc-bridge-b", "slumc-walkway-entrance",
          "slumc-walkway-round", "slumc-walkway-straight", "slumc-lamp-post", "slumc-pipes-and-boxes"]:
    R_.pop(k)
for name, (nx, nz, seed, desc) in {
    "slumc-block-wide": (4, 2, 13, "A wide block of the rebuilt slums, four bays by two"),
    "slumc-block-deep": (1, 2, 14, "A deep block of the rebuilt slums, one bay by two"),
    "slumc-slab-short": (1, 0, 15, "A short thin block of the rebuilt slums: one bay a face, four corners"),
    "slumc-slab-very-long": (4, 0, 16, "A very long thin block of the rebuilt slums, four bays"),
    "slumc-block-c": (2, 1, 17, "A block of the rebuilt slums, two bays by one, a third mix of bays"),
    "slumc-block-square-c": (2, 2, 18, "A square block of the rebuilt slums, a third mix of bays"),
    "slumc-block-small-c": (1, 1, 19, "A small block of the rebuilt slums, a third mix of bays"),
}.items():
    p, _ = B.ring(nx, nz, random.Random(seed), drop=DROP)
    R_[name] = dict(kind="building", desc=desc, pieces=p)
R_["slumc-front-1-bay"] = dict(kind="wall", desc="A rebuilt slums front of one bay with its two rounded corners", pieces=facade(1, 26, True))
R_["slumc-front-3-bays"] = dict(kind="wall", desc="A rebuilt slums front of three bays with its two rounded corners", pieces=facade(3, 27, True))
tree = R_["slumc-tree-planter"]["pieces"]
R_["slumc-tree-pair"] = dict(kind="decor", desc="Two trees in their planters, 20 m apart", pieces=tree + [(p, T(20, 0, 3) @ R(140) @ m) for p, m in tree])
row = []
for i in range(5):
    row += [(p, T(i * 14.0, 0, 0) @ m) for p, m in lamp]
R_["slumc-street-lamps-long"] = dict(kind="decor", desc="Five street lamps of the rebuilt slums along 56 m", pieces=row)


# ---------------------------------------------------------------- third round: the level's unique shells, corners, a bridge between two blocks
STREET = r"road-|light-stand|light-single|bridge|elevator|tower-round|back-tower"


def shell(level, lo, hi, yaw=0.0, drop=STREET, keep=None):
    """the pieces whose origin lies in the world box lo..hi of `level` (a building or a front as the
    level made it), its middle at x z 0, the street level (B.ref) at y 0, turned by R(yaw) (-90 turns
    a front facing +x to +z, 90 one facing -x)"""
    lo, hi = np.array(lo, float), np.array(hi, float)
    c = (lo + hi) / 2
    M = R(yaw) @ T(-c[0], -B.ref, -c[2])
    return [(p, M @ m) for p, m, l in K.copies if l == level and np.all(m[:3, 3] >= lo) and np.all(m[:3, 3] <= hi)
            and not re.search(drop, p) and (keep is None or re.search(keep, p)) and float(np.max(K.size(p, m))) < BIG]


def grounded(pieces):
    """centred in x z, its lowest point at y 0"""
    lo, hi = K.box(pieces)
    return [(p, T(-(lo[0] + hi[0]) / 2, -lo[1], -(lo[2] + hi[2]) / 2) @ m) for p, m in pieces]


def gate(i):
    """big door copy i (its arch, local z 15..39 off its origin) and the doors inside it, its middle at x z 0,
    the street level at y 0, its front (-x, the facade it stands in) turned to +z"""
    p, m = K.of(r"door-big$", "ctyslumc")[i]
    lo, hi = K.box([(p, m)])
    inside = [(q, mq) for q, mq, l in K.copies if l == "ctyslumc" and re.search(r"door-single|door-wall", q)
              and np.all(mq[:3, 3] >= lo - 1) and np.all(mq[:3, 3] <= hi + 1)]
    c = (lo + hi) / 2
    M = R(90) @ T(-c[0], -B.ref, -c[2])
    return [(q, M @ mq) for q, mq in [(p, m)] + inside]


def corner_front(nf, ns, seed):
    """a street corner: nf bays facing +z, ns facing +x, the rounded corner where they meet and one
    turning back at each far end (front only, open behind)"""
    rng = random.Random(seed)
    hx, hz = (nf - 1) / 2 * B.w + B.e, (ns - 1) / 2 * B.w + B.e
    out = []
    for f, n, h in ((np.array([0, 0, 1.0]), nf, hz), (np.array([1.0, 0, 0]), ns, hx)):
        w = np.cross([0, 1.0, 0], f)
        for i in range(n):
            out += B.column(rng.choice(B.cols), f * h + w * (i - (n - 1) / 2) * B.w, f, DROP)
    for sx, sz in ((1, 1), (-1, 1), (1, -1)):
        out += B.corner(rng.choice(B.corners), (sx * hx, 0, sz * hz), np.array([sx, 0, sz]) / math.sqrt(2), DROP)
    return out


def col_at(x, z):
    return min(B.cols, key=lambda c: np.hypot(c[1][0, 3] - x, c[1][2, 3] - z))


def bridge_blocks(seed=31):
    """two small blocks facing each other across 44 m, the covered bridge between them as the level
    joins its buildings (the bridge at 632, -724: its bays 44.1 m apart, anchor to anchor)"""
    a, b = col_at(636.2, -702.5), col_at(624.6, -746.6)
    gap = abs(a[1][2, 3] - b[1][2, 3])
    rng = random.Random(seed)
    left, info = B.ring(1, 1, rng, pick=lambda s, i: a if s == 1 else rng.choice(B.cols), drop=DROP)
    hx = info["hx"]
    right, _ = B.ring(1, 1, rng, pick=lambda s, i: b if s == 3 else rng.choice(B.cols), drop=DROP, at=(2 * hx + gap, 0, 0))
    br = lift(K, (631.9, B.ref, -724.6), 26, keep=r"bridge", height=30, below=2, level="ctyslumc")
    br = [(p, T(hx + gap / 2, 0, 0) @ R(90) @ m) for p, m in br]    # its span along x
    return left + right + br


NEW = {
    "slumc-octagon-hall": ("building", "The great octagonal hall of the rebuilt slums, 130 x 95 m and 70 m high: two tiers of glass walls, an arcade of columns below, its big signs",
                           shell("ctyslumb", (575, -20, -378), (712, 120, -262))),
    "slumc-front-arcade": ("wall", "A waterfront front of the rebuilt slums, 145 m: two tall arched gates, an arcade of columns, glass bands under its cornice. Front only, open behind",
                           shell("ctyslumb", (742, -20, -372), (775, 120, -228), yaw=-90)),
    "slumc-front-fans": ("wall", "A canal front of the rebuilt slums, 100 m: three great fans in their housings at the waterline, glass floors above, an arched door at each end. Front only",
                         shell("ctyslumb", (612, -20, -118), (640, 120, -8), yaw=90)),
    "slumc-front-canal": ("wall", "A canal of the rebuilt slums, 100 m long: two fronts facing each other across the water, three great fans in each. Front only, open behind",
                          shell("ctyslumb", (540, -20, -118), (640, 120, -8))),
    "slumc-front-corner": ("wall", "A street corner of the rebuilt slums: two bays on each face, the rounded glass corner where they meet. Front only, open behind",
                           corner_front(2, 2, 41)),
    "slumc-bridge-blocks": ("building", "Two small blocks of the rebuilt slums joined by a covered bridge across a 44 m street",
                            bridge_blocks()),
    "slumc-front-screen": ("wall", "A rebuilt slums front, 80 m, carrying a great screen on its cornice, balcony gardens below. Front only, open behind",
                           shell("ctyslumc", (535, -20, -652), (612, 80, -612))),
    "slumc-gate-arch": ("wall", "A great arched gate of the rebuilt slums, 41 m high: its frame and its tall double door. Front only, put it against a wall",
                        gate(0)),
    "slumc-big-screen": ("decor", "A great screen of the rebuilt slums on its supports, 40 m wide: to put on a roof's edge",
                         grounded(shell("ctyslumc", (550, 36, -632), (597, 62, -616), keep=r"sign-big2|sign-support|wall-beam4"))),
}
for name, (kind, desc, pieces) in NEW.items():
    R_[name] = dict(kind=kind, desc=desc, pieces=pieces)


# ---------------------------------------------------------------- fourth round: ramparts of the buildings' blind walls
def blind_column(i=5):
    """a stack of the rebuilt slums' blind walls (ctyslumc-wall-flat, floors 10 m apart, as the level
    stacks them on the sides of its buildings) with the pipes and lamps it hangs on them, their face
    turned to +z"""
    p, m = K.of(r"^ctyslumc-wall-flat$", "ctyslumc")[i]
    F = np.array(m, float)
    F[:3, :3] /= scale_of(F)
    inv = np.linalg.inv(F)
    out = []
    for q, mq, lv in K.copies:
        if lv != "ctyslumc" or float(np.max(K.size(q, mq))) > BIG:
            continue
        rel = inv @ mq
        loc = rel[:3, 3]
        if -2.5 <= loc[0] <= 6.0 and -26.0 <= loc[1] <= 12.0 and abs(loc[2]) <= 16.5 \
                and re.search(r"wall-flat$|pipe|light-small|light-wall|vent|decal-stain", q):
            if q.endswith("wall-flat") and abs(yaw_of(rel)) > 10 and abs(abs(yaw_of(rel)) - 180) > 10:
                continue                        # a wall of the next side, across this one
            if float(np.max(K.size(q, mq))) > 20 and not q.endswith("wall-flat"):
                continue                        # a pipe running on along the street
            out.append((q, R(-90) @ rel))
    return out


COL = blind_column()
_lo, _hi = K.box(COL)
BAY = float(_hi[0] - _lo[0])


def rampart(n, at=0.0):
    """n stacks of blind walls along x, each doubled back to back: a wall faced on both sides"""
    out = []
    for i in range(n):
        x = at + (i - (n - 1) / 2) * BAY
        out += [(q, T(x, 0, 0) @ mq) for q, mq in COL] + [(q, T(x, 0, 0) @ R(180) @ mq) for q, mq in COL]
    return out


R_["slumc-rampart"] = dict(kind="wall", desc="A rampart of the rebuilt slums: their buildings' blind walls stacked three floors high, back to back, pipes and lamps on both faces, one bay",
                           pieces=grounded(rampart(1)))
R_["slumc-rampart-long"] = dict(kind="wall", desc="A rampart of the rebuilt slums, three bays of blind walls back to back",
                                pieces=grounded(rampart(3)))
g = gate(0)
_glo, _ghi = K.box(g)
half = float(_ghi[0] - _glo[0]) / 2
R_["slumc-rampart-gate"] = dict(kind="wall", desc="The rebuilt slums' great arched gate between two bays of rampart: a walled entrance",
                                pieces=grounded(g + rampart(1, at=-(half + BAY / 2)) + rampart(1, at=half + BAY / 2)))

if __name__ == "__main__":
    save_set({k: v for k, v in R_.items() if not k.startswith("_")}, K, recipes_path("slumc"))
    for k, v in R_.items():
        if k.startswith("_"):
            continue
        lo, hi = K.box(v["pieces"]) if v["pieces"] else (np.zeros(3), np.zeros(3))
        print(f"{k:28s} {v['kind']:9s} {len(v['pieces']):4d} pieces size {(hi - lo).round(1)}")
    print(len(R_) - 1, "prefabs")
