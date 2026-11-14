"""Modular walls of each zone, that fit together exactly: a corner, a wall, a double wall.

    python recipes_kits.py -> .cache/level-prefabs/recipes-kits.json
    python run_build.py kits all 1 --headless --shots

The rule, the same in every zone (U, T and L whole or half meters, given in each piece's description):
- the corner is a pillar about T x T m, the zone's own pillar or joint scaled to it; it turns a wall,
  ends it or joins three or four of them. A pillar the game makes as a facade (open behind and on
  top: the industrial zone's joints, the canal's spacers, Haven's wall pillars) is doubled: its copy
  turned half round behind it, a lid on top where it has none;
- the wall is the zone's wall module between two corners, faced on both sides (the module and its
  copy turned half round, or two sheets back to back), its ends inside the corners (no gap where a
  joint is narrower at the wall than at its back);
- the double wall is two walls and the corner between them, 2U - T m, its origin that corner;
- the gate takes a wall's place: an opening framed by two posts of the pillar, the wall over it;
- the watchtower takes a corner's place: the pillar wider and higher under a wider head;
- the floor and the ceiling are tiles of the zone's deck, ground or roof piece, U/n m square (n
  whole: the tiles line up with the corners), their top at their origin; the ceiling seen from below
  too; the stairs go one storey (H m) up along +z from their foot, steps of the deck on the pillar.

Three zones are put together as their level puts them (canal(), port(), citywall()): Main Town's
canal wall (its panels between spacers, its ledge mapped again where the game stretches it), the
port's bays (a great door between two buttresses, the arch over it), Haven's wall whole (its foot,
its hexagon plates and its crown).

Each piece's description and its asset extras (jle_prefab.module: [U, T, L, H]) give the module:
the editor's ramparts (the Terrain tab's Walls and Door, the Build tool, structure kind "rampart") put
them together and grow them.

Corners stand every U m along the wall's line, walls between them. Each piece's origin is its
exact middle at its foot (`pivot`), whatever sticks out of it: with the editor's snap at 0.5 m
(and 90 degree turns), a corner at (0, 0), a wall at (U/2, 0), the next corner at (U, 0) meet
without a gap; U is whole meters, so U/2 is on the grid. The pieces are the zone's own, scaled along the wall at most a few tenths."""
import json, math, os
import numpy as np
from engine import *

# zone, game, level, the wall module, the corner's pillar, the head of its watchtower (None: the
# pillar again), what the zone calls it
KITS = [
    ("j3-ctyind", "jak3", "ctyinda", "city-ind-facade-wall-32w-16h-01", "city-ind-joint-BOT-01", "city-ind-joint-TOP-01", "the industrial zone's plated walls and their joints"),
]
# zones whose pillar is a facade (open behind, open on top): two of it back to back under a lid of
# this texture
FACADE_PILLARS = {"j3-ctyind": "city-ind-wall-02"}
REACH = 1.0         # meters a wall goes into each of its corners
GAP = 1.0           # two sheets back to back: this far apart (the build makes each 0.5 m thick inward)
_KITS = {}


def kit_of(game, level):
    if (game, level) not in _KITS:
        _KITS[game, level] = cached(f"kit-{game}-{level}", lambda: Kit([(game, level)]))
    return _KITS[game, level]


def piece_front(game, level, piece):
    """the way a piece's faces look on the whole, in its own axes (their area-weighted normal)"""
    j, b = P.read_glb(os.path.join(LIB, game, level, "decor", f"{level}-background.glb"))
    for n in j["nodes"]:
        if "mesh" in n and P.piece_name(n.get("name", "")) == piece:
            acc = np.zeros(3)
            for prim in j["meshes"][n["mesh"]]["primitives"]:
                v = np.asarray(P.accessor(j, b, prim["attributes"]["POSITION"]), float).reshape(-1, 3)
                idx = np.asarray(P.accessor(j, b, prim["indices"]), int).reshape(-1, 3)
                acc += np.cross(v[idx[:, 1]] - v[idx[:, 0]], v[idx[:, 2]] - v[idx[:, 0]]).sum(0) / 2
            return acc
    return np.array([0.0, 0.0, 1.0])


def top_ring(game, level, piece, within=0.5):
    """the piece's vertices at its top (within `within` m of it), in its own axes"""
    j, b = P.read_glb(os.path.join(LIB, game, level, "decor", f"{level}-background.glb"))
    for n in j["nodes"]:
        if "mesh" in n and P.piece_name(n.get("name", "")) == piece:
            v = np.vstack([np.asarray(P.accessor(j, b, prim["attributes"]["POSITION"]), float).reshape(-1, 3)
                           for prim in j["meshes"][n["mesh"]]["primitives"]])
            return v[v[:, 1] > v[:, 1].max() - within]
    raise KeyError(piece)


def hull(pts):
    """the convex hull of 2D points, counterclockwise"""
    pts = sorted(set(map(tuple, np.round(pts, 4))))
    cross = lambda o, a, b: (a[0] - o[0]) * (b[1] - o[1]) - (a[1] - o[1]) * (b[0] - o[0])
    lo, hi = [], []
    for p in pts:
        while len(lo) > 1 and cross(lo[-2], lo[-1], p) <= 0:
            lo.pop()
        lo.append(p)
    for p in reversed(pts):
        while len(hi) > 1 and cross(hi[-2], hi[-1], p) <= 0:
            hi.pop()
        hi.append(p)
    return lo[:-1] + hi[:-1]


def lid(game, level, piece, mats, tex, thick=0.3):
    """a slab over the copies `mats` of a piece open on top (the outline of their tops), as a recipe's
    "meshes" entry: [verts, faces, tex, game, level]"""
    ring = top_ring(game, level, piece)
    pts, top = [], -1e9
    for M in mats:
        w = (np.asarray(M) @ np.c_[ring, np.ones(len(ring))].T).T
        pts += [(x, z) for x, _, z in w[:, :3]]
        top = max(top, w[:, 1].max())
    out = hull(pts)
    n = len(out)
    verts = [[x, top - thick, z] for x, z in out] + [[x, top + 0.02, z] for x, z in out]
    faces = [list(range(n)), list(range(2 * n - 1, n - 1, -1))] + [[i, (i + 1) % n, n + (i + 1) % n, n + i] for i in range(n)]
    return [verts, faces, tex, game, level]


def along_x(lo, hi):
    """the turn that lays a piece's longest horizontal side along x: (R, its length, its thickness)"""
    sx, sz = hi[0] - lo[0], hi[2] - lo[2]
    return (R(0), sx, sz) if sx >= sz else (R(90), sz, sx)


def fitted(kit, piece, length=None, foot=None, height=None, depth=None):
    """piece as a matrix: its longest side along x scaled to `length` (or its square foot to `foot`
    x `foot`; `depth`: its thickness to it), its middle at x z 0, its foot at y 0 (height: scaled to
    it); and its thickness"""
    lo, hi = kit.bounds[piece]
    turn, ln, th = along_x(lo, hi)
    sx = (length / ln) if length else (foot / ln if foot else 1.0)
    sz = (depth or foot) / max(th, 0.1) if (depth or foot) else 1.0
    sy = (height / (hi[1] - lo[1])) if height else 1.0
    c = (lo + hi) / 2
    # its middle and foot to the origin, turned, then scaled in the world's axes (x along the wall)
    M = S(sx, sy, sz) @ turn @ T(-c[0], -lo[1], -c[2])
    return M, th * sz


def doubled(piece, M):
    """a facade piece and its copy turned half round behind it (a hair narrower: their sides never
    show through each other)"""
    return [(piece, M), (piece, R(180) @ S(0.999, 1, 1) @ M)]


def pillar_of(k, piece, facade, foot, height=None, at=(0.0, 0.0)):
    """the pillar `foot` m square (`height` m high) at x, y `at`; a facade one: each half foot/2 deep,
    its open back on the wall's line, the other turned half round behind it"""
    x, y = at
    if not facade:
        return [(piece, T(x, y, 0) @ fitted(k, piece, foot=foot, height=height)[0])]
    M, th = fitted(k, piece, length=foot, depth=foot / 2, height=height)
    return [(p, T(x, y, 0) @ m) for p, m in doubled(piece, T(0, 0, th / 2) @ M)]


def bundle(zone, game, level, what, module, corner, one, gate, tower, gate_what, tower_what, meshes=None):
    """the zone's kit as recipes: its corner, wall, double wall, gate and watchtower (`meshes`: piece
    -> the recipe's modeled parts)"""
    U, Tc, L, H = module
    rule = f"Kit of {what}: corners every {U:g} m, walls {L:g} m between them, corner {Tc:g} x {Tc:g} m; snap 0.5 m"
    meshes = meshes or {}

    def piece(key, pieces, desc, **extra):
        r = dict(kind="kit", desc=f"{desc}. {rule}", pieces=pieces, zone=zone, game=game, level=level,
                 pivot=[0.0, 0.0, 0.0], module=[U, Tc, L, H], **extra)
        if meshes.get(key):
            r["meshes"] = meshes[key]
        return r

    shift = lambda pieces, x: [(p[0], T(x, 0, 0) @ p[1], *p[2:]) for p in pieces]
    double = shift(one, -U / 2) + corner + shift(one, U / 2)
    dm = [[[[v[0] + dx, v[1], v[2]] for v in m[0]], *m[1:]] for dx in (-U / 2, U / 2) for m in meshes.get("wall", [])]
    out = {
        f"prefab-{zone}-kit-corner": piece("corner", corner, f"A corner of {what}: turns a wall, ends it or joins three or four"),
        f"prefab-{zone}-kit-wall": piece("wall", one, f"A wall of {what}, {L:g} m between two corners"),
        f"prefab-{zone}-kit-wall-double": piece("double", double, f"Two walls of {what} and the corner between them, {2 * U - Tc:g} m: put its middle where a corner goes"),
        f"prefab-{zone}-kit-gate": piece("gate", gate[0], f"A gate in {what}: {gate_what}", **gate[1]),
        f"prefab-{zone}-kit-tower": piece("tower", tower, f"A watchtower of {what}, {tower_what}: in a corner's place"),
    }
    if meshes.get("corner") or dm:
        out[f"prefab-{zone}-kit-wall-double"]["meshes"] = dm + meshes.get("corner", [])
    return out


def kit(zone, game, level, wall, pillar, head, what):
    k = kit_of(game, level)
    facade = zone in FACADE_PILLARS
    reach = REACH if facade else 0.0
    wlo, whi = k.bounds[wall]
    _, wlen, wth = along_x(wlo, whi)
    plo, phi = k.bounds[pillar]
    _, pln, pth = along_x(plo, phi)
    sheet = wth < 0.3
    thick = GAP if sheet else wth
    # the corner: square, as wide as its pillar, never narrower than the wall; all in half meters
    Tc = math.ceil(max(pln, pth, thick + 0.5) * 2) / 2
    U = float(round(wlen + Tc))       # whole meters: a wall's middle, U/2 from a corner, on the 0.5 m grid
    L = U - Tc
    H = float(whi[1] - wlo[1])
    ph = float(phi[1] - plo[1])
    corner = pillar_of(k, pillar, facade, Tc, height=max(ph, H + 1.0) if ph < H + 1.0 else None)
    face = R(0)
    if sheet:
        turn, _, _ = along_x(wlo, whi)
        face = R(0) if (turn[:3, :3] @ piece_front(game, level, wall))[2] >= 0 else R(180)

    def walls(length, height=None, y0=0.0, x=0.0):
        """the wall module `length` m long (`height` m high, its foot at y0), faced on both sides"""
        M = T(x, y0, 0) @ fitted(k, wall, length=length, height=height)[0]
        if sheet:     # two sheets back to back, each with its face out
            return [(wall, T(0, 0, GAP / 2) @ face @ M), (wall, T(0, 0, -GAP / 2) @ R(180) @ face @ M)]
        return [(wall, M), (wall, R(180) @ M)]

    # the gate: an opening in the middle of a wall, framed by two posts of its pillar, the wall's
    # own module over it as a lintel; the stubs' outer ends into the corners
    W = max(3.0, float(round(L * 0.4)))
    Hd = float(round(max(3.0, min(H * 0.65, H - 2.0))))
    stub = (L - W) / 2
    post_foot = min(Tc, thick + 1.0)
    gate = walls(stub + reach, x=-(W + stub + reach) / 2) + walls(stub + reach, x=(W + stub + reach) / 2) + walls(W, height=H - Hd, y0=Hd)
    for sx in (-1, 1):
        gate += pillar_of(k, pillar, facade, post_foot, height=H, at=(sx * W / 2, 0.0))
    # the watchtower: its pillar wider and higher, a wider head on it (the level's own head where it
    # stacks one on its pillars)
    Ht = max(ph, H) * 1.3
    top = head or pillar
    tower = pillar_of(k, pillar, facade, 1.4 * Tc, height=Ht)
    tower += [(top, T(0, Ht, 0) @ fitted(k, top, foot=(1.8 if head else 1.4) * Tc, height=0.3 * Ht)[0])]   # no head of its own: the shaft goes on
    meshes = {}
    if facade:      # the facade pillars' lids (the tower's head covers its shaft)
        lids = lambda ps: [lid(game, level, pillar, [m for p, m in ps if p == pillar], FACADE_PILLARS[zone])]
        meshes = {"corner": lids(corner),
                  "gate": [lid(game, level, pillar, [m for p, m in gate if p == pillar and m[0, 3] * sx > 0], FACADE_PILLARS[zone]) for sx in (-1, 1)]}
    return bundle(zone, game, level, what, [U, Tc, L, H], corner, walls(L + 2 * reach), (gate, {}), tower,
                  f"a {W:g} m opening {Hd:g} m high in a wall's place, between two corners", f"{1.3 * Ht:.0f} m high", meshes)


def canal():
    """Main Town's canal wall (Jak II, ctygenb), as the town lays it along its canals: its stone
    panels with the Precursor frieze between narrow spacers, the metal ledge on top. A retaining
    wall: faced on both sides here (each face's ledge 1.2 m deep, meeting the other's), the
    spacers doubled (the game's are open behind), the ledge and the middle band repeated every 2 m
    (the game lays their textures once along the panel's 8 m: stretched)"""
    game, level = "jak2", "ctygenb"
    k = kit_of(game, level)
    wall, sp = "city-canal-wall-01", "city-canal-spacer-01"
    Tc, U = 3.0, 11.0
    L, w = U - Tc, 1.2               # each face's plane 1.2 m off the wall's line: the two ledges meet
    H = float(k.bounds[wall][1][1] - k.bounds[wall][0][1])

    def face(piece, x0, x1, y0=0.0, height=None):
        """the piece from x0 to x1 (its own length scaled to it), its face plane at z w, its foot at y0"""
        lo, hi = k.bounds[piece]
        sy = height / (hi[1] - lo[1]) if height else 1.0
        return T(x0, y0, w) @ S((x1 - x0) / (hi[0] - lo[0]), sy, 1) @ T(-lo[0], -lo[1], 0)

    both = lambda piece, M: [(piece, M), (piece, R(180) @ M)]
    r = 0.3                           # each panel's ends this far into the spacers
    wall_of = lambda x0, x1, **kw: both(wall, face(wall, x0, x1, **kw))
    post = lambda x, wd, **kw: both(sp, face(sp, x - wd / 2, x + wd / 2, **kw))
    corner = post(0.0, Tc)
    one = wall_of(-L / 2 - r, L / 2 + r)
    W, Hd = 3.0, 9.0
    stub = (L - W) / 2
    gate = (wall_of(-L / 2 - r, -W / 2) + wall_of(W / 2, L / 2 + r) + wall_of(-W / 2, W / 2, y0=Hd, height=H - Hd)
            + post(-W / 2, 1.0, height=H) + post(W / 2, 1.0, height=H))
    Ht = H * 1.3
    tower = post(0.0, 1.4 * Tc, height=Ht) + post(0.0, 1.8 * Tc, y0=Ht, height=0.3 * Ht)
    reuv = {wall: {"city-metal-canal|city-canal-bottom": 4.0}}    # the game's once along 8 m: a plate every 2 m
    what = "Main Town's canal wall, its stone panels between spacers"
    out = bundle("j2-ctygen", game, level, what, [U, Tc, L, H], corner, one, (gate, {}), tower,
                 f"a {W:g} m opening {Hd:g} m high in a wall's place, between two corners", f"{1.3 * Ht:.0f} m high")
    for v in out.values():
        v["reuv"] = reuv
    return out


def port():
    """The port's walls (Jak 3, ctyport), bay by bay as its quays have them: a great door with the
    Krimzon Guard's mark between two buttresses, the arch and its teeth over it, a lamp. The
    buttresses stand as the quays stand them, across the wall, their foot flaring out to the street,
    24.75 m apart (here 25); at a turn the corner's buttress runs on the turn's bisector (its
    "turn": "bisect"). Faced on both sides: each face's recess goes from its mouth (the buttresses'
    middle) to its door, 0.75 m off the wall's line (the game's recess, 10 m deep behind one face,
    made 5 m), a buttress on each face"""
    game, level = "jak3", "ctyport"
    k = kit_of(game, level)
    sup = "city-port-support-facade-01"
    BAY = r"^city-port-(bigdoor-02|facade-inside-arch-01|facade-arch-teeth-01|lamp-enlongated-01|facade-basic-02-inner|decal-02)$"
    # a buttress with buttresses on both sides (its bays as the quays have them), the bay on its +z
    m0 = next(m for p, m in k.of(r"^city-port-support-facade-01$") if np.allclose(m[:3, 3], [647.62, 7.62, 1393.56], atol=0.1))
    inv = np.linalg.inv(m0)
    rel = [(p, inv @ m) for p, m, lv in k.copies if re.search(BAY, p)
           and 0.3 < (inv @ m)[2, 3] < 24.5 and abs((inv @ m)[0, 3]) < 16]
    lo, hi = k.bounds[sup]                           # x across the wall (its foot's flare +x), z along it
    Tc, U = 8.5, 25.0                                # the game's: 8.38 m wide, 24.75 m apart
    L = U - Tc
    door_x, mid_z, opening = -9.87, 12.24, 0.12      # the game's: its door's plane, the bay's middle, the recess's mouth
    z0, front = 0.75, 6.0                            # here: the door's plane and the recess's mouth off the wall's line
    s = (front - z0) / (opening - door_x)
    sx = L / (24.75 - (hi[2] - lo[2]))
    Wm = T(0, 0, z0 - door_x * s) @ S(sx, 1, s) @ R(-90) @ T(0, 0, -mid_z)
    bay = []
    for p, m in rel:
        m = m.copy()
        if "decal" in p:
            m[0, 3] = door_x + 0.08                  # the mark on the door, not behind it
        bay.append((p, Wm @ m))
    H = float(max(k.corners(p, m)[:, 1].max() for p, m in bay))
    # the buttress: the game's across the wall, its middle at the mouth; its copy on the other face
    corner = doubled(sup, T(0, 0, front - opening) @ S(Tc / (hi[2] - lo[2]), 1, 1) @ R(-90))
    lids = lambda ps: [lid(game, level, sup, [m for p, m in ps if p == sup], "city-port-dark-marble")]   # the buttress is open on top
    both = lambda ps: list(ps) + [(p[0], R(180) @ p[1], *p[2:]) for p in ps]
    one = both(bay)
    # the gate: the bay without its doors, the recess open through (the frames behind the doors cut)
    cut = {"city-port-facade-basic-02-inner": [[-4.0, -1e3, -1e3], [1e3, 1e3, 1e3]],
           "city-port-facade-inside-arch-01": [[-3.85, -1e3, -1e3], [1e3, 1e3, 1e3]]}
    gate = both([(p, m, None, None, cut[p]) if p in cut else (p, m) for p, m in bay if not re.search("bigdoor|decal", p)])
    tower = [(p, S(1.4, 1.3, 1.4) @ m) for p, m in corner]
    what = "the port's walls, a great door between two buttresses"
    lo, hi = k.box([(p, m) for p, m in bay if "bigdoor" in p])
    out = bundle("j3-ctyport", game, level, what, [U, Tc, L, H], corner, one,
                 (gate, {"drawn_only": [p for p in cut] + ["city-port-facade-arch-teeth-01", "city-port-lamp-enlongated-01"]}),
                 tower, f"its door taken out, a {hi[0] - lo[0]:.0f} m opening {hi[1]:.0f} m high under the arch", f"{1.3 * H:.0f} m high",
                 {"corner": lids(corner), "tower": lids(tower)})
    out["prefab-j3-ctyport-kit-corner"]["turn"] = "bisect"
    return out


def citywall():
    """Haven's wall (Jak 3, ctywide) whole, as the city stands it: the foot with its vents between
    two pillars, the wall of hexagon plates over it, the crown with its posts, a bay every 99 m like
    the game's. Faced on both sides (every band and its copy turned half round); the pillars, open
    behind in the game, doubled; each pillar's upper part (the crown piece's own, cut from it at 8 m)
    goes with the corner (its faces wholly over the pillar), the rest of the crown with the wall"""
    game, level = "jak3", "ctywide"
    k = kit_of(game, level)
    W = "citywide-citywall-back-"
    U, Tc = 99.0, 21.0
    L = U - Tc
    P0 = -U / 2                                     # the bay's left pillar, the game's offsets from it
    shaft = [[-1e3, -1e3, -1e3], [8.6, 1e3, 1e3], "all"]       # the faces wholly over the pillar
    band = shaft[:2] + ["not-all"]
    front = [(W + "bottom", T(P0 + 51.1, 0, 0)), (W + "mid-optimized", T(P0, 25.0, 5.3)),
             (W + "top-optimized", T(P0, 49.0, 8.8), None, None, band)]
    one = front + [(p[0], R(180) @ p[1], *p[2:]) for p in front]
    top = T(0, 49.0, 8.8)
    corner = doubled(W + "bottom-pillar", np.eye(4)) + [(W + "top-optimized", top, None, None, shaft),
                                                         (W + "top-optimized", R(180) @ top, None, None, shaft)]
    H = float(round(49.0 + k.bounds[W + "top-optimized"][1][1], 2))
    Hb = float(k.bounds[W + "bottom"][1][1])
    # the gate: Jak II's airlock to Dead Town through the wall (recipes_airlock's: its room, its
    # portals and the gate of Jak II's city wall, their dressing, the portals' sides), its floor on
    # the ground, between two posts (the pillar at half its width); the foot from the corners to the
    # posts and over the portals (the foot's module), the wall over it. Its four doors (Jak II's
    # airlock has two at each end) are objects of the game the editor places with the gate ("objects")
    gate = [p for p in one if p[0] != W + "bottom"]
    air, air_meshes, air_solids = airlock_through(T(-1048.0, -AL.FLOOR, -AL.WZ))
    gate += air
    Pw, Ha = AL.P_E - 1048.0, AL.TOP - AL.FLOOR     # the posts' middle; the portals' roof
    fit = lambda length, height: fitted(k, W + "bottom", length=length, height=height)[0]
    foot = lambda x0, x1, y0=0.0, height=None: [(W + "bottom", T((x0 + x1) / 2, y0, 0) @ M)
                                                for M in (fit(x1 - x0, height), R(180) @ fit(x1 - x0, height))]
    gate += foot(-U / 2, -Pw) + foot(Pw, U / 2) + foot(-Pw, Pw, Ha, Hb - Ha)
    for sx in (-1, 1):
        gate += doubled(W + "bottom-pillar", T(sx * Pw, 0, 0) @ S(AL.POST, 1, 1))
    pb = k.bounds[W + "bottom-pillar"]
    Wd = 2 * Pw - AL.POST * (pb[1][0] - pb[0][0])
    doors = [[name, 0.0, 0.0, round(z - AL.WZ, 3), yaw] for name, z, yaw in AIRLOCK_DOORS]
    # the watchtower: the corner, wider and higher
    tower = [(p[0], S(1.4, 1.15, 1.4) @ p[1], *p[2:]) for p in corner]
    what = "Haven's wall, whole: its foot, its hexagon plates and its crown"
    out = bundle("j3-ctywide", game, level, what, [U, Tc, L, H], corner, one,
                 (gate, {"shape_collision": True, "solids": air_solids, "objects": doors}), tower,
                 f"Jak II's airlock through it, its floor on the ground, a {Wd:.0f} m opening {Ha:.0f} m high between two posts, "
                 f"its four doors placed with it", f"{1.15 * H:.0f} m high", {"gate": air_meshes})
    return out, Hb


# Jak II's airlock in Haven's wall (recipes_airlock: at the world's place it was made for) and its
# doors as the try in the game walked it (2026-11-11): (type, z in the world, yaw); x 1048, its floor
import recipes_airlock as AL
AIRLOCK_DOORS = [("com-airlock-outer", -3.72, 0.0), ("com-airlock-inner", -7.98, 180.0),
                 ("com-airlock-inner", -31.56, 0.0), ("com-airlock-outer", -35.97, 180.0)]


def airlock_through(G):
    """recipes_airlock's airlock (its pieces of Jak II, its modeled panels, the solids of its portals'
    sides and of its way), moved by G: (pieces, meshes, solids)"""
    pieces = [(r[0], G @ np.asarray(r[1]), r[2], r[3], r[4], r[5], r[6]) for r in AL.pieces if r[2] == "jak2"]
    meshes = [[[(G @ [*v, 1.0])[:3].round(4).tolist() for v in m[0]], *m[1:]] for m in AL.meshes if m[3] == "jak2"]
    solids = []
    for size, M in AL.solids:
        c = np.asarray(M)[:3, 3]
        if 1037.0 < c[0] < 1059.0 and -38.6 < c[2] < -1.4 and c[1] > AL.FLOOR - 1.5:
            solids.append([size, (G @ np.asarray(M)).round(5).tolist()])
    return pieces, meshes, solids


def village_fence():
    """Sandover has no fence: one of its own pieces, as it builds its huts and its pier: posts (the
    huts' posts) and three planks along, a wooden fence of the village"""
    k = kit_of("jak2", "village1")
    Tc, L = 1.0, 6.0
    U = L + Tc
    post, _ = fitted(k, "vil1-hut-post", foot=Tc, height=3.4)
    rails = []
    for y in (0.7, 1.6, 2.5):
        M, _ = fitted(k, "vil1-plank2", length=L)
        rail = RX(90) @ M                                       # each plank on its edge, along the fence
        lo, hi = k.box([("vil1-plank2", rail)])
        rails += [("vil1-plank2", T(0, y, -(lo[2] + hi[2]) / 2) @ rail)]   # on the posts' line
    rule = f"Kit of Sandover's wooden fence: posts every {U:g} m, fences {L:g} m between them, post {Tc:g} x {Tc:g} m; snap 0.5 m"
    piece = lambda pieces, desc: dict(kind="kit", desc=f"{desc}. {rule}", pieces=pieces, zone="j1-village1", game="jak1",
                                      level="village1", pivot=[0.0, 0.0, 0.0], module=[U, Tc, L, 3.4])
    double = [(p, T(-U / 2, 0, 0) @ m) for p, m in rails] + [("vil1-hut-post", post)] + [(p, T(U / 2, 0, 0) @ m) for p, m in rails]
    # a gate: the fence's planks on either side of a 3 m opening, a post at each side of it
    W, stub = 3.0, (L - 3.0) / 2
    short = []
    for y in (0.7, 1.6, 2.5):
        M, _ = fitted(k, "vil1-plank2", length=stub)
        rail = RX(90) @ M
        lo, hi = k.box([("vil1-plank2", rail)])
        short += [("vil1-plank2", T(0, y, -(lo[2] + hi[2]) / 2) @ rail)]
    gate = [(p, T(sx * (W + stub) / 2, 0, 0) @ m) for sx in (-1, 1) for p, m in short]
    gate += [("vil1-hut-post", T(sx * W / 2, 0, 0) @ fitted(k, "vil1-hut-post", foot=0.8, height=4.2)[0]) for sx in (-1, 1)]
    # a watchtower: four posts 7 m high, a deck of planks 5 m up, a railing around it
    tower = [("vil1-hut-post", T(sx * 1.4, 0, sz * 1.4) @ fitted(k, "vil1-hut-post", foot=0.7, height=7.0)[0])
             for sx in (-1, 1) for sz in (-1, 1)]
    for z in (-0.95, 0.0, 0.95):
        tower.append(("vil1-plank2", T(0, 5.0, z) @ fitted(k, "vil1-plank2", length=3.6)[0]))
    for yaw in (0, 90, 180, -90):
        rail = RX(90) @ fitted(k, "vil1-plank2", length=3.4)[0]
        tower.append(("vil1-plank2", R(yaw) @ T(0, 6.0, 1.6) @ rail))
    return {
        "prefab-j1-village1-kit-gate": piece(gate, "A gate in Sandover's fence: a 3 m opening between two posts, in a fence's place"),
        "prefab-j1-village1-kit-tower": piece(tower, "A watchtower of Sandover: four posts, a deck of planks 5 m up and its railing, in a post's place"),
        "prefab-j1-village1-kit-corner": piece([("vil1-hut-post", post)], "A post of Sandover's fence: turns it, ends it or joins it"),
        "prefab-j1-village1-kit-wall": piece(rails, f"Sandover's wooden fence, three planks along, {L:g} m between two posts"),
        "prefab-j1-village1-kit-wall-double": piece(double, f"Two lengths of Sandover's fence and the post between them, {2 * U - Tc:g} m: put its middle where a post goes"),
    }, k


# Floors, ceilings and stairs of each zone (the Build tool's: floors dragged on the walls' grid, a
# ceiling on their top, stairs one storey high): the zone's deck or roof plates (square tiles: the
# slums' ground chunks and wood spans are not, their roof plates are); the stairs solid steps of the
# zone's pillar ("solid": each step a block of it from the ground), or planks on its posts.
# zone: the game and level of these pieces, the floor's, the ceiling's, the steps' (posts), the kind
FLOORS = {
    "j3-ctyind": ("jak3", "ctyinda", "city-ind-catwalk-main-01", "city-ind-catwalk-main-01", None, "solid"),
    "j3-ctyport": ("jak3", "ctyport", "city-port-lilbridge-section-01", "city-port-towers-balcony-platform-01", None, "solid"),
    "j2-ctygen": ("jak2", "ctygenb", "city-canal-bridge-span", "city-roof-metalplates-large-01", None, "solid"),
    "j3-ctywide": ("jak3", "ctywide", "city-slum-roof-metalplates-damaged-lowres-01", "city-slum-roof-metalplates-damaged-lowres-01", None, "solid"),
    "j1-village1": ("jak2", "village1", "vil1-hutplanks", "vil1-rooftile-1", "vil1-hutplanks", "posts"),
}
TILE = 11.0         # about this many meters a floor tile: the module U cut in whole tiles


def boxed(k, piece, w, d, h):
    """piece as a matrix: its longest horizontal side along x scaled to w, its other to d, its
    height to h, its middle at x z 0, its foot at y 0"""
    lo, hi = k.bounds[piece]
    turn, ln, th = along_x(lo, hi)
    c = (lo + hi) / 2
    return S(w / ln, h / max(hi[1] - lo[1], 0.05), d / max(th, 0.1)) @ turn @ T(-c[0], -lo[1], -c[2])


def floors(zone, module, pillar, pillar_src, what):
    """the floor tile, the ceiling tile and the stairs of a zone's kit: (recipes, their pieces' game and level)"""
    U, Tc, L, H = module
    game, level, floor_p, ceil_p, step_p, support = FLOORS[zone]
    k, kp = kit_of(game, level), kit_of(*pillar_src)
    n = max(1, round(U / TILE))
    F = U / n                         # the tile: whole tiles between two corners
    rule = f"Kit of {what}: floor tiles {F:g} x {F:g} m on the walls' grid (corners every {U:g} m), storeys {H:g} m high"

    def slab(piece, thick, two_sided):
        """a tile F x F, flattened to `thick` m at most (its rims a joint, not a low wall between the
        tiles), its top at y 0 (its origin); seen from below too: a copy turned face down under it"""
        lo, hi = k.bounds[piece]
        h = float(min(hi[1] - lo[1], thick))
        M = boxed(k, piece, F, F, h)
        out = [(piece, T(0, -h, 0) @ M)]
        if two_sided:
            out.append((piece, T(0, -0.02, 0) @ RX(180) @ M))   # its face down, under the other's
        return out

    # the stairs: from the foot (z 0) up along +z to the storey's height
    # steps Jak walks up: 0.35 m at most (the slums' road stairs: 0.39 m; a 0.5 m step stops him), 1 m deep
    W = float(min(max(3.0, round(F * 0.6)), 8.0))
    N = max(3, math.ceil(H / 0.35))
    r = H / N
    d = round(r / 0.35, 2)
    if support == "solid":
        # each step a block of the pillar from the ground to its top: solid stairs, a stepped side
        stairs = [(pillar, T(0, 0, (i + 0.5) * d) @ boxed(kp, pillar, W, d, (i + 1) * r)) for i in range(N)]
    else:
        # planks of the deck on posts of the pillar, a post every 4 m or so on each side
        lo, hi = k.bounds[step_p]
        ts = float(min(max(hi[1] - lo[1], 0.3), r))
        stairs = [(step_p, T(0, (i + 1) * r - ts, (i + 0.5) * d) @ boxed(k, step_p, W, d, ts)) for i in range(N)]
        every = max(1, round(4.0 / d))
        for i0 in range(every - 1, N, every):
            hb = (i0 + 1) * r - ts
            for sx in (-1, 1):
                stairs.append((pillar, T(sx * (W / 2 - 0.35), 0, (i0 + 0.5) * d) @ boxed(kp, pillar, 0.7, 0.7, hb)))
    src = {floor_p: (game, level), ceil_p: (game, level), pillar: pillar_src}
    if step_p:
        src[step_p] = (game, level)
    piece = lambda pieces, desc, mod: dict(kind="kit", desc=f"{desc}. {rule}", pieces=pieces, zone=zone,
                                           game=pillar_src[0] if zone != "j1-village1" else "jak1",
                                           level=pillar_src[1], pivot=[0.0, 0.0, 0.0], module=mod, src=src)
    return {
        f"prefab-{zone}-kit-floor": piece(slab(floor_p, 0.3, False), f"A floor tile of {what}, {F:g} x {F:g} m, its top at its origin", [F, Tc, L, H]),
        f"prefab-{zone}-kit-ceiling": piece(slab(ceil_p, 0.6, True), f"A ceiling tile of {what}, {F:g} x {F:g} m, on the walls' top: the next storey's floor", [F, Tc, L, H]),
        f"prefab-{zone}-kit-stairs": piece(stairs, f"Stairs of {what}, {H:g} m up over {N * d:.0f} m, {W:g} m wide: their foot at their origin, going up along +z", [U, Tc, L, H]),
    }


def catwalk(zone, game, level, deck, pillar, tee, what):
    """a raised walkway drawn as a rampart: each corner a pillar under a square deck, the walls between
    them decks (two of them: the pillars every three decks), the watchtower a junction (T) on its
    pillar; drawn longer, it gets more pillars and decks, shorter fewer. The decks lie on the pillars
    as the game lays them: their foot 7 cm under the pillar's top, its cup under their floor"""
    k = kit_of(game, level)
    dlo, dhi = k.bounds[deck]
    plo, phi = k.bounds[pillar]
    _, dl, _ = along_x(dlo, dhi)
    Tc = float(math.ceil(dl * 2) / 2)          # the corner: one square deck
    L = 2 * Tc                                 # two decks between two pillars
    U = Tc + L
    Hd = float(phi[1] - plo[1]) - 0.07         # the decks' foot
    Ht = Hd + float(dhi[1] - dlo[1])           # their top
    at = lambda x: T(x, Hd, 0) @ fitted(k, deck, length=Tc)[0]
    post = fitted(k, pillar)[0]
    span = [(deck, at(-Tc / 2)), (deck, at(Tc / 2))]
    rule = f"Kit of {what}: a pillar every {U:g} m under a {Tc:g} m deck, {L:g} m of decks between them, {Ht:g} m up; snap 0.5 m"
    piece = lambda pieces, desc: dict(kind="kit", desc=f"{desc}. {rule}", pieces=pieces, zone=zone, game=game,
                                      level=level, pivot=[0.0, 0.0, 0.0], module=[U, Tc, L, Ht])
    return {
        f"prefab-{zone}-kit-corner": piece([(pillar, post), (deck, at(0))], f"A pillar of {what} under its deck: turns the walkway, ends it or joins it"),
        f"prefab-{zone}-kit-wall": piece(span, f"Decks of {what}, {L:g} m between two pillars"),
        f"prefab-{zone}-kit-gate": piece(span, f"Decks of {what}, {L:g} m between two pillars"),
        f"prefab-{zone}-kit-tower": piece([(pillar, post), (tee, T(0, Hd, 0) @ fitted(k, tee, length=Tc)[0])], f"A junction of {what} on its pillar"),
    }


# raised walkways: zone, game, level, the deck, the pillar, the junction
CATWALKS = [
    ("j3-ctyind-catwalk", "jak3", "ctyinda", "city-ind-catwalk-main-01", "city-ind-catwalk-support-02", "city-ind-catwalk-T-01", "the industrial zone's catwalk on its red pillars"),
]

R_ = {}
GAME_OF = {}
for zone, game, level, deck, pillar, tee, what in CATWALKS:
    R_.update(catwalk(zone, game, level, deck, pillar, tee, what))
    GAME_OF.update({p: (game, level) for p in (deck, pillar, tee)})
for zone, game, level, wall, pillar, head, what in KITS:
    R_.update(kit(zone, game, level, wall, pillar, head, what))
    GAME_OF.update({p: (game, level) for p in (wall, pillar, head) if p})
    R_.update(floors(zone, R_[f"prefab-{zone}-kit-wall"]["module"], pillar, (game, level), what))
for make, zone, game, level, pillar, what in [
        (canal, "j2-ctygen", "jak2", "ctygenb", "city-canal-spacer-01", "Main Town's canal wall"),
        (port, "j3-ctyport", "jak3", "ctyport", "city-port-support-facade-01", "the port's walls")]:
    made = make()
    R_.update(made)
    GAME_OF.update({e[0]: (game, level) for v in made.values() for e in v["pieces"]})
    R_.update(floors(zone, made[f"prefab-{zone}-kit-wall"]["module"], pillar, (game, level), what))
made, Hb = citywall()
R_.update(made)
GAME_OF.update({e[0]: ("jak3", "ctywide") for v in made.values() for e in v["pieces"] if len(e) != 7})
U, Tc, L, _ = made["prefab-j3-ctywide-kit-wall"]["module"]
R_.update(floors("j3-ctywide", [U, Tc, L, Hb], "citywide-citywall-back-bottom-pillar", ("jak3", "ctywide"), "Haven's wall"))
fence, kv = village_fence()
R_.update(fence)
GAME_OF.update({p: ("jak2", "village1") for p in ("vil1-hut-post", "vil1-plank2")})
R_.update(floors("j1-village1", R_["prefab-j1-village1-kit-wall"]["module"], "vil1-hut-post", ("jak2", "village1"),
                 "Sandover's wooden fence"))

if __name__ == "__main__":
    # each piece's game and level: the recipe's own (src) where it says, else the zone's kit's; a
    # piece cut to a box: [piece, matrix, game, level, None, None, the box]
    src = lambda v, p: v.get("src", {}).get(p) or GAME_OF[p]
    row = lambda v, e: ([e[0], np.asarray(e[1]).round(5).tolist(), *e[2:]] if len(e) == 7 else
                        [e[0], np.asarray(e[1]).round(5).tolist(), *src(v, e[0])] + ([None, None, e[4]] if len(e) > 4 else []))
    out = {k: {**{a: b for a, b in v.items() if a not in ("pieces", "src")},
               "pieces": [row(v, e) for e in v["pieces"]]} for k, v in R_.items()}
    with open(recipes_path("kits"), "w", encoding="utf-8") as f:
        json.dump(out, f)
    for k, v in R_.items():
        print(f"{k:42s} {len(v['pieces']):3d} pieces  module U {v['module'][0]:g} T {v['module'][1]:g} L {v['module'][2]:g} H {v['module'][3]:g}")
    print(len(R_), "pieces")
