"""Haven City's Main Town in Jak II (ctygenb, the markets ctymarka/ctymarkb, ctygenc): 41 prefabs.

    python recipes_maintown.py -> .cache/level-prefabs/recipes-maintown.json

- ctygenb's metal blocks: its facade modules dressed by the game, back to back (as the level pairs
  them), a corner joint closing each end (block()); its tall facades with their corner joints (front
  only) and its square houses, where the level has them.
- The markets: halls, arcades and pavilions of stalls (mk_row) made as the level makes its rows: an
  end cap, back-to-back units, the cap turned round at the other end, the roof's two slopes and
  ridge knobs laid along. Their umbrellas and the raised road over them (skyway) are lifted from
  the level.
- ctygenc's great glass hall. ctygena and ctygenc's other buildings are part of the levels' ground
  mesh (tfrag), not pieces, so they cannot be taken.
extras() then adds banners and lamps and composes squares and rows of the set's own prefabs."""
from engine import *


# ---------------------------------------------------------------- helpers
def rigid(m):
    """m without its scale (a frame)"""
    r = np.array(m, float).copy()
    r[:3, :3] = r[:3, :3] / scale_of(r)
    return r


def box_lift(kit, M, lo, hi, level=None, keep=None, drop=r"^$", max_size=100.0):
    """the level's pieces whose origin lies in the box lo..hi of frame M, moved into that frame"""
    F = rigid(M)
    inv = np.linalg.inv(F)
    lo, hi = np.asarray(lo, float), np.asarray(hi, float)
    out = []
    for p, m, lv in kit.copies:
        if level and lv != level:
            continue
        if (keep and not re.search(keep, p)) or re.search(drop, p):
            continue
        r = inv @ m
        q = r[:3, 3]
        if np.all(q >= lo) and np.all(q <= hi) and float(np.max(kit.size(p, m))) < max_size:
            out.append((p, r))
    return out


def moved(pieces, M):
    return [(p, M @ m) for p, m in pieces]


def grounded(kit, pieces):
    """the pieces with their lowest point at y 0, centered on x z"""
    lo, hi = kit.box(pieces)
    return moved(pieces, T(-(lo[0] + hi[0]) / 2, -lo[1], -(lo[2] + hi[2]) / 2))


# ---------------------------------------------------------------- the market's rows
MK_DROP = r"ground-blotch|border-rocks|ground-border|wall-blotch|ind-wall-stain|roof-16w-01|roof-topknob|wire-01|ball-light|hangsign|redlight|highway"


def mk_find(kit, rx, x, z):
    return [m for p, m in kit.of(rx) if abs(m[0, 3] - x) < 1 and abs(m[2, 3] - z) < 1][0]


def mk_row(kit, cap, units, roof_src, knob_src, cap_w=8.7, seed=1):
    """a closed market row: an end cap, back-to-back units ((front facade matrix, 16 or 8 for its
    width)), the cap turned round at the other end; roofs and ridge knobs laid along it as the level
    lays them. Pitches measured in the level: cap-16w 19.5, cap-8w 14.0, 16w-16w 24.5, 8w-8w 14.8,
    16w-8w 20.4"""
    pitch = {(0, 16): 19.5, (0, 8): 14.0, (16, 16): 24.5, (8, 8): 14.8, (16, 8): 20.4, (8, 16): 20.4}
    half = {16: 12.25, 8: 7.4}
    units = [u if isinstance(u, tuple) else (u, 16) for u in units]
    own = lambda ps: [(p, m) for p, m in ps if not re.search("roof|facade-new|joint|gapfill", p) or -21.5 < m[2, 3] < 3.5]   # not a crossing row's
    out = own(box_lift(kit, cap, (-11, -2, -28), (cap_w, 20, 10), drop=MK_DROP))
    x, prev = 0.0, 0
    for u, w in units:
        x += pitch[(prev, w)]
        sl = own(box_lift(kit, u, (-half[w], -2, -28), (half[w], 20, 10), drop=MK_DROP))
        out += moved(sl, T(x, 0, 0))
        prev = w
    L = x + (pitch[(0, prev)] if units else 2 * cap_w)
    back = own(box_lift(kit, cap, (-11, -2, -28), (cap_w, 20, 10), drop=MK_DROP))
    out += moved(back, T(L, 0, -17.9) @ R(180))
    # roofs: both slopes, from the first cap's to the last's
    rf, rb = roof_src
    n = max(1, int(math.ceil((L - 19.2) / 17.5)) + 1)
    for k in range(n):
        xr = 9.6 + (L - 19.2) * (k / (n - 1) if n > 1 else 0.5)
        out.append(("city-mark-roof-16w-01", T(xr, 0, 0) @ rf))
        out.append(("city-mark-roof-16w-01", T(xr, 0, 0) @ rb))
    nk = max(1, int(round((L - 11.4) / 15.0)) + 1)
    for k in range(nk):
        xk = 5.7 + (L - 11.4) * (k / (nk - 1) if nk > 1 else 0.5)
        out.append(("city-mark-roof-topknob-01", T(xk, 0, 0) @ knob_src))
    return out, L


def groups_of(kit, rx, r=6.0, level=None):
    """the copies of rx grouped where the level puts them together (chains within r m), biggest first"""
    pts = kit.of(rx, level)
    lab = list(range(len(pts)))
    def root(i):
        while lab[i] != i:
            i = lab[i]
        return i
    for i in range(len(pts)):
        for j in range(i):
            if np.linalg.norm(pts[i][1][:3, 3] - pts[j][1][:3, 3]) < r:
                lab[root(i)] = root(j)
    g = collections.defaultdict(list)
    for i, x in enumerate(pts):
        g[root(i)].append(x)
    return sorted(g.values(), key=len, reverse=True)


# ---------------------------------------------------------------- the levels
GENB_MODS = r"^city-facade-new-(24|48)h-48w-0\d$|^city-new-corner-joint|^city-facade-new-SIDE|^city-36x48x24"
GENB_SKIP = r"^city-facade-new|^city-new-corner|^city-36x|^city-40-40|ground|canal|seamcover|city-step|dirt"


def _read():
    """KB: ctygenb's metal blocks, D: their facade modules dressed; KM: the markets; KR: the rest of
    Main Town; ROOF: a market row's two roof slopes and its ridge knob, at x 0"""
    KB = Kit([("jak2", "ctygenb")])
    D = KB.dressings(GENB_MODS, skip=GENB_SKIP, margin=2.0)
    # the modules' fronts as measured with all of ctygenb's block modules (the recipes were tuned on them)
    KB.dressings(GENB_MODS.replace("^city-36x48x24", "^city-36x|^city-40-40"), skip=GENB_SKIP, margin=2.0)
    KM = Kit([("jak2", "ctymarka"), ("jak2", "ctymarkb")])
    KR = Kit([("jak2", "ctygena"), ("jak2", "ctygenc"), ("jak2", "ctymarka"), ("jak2", "ctymarkb")])
    cap = mk_find(KM, r"^city-mark-facade-new-end-16w-8h-01$", 716, 659)
    row = box_lift(KM, cap, (-11, -2, -28), (84, 30, 10))
    rf = [m for p, m in row if p == "city-mark-roof-16w-01" and abs(m[0, 3] - 9.6) < 0.2 and m[2, 3] > 0][0]
    rb = [m for p, m in row if p == "city-mark-roof-16w-01" and abs(m[0, 3] - 9.9) < 0.2 and m[2, 3] < -10][0]
    kn = [m for p, m in row if p == "city-mark-roof-topknob-01" and abs(m[0, 3] - 5.7) < 0.5][0]
    return KB, D, KM, KR, (T(-rf[0, 3], 0, 0) @ rf, T(-rb[0, 3], 0, 0) @ rb, T(-kn[0, 3], 0, 0) @ kn)


KB, D, KM, KR, ROOF = cached("maintown", _read)

# one kit for the export: every piece's game and level
K = KB
for k in (KM, KR):
    for p in k.bounds:
        if p not in K.bounds:
            K.bounds[p] = k.bounds[p]; K.game_of[p] = k.game_of[p]

R_ = {"_level": "ctygenb"}


def trimmed(D, kit, margin=1.5):
    """each module's details without what reaches past its ends (a neighbour's roof plates and
    windows) and without the street's pipes lying on the ground"""
    out = {}
    for mod, insts in D.items():
        fi, s, wi = kit.frame(mod)
        lo, hi = kit.bounds[mod]
        out[mod] = []
        for mm, det in insts:
            keep = []
            for p, rel in det:
                c = kit.corners(p, rel)
                if c[:, wi].min() < lo[wi] - margin or c[:, wi].max() > hi[wi] + margin:
                    continue
                if "tinypipe" in p and rel[1, 3] < 1.0:
                    continue
                keep.append((p, rel))
            out[mod].append((mm, keep))
    return out


D = trimmed(D, KB)

# ---------------------------------------------------------------- Main Town's metal blocks (ctygenb)
# what the dressing gathers from the street or a neighbour
DROP_G = (r"facade-wall-32x64|stickout-sign|street-lamp|gen-wire|mark-wire|wire-transformer|canal|bridge|"
          r"groundlamp|ground-vent|beam-tapered|support-24|roof-structure|facade-new-SIDE|dirt|decal-0")
F24 = "city-facade-new-24h-48w-0%s"
J24, J48 = "city-new-corner-joint-24h-12w-01", "city-new-corner-joint-48h-12w-01"
GAP = {"1": -0.3, "3": -0.3}


def block(types, seed, caps=J24, gaps=None):
    """facades back to back (each front out, as the level pairs them), units along x 4.8 m into
    each other, the level's corner joint closing each end"""
    C = Composer(KB, D, seed=seed)
    out, x, prev = [], 0.0, None
    for i, t in enumerate(types):
        mod = F24 % t
        g = KB.geom(mod, C.pick(mod)[0])
        if prev is not None:
            x += prev + g["hw"] - 4.8
        a = g["in"] + (gaps or GAP)[t]
        for z, yaw in ((a, 0), (-a, 180)):
            out += C.place(mod, C.pick(mod), (x, 0, z), yaw, DROP_G)
        prev = g["hw"]
        if i == 0:
            first = (x, g["hw"])
    if caps:
        clean = [inst for inst in D[caps] if len(inst[1]) < (20 if caps == J24 else 26)]
        for xe, yaw in ((first[0] - first[1] - 2.0, -90), (x + prev + 2.0, 90)):
            out += C.place(caps, C.rng.choice(clean), (xe, 0, 0), yaw, DROP_G)
    return out


for name, (types, seed, desc) in {
    "maintown-block-towers": (["1"], 1, "A Main Town block: two facades with their corner towers back to back, a joint closing each end"),
    "maintown-block-crown": (["3"], 2, "A low Main Town block under its crown of roof plates, back to back, closed at its ends"),
    "maintown-block-towers-long": (["1", "1"], 3, "A long Main Town block: two towered facades a side"),
    "maintown-block-crown-long": (["3", "3"], 6, "A long low Main Town block under roof-plate crowns"),
    "maintown-block-mixed": (["1", "3"], 7, "A Main Town block as the level makes one: a towered half and a crowned half"),
    "maintown-block-mixed-long": (["3", "1", "3"], 8, "A long Main Town block: crowned, towered, crowned"),
}.items():
    R_[name] = dict(kind="building", desc=desc, pieces=block(types, seed))


def inst(mod, x, z):
    return [i for i in D[mod] if abs(i[0][0, 3] - x) < 1.5 and abs(i[0][2, 3] - z) < 1.5][0]


def dressed(mod, i):
    mm, det = i
    return [(mod, mm)] + [(p, mm @ rel) for p, rel in det if not re.search(DROP_G, p)]


def tall(mod, x, z, joints=(True, True)):
    """a tall Main Town facade where the level has it, with its corner joints inline (5 m out from
    its ends, 2.7 m forward, as on the level's edge)"""
    i = inst(mod, x, z)
    mm = rigid(i[0])
    out = dressed(mod, i)
    hw = KB.geom(mod, i[0])["hw"]
    C = Composer(KB, D, seed=int(abs(x)))
    j = [k for k in D[J48] if len(k[1]) < 26]
    for s, on in zip((-1, 1), joints):
        if on:
            mj, det = C.rng.choice(j)
            at = mm @ T(s * (hw + 5.0), 0, -2.7) @ S(*scale_of(mj))      # the facade's front is -z
            out += [(J48, at)] + [(p, at @ rel) for p, rel in det if not re.search(DROP_G, p)]
    # front to +z, at the origin
    return moved(out, R(180) @ np.linalg.inv(mm))


R_["maintown-facade-tall-a"] = dict(kind="wall", desc="A tall Main Town facade, 48 m, pipes and lit windows, its corner joints: front only, against a wall or the level's edge",
                                    pieces=tall("city-facade-new-48h-48w-01", 232.2, -207.5))
R_["maintown-facade-tall-b"] = dict(kind="wall", desc="A tall Main Town facade with bay roofs and yellow lamps, 48 m: front only",
                                    pieces=tall("city-facade-new-48h-48w-02", 170.3, -372.9))
R_["maintown-facade-tall-c"] = dict(kind="wall", desc="A tall Main Town facade of green-blue panels and vents, 48 m: front only",
                                    pieces=tall("city-facade-new-48h-48w-03", 244.0, -51.7))


for k, (x, z) in enumerate(((355.0, -68.9), (79.0, -181.3))):
    i = inst("city-36x48x24-01", x, z)
    R_["maintown-tower" + ("" if k == 0 else "-b")] = dict(
        kind="building", desc="A square Main Town house of olive metal, 36 m, pipes, doors and windows as the level dresses it" + ("" if k == 0 else ", other dressing"),
        pieces=moved(dressed("city-36x48x24-01", i), np.linalg.inv(rigid(i[0]))))

# ---------------------------------------------------------------- the market's halls (ctymarka, ctymarkb)
rf, rb, kn = ROOF
CAP_A = mk_find(KM, "^city-mark-facade-new-end-16w-8h-01$", 716, 659)
CAP_B = mk_find(KM, "^city-mark-facade-new-end-16w-8h-01$", 641, 525)
CAP_C = mk_find(KM, "^city-mark-facade-new-end-16w-8h-01$", 504, 493)
U = lambda x, z: mk_find(KM, "^city-mark-facade-new-16w-8h-01$", x, z)
V = lambda x, z: (mk_find(KM, "^city-mark-facade-new-8w-8h-01$", x, z), 8)
for name, (cap, units, desc) in {
    "maintown-market-pavilion": (CAP_A, [], "A small market house: two of the market's hipped ends joined, stalls under its arcades on every side"),
    "maintown-market-pavilion-b": (CAP_B, [], "A small market house of two hipped ends, other stalls"),
    "maintown-market-hall": (CAP_A, [U(684.9, 640.5)], "A market hall: one bay of stalls each side between its two hipped ends"),
    "maintown-market-hall-b": (CAP_B, [U(640.1, 640.5)], "A market hall of one bay each side, other stalls"),
    "maintown-market-hall-long": (CAP_A, [U(485.1, 511.3), U(440.4, 511.3)], "A long market hall: two bays of stalls each side, hipped ends"),
    "maintown-market-hall-long-b": (CAP_B, [U(653.7, 757.7), U(653.7, 732.8)], "A long market hall of two bays each side, other stalls"),
    "maintown-market-arcade": (CAP_A, [U(485.1, 511.3), U(440.4, 511.3), U(415.9, 511.3)], "A market arcade: three bays of stalls each side under one long roof"),
    "maintown-market-arcade-long": (CAP_B, [U(641.2, 505.6), U(684.9, 640.5), U(512.4, 455.1), U(641.2, 432.7)], "A very long market arcade: four bays each side"),
    "maintown-market-house": (CAP_A, [V(701.7, 677.2)], "A market house of one narrow bay each side between its hipped ends"),
    "maintown-market-house-b": (CAP_B, [V(662.6, 640.5), V(463.1, 511.3)], "A market house of two narrow bays each side"),
    "maintown-market-hall-mixed": (CAP_A, [U(485.1, 511.3), V(701.7, 677.2), U(440.4, 511.3)], "A market hall of wide, narrow and wide bays, as the market alternates them"),
    "maintown-market-hall-mixed-b": (CAP_C, [V(662.6, 640.5), U(640.1, 640.5), V(463.1, 511.3)], "A market hall of narrow, wide and narrow bays"),
    "maintown-market-pavilion-c": (CAP_C, [], "A small market house of two hipped ends, a third set of stalls"),
    "maintown-market-hall-c": (CAP_C, [U(512.4, 430.8), U(623.3, 432.9)], "A long market hall of two bays each side, a third set of stalls"),
}.items():
    p, L = mk_row(KM, cap, units, (rf, rb), kn)
    R_[name] = dict(kind="building", desc=desc, pieces=moved(p, T(-L / 2, 0, 8.95)))

# the market's street pieces
umb = groups_of(KM, r"^city-mark-umbrella$", r=9)
for k, g in enumerate(umb[:2]):
    c = np.mean([m[:3, 3] for _, m in g], 0)
    R_["maintown-market-umbrellas" + ("" if k == 0 else "-b")] = dict(
        kind="decor", desc="Market umbrellas standing together, as in the market's squares", pieces=moved(g, T(-c[0], -8.4, -c[2])))
sky = lift(KM, (637.8, 19.3, 607.5), 24, height=8, below=12, keep="highway|redlight")
R_["maintown-market-skyway"] = dict(kind="decor", desc="A raised road over the market on its stone supports, a 45 degree turn at its end", pieces=moved(sky, T(0, 11, 0)))


def skyway(x0, x1, z0, z1):
    """the raised road's sections, supports and rails in a box of the level; rails cut to the deck"""
    out = [(p, m) for p, m, l in KM.copies if x0 < m[0, 3] < x1 and z0 < m[2, 3] < z1 and re.search("highway|redlight", p)]
    lo, hi = KM.box([(p, m) for p, m in out if re.search(r"section", p)])
    out = [(p, m) for p, m in out if not re.search("rail", p) or
           (KM.corners(p, m)[:, [0, 2]].min(0) > lo[[0, 2]] - 1.5).all() and (KM.corners(p, m)[:, [0, 2]].max(0) < hi[[0, 2]] + 1.5).all()]
    c = (lo + hi) / 2
    return moved(out, T(-c[0], -8.4, -c[2]))


R_["maintown-market-skyway-straight"] = dict(kind="decor", desc="Three straight sections of the market's raised road on their supports", pieces=skyway(553, 600, 595, 620))
R_["maintown-market-skyway-long"] = dict(kind="decor", desc="Six straight sections of the market's raised road, 95 m", pieces=skyway(540, 632, 595, 620))
R_["maintown-market-skyway-ramp"] = dict(kind="decor", desc="The market's raised road coming down to the street", pieces=skyway(670, 740, 415, 445))
for name in ("maintown-market-skyway",):
    p = R_[name]["pieces"]
    lo, hi = K.box([(q, m) for q, m in p if "section" in q])
    R_[name]["pieces"] = [(q, m) for q, m in p if "rail" not in q or ((K.corners(q, m)[:, [0, 2]].min(0) > lo[[0, 2]] - 1.5).all() and (K.corners(q, m)[:, [0, 2]].max(0) < hi[[0, 2]] + 1.5).all())]

# ---------------------------------------------------------------- Main Town's landmarks (ctygena, ctygenc)
GD = r"ground|dirt|seamcover|city-step|stone-single|canal|city-mark-wire|stdmb"
hall = [(p, m) for p, m, lv in KR.copies if lv == "ctygenc" and 138 < m[0, 3] < 246 and 125 < m[2, 3] < 275 and m[1, 3] < 75
        and not re.search(GD, p) and float(np.max(KR.size(p, m))) < 100]
R_["maintown-grand-hall"] = dict(kind="building", desc="Main Town's great glass hall (ctygenc): braced stone frames over glass walls; its roof is the level's ground mesh, open here",
                                 pieces=moved(hall, T(-192, -7.6, -200)))

# ---------------------------------------------------------------- added: ctygenb's other houses, the canals, the market's fish lines and upper houses
# ctygenb's houses of one mesh each (the level dresses each kind the same wherever it puts it), front to +z
HOUSES = r"^city-36x36x24-01$|^city-40-40-02$|^city-36x48x01$"
DH = trimmed(KB.dressings(HOUSES, skip=GENB_SKIP, margin=2.0), KB)


def house(mod):
    mm, det = DH[mod][0]
    out = moved(dressed(mod, (mm, det)), KB.A(mod) @ np.linalg.inv(rigid(mm)))
    return [(p, m) for p, m in out if KB.corners(p, m)[:, 1].max() > 0.5]        # not what lies under the street


R_["maintown-house-tall"] = dict(kind="building", desc="A tall Main Town house of tan and blue metal, 48 m: pipes up its walls, lit windows, roof plates",
                                 pieces=house("city-36x48x01"))
R_["maintown-house-wide"] = dict(kind="building", desc="A wide Main Town house of metal, 40 m: doors, lit windows, seam covers and pipes, roof plates at its corners",
                                 pieces=house("city-40-40-02"))
R_["maintown-house-gable"] = dict(kind="building", desc="A Main Town house under a steep gable, 50 m high: windows on every floor, pipes climbing its walls",
                                  pieces=house("city-36x36x24-01"))
_row, _x = [], 0.0
for n in ("maintown-house-wide", "maintown-house-gable", "maintown-house-tall"):
    lo, hi = K.box(R_[n]["pieces"])
    _row += moved(R_[n]["pieces"], T(_x - lo[0], 0, -(lo[2] + hi[2]) / 2))
    _x += hi[0] - lo[0] + 2.0
R_["maintown-house-row"] = dict(kind="building", desc="Three Main Town houses side by side along a street: a wide one, a gabled one, a tall one, 115 m",
                                pieces=moved(_row, T(-_x / 2, 0, 0)))

# the canals of ctygenb: a bridge across, a stretch of quay, a stretch of canal with its bridge
CANAL = r"canal-(wall|rail|spacer|liltrapezoid|gapfiller|corner)"
R_["maintown-canal-bridge"] = dict(kind="decor", desc="A bridge over Main Town's canal: a metal deck on beams, railings both sides, its piers down into the canal, 18 m",
                                   pieces=moved(box_lift(KB, T(314.1, 8.8, -248.3), (-10, -12, -10.5), (10, 6, 10.5), keep=r"canal-bridge|canal-rail|bridgebeam|liltrapezoid|gapfiller"), R(90)))
R_["maintown-canal-quay-front"] = dict(kind="wall", desc="A quay of Main Town's canal: its stone wall, pilasters and railing along the top, 40 m. Front only (the water side)",
                                       pieces=moved(box_lift(KB, T(140.0, 0.4, -240.7), (-20, -8, -1.5), (20, 14, 3.5), keep=CANAL), R(180)))
R_["maintown-canal"] = dict(kind="wall", desc="A stretch of Main Town's canal: its two walls 15 m apart, railings along both, a bridge across, 50 m",
                            pieces=box_lift(KB, T(152.0, 0.4, -248.0), (-26, -8, -9), (26, 14, 9), keep=CANAL + r"|canal-bridge|bridgebeam"))
# the longest straight run of the canal's wall (x 79, nine modules 10 m apart), along x
R_["maintown-canal-wall-long"] = dict(kind="wall", desc="A long stretch of Main Town's canal wall: nine stone modules with their pilasters and the railing along the top, 90 m. Front only (the water side)",
                                      pieces=grounded(K, box_lift(KB, T(79.2, 0.4, -300.1) @ R(90), (-46, -8, -4), (46, 14, 4), keep=CANAL)))

# Haven's wall around Main Town (Jak II's ctywide): the same bays as Jak 3's, 99 m, Jak II's own pieces
KW = cached("j2-ctywide", lambda: Kit([("jak2", "ctywide")]))
for _p in KW.bounds:
    if _p not in K.bounds:
        K.bounds[_p], K.game_of[_p] = KW.bounds[_p], KW.game_of[_p]


def city_wall(bays, high=True):
    """bays of the city's wall along +x, seen from the city: its foot between pillars, the middle and
    top bands 25 and 49 m up (as ctywide places them), a pillar closing the end"""
    W = "citywide-citywall-back-"
    out = []
    for i in range(bays):
        x = i * 99.0
        out += [(W + "bottom", T(x, 0, 0)), (W + "bottom-pillar", T(x - 51.1, 0, 0))]
        if high:
            out += [(W + "mid", T(x - 51.1, 25.0, 5.3)), (W + "top", T(x - 51.1, 49.0, 8.8))]
    return out + [(W + "bottom-pillar", T(bays * 99.0 - 51.1, 0, 0))]


R_["maintown-city-wall"] = dict(kind="wall", desc="One bay of Haven's wall around Main Town (Jak II), 100 m long and 100 m high, seen from the city", pieces=city_wall(1))
R_["maintown-city-wall-long"] = dict(kind="wall", desc="Three bays of Haven's wall around Main Town (Jak II), 300 m", pieces=city_wall(3))
R_["maintown-city-wall-low"] = dict(kind="wall", desc="The foot of Haven's wall (Jak II), two bays: 26 m high, its pillars 39 m", pieces=city_wall(2, False))

# the market: poles and ropes of fish drying; the upper house it raises over its halls
fish = groups_of(KM, r"fishpole|fishrope|mark-fish-01", r=5)[0]
R_["maintown-fish-line"] = dict(kind="decor", desc="A fishmonger's line of the market: poles and ropes hung with fish, 17 m", pieces=grounded(K, fish))
top = [m for p, m in KM.of(r"^city-mark-top-01$") if abs(m[0, 3] + 71.2) < 1 and abs(m[2, 3] - 769.3) < 1][0]
R_["maintown-market-upper-house"] = dict(
    kind="building", desc="The upper house the market raises over its halls: walls of windows under a mansard roof with dormers and a ridge knob, 28 m high (it stands on a hall's roof)",
    pieces=grounded(K, box_lift(KM, top, (-22, -10, -12), (22, 20, 12), keep=r"mark-top|roof-16w|topknob|span-joint|window|blotch")))


def extras(kit, box, moved):
    """prefabs added once the first ones were seen in the editor: the market's banners and ground
    lamps, and compositions of the set's own prefabs (squares, rows, a corner of two blocks)"""
    gl = kit.game_of
    entries = lambda pieces: [[p, np.asarray(m).round(5).tolist(), *gl[p]] for p, m in pieces]
    first = lambda rx, k=0: kit.of(rx)[k][1][:3, 3]
    ban = lift(kit, first(r"^city-mark-verticle-banner-pole-01$", 0), 5, keep=r"verticle-banner", height=20, below=1)
    lamp = lift(kit, first(r"^city-groundlamp-01$", 0), 2.5, keep=r"groundlamp", height=6, below=1)
    out = {}

    def add(name, kind, desc, pieces):
        out[name] = {"kind": kind, "desc": desc, "pieces": pieces}

    add("maintown-banner-post", "decor", "A market banner on its pole, 17 m", entries(ban))
    add("maintown-banner-row", "decor", "Three market banners on their poles, 12 m apart",
        entries([(p, T(i * 12.0, 0, 0) @ m) for i in range(3) for p, m in ban]))
    add("maintown-ground-lamps", "decor", "Four of the market's ground lamps, 10 m apart",
        entries([(p, T(i * 10.0, 0, 0) @ m) for i in range(4) for p, m in lamp]))
    add("maintown-market-square", "decor", "A market square: a pavilion, two groups of umbrellas, a row of ground lamps",
        moved("maintown-market-pavilion-c", T(0, 0, 0)) + moved("maintown-market-umbrellas", T(-28, 0, 26))
        + moved("maintown-market-umbrellas-b", T(26, 0, 28) @ R(60))
        + [[p, (T(x, 0, 40) @ np.array(m)).round(5).tolist(), *gl[p]] for x in (-30, -10, 10, 30) for p, m in lamp])
    lt, ht = box("maintown-block-towers")
    lc, hc = box("maintown-block-crown")
    add("maintown-block-corner", "building", "Two main town blocks meeting at a right angle: a towered one and a crowned one",
        moved("maintown-block-towers", T(0, 0, 0)) + moved("maintown-block-crown", T((ht[0] - lt[0]) / 2 + (hc[2] - lc[2]) / 2 + 1, 0,
                                                                                       (hc[0] - lc[0]) / 2 - (ht[2] - lt[2]) / 2) @ R(90)))
    add("maintown-umbrella-row", "decor", "Three groups of market umbrellas in a row, 60 m",
        moved("maintown-market-umbrellas", T(0, 0, 0)) + moved("maintown-market-umbrellas-b", T(22, 0, 3) @ R(40))
        + moved("maintown-market-umbrellas", T(44, 0, -2) @ R(200)))
    add("maintown-market-square-b", "decor", "Another market square: a market house, umbrellas, three banners",
        moved("maintown-market-house", T(0, 0, 0)) + moved("maintown-market-umbrellas-b", T(-26, 0, 26))
        + [[p, (T(x, 0, 34) @ np.array(m)).round(5).tolist(), *gl[p]] for x in (-24, 0, 24) for p, m in ban])
    l1, h1 = box("maintown-tower")
    add("maintown-tower-pair", "building", "Two of the main town's tall houses side by side",
        moved("maintown-tower", T(0, 0, 0)) + moved("maintown-tower-b", T(h1[0] - l1[0] + 2, 0, 0)))
    add("maintown-block-row", "building", "A towered block and a crowned block end to end along a street",
        moved("maintown-block-towers", T(0, 0, 0)) + moved("maintown-block-crown", T((ht[0] - lt[0]) / 2 + (hc[0] - lc[0]) / 2 + 1, 0, 0)))
    return out


if __name__ == "__main__":
    NAMES = [k for k in R_ if not k.startswith("_")]
    save_set({k: R_[k] for k in NAMES}, K, recipes_path("maintown"))
    for k in NAMES:
        lo, hi = K.box(R_[k]["pieces"])
        print(f"{k:34s} {R_[k]['kind']:9s} {len(R_[k]['pieces']):4d} pieces size {(hi - lo).round(1)}")
    added = compose_saved(recipes_path("maintown"), extras, [("jak2", "ctymarka"), ("jak2", "ctymarkb"), ("jak2", "ctygenb")])
    print(len(NAMES) + len(added), "prefabs")
