"""Haven's old slums (ctysluma, Jak 3): 40 prefabs of the level's own pieces as the level assembles them.

    python recipes_ctysluma.py -> .cache/level-prefabs/recipes-ctysluma.json

The slums' buildings are stacks of facade modules (city-slum-facade-bottom/mid/cap), each dressed by
the game with its windows, beams, doors and stains (Level.dressings: every detail goes to the module
nearest to it). Houses are four dressed modules turned out around a footprint, floors stacked with
the offsets measured in the level (STACK), the top floor trimmed, a roof of the level's wood panels
on top; slabs are two modules back to back closed by the level's dividers. Walls are the slums'
fortress walls, fronts back to back and railing fences. Decor is lifted where the level put it
(craters, rubble, burning barrels, raised paving) or rebuilt from its beams and props (lamp posts,
market stalls, a sign gantry, a clothesline).

This set was the first, made with the older reader (Level, save: Jak 3 entries without their level;
blender_build.py takes the set's name for it). The later sets use Kit and Composer."""
import random
from engine import *

L = Level("ctysluma")
D = L.dressings(r"facade-(bottom|mid|cap|side)", detail_skip=r"facade-(bottom|mid|cap|side|divider)|roof-woopanel|woodspans")
M = lambda t: "city-slum-facade-" + t

# the floor above a module, as the level stacks them: (upper module, height per unit of the lower's
# y scale, how far out of the lower's front)
STACK = {
    "bottom-12w-12h-01": ("mid-12w-12h-01", 14.63, -0.26), "mid-12w-12h-01": ("mid-12w-12h-01", 14.78, -0.14),
    "bottom-12w-12h-01-BLASTED": ("mid-12w-12h-01-BLASTED", 14.63, -0.25),
    "bottom-24w-12h-01": ("mid-24w-12h-01", 15.38, -4.14), "mid-24w-12h-01": ("mid-24w-12h-01", 15.45, -0.73),
    "bottom-36w-12h-01": ("mid-36w-12h-01", 15.08, -2.10), "mid-36w-12h-01": ("mid-36w-12h-01", 14.24, -1.90),
    "bottom-48w-12h-01": ("mid-48w-12h-01", 14.07, 4.19), "mid-48w-12h-01": ("cap-36w-12h-01", 11.15, -2.55),
    "bottom-48w-12h-02": ("mid-48w-12h-02", 12.10, 2.05), "mid-48w-12h-02": ("cap-36w-12h-01", 13.80, 0.05),
}


def pick(t, sx, rng):
    """a copy of module t dressed by the game, its width scale near sx"""
    inst = D[M(t)]
    best = min(abs(scale_of(m)[0] - sx) for m, _ in inst)
    return rng.choice([(m, d) for m, d in inst if abs(scale_of(m)[0] - sx) <= best + 0.03])


def geom(t, m):
    lo, hi = L.bounds[M(t)]
    s = scale_of(m)
    return {"hw": (hi[0] - lo[0]) / 2 * s[0], "in": -lo[2] * s[2], "out": hi[2] * s[2], "h": hi[1] * s[1], "s": s}


def trim(t, inst):
    """a module on top of its stack: without the beams the game leans against the floor above it"""
    mm, det = inst
    top = L.bounds[M(t)][1][1] + 1.5 / scale_of(mm)[1]
    keep = []
    for p, rel in det:
        lo, hi = L.bounds[p]
        corners = np.array([[x, y, z, 1.0] for x in (lo[0], hi[0]) for y in (lo[1], hi[1]) for z in (lo[2], hi[2])])
        if (rel @ corners.T)[1].max() <= top:
            keep.append((p, rel))
    return mm, keep


def place(t, inst, pos, yaw):
    mm, det = inst
    return dressed(M(t), mm, det, T(*pos) @ R(yaw) @ S(*scale_of(mm)))


def wall_stack(t, sx, floors, pos, yaw, rng, top=None):
    """a module, the floors above it as the level stacks them; (pieces, top module, its pos, the module's offset out)"""
    pieces, out_total = [], 0.0
    pos = np.array(pos, float)
    for f in range(floors):
        inst = pick(t, sx, rng)
        if f + 1 == floors:
            inst = trim(t, inst)
        pieces += place(t, inst, pos, yaw)
        g = geom(t, inst[0])
        last = (t, inst[0], pos.copy())
        if f + 1 < floors:
            up, k, out = STACK[t]
            if top and f + 2 == floors and t.startswith("mid") and STACK[t][0] != top:
                up = top
            a = math.radians(yaw)
            pos = pos + np.array([math.sin(a) * out, k * g["s"][1], math.cos(a) * out])
            out_total += out
            t = up
    return pieces, last, out_total


def roof(cx, cz, w, d, y, rng, chimneys=1):
    """the slums' plank roof over w x d (x, z) at y: large wood panels a little askew, as the level lays them, chimneys"""
    out = []
    nx, nz = max(1, round(w / 12)), max(1, round(d / 12))
    pw, pd = w / nx, d / nz
    for i in range(nx):
        for k in range(nz):
            x, z = cx - w / 2 + (i + 0.5) * pw, cz - d / 2 + (k + 0.5) * pd
            yaw = rng.choice([0, 90, 180, -90]) + rng.uniform(-5, 5)
            sx, sz = (pw, pd) if abs(yaw) % 180 < 45 else (pd, pw)
            out.append(("city-slum-roof-woopanel-large-01", T(x, y + rng.uniform(-0.15, 0.15), z) @ R(yaw) @ S(sx * 1.04 / 23.41, 1.0, sz * 1.04 / 23.41)))
    for _ in range(chimneys):
        c = rng.choice(["city-slum-chimney-01", "city-slum-chimney-02"])
        x, z = cx + rng.uniform(-w / 3, w / 3), cz + rng.uniform(-d / 3, d / 3)
        out.append((c, T(x, y + 1.2, z) @ R(rng.uniform(0, 360)) @ S(1.12, 1.0, 1.12)))
    return out


def house(front, side, sx_f, sx_s, floors, rng, chimneys=1, at=(0, 0, 0), roofed=True, sides=None):
    """a house closed on its four sides: front and back modules of `front`, ends of `side`, each dressed
    as the game dresses it, `floors` high (a list per side: front, right, back, left), its plank roof"""
    fl = floors if isinstance(floors, (list, tuple)) else [floors] * 4
    gf, gs = geom(front, pick(front, sx_f, rng)[0]), geom(side, pick(side, sx_s, rng)[0])
    d_side = gf["hw"] + gs["in"] - 1.0
    d_front = gs["hw"] + gf["in"] - 1.0
    ax, ay, az = at
    walls = [(front, sx_f, (ax, ay, az + d_front), 0), (side, sx_s, (ax + d_side, ay, az), 90),
             (front, sx_f, (ax, ay, az - d_front), 180), (side, sx_s, (ax - d_side, ay, az), -90)]
    if sides:
        walls = [(sides[i] or w[0], w[1], w[2], w[3]) for i, w in enumerate(walls)]
    pieces, tops, outs = [], [], []
    for (t, sx, pos, yaw), n in zip(walls, fl):
        p, last, out = wall_stack(t, sx, n, pos, yaw, rng)
        pieces += p
        tops.append(last); outs.append(out)
    if roofed:
        # over the top floor, inside its walls
        t, m, pos = max(tops, key=lambda x: x[2][1])
        y = pos[1] + geom(t, m)["h"] + 0.2
        w = 2 * (d_side + min(outs[1], outs[3])) - 2
        d = 2 * (d_front + min(outs[0], outs[2])) - 2
        pieces += roof(ax, az, w, d, y, rng, chimneys)
    return pieces, (d_side, d_front)


def slab(t, floors, rng, top=None, ends=True, roofed=True, gap=4.5):
    """two modules back to back closed at their ends by the level's dividers (the slums' long blocks);
    gap: how far apart their backs are (about 0: a wall dressed on both faces)"""
    inst = pick(t, 0.8, rng)
    g = geom(t, inst[0])
    a = g["in"] + gap
    pieces = []
    tops = []
    for z, yaw in ((a, 0), (-a, 180)):
        p, last, _ = wall_stack(t, 0.8, floors, (0, 0, z), yaw, rng, top=top)
        pieces += p
        tops.append(last)
    y, h = 0.0, None
    if ends:
        # as the level closes its blocks: one divider a floor, 1.0 then 0.87 high
        for y, sy in [(0.4, 1.01), (12.07, 0.87)][:floors]:
            for x, yaw in ((g["hw"] - 1.0, 0), (-(g["hw"] - 1.0), 180)):
                pieces.append(("city-slum-facade-divider-12h-02", T(x, y, 0) @ R(yaw + rng.uniform(-6, 6)) @ S(0.8, sy, max(1.0, (2 * a + 2) / 11.09))))
    if roofed:
        t2, m2, pos = tops[0]
        yr = pos[1] + geom(t2, m2)["h"] + 0.2
        pieces += roof(0, 0, 2 * g["hw"] - 4, 2 * a, yr, rng, 2)
    return pieces


def lift(rx_center, k, radius, keep=None, drop=r"^$", center=None, height=4.0):
    """the level's own pieces around the k-th copy of rx_center (a cluster the level made), moved to the origin"""
    c = center if center is not None else L.of(rx_center)[k][1][:3, 3]
    out = []
    for p, m in L.copies:
        q = m[:3, 3]
        if np.hypot(q[0] - c[0], q[2] - c[2]) <= radius and -1.5 < q[1] - c[1] < height and (keep is None or re.search(keep, p)) and not re.search(drop, p):
            out.append((p, T(-c[0], -c[1], -c[2]) @ m))
    return out


def post(x, z, h, lean=(0, 0), y=0.0, yaw=0.0):
    """a wooden beam of the slums standing h m high (its long axis is its z)"""
    return ("city-woodbeam-small-01", T(x, y + h / 2, z) @ R(yaw) @ RZ(lean[0]) @ RX(lean[1] - 90) @ S(2.0, 1.3, h / 8.06))


R_ = {}
rng = random.Random(7)

# ---------------------------------------------------------------- buildings
R_["ctysluma-hut"] = dict(kind="building", desc="A one-floor slum house, about 20 m square, closed on its four sides",
                          pieces=house("bottom-12w-12h-01", "bottom-12w-12h-01", 0.8, 0.8, 1, rng)[0])
R_["ctysluma-tower"] = dict(kind="building", desc="A narrow slum house three floors high",
                            pieces=house("bottom-12w-12h-01", "bottom-12w-12h-01", 0.8, 0.8, 3, rng, chimneys=2)[0])
R_["ctysluma-townhouse"] = dict(kind="building", desc="A slum house of two floors, the upper one set back",
                                       pieces=house("bottom-24w-12h-01", "bottom-24w-12h-01", 0.8, 0.65, 2, rng)[0])
R_["ctysluma-big-house"] = dict(kind="building", desc="A wide slum house of two floors, doors on every side",
                                pieces=house("bottom-36w-12h-01", "bottom-36w-12h-01", 0.8, 0.8, 2, rng, chimneys=2)[0])
R_["ctysluma-long-house"] = dict(kind="building", desc="A long slum house, 36 m by 20 m, two floors",
                                 pieces=house("bottom-36w-12h-01", "bottom-12w-12h-01", 0.8, 0.8, 2, rng, chimneys=2)[0])
lh, (ds, df) = house("bottom-24w-12h-01", "bottom-24w-12h-01", 0.8, 0.65, 2, rng)
lh += house("bottom-12w-12h-01", "bottom-12w-12h-01", 0.8, 0.8, 1, rng, at=(ds + 7.5, 0, -df + 9.45))[0]
R_["ctysluma-l-house"] = dict(kind="building", desc="A two-floor slum house with a one-floor wing beside it", pieces=lh)
R_["ctysluma-block"] = dict(kind="building", desc="A long block of the slums, three floors, its ends closed",
                            pieces=slab("bottom-48w-12h-02", 2, rng, top="cap-36w-12h-01"))
# a row: three houses side by side, of 1, 3 and 2 floors
row = []
p, (ds, _) = house("bottom-12w-12h-01", "bottom-12w-12h-01", 0.8, 0.8, 1, rng, at=(-21, 0, 0)); row += p
p, _ = house("bottom-12w-12h-01", "bottom-12w-12h-01", 0.8, 0.8, 3, rng, at=(0, 0, 0)); row += p
p, _ = house("bottom-12w-12h-01", "bottom-12w-12h-01", 0.8, 0.8, 2, rng, at=(21, 0, 0)); row += p
R_["ctysluma-row-of-houses"] = dict(kind="building", desc="Three slum houses side by side: one, three and two floors", pieces=row)
# a ruin: the level's blasted fronts on a house left open to the sky, rubble inside
rng2 = random.Random(3)
ruin, _ = house("bottom-12w-12h-01", "bottom-12w-12h-01", 0.8, 0.8, [2, 1, 2, 1], rng2, roofed=False,
                sides=["bottom-12w-12h-01-BLASTED", None, None, "bottom-12w-12h-01-BLASTED"])
for i in range(4):
    a = rng2.uniform(0, 360)
    ruin.append(("city-slum-rubble-01", T(rng2.uniform(-5, 5), 0, rng2.uniform(-5, 5)) @ R(a) @ S(0.9, 1.1, 1.0)))
for i in range(8):
    ruin.append((rng2.choice(["city-slum-crater-rock-01", "city-slum-crater-rock-02"]),
                 T(rng2.uniform(-14, 14), 0, rng2.uniform(11, 16) * rng2.choice([-1, 1])) @ R(rng2.uniform(0, 360)) @ S(1.1, 1.0, 1.1)))
R_["ctysluma-ruined-house"] = dict(kind="building", desc="A slum house broken by the war: blasted fronts, no roof, rubble", pieces=ruin)

# ---------------------------------------------------------------- walls
def fortress(bays):
    out = []
    for b in range(bays + 1):
        z = b * 41.52
        out += [("city-slum-fortress-wall-column-bot", T(0, 0, z)), ("city-slum-fortress-wall-column-top", T(0, 0.01, z))]
        if b < bays:
            out += [("city-slum-fortress-wall-center-bot", T(-2.88, -18.06, z + 20.76)),
                    ("city-slum-fortress-wall-center-top", T(-2.85, 1.85, z + 20.76) @ S(1, 1, 1.12))]
            for dz in (10.26, 21.01, 31.35):
                out.append(("city-slum-fortress-wall-bump", T(-5.93, 23.44, z + dz) @ S(0.5, 0.78, 0.61)))
    return [(p, R(-90) @ m) for p, m in out]   # along x, its outer face to +z


R_["ctysluma-fortress-wall"] = dict(kind="wall", desc="One bay of Haven's fortress wall, 42 m long and 44 m high", pieces=fortress(1))
R_["ctysluma-fortress-wall-long"] = dict(kind="wall", desc="Three bays of Haven's fortress wall, 125 m long", pieces=fortress(3))
R_["ctysluma-wall-16m"] = dict(kind="wall", desc="A wall of the slums 16 m long and 12 m high, dressed on both faces",
                              pieces=slab("bottom-12w-12h-01", 1, random.Random(11), ends=False, roofed=False, gap=-0.6))
R_["ctysluma-wall-23m"] = dict(kind="wall", desc="A wall of the slums 23 m long, its arched doorways on both faces",
                              pieces=slab("bottom-24w-12h-01", 1, random.Random(12), ends=False, roofed=False, gap=-0.6))
R_["ctysluma-wall-44m"] = dict(kind="wall", desc="A long wall of the slums, 44 m, its ends closed",
                              pieces=slab("bottom-48w-12h-02", 1, random.Random(13), roofed=False, gap=-0.4))
fence = []
rng3 = random.Random(5)
for i in range(4):
    x = -13.65 + i * 9.1
    fence.append(post(x, 0, 3.4, lean=(rng3.uniform(-3, 3), rng3.uniform(-3, 3))))
    if i < 3:
        fence.append(("city-slum-railing-frame-01", T(x + 4.55, 1.55, 0) @ R(rng3.uniform(-2, 2)) @ RZ(rng3.uniform(-1.5, 1.5)) @ S(0.8)))
R_["ctysluma-railing-fence"] = dict(kind="wall", desc="A fence of the slums' balcony railings between leaning posts, 27 m", pieces=fence)

# ---------------------------------------------------------------- decor
R_["ctysluma-blast-crater"] = dict(kind="decor", desc="A blast crater of the slums: scorched ground, rocks and shards",
                                   pieces=lift("crater", 0, 13, keep=r"crater|scorch|rubble|bullet", center=np.array([1090.0, 7.0, 359.0])))
heap = []
rng4 = random.Random(9)
for i in range(3):
    heap.append(("city-slum-rubble-01", T(rng4.uniform(-3, 3), 0, rng4.uniform(-3, 3)) @ R(rng4.uniform(0, 360)) @ S(rng4.uniform(0.8, 1.1), rng4.uniform(0.9, 1.3), 1.0)))
for i in range(10):
    a, r = rng4.uniform(0, 2 * math.pi), rng4.uniform(4, 8)
    heap.append((rng4.choice(["city-slum-crater-rock-01", "city-slum-crater-rock-02", "city-slum-crater-shards-01"]),
                 T(r * math.cos(a), 0, r * math.sin(a)) @ R(rng4.uniform(0, 360)) @ S(1.0)))
R_["ctysluma-rubble-heap"] = dict(kind="decor", desc="A heap of rubble with broken stones around it", pieces=heap)
junk = []
barrel = lift("trashcan", 0, 2.2, keep=r"trashcan|beam|cattail")
rng5 = random.Random(4)
for x, z, a in ((0, 0, 0), (2.6, 1.2, 140), (-1.4, 2.8, 250)):
    junk += [(p, T(x, 0, z) @ R(a) @ m) for p, m in barrel]
for i in range(5):
    junk.append((rng5.choice(["city-slum-crater-rock-01", "city-slum-crater-rock-02"]), T(rng5.uniform(-3, 5), 0, rng5.uniform(-2, 5)) @ R(rng5.uniform(0, 360))))
junk.append(post(-3.0, -1.0, 4.5, lean=(18, 6)))
R_["ctysluma-burning-barrels"] = dict(kind="decor", desc="Three barrels with planks in them, stones and a leaning beam", pieces=junk)
lamp = [post(0, 0, 8.0, lean=(2, 0)), ("city-slum-lamp-01", T(0.25, 7.2, 0) @ R(180))]
R_["ctysluma-lamp-post"] = dict(kind="decor", desc="A slum lamp hung from a leaning wooden post, 8 m", pieces=lamp)
stall = [post(-4.5, -2, 4.5, (2, 0)), post(4.5, -2, 4.6, (-2, 1)), post(-4.5, 2.2, 3.4, (1, 0)), post(4.5, 2.2, 3.4, (0, -2)),
         ("city-slum-awning-rustymetal-01", T(0, 4.1, -2.4) @ RX(-14) @ S(0.8, 0.55, 0.75)),
         ("city-slum-trashcan-01", T(-3.2, 0, 0.6) @ S(1.0)),
         ("city-slum-roof-woodslats-01", T(0, 1.2, -2.2) @ S(0.8, 0.3, 0.35))]
R_["ctysluma-market-stall"] = dict(kind="decor", desc="A market stall: four posts, a rusty sheet roof, a plank counter", pieces=stall)
gantry = [post(-6, 0, 9.0, (1, 0)), post(6, 0, 9.0, (-1, 0)),
          ("city-woodbeam-small-01", T(0, 8.6, 0) @ R(90) @ S(2.0, 1.3, 1.65)),
          ("city-slum-hangsign-01", T(-2.5, 8.3, 0) @ S(1.24)), ("city-slum-hangsign-03", T(3.2, 8.3, 0) @ S(1.25, 1.6, 1.25))]
R_["ctysluma-sign-gantry"] = dict(kind="decor", desc="Two posts and a beam across a street, signs hanging from it", pieces=gantry)
line = [post(-7, 0, 7.0, (2, 0)), post(7, 0, 7.0, (-2, 1)),
        ("city-slum-clothesline-01", T(0, 3.2, 0) @ S(0.95, 0.75, 1.0))]
R_["ctysluma-clothesline"] = dict(kind="decor", desc="Washing hung between two posts, 14 m", pieces=line)
R_["ctysluma-raised-paving"] = dict(kind="decor", desc="A raised island of paving with grass at its edges",
                                    pieces=lift("raised-ground", 2, 13, keep=r"raised-ground|cattail|dirt-patch|pebbles"))

# ---------------------------------------------------------------- the second round: 17 more
rng6 = random.Random(21)
R_["ctysluma-hut-b"] = dict(kind="building", desc="A one-floor slum house, other fronts",
                            pieces=house("bottom-12w-12h-01", "bottom-12w-12h-01", 0.8, 0.8, 1, rng6)[0])
R_["ctysluma-house"] = dict(kind="building", desc="A one-floor slum house of the 24 m fronts, 30 m by 25 m",
                            pieces=house("bottom-24w-12h-01", "bottom-24w-12h-01", 0.8, 0.65, 1, rng6)[0])
R_["ctysluma-townhouse-tall"] = dict(kind="building", desc="A slum house of three floors, each set back",
                                     pieces=house("bottom-24w-12h-01", "bottom-24w-12h-01", 0.8, 0.65, 3, rng6, chimneys=2)[0])
R_["ctysluma-big-house-low"] = dict(kind="building", desc="A wide one-floor slum house, doors on every side",
                                    pieces=house("bottom-36w-12h-01", "bottom-36w-12h-01", 0.8, 0.8, 1, rng6, chimneys=2)[0])
R_["ctysluma-tower-b"] = dict(kind="building", desc="A narrow slum house three floors high, other fronts",
                              pieces=house("bottom-12w-12h-01", "bottom-12w-12h-01", 0.8, 0.8, 3, rng6, chimneys=2)[0])
R_["ctysluma-tall-tower"] = dict(kind="building", desc="A narrow slum tower four floors high",
                                 pieces=house("bottom-12w-12h-01", "bottom-12w-12h-01", 0.8, 0.8, 4, rng6, chimneys=1)[0])
R_["ctysluma-long-house-low"] = dict(kind="building", desc="A long one-floor slum house, 36 m by 20 m",
                                     pieces=house("bottom-36w-12h-01", "bottom-12w-12h-01", 0.8, 0.8, 1, rng6, chimneys=2)[0])
R_["ctysluma-block-low"] = dict(kind="building", desc="A long block of the slums, two floors, its ends closed",
                                pieces=slab("bottom-48w-12h-02", 2, random.Random(22)))
R_["ctysluma-block-plaster"] = dict(kind="building", desc="A long plastered block of the slums, two floors and a cornice",
                                    pieces=slab("bottom-48w-12h-01", 2, random.Random(23), top="cap-36w-12h-01"))
# four huts around a yard, their backs to it
yard = []
for (x, z, fl) in ((-14, -14, 1), (14, -14, 2), (14, 14, 1), (-14, 14, 1)):
    yard += house("bottom-12w-12h-01", "bottom-12w-12h-01", 0.8, 0.8, fl, rng6, at=(x * 1.6, 0, z * 1.6))[0]
R_["ctysluma-hamlet"] = dict(kind="building", desc="Four slum houses around a yard, 70 m across", pieces=yard)
R_["ctysluma-wall-16m-tall"] = dict(kind="wall", desc="A wall of the slums 16 m long and two floors high, dressed on both faces",
                                    pieces=slab("bottom-12w-12h-01", 2, random.Random(24), ends=False, roofed=False, gap=-0.6))
R_["ctysluma-wall-33m"] = dict(kind="wall", desc="A wall of the slums 33 m long, its doors on both faces",
                               pieces=slab("bottom-36w-12h-01", 1, random.Random(25), ends=False, roofed=False, gap=-0.6))
R_["ctysluma-fortress-wall-2-bays"] = dict(kind="wall", desc="Two bays of Haven's fortress wall, 83 m long", pieces=fortress(2))
fence2 = []
for i in range(7):
    x = -27.3 + i * 9.1
    fence2.append(post(x, 0, 3.4, lean=(rng3.uniform(-3, 3), rng3.uniform(-3, 3))))
    if i < 6:
        fence2.append(("city-slum-railing-frame-01", T(x + 4.55, 1.55, 0) @ R(rng3.uniform(-2, 2)) @ RZ(rng3.uniform(-1.5, 1.5)) @ S(0.8)))
R_["ctysluma-railing-fence-long"] = dict(kind="wall", desc="A fence of the slums' balcony railings between leaning posts, 55 m", pieces=fence2)
lamps = []
for i in range(3):
    lamps += [(p, T(i * 12.0, 0, 0) @ R(i * 7) @ m) for p, m in lamp]
R_["ctysluma-lamp-posts"] = dict(kind="decor", desc="Three slum lamps on leaning posts, 12 m apart", pieces=lamps)
market = []
for i, a in enumerate((0, 4, -3)):
    market += [(p, T(i * 11.0, 0, 0) @ R(a) @ m) for p, m in stall]
R_["ctysluma-market-row"] = dict(kind="decor", desc="Three market stalls side by side, 32 m", pieces=market)
R_["ctysluma-blast-crater-small"] = dict(kind="decor", desc="A smaller blast crater: scorched ground, rocks and shards",
                                         pieces=lift("crater", 0, 9, keep=r"crater|scorch|rubble|bullet", center=np.array([1107.0, 7.0, 304.0])))

if __name__ == "__main__":
    save(R_, recipes_path("ctysluma"))
    for k, v in R_.items():
        print(f"{k:36s} {v['kind']:9s} {len(v['pieces']):4d} pieces")
