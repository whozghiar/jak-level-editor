"""Haven's port (ctyport, Jak 3), with Jak II's port for what Jak 3's lacks: 42 prefabs.

    python recipes_port.py -> .cache/level-prefabs/recipes-port.json

The port is made of big single pieces (warehouse, hangar and shed fronts, tanks, sea towers, quays)
with their surroundings. region() takes a piece and what lies inside its own box, turned so that its
front faces +z; take() and lift2() lift a round cluster of Jak 3's or Jak II's port (the loading
towers are only in Jak II's). The fronts are open behind (the city's wall backs them in the game):
b2b() puts two back to back where a closed block is wanted. extras() then composes prefabs of the
set's own prefabs (a yard of tanks, a row of fronts, a quay with tanks)."""
from engine import *


def _read():
    """Jak 3's port; Jak II's port for the pieces Jak 3 lacks (its copies tagged "jak2")"""
    K = Kit([("jak3", "ctyport")])
    K2 = Kit([("jak2", "ctyport")])
    for p, b in K2.bounds.items():
        if p not in K.bounds:
            K.bounds[p] = b
            K.game_of[p] = ("jak2", "ctyport")
    K.copies += [(p, m, "jak2") for p, m, _ in K2.copies if K.game_of[p][0] == "jak2"]
    K.j2all, K.b2 = [(p, m) for p, m, _ in K2.copies], K2.bounds
    return K


K = cached("port", _read)



def region(p, m, front, margin=(2, 2, 2), keep=None, drop=r"^$", level="ctyport", ground=None, lo=None, hi=None):
    """the pieces whose origin lies in copy (p, m)'s own box (`margin` m around, or lo/hi in its axes),
    moved so that its front (`front`: +-0/+-2 axis, or 'x', '-x', 'z', '-z') faces +z, its middle at 0
    and `ground` (world y) at 0"""
    ax = {"x": 0, "-x": -10, "z": 2, "-z": -2}[front] if isinstance(front, str) else front
    v = m[:3, :3] @ np.eye(3)[{0: 0, -10: 0, 2: 2, -2: 2}[ax]] * (-1 if ax in (-10, -2) else 1)
    yaw = math.degrees(math.atan2(v[0], v[2]))
    inv = np.linalg.inv(m)
    blo, bhi = K.bounds[p]
    sc = scale_of(m)
    lo_ = blo - np.array(margin) / sc if lo is None else np.array(lo)
    hi_ = bhi + np.array(margin) / sc if hi is None else np.array(hi)
    out = []
    for q, mq, lv in K.copies:
        if level and lv != level:
            continue
        if keep and not re.search(keep, q) and q != p:
            continue
        if re.search(drop, q):
            continue
        loc = (inv @ np.append(mq[:3, 3], 1.0))[:3]
        if np.all(loc >= lo_) and np.all(loc <= hi_):
            out.append((q, mq))
    wlo, whi = K.box([(p, m)])
    c = (wlo + whi) / 2
    c[1] = wlo[1] if ground is None else ground
    to = R(-yaw) @ T(-c[0], -c[1], -c[2])
    return [(q, to @ mq) for q, mq in out]



def lift2(center, radius, keep=None, drop=r"^$", height=4.0, below=1.5, yaw=0.0):
    """lift() in Jak II's port (all its copies; shared pieces are built with Jak 3's same meshes),
    turned by -yaw"""
    c = np.asarray(center, float)
    out = []
    for p, m in K.j2all:
        q = m[:3, 3]
        if np.hypot(q[0] - c[0], q[2] - c[2]) <= radius and -below < q[1] - c[1] < height \
                and (keep is None or re.search(keep, p)) and not re.search(drop, p):
            out.append((p, R(-yaw) @ T(-c[0], -c[1], -c[2]) @ m))
    return out


def take(center, radius, keep=None, drop=r"^$", height=4.0, below=1.5, yaw=0.0, level="ctyport"):
    """lift() turned by -yaw (so the side facing `yaw` faces +z)"""
    return [(p, R(-yaw) @ m) for p, m in lift(K, center, radius, keep, drop, height, below, level)]



R_ = {"_level": "ctyport"}
JUNK = r"grease|ground-|crater|scorch|bullet|seawall|lilbridge|bigbridge|tower-cable|shard|fallen|huge-cable|bigpipe"


def add(name, kind, desc, pieces):
    R_[name] = dict(kind=kind, desc=desc, pieces=pieces)


def ground(pieces, rx=None):
    """moved so that the lowest point of the pieces matching rx (all by default) is at y 0"""
    lo, _ = K.box([(p, m) for p, m in pieces if rx is None or re.search(rx, p)])
    return [(p, T(0, -lo[1], 0) @ m) for p, m in pieces]


def centered(pieces, rx=None):
    lo, hi = K.box([(p, m) for p, m in pieces if rx is None or re.search(rx, p)])
    c = (lo + hi) / 2
    return [(p, T(-c[0], -lo[1], -c[2]) @ m) for p, m in pieces]


def nth(rx, i=0, level="ctyport"):
    return K.of(rx, level)[i]


# ---------------------------------------------------------------- warehouses, hangars, sheds
# the port's warehouses, hangars and sheds are fronts: open behind (the city's wall backs them)
def capped(pieces, top):
    return [(p, m) for p, m in pieces if K.corners(p, m)[:, 1].max() <= top]


def b2b(pieces, main_rx, gap=0.0):
    """two copies of a front back to back: a block closed on its long sides"""
    zmin = min(K.corners(p, m)[:, 2].min() for p, m in pieces if re.search(main_rx, p))
    one = [(p, T(0, 0, -zmin + gap / 2) @ m) for p, m in pieces]
    return one + [(p, R(180) @ m) for p, m in one]


WH = r"city-port-facade-100w-36h-02"
HG = r"city-port-facade-96w-36h-01"
SH = r"city-port-facade-100w-36h-01$"
wh = {i: capped(ground(region(*nth(WH, i), "x", lo=(-31, -3, -71), hi=(26, 80, 71), drop=JUNK)), 62) for i in (0, 2, 4)}
hg = {i: ground(region(*nth(HG, i), "x", lo=(-37, -2, -53), hi=(14, 70, 53), drop=JUNK)) for i in (0, 2)}
sh = ground(region(*nth(SH, 0), "x", lo=(-13, -2, -71), hi=(12, 60, 71), drop=JUNK))
add("ctyport-warehouse-front", "wall", "A warehouse front of the port, 165 m: five buttresses, four big doors under its roof. Front only: open behind, put it against a wall", wh[0])
add("ctyport-warehouse-front-b", "wall", "Another warehouse front of the port, its own lamps and pipes. Front only", wh[4])
add("ctyport-warehouse-front-c", "wall", "A warehouse front of the port's west wing, cables and lamps on its buttresses. Front only", wh[2])
add("ctyport-hangar-front", "wall", "An arched hangar front of the port, 110 m: two big doors under its curved roof. Front only: open behind", hg[0])
add("ctyport-shed-front", "wall", "The long shed of the port's end, 140 m, zigzag roof and three doors. Front only, put it against a wall", sh)
add("ctyport-warehouse-block", "building", "A warehouse block of the port: two warehouse fronts back to back, doors on both long sides", b2b(wh[0], WH))
add("ctyport-hangar-block", "building", "An arched hangar block: two hangar fronts back to back, doors on both sides", b2b(hg[0], HG))
add("ctyport-shed-block", "building", "A long shed block: two shed fronts back to back, doors on both sides", b2b(sh, SH))
# a hangar and its quay, as the port has them
p, m = nth(HG, 0)
add("ctyport-hangar-dock", "wall", "An arched hangar front on its quay, the sea wall and bumpers in front. Front only",
    ground(region(p, m, "x", lo=(-37, -12, -53), hi=(45, 70, 53), drop=r"grease|ground-|crater|scorch|bullet|lilbridge|bigbridge|tower-cable|shard|fallen|huge-cable|bigpipe"), HG))

# ---------------------------------------------------------------- tanks
p, m = nth(r"tank-backing", 2)
add("ctyport-tank-bay", "building", "An alcove of riveted plates holding two round tanks on their legs, pipes and red lights",
    ground(region(p, m, "z", lo=(-18, -2, -4), hi=(18, 32, 22), drop=JUNK)))
p, m = nth(r"tank-backing", 0)
add("ctyport-dome-tank-bay", "building", "An alcove of riveted plates under a great round tank on its girders, pipes around",
    capped(ground(region(p, m, "z", lo=(-18, -2, -4), hi=(18, 48, 26), drop=JUNK)), 36.5))
add("ctyport-big-tank", "decor", "A great round tank of the port on its four tapered girders, 30 m",
    ground(take((725.1, 15.0, 1421.8), 16, keep=r"bigtank|girder-tapered", height=60, below=2)))
add("ctyport-twin-tanks", "decor", "Two round tanks of the port on their legs, with their pipes and red lights",
    ground(take((270.7, 10, 1335), 11, keep=r"smalltank|beam-large|smallpipe|redlight", height=30, below=12, yaw=-9.3 + 180)))
add("ctyport-blasted-tank", "decor", "A round tank of the port burst open, 15 m",
    ground(take((774, 5, 1241), 14, keep=r"smalltank|crater|broken|scorch", height=20, below=3)))

# ---------------------------------------------------------------- the sea towers
TOWER = (48.2, 7.7, 1748.1)
tower = take(TOWER, 42, drop=r"tower-cable|seawall|bigbridge|knuckle|grease", height=120, below=1)
add("ctyport-sea-tower", "building", "A tower of the port's sea islands, 100 m: four stacked walls, balconies, landing lights", tower)
low = [(p, m) for p, m in tower if K.corners(p, m)[:, 1].max() < 66]
add("ctyport-sea-tower-low", "building", "The lower half of a sea tower, 58 m: its base, walls and the balcony ring", low)
island = take(TOWER, 66, keep=r"seawall", height=10, below=12)
add("ctyport-round-quay", "wall", "The round quay of a sea island, 130 m across, its bumpers all around", ground(island))
add("ctyport-sea-tower-island", "building", "A sea tower on its round island, 130 m across and 110 m high",
    ground(tower + island))

# ---------------------------------------------------------------- quays and sea walls
QUAY = r"seawall|buldge|riser"
qs = K.of(r"city-port-seawall-section-basic-02$")
q1 = [x for x in qs if abs(x[1][0, 3] + 91.7) < 1][0]
add("ctyport-quay", "wall", "A section of the port's quay, 40 m: its paving, the sea wall and its bumpers",
    region(*q1, "x", lo=(-52, -9, -20.3), hi=(12, 6, 20.6), keep=QUAY, ground=q1[1][1, 3] + 3.9))
add("ctyport-quay-long", "wall", "Three sections of the port's quay, 110 m, gently curved as the port is",
    region(*q1, "x", lo=(-60, -9, -58), hi=(16, 6, 58), keep=QUAY, ground=q1[1][1, 3] + 3.9))
r1 = K.of(r"seawall-section-basic-flat2down-02$")[0]
add("ctyport-quay-ramp", "wall", "A quay section sloping down to the lower quay, with its sea wall",
    region(*r1, "x", lo=(-52, -12, -21), hi=(12, 10, 21), keep=QUAY))
ring = take(TOWER, 66, keep=r"seawall", height=10, below=12)
arc = [(p, m) for p, m in ring if math.degrees(math.atan2(m[0, 3], m[2, 3])) > 100 or math.degrees(math.atan2(m[0, 3], m[2, 3])) < -100]
add("ctyport-quay-curve", "wall", "A curved quay of the port's islands, a quarter turn with its bumpers", centered(arc))

# ---------------------------------------------------------------- bridges
add("ctyport-big-bridge", "wall", "The bridge between the sea towers, 150 m, three spans on their piers",
    ground(take((192.2, 8, 1748), 80, keep=r"bigbridge", height=20, below=30), r"bigbridge-section"))
b1 = K.of(r"bigbridge-section")[1]
add("ctyport-big-bridge-span", "wall", "One span of the port's big bridge with its two piers, 60 m",
    ground(take((-153.1, 4.0, 1630.8), 34, keep=r"bigbridge", height=20, below=30, yaw=-19.4), r"bigbridge-section"))

# ---------------------------------------------------------------- the wreck of the palace
add("ctyport-palace-wreck", "decor", "The palace's fallen supports and shards, crashed on the port's quay",
    ground(take((197, 20, 1190), 42, keep=r"fallen|shard|palace", height=80, below=20)))
add("ctyport-smashed-wall", "decor", "A wall smashed by the palace's fall, its plates and beams hanging",
    ground(take((225, 8, 1235), 18, keep=r"smashed|beam-large|palace|smallpipe", height=50, below=5)))
add("ctyport-blast-craters", "decor", "Blast craters in the quay's plates", ground(take((735, 5, 1317), 16, keep=r"crater|scorch|broken", height=5, below=3)))

# ---------------------------------------------------------------- machinery
add("ctyport-pipe-tower", "decor", "The port's big pipes climbing a wall plate on their rings",
    ground(take((667, 20, 1670), 14, keep=r"bigpipe|facade-basic-02|beam-large", height=30, below=30)))
add("ctyport-smokestack", "decor", "A smokestack of the port with its girders and pipes",
    ground(take((504.7, 60, 1445.7), 9, keep=r"smokestack|girder|metalbeam|smallpipe", height=60, below=5)))
add("ctyport-antennas", "decor", "Three radio masts of the port's roofs, 20 m",
    ground(take(nth(r"antenae-0")[1][:3, 3], 12, keep=r"antenae", height=30, below=5)))

# ---------------------------------------------------------------- Jak II's loading towers
lt = [x for x in K.of(r"loading-tower", "jak2")]
p, m = lt[0]
add("ctyport-loading-tower", "building", "A loading tower of Jak II's port, 98 m: its lattice crane top, winch and corner pillars",
    ground(lift2(m[:3, 3], 26, height=90, below=2, yaw=yaw_of(m), drop=r"grease|seawall|overhead")))
p, m = lt[1]
add("ctyport-loading-tower-b", "building", "Another loading tower of Jak II's port, 59 m, without the lattice top: its signs and pipes",
    ground(lift2(m[:3, 3], 26, height=90, below=2, yaw=yaw_of(m), drop=r"grease|seawall|overhead")))


# ---------------------------------------------------------------- second round
# a warehouse front on its quay
p, m = nth(WH, 2)
add("ctyport-warehouse-front-on-quay", "wall", "A warehouse front of the port on its quay, the sea wall and bumpers in front. Front only",
    capped(ground(region(p, m, "x", lo=(-31, -12, -71), hi=(70, 80, 71), drop=r"grease|ground-|crater|scorch|bullet|lilbridge|bigbridge|tower-cable|shard|fallen|huge-cable|bigpipe"), WH), 62))
R_["ctyport-hangar-front-on-quay"] = R_.pop("ctyport-hangar-dock")
r2 = K.of(r"seawall-section-basic-down2flat-02$")[0]
add("ctyport-quay-ramp-up", "wall", "A quay section climbing from the lower quay, with its sea wall",
    region(*r2, "x", lo=(-52, -12, -21), hi=(12, 10, 21), keep=QUAY))
add("ctyport-quay-very-long", "wall", "Five sections of the port's quay, 180 m, gently curved as the port is",
    region(*q1, "x", lo=(-62, -9, -96), hi=(20, 6, 96), keep=QUAY, ground=q1[1][1, 3] + 3.9))
add("ctyport-big-bridge-curved", "wall", "The port's big bridge from the quay to the sea towers, 200 m, curving on its piers",
    ground(take((-111, 4, 1655), 105, keep=r"bigbridge", height=20, below=30, yaw=-24), r"bigbridge-section"))
p, m = K.of(r"loading-tower", "jak2")[2]
add("ctyport-loading-tower-c", "building", "A loading tower of Jak II's port by the warehouses, 58 m",
    ground(lift2(m[:3, 3], 26, height=90, below=2, yaw=yaw_of(m), drop=r"grease|seawall|overhead")))
p, m = nth(r"tank-backing", 4)
add("ctyport-tank-bay-b", "building", "An alcove of riveted plates at the port's end, a round tank on its legs beside a burst one",
    ground(region(p, m, "z", lo=(-18, -2, -4), hi=(18, 32, 22), drop=JUNK)))
tb = [(p, m) for p, m in K.j2all if "tank-backing" in p and abs(m[0, 3] - 676) < 2][0]
inv = np.linalg.inv(tb[1])
yaw = math.degrees(math.atan2(*(tb[1][:3, :3] @ np.array([0, 0, 1.0]))[[0, 2]]))
near = [(p, mm) for p, mm in K.j2all if np.all(np.abs((inv @ np.append(mm[:3, 3], 1))[:3] - np.array([0, 15, 9])) < np.array([18, 17, 13]))
        and not re.search(r"grease|ground-|seawall|bigpipe", p)]
add("ctyport-tank-bay-c", "building", "An alcove of riveted plates of Jak II's port, two round tanks on saw-shaped girders",
    centered([(p, R(-yaw) @ mm) for p, mm in near], r"tank-backing"))
add("ctyport-ground-pipe", "decor", "A big pipe of the port on its two ground supports, 40 m",
    ground(take((-172.6, 5.3, 1449.8), 22, keep=r"bigpipe", height=10, below=2, yaw=-36.7)))
add("ctyport-fallen-cable", "decor", "A huge cable of the fallen palace plunging into the ground, its clamps around",
    ground(take((405, 10, 1490), 28, keep=r"huge-cable", height=30, below=25, yaw=166)))
for k in ["ctyport-round-quay", "ctyport-smashed-wall", "ctyport-blast-craters", "ctyport-pipe-tower", "ctyport-smokestack"]:
    R_.pop(k)

# ---------------------------------------------------------------- third round
def no_floating(pieces, front=23.0, above=25.0):
    """without what hangs over the street in front of a front (the gantries of the port's cables)"""
    return [(p, m) for p, m in pieces if not (K.corners(p, m)[:, 1].min() > above and K.corners(p, m)[:, 2].max() > front)]


R_["ctyport-warehouse-front-on-quay"]["pieces"] = [(p, m) for p, m in no_floating(R_["ctyport-warehouse-front-on-quay"]["pieces"])
                                                   if not re.search(r"girder-sawshaped", p)]
R_["ctyport-tank-bay-c"]["pieces"] = capped(R_["ctyport-tank-bay-c"]["pieces"], 33)
R_["ctyport-dome-tank-bay"]["pieces"] = capped(ground(region(*nth(r"tank-backing", 0), "z", lo=(-18, -2, -4), hi=(18, 48, 26), drop=JUNK)), 38.5)
for k in ["ctyport-warehouse-front-c", "ctyport-loading-tower-c", "ctyport-fallen-cable", "ctyport-warehouse-block", "ctyport-hangar-block", "ctyport-shed-block"]:
    R_.pop(k)
add("ctyport-warehouse-front-c", "wall", "A warehouse front of the port's west wing, pipes running along its buttresses. Front only",
    no_floating(capped(ground(region(*nth(WH, 3), "x", lo=(-31, -3, -71), hi=(26, 80, 71), drop=JUNK)), 62)))

# ---------------------------------------------------------------- fourth round
def keep_box(pieces, xr=None, keep_rx=r"$^"):
    return [(p, m) for p, m in pieces if re.search(keep_rx, p) or xr is None
            or (K.corners(p, m)[:, 0].min() > xr[0] and K.corners(p, m)[:, 0].max() < xr[1])]


R_["ctyport-warehouse-front-on-quay"]["pieces"] = no_floating(keep_box(R_["ctyport-warehouse-front-on-quay"]["pieces"], (-76, 76), QUAY), 23.0, 6.0)
# the dome tank: its sphere whole, without the pipes climbing to the roof above it
dome = ground(region(*nth(r"tank-backing", 0), "z", lo=(-18, -2, -4), hi=(18, 48, 26), drop=JUNK))
top = max(K.corners(p, m)[:, 1].max() for p, m in dome if "bigtank" in p)
R_["ctyport-dome-tank-bay"]["pieces"] = [(p, m) for p, m in dome if "bigtank" in p or K.corners(p, m)[:, 1].max() <= top + 0.6]
R_["ctyport-tank-bay-c"]["pieces"] = [(p, m) for p, m in R_["ctyport-tank-bay-c"]["pieces"]
                                      if "tank-backing" in p or K.corners(p, m)[:, 1].min() < 20]
# a dock front of bays (buttress, recess, door) as the warehouses repeat them every 23.8 m
wb = R_["ctyport-warehouse-front-b"]["pieces"]
BAY = r"support-facade|basic-02-inner|bigdoor-02|inside-arch|arch-teeth|lamp-enlongated|wall-stain|blotch|decal"
bay = [(p, T(11.85, 0, 0) @ m) for p, m in wb if re.search(BAY, p) and -23.4 <= m[0, 3] < -0.6 and "support-facade" not in p]
post = [(p, T(0.1, 0, 0) @ m) for p, m in wb if "support-facade" in p and abs(m[0, 3] + 0.1) < 1]


def dock_front(n):
    out = []
    for i in range(n):
        dx = (i - (n - 1) / 2) * 23.8
        out += [(p, T(dx, 0, 0) @ m) for p, m in bay]
        out += [(p, T(dx + 11.9, 0, 0) @ m) for p, m in post]
    out += [(p, T(-(n - 1) / 2 * 23.8 - 11.9, 0, 0) @ m) for p, m in post]
    return ground(out)


for n, word in [(1, "one bay"), (2, "two bays"), (3, "three bays"), (4, "four bays")]:
    add(f"ctyport-dock-front-{n}-bay{'s' if n > 1 else ''}", "wall",
        f"A dock front of the port, {word} of 23.8 m: curved buttresses, recessed big doors under their arches, 34 m high. Front only", dock_front(n))


def b2b_front(pieces):
    """a dock front and its copy turned back to back: a wall dressed on both faces"""
    zmin = min(K.corners(p, m)[:, 2].min() for p, m in pieces if "basic-02-inner" in p)
    one = [(p, T(0, 0, -zmin) @ m) for p, m in pieces]
    return one + [(p, R(180) @ m) for p, m in one]


for n, word in [(2, "two bays"), (3, "three bays")]:
    add(f"ctyport-dock-wall-{n}-bays", "wall",
        f"A thick dock wall of the port, {word}: buttresses and big doors on both faces, 34 m high", b2b_front(dock_front(n)))
tbk = [(p, m) for p, m in K.j2all if "tank-backing" in p and abs(m[0, 3] - 655.7) < 1][0][1]
add("ctyport-twin-tanks-b", "decor", "Two round tanks of Jak II's port on their legs and Y-shaped feet, pipes and red lights",
    ground(lift2((648.8, 4.3, 1869.7), 14, keep=r"smalltank|beam-large-01|girder-y|smallpipe|redlight", height=25, below=2, yaw=yaw_of(tbk))))
add("ctyport-sea-tower-island-low", "building", "The lower half of a sea tower on its round island, 130 m across and 60 m high",
    ground(low + island))


# ---------------------------------------------------------------- fifth round: closed dock buildings, corners, yards, the roofed towers
def side(n):
    """n dock bays facing +z, a buttress at each end and between them, the wall's middle at z 0"""
    out = []
    for i in range(n):
        out += [(p, T((i - (n - 1) / 2) * 23.8, 0, -1.2) @ m) for p, m in bay]
    for i in range(n + 1):
        out += [(p, T((i - n / 2) * 23.8, 0, -1.2) @ m) for p, m in post]
    return out


def sides(walls):
    """dock walls [(n bays, matrix)] put together, grounded and centred"""
    return centered([(p, M @ m) for n, M in walls for p, m in side(n)])


def dock_ring(n, k):
    """a closed dock building: n bays front and back, k at the ends; the buttresses of two walls
    meeting at each corner"""
    W, D = n * 23.8, k * 23.8
    return sides([(n, T(0, 0, D / 2)), (n, R(180) @ T(0, 0, D / 2)), (k, R(90) @ T(0, 0, W / 2)), (k, R(-90) @ T(0, 0, W / 2))])


def region2(p, m, lo, hi, ground_y, drop=JUNK):
    """region() in Jak II's port (all its copies), lo/hi in the copy's own axes, its front (+z) kept"""
    inv = np.linalg.inv(m)
    out = [(q, mq) for q, mq in K.j2all if not re.search(drop, q)
           and np.all((inv @ np.append(mq[:3, 3], 1.0))[:3] >= lo) and np.all((inv @ np.append(mq[:3, 3], 1.0))[:3] <= hi)]
    yaw = yaw_of(m)
    wlo, whi = K.box(out)
    c = (wlo + whi) / 2
    return [(q, R(-yaw) @ T(-c[0], -ground_y, -c[2]) @ mq) for q, mq in out]


OVH = r"facade-overhang-structure-01"
ovh = nth(OVH, 0)
o2 = [(p, m) for p, m in K.j2all if re.search(OVH, p) and abs(m[0, 3] - 637.3) < 1][0]
add("ctyport-dock-block", "building", "A closed dock building of the port, 71 x 48 m and 34 m high: three bays front and back, two at its ends, curved buttresses and big doors all around",
    dock_ring(3, 2))
add("ctyport-dock-house", "building", "A small closed dock house of the port, 24 x 24 m and 34 m high: one bay with its big door on each side, a buttress at each corner",
    dock_ring(1, 1))
add("ctyport-dock-hall", "building", "A long closed dock hall of the port, 119 x 24 m: five bays on its long sides, one at each end",
    dock_ring(5, 1))
add("ctyport-dock-front-corner", "wall", "A street corner of the port's docks: two bays on each face, a buttress where they meet. Front only, open behind",
    sides([(2, T(0, 0, 23.8)), (2, R(90) @ T(0, 0, 23.8))]))
add("ctyport-dock-front-yard", "wall", "A loading yard of the port: three dock bays at the back, two on each side, facing in around the yard. Front only, open behind",
    sides([(3, T(0, 0, -23.8)), (2, R(90) @ T(0, 0, -35.7)), (2, R(-90) @ T(0, 0, -35.7))]))
add("ctyport-twin-towers", "building", "Two roofed towers of the port on their stilts, joined high up, 180 m: tiered green roofs, round windows, antennas, pipes (the stilts go 56 m under the quay)",
    region(*ovh, "z", margin=(4, 4, 4), drop=JUNK, ground=8.0))
add("ctyport-roof-hall", "building", "A hall of Jak II's port on stilts, 160 x 90 m: two rows of roofed towers facing each other, tiered green roofs (the stilts go under the quay)",
    region2(*o2, np.array([-87, -90, -95]), np.array([88, 66, 20]), 5.0))
def in_row(names, gap=0.0):
    """the prefabs side by side along x, their fronts (+z) in line"""
    out, x = [], 0.0
    for n in names:
        lo, hi = K.box(R_[n]["pieces"])
        out += [(p, T(x - lo[0], -lo[1], -hi[2]) @ m) for p, m in R_[n]["pieces"]]
        x += hi[0] - lo[0] + gap
    return centered(out)


add("ctyport-tank-row", "wall", "A row of three tank alcoves of the port, 140 m: riveted plates, round tanks on their legs and girders, pipes and red lights. Front only",
    in_row(["ctyport-tank-bay", "ctyport-tank-bay-c", "ctyport-tank-bay-b"], -2.0))
q = R_["ctyport-quay"]["pieces"]
add("ctyport-jetty", "wall", "A jetty of the port: two quay sections back to back, their sea walls and bumpers on both sides, 40 m long",
    b2b(q, r"seawall-section-basic-02$"))


def dedupe(pieces):
    seen, out = set(), []
    for p, m in pieces:
        k = (p, tuple(np.round(m, 2).ravel()))
        if k not in seen:
            seen.add(k); out.append((p, m))
    return out


for v in R_.values():
    if isinstance(v, dict):
        v["pieces"] = dedupe(v["pieces"])


def extras(kit, box, moved):
    """compositions of the set's own prefabs, added once the first ones were seen in the editor"""
    lh, hh = box("ctyport-hangar-front")
    ls, hs = box("ctyport-shed-front")
    lq, hq = box("ctyport-quay")
    top = hq[1] - lq[1]
    return {
        "ctyport-tank-yard": {"kind": "decor", "desc": "A yard of the port's tanks: the great sphere, two twin tanks, a ground pipe",
                              "pieces": moved("ctyport-big-tank", T(0, 0, 0)) + moved("ctyport-twin-tanks", T(42, 0, -6))
                              + moved("ctyport-twin-tanks-b", T(42, 0, 16) @ R(180)) + moved("ctyport-ground-pipe", T(20, 0, 30))},
        "ctyport-dock-row-front": {"kind": "wall", "desc": "The arched hangar and the long shed side by side, 250 m of port fronts (front only)",
                                   "pieces": moved("ctyport-hangar-front", T(-(hs[0] - ls[0]) / 2 - 2, 0, 0))
                                   + moved("ctyport-shed-front", T((hh[0] - lh[0]) / 2 - 2, 0, 0))},
        "ctyport-quay-with-tanks": {"kind": "decor", "desc": "A quay section with twin tanks standing on its paving",
                                    "pieces": moved("ctyport-quay", T(0, 0, 0)) + moved("ctyport-twin-tanks", T(-6, top - 0.2, -8))
                                    + moved("ctyport-twin-tanks-b", T(8, top - 0.2, 10) @ R(90))},
    }


if __name__ == "__main__":
    save_set({k: v for k, v in R_.items() if not k.startswith("_")}, K, recipes_path("port"))
    for k, v in R_.items():
        if k.startswith("_"):
            continue
        lo, hi = K.box(v["pieces"]) if v["pieces"] else (np.zeros(3), np.zeros(3))
        print(f"{k:28s} {v['kind']:9s} {len(v['pieces']):4d} pieces size {(hi - lo).round(1)} lo {lo.round(1)}")
    print(len(R_) - 1 + len(compose_saved(recipes_path("port"), extras)), "prefabs")
