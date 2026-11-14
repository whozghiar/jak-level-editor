"""Prefabs for Jak Level Editor made of a game level's own pieces, arranged as the level arranges them.
This file is the engine the recipes_<set>.py scripts share.

A set is made in three steps (Python 3 with numpy and Pillow; the levels extracted in library/):

    python recipes_<set>.py              # composes the prefabs -> .cache/level-prefabs/recipes-<set>.json
    python run_build.py <set> all        # Blender builds and exports them -> library/prefabricated/<name>.glb
    python editor.py start; python review.py <set>; python editor.py stop   # a picture of each

The sets: ctysluma (Haven's old slums, Jak 3), slumc (the rebuilt slums, ctyslumb/c), citywall
(the wall around Haven, ctywide), ind (the industrial zone, ctyinda/b), port (ctyport, with Jak II's
port), spargus (wascitya/b), maintown (Jak II's Main Town and markets), sandover (Jak II's village1
and sagehut), kits (each zone's modular kit), fortress (Haven's fortress, outside and inside), stairs
(stairs of seven shapes in five zones' textures). study.py helps write a new set.

The method. A prefab holds only the level's pieces (its tie meshes, their textures, UVs and triangle
counts), never invented shapes; new prefabs come from recombining them as the level does:
- dressed modules (Composer): a facade module (a big wall piece) carries the details the game hangs
  on it (doors, windows, beams, pipes, stains); modules are turned out around a footprint and their
  floors stacked with the offsets measured in the level (Kit.dressings, Kit.stacking);
- bays and corners (Bays): an anchor piece every bay of a facade has once, with all the game puts in
  its bay, and the anchors where two facades meet; ring(nx, nz) closes a building;
- lifted clusters (lift, clusters): decor taken whole where the level made it;
- front-only facades are fine when named -facade-/-front- (the game's are open behind).

What the first sets taught:
- the game often flips its copies (their local Y down): keep each copy's own matrix (turned()),
  never rebuild a rotation from its yaw alone;
- never mix modules of different street levels or buildings of different heights: filter by height;
- limit what a column or a lift gathers (a height range, a radius, a keep regex); skip level-wide
  meshes (over 60 m) and the ground;
- a module on top of its stack drops the beams that lean on the floor above (Composer.trim);
- prefabs hold structures, not crumbs: nothing under about 2 m on its own; the game's buildings
  are 5,000 to 20,000 triangles.

Axes are the game's: Y up, meters, a prefab's front +Z; matrices are 4x4 numpy arrays."""
import collections, importlib.util, json, math, os, pickle, random, re
import numpy as np

REPO = os.path.dirname(os.path.dirname(os.path.dirname(os.path.abspath(__file__))))
LIB = os.path.join(REPO, "library")
WORK = os.path.join(REPO, ".cache", "level-prefabs")
_spec = importlib.util.spec_from_file_location(
    "patterns", os.path.join(REPO, "tools", "blender", "jak_structure_creation_helper", "patterns.py"))
P = importlib.util.module_from_spec(_spec); _spec.loader.exec_module(P)


def recipes_path(s):
    os.makedirs(WORK, exist_ok=True)
    return os.path.join(WORK, f"recipes-{s}.json")


# each set's zone (the game and the level that inspired it: "j3-ctyind"), its game, and the prefix its
# recipes' names had before the zone named them (stripped)
ZONES = {
    "ctysluma": ("j3-ctysluma", "jak3", "ctysluma-"),
    "slumc": ("j3-ctyslum", "jak3", "slumc-"),
    "citywall": ("j3-ctywide", "jak3", "haven-"),
    "ind": ("j3-ctyind", "jak3", "ctyind-"),
    "port": ("j3-ctyport", "jak3", "ctyport-"),
    "spargus": ("j3-wascity", "jak3", "spargus-"),
    "maintown": ("j2-ctygen", "jak2", "maintown-"),
    "maintown2": ("j2-ctygen", "jak2", "maintown-"),
    "details": ("", "", ""),       # recipes_details.py: the ground's details of each level, each names its own zone   # recipes_maintown2.py: ctygena and ctygenc's buildings and street pieces
    "sandover": ("j1-village1", "jak1", "sandover-"),
    "j2ind": ("j2-ctyind", "jak2", ""),
    "j2slum": ("j2-ctyslum", "jak2", ""),
    "kits": ("", "", ""),          # recipes_kits.py: each piece names its own zone
    "fortress": ("j3-fortress", "jak3", ""),   # recipes_fortress.py: the fortress, its outside and inside
    "stairs": ("", "", ""),        # recipes_stairs.py: stairs of several shapes, each names its own zone
    "airlock": ("j3-ctywide", "jak3", ""),   # recipes_airlock.py: a bay of Haven's wall with Jak II's airlock through it
}


def custom_name(s, name):
    """a recipe's prefab as the editor lists it: prefab-<zone>-<name> ("prefab-j3-ctyind-wall")"""
    zone, _, prefix = ZONES[s]
    if name.startswith(("prefab-", "custom_")):   # named already (custom_j3_fortress_exterior)
        return name
    return f"prefab-{zone}-{name[len(prefix):] if prefix and name.startswith(prefix) else name}"


def custom_meta(s, name, recipe, default_level):
    """what a custom prefab says it is (its asset extras' jle_prefab, which the editor reads)"""
    zone, game, _ = ZONES[s]
    zone, game = recipe.get("zone", zone), recipe.get("game", game)
    levels = collections.Counter(e[3] for e in recipe["pieces"] if len(e) > 3)
    meta = {"kind": "custom", "name": custom_name(s, name), "game": game,
            "level": levels.most_common(1)[0][0] if levels else default_level, "zone": zone,
            "description": recipe.get("desc", "")}
    if "module" in recipe:
        meta["module"] = recipe["module"]          # a kit's piece: U, T, L, H (recipes_kits.py)
    for k in ("turn", "objects"):                  # a kit's corner turned on a turn's bisector; a gate's objects of the game
        if k in recipe:
            meta[k] = recipe[k]
    return meta


def cached(name, make):
    """make()'s result, kept in WORK/cache-<name>.pkl: reading a level takes minutes, so a set's
    levels are read once (delete the file after changing what make() reads)"""
    path = os.path.join(WORK, f"cache-{name}.pkl")
    if os.path.exists(path):
        with open(path, "rb") as f:
            return pickle.load(f)
    os.makedirs(WORK, exist_ok=True)
    value = make()
    with open(path, "wb") as f:
        pickle.dump(value, f)
    return value


# ---------------------------------------------------------------- matrices (game axes)
# what lies on the ground: never a module's detail, never in a prefab on its own
GROUND = re.compile(r"dirt-pebbles|dirt-patch|rubble|raised-ground|recessed-ground|ground|road-rocks|cactus|crater|ditch|scorch|bullet-hole")


def T(x=0.0, y=0.0, z=0.0):
    """moved by (x, y, z)"""
    m = np.eye(4); m[:3, 3] = (x, y, z); return m


def R(yaw_deg):
    """turned around Y (up): local +z goes to (sin, 0, cos)"""
    a = math.radians(yaw_deg); c, s = math.cos(a), math.sin(a)
    m = np.eye(4); m[0, 0], m[0, 2], m[2, 0], m[2, 2] = c, s, -s, c; return m


def RX(deg):
    a = math.radians(deg); c, s = math.cos(a), math.sin(a)
    m = np.eye(4); m[1, 1], m[1, 2], m[2, 1], m[2, 2] = c, -s, s, c; return m


def RZ(deg):
    a = math.radians(deg); c, s = math.cos(a), math.sin(a)
    m = np.eye(4); m[0, 0], m[0, 1], m[1, 0], m[1, 1] = c, -s, s, c; return m


def S(x, y=None, z=None):
    """scaled by x (or x, y, z)"""
    return np.diag([x, x if y is None else y, x if z is None else z, 1.0])


def scale_of(m):
    return np.linalg.norm(m[:3, :3], axis=0)


def yaw_of(m):
    return math.degrees(math.atan2(m[0, 2], m[2, 2]))


# ---------------------------------------------------------------- reading a level
class Level:
    """one level's tie pieces: their local bounds and every copy's world matrix. The first reader
    (ctysluma's recipes and study.py use it); Kit reads several levels and measures modules"""

    def __init__(self, level, game="jak3"):
        self.level = level
        path = os.path.join(LIB, game, level, "decor", f"{level}-background.glb")
        j, _ = P.read_glb(path)
        self.bounds = {}     # piece -> (min, max) of its mesh, local
        self.copies = []     # (piece, world matrix)
        for n, m in P.world_nodes(j):
            name = n.get("name", "")
            if ".mb" not in name and not name.startswith("city-slum-litwindow"):
                continue
            piece = P.piece_name(name)
            mesh = j["meshes"][n["mesh"]]
            lo, hi = np.full(3, 1e9), np.full(3, -1e9)
            for prim in mesh["primitives"]:
                a = j["accessors"][prim["attributes"]["POSITION"]]
                lo = np.minimum(lo, a["min"]); hi = np.maximum(hi, a["max"])
            self.bounds[piece] = (lo, hi)
            self.copies.append((piece, m))
        self.names = sorted(self.bounds)

    def of(self, rx):
        return [(p, m) for p, m in self.copies if re.search(rx, p)]

    def size(self, piece, m=None):
        lo, hi = self.bounds[piece]
        return (hi - lo) * (scale_of(m) if m is not None else 1)

    def dressings(self, module_rx, detail_skip=r"facade-(bottom|mid|cap|side)|roof-woopanel|woodspans", margin=1.5):
        """{module piece: [(module matrix, [(detail, matrix relative to the module)])]}: every copy of
        the modules matching module_rx with the pieces the game hangs on it (inside its box, `margin` m
        around), each detail given to one module only (the nearest)"""
        mods = self.of(module_rx)
        inv = [np.linalg.inv(m) for _, m in mods]
        out = {p: [] for p, _ in mods}
        bag = [[] for _ in mods]
        for piece, m in self.copies:
            if re.search(detail_skip, piece) or GROUND.search(piece):
                continue
            pos = m[:3, 3]
            best, bd = None, 1e9
            for i, (mp, mm) in enumerate(mods):
                q = (inv[i] @ np.append(pos, 1.0))[:3]
                lo, hi = self.bounds[mp]
                sc = scale_of(mm)
                mg = margin / sc
                if np.all(q >= lo - mg) and np.all(q <= hi + mg):
                    d = np.linalg.norm((q - (lo + hi) / 2) * sc)
                    if d < bd:
                        best, bd = i, d
            if best is not None:
                bag[best].append((piece, inv[best] @ m))
        for i, (mp, mm) in enumerate(mods):
            out[mp].append((mm, bag[i]))
        return out


def dressed(module, mm, details, at):
    """the module and its details where the module goes (`at`: its new matrix)"""
    return [(module, at)] + [(p, at @ rel) for p, rel in details]


def save(recipes, path):
    """writes recipes {name: {kind, desc, pieces}} with [piece, matrix] entries: the pieces of one
    Jak 3 level, the set's (save_set writes each piece's game and level)"""
    with open(path, "w", encoding="utf-8") as f:
        json.dump({k: {**v, "pieces": [[p, np.asarray(m).round(5).tolist()] for p, m in v["pieces"]]}
                   for k, v in recipes.items()}, f)


class Kit:
    """the tie pieces of one or more levels: bounds[piece] (local), copies [(piece, world matrix,
    level)], game_of[piece] (the first level that has it, whose mesh Blender copies); and the
    measures of a level's facade modules, for Composer"""

    def __init__(self, levels):
        self.levels = levels
        self.bounds, self.copies, self.game_of = {}, [], {}
        for game, level in levels:
            path = os.path.join(LIB, game, level, "decor", f"{level}-background.glb")
            j, _ = P.read_glb(path)
            for n, m in P.world_nodes(j):
                name = n.get("name", "")
                if ".mb" not in name:
                    continue
                piece = P.piece_name(name)
                if piece not in self.bounds:
                    lo, hi = np.full(3, 1e9), np.full(3, -1e9)
                    for prim in j["meshes"][n["mesh"]]["primitives"]:
                        a = j["accessors"][prim["attributes"]["POSITION"]]
                        lo = np.minimum(lo, a["min"]); hi = np.maximum(hi, a["max"])
                    self.bounds[piece] = (lo, hi)
                    self.game_of[piece] = (game, level)
                self.copies.append((piece, m, level))
        self._frames = {}

    # ---------------------------------------------------------------- reading
    def of(self, rx, level=None):
        return [(p, m) for p, m, lv in self.copies if re.search(rx, p) and (level is None or lv == level)]

    def size(self, p, m=None):
        lo, hi = self.bounds[p]
        return (hi - lo) * (scale_of(m) if m is not None else 1)

    def counts(self, rx="."):
        return collections.Counter(p for p, _, _ in self.copies if re.search(rx, p))

    def corners(self, p, m):
        lo, hi = self.bounds[p]
        c = np.array([[x, y, z, 1.0] for x in (lo[0], hi[0]) for y in (lo[1], hi[1]) for z in (lo[2], hi[2])])
        return (m @ c.T).T[:, :3]

    def box(self, pieces):
        pts = np.vstack([self.corners(p, np.asarray(m)) for p, m in pieces])
        return pts.min(0), pts.max(0)

    # ---------------------------------------------------------------- modules
    def frame(self, p):
        """(front axis index, its sign, width axis index) of module p in its own axes"""
        if p in self._frames:
            return self._frames[p]
        lo, hi = self.bounds[p]
        fi = 0 if (hi[0] - lo[0]) < (hi[2] - lo[2]) else 2
        self._frames[p] = (fi, 1.0, 2 - fi)
        return self._frames[p]

    def measure_fronts(self, mods, dress):
        """the front's sign of each module: where the details the game hangs on it lie"""
        for p, insts in dress.items():
            fi, _, wi = self.frame(p)
            lo, hi = self.bounds[p]
            mid = (lo[fi] + hi[fi]) / 2
            votes = [np.sign(np.mean([rel[fi, 3] for _, rel in det]) - mid) for _, det in insts if det]
            s = 1.0 if sum(votes) >= 0 else -1.0
            self._frames[p] = (fi, s, wi)

    def A(self, p):
        """the rotation turning module p's front to +z"""
        fi, s, _ = self.frame(p)
        return {(2, 1.0): R(0), (2, -1.0): R(180), (0, 1.0): R(-90), (0, -1.0): R(90)}[(fi, s)]

    def geom(self, p, m):
        fi, s, wi = self.frame(p)
        lo, hi = self.bounds[p]
        sc = scale_of(m)
        return {"hw": (hi[wi] - lo[wi]) / 2 * sc[wi], "cw": (hi[wi] + lo[wi]) / 2 * sc[wi],
                "in": (-lo[fi] if s > 0 else hi[fi]) * sc[fi], "out": (hi[fi] if s > 0 else -lo[fi]) * sc[fi],
                "h": hi[1] * sc[1], "lo": lo[1] * sc[1], "s": sc}

    def dressings(self, module_rx, skip=None, margin=1.5, level=None):
        """{module: [(its matrix, [(detail, matrix relative to it)])]}: each copy of the modules with the
        pieces the game hangs on it (inside its box, `margin` m around), each detail on one module"""
        mods = self.of(module_rx, level)
        inv = [np.linalg.inv(m) for _, m in mods]
        bag = [[] for _ in mods]
        skip_rx = re.compile(skip or module_rx)
        for piece, m, lv in self.copies:
            if (level and lv != level) or skip_rx.search(piece) or GROUND.search(piece):
                continue
            pos = m[:3, 3]
            best, bd = None, 1e9
            for i, (mp, mm) in enumerate(mods):
                q = (inv[i] @ np.append(pos, 1.0))[:3]
                lo, hi = self.bounds[mp]
                mg = margin / scale_of(mm)
                if np.all(q >= lo - mg) and np.all(q <= hi + mg):
                    d = np.linalg.norm((q - (lo + hi) / 2) * scale_of(mm))
                    if d < bd:
                        best, bd = i, d
            if best is not None:
                bag[best].append((piece, inv[best] @ m))
        out = collections.defaultdict(list)
        for i, (mp, mm) in enumerate(mods):
            out[mp].append((mm, bag[i]))
        self.measure_fronts(mods, out)
        return dict(out)

    def stacking(self, module_rx):
        """{lower: [(upper, k (height per unit of the lower's y scale), out, along, count)]} as the level
        stacks its modules: same turn, one above the other"""
        mods = self.of(module_rx)
        pairs = collections.defaultdict(list)
        for pb, mb in mods:
            gb = self.geom(pb, mb)
            h = gb["h"] - gb["lo"]
            fb = mb[:3, :3] @ self.A(pb)[:3, :3].T @ np.array([0, 0, 1.0])
            fb /= np.linalg.norm(fb)
            wb = np.cross([0, 1.0, 0], fb)
            for pu, mu in mods:
                if mu is mb:
                    continue
                d = mu[:3, 3] - mb[:3, 3]
                if not (0.3 * h < d[1] < 1.5 * h):
                    continue
                fu = mu[:3, :3] @ self.A(pu)[:3, :3].T @ np.array([0, 0, 1.0])
                fu /= np.linalg.norm(fu)
                if np.dot(fu, fb) < 0.995:
                    continue
                along, out = float(np.dot(d, wb)), float(np.dot(d, fb))
                if abs(along) > 0.3 * gb["hw"] * 2 or abs(out) > 0.5 * gb["hw"] * 2:
                    continue
                pairs[(pb, pu)].append((d[1] / scale_of(mb)[1], out, along))
        table = collections.defaultdict(list)
        for (pb, pu), v in pairs.items():
            a = np.median(np.array(v), axis=0)
            table[pb].append((pu, float(a[0]), float(a[1]), float(a[2]), len(v)))
        for k in table:
            table[k].sort(key=lambda x: -x[4])
        return dict(table)


class Composer:
    """houses, walls and stacks of a kit's dressed modules"""

    def __init__(self, kit, dress, stack=None, seed=1):
        self.kit, self.D, self.ST = kit, dress, stack or {}
        self.rng = random.Random(seed)

    def pick(self, t, sw=None):
        inst = self.D[t]
        if sw is None:
            return self.rng.choice(inst)
        wi = self.kit.frame(t)[2]
        best = min(abs(scale_of(m)[wi] - sw) for m, _ in inst)
        return self.rng.choice([(m, d) for m, d in inst if abs(scale_of(m)[wi] - sw) <= best + 0.03])

    def trim(self, t, inst, above=1.5):
        """a module on top: without what the game leans against the floor above it"""
        mm, det = inst
        top = self.kit.bounds[t][1][1] + above / scale_of(mm)[1]
        keep = [(p, rel) for p, rel in det if self.kit.corners(p, rel)[:, 1].max() <= top]
        return mm, keep

    def place(self, t, inst, pos, yaw, drop=None):
        mm, det = inst
        g = self.kit.geom(t, mm)
        rot = R(yaw) @ self.kit.A(t)
        # centered along its width
        shift = (rot[:3, :3] @ np.eye(3)[self.kit.frame(t)[2]]) * g["cw"]
        at = T(*(np.asarray(pos, float) - shift)) @ rot @ S(*scale_of(mm))
        return [(t, at)] + [(p, at @ rel) for p, rel in det if not (drop and re.search(drop, p))]

    def column(self, t, floors, pos, yaw, sw=None, top=None, drop=None, ups=None):
        """a module and the floors above it as the level stacks them: (pieces, [(type, matrix, pos)], out total)"""
        pieces, tops, out_total = [], [], 0.0
        pos = np.array(pos, float)
        for f in range(floors):
            inst = self.pick(t, sw)
            if f + 1 == floors:
                inst = self.trim(t, inst)
            pieces += self.place(t, inst, pos, yaw, drop)
            tops.append((t, inst[0], pos.copy()))
            if f + 1 < floors:
                choices = self.ST.get(t) or []
                if ups and f < len(ups) and ups[f]:
                    choices = [c for c in choices if c[0] == ups[f]] or choices
                if top and f + 2 == floors:
                    choices = [c for c in choices if c[0] == top] or choices
                up, k, out, along, _ = choices[0]
                a = math.radians(yaw)
                pos = pos + np.array([math.sin(a) * out, k * scale_of(inst[0])[1], math.cos(a) * out])
                out_total += out
                t = up
        return pieces, tops, out_total

    def house(self, F, S_, floors, sw_f=None, sw_s=None, at=(0, 0, 0), sides=None, overlap=1.0, drop=None, ups=None):
        """closed on its four sides: F front and back, S_ the ends, each dressed by the game; floors an
        int or a list per side (front, right, back, left); (pieces, info)"""
        fl = floors if isinstance(floors, (list, tuple)) else [floors] * 4
        gf = self.kit.geom(F, self.pick(F, sw_f)[0])
        gs = self.kit.geom(S_, self.pick(S_, sw_s)[0])
        d_side = gf["hw"] + gs["in"] - overlap
        d_front = gs["hw"] + gf["in"] - overlap
        ax, ay, az = at
        walls = [(F, sw_f, (ax, ay, az + d_front), 0), (S_, sw_s, (ax + d_side, ay, az), 90),
                 (F, sw_f, (ax, ay, az - d_front), 180), (S_, sw_s, (ax - d_side, ay, az), -90)]
        if sides:
            walls = [(sides[i] or w[0], w[1], w[2], w[3]) for i, w in enumerate(walls)]
        pieces, tops, outs = [], [], []
        for (t, sw, pos, yaw), n in zip(walls, fl):
            p, tp, out = self.column(t, n, pos, yaw, sw, drop=drop, ups=ups)
            pieces += p; tops.append(tp[-1]); outs.append(out)
        t, m, pos = max(tops, key=lambda x: x[2][1])
        g = self.kit.geom(t, m)
        info = {"d_side": d_side, "d_front": d_front, "top": pos[1] + g["h"], "outs": outs,
                "w": 2 * (d_side + min(outs[1], outs[3])), "d": 2 * (d_front + min(outs[0], outs[2])), "at": at}
        return pieces, info

    def back_to_back(self, t, floors=1, gap=-0.5, sw=None, top=None, drop=None):
        """two of module t back to back: a wall dressed on both faces (gap about 0), or a block"""
        g = self.kit.geom(t, self.pick(t, sw)[0])
        a = g["in"] + gap
        pieces, tops = [], []
        for z, yaw in ((a, 0), (-a, 180)):
            p, tp, _ = self.column(t, floors, (0, 0, z), yaw, sw, top=top, drop=drop)
            pieces += p; tops.append(tp[-1])
        return pieces, {"a": a, "hw": g["hw"], "top": tops[0][2][1] + self.kit.geom(tops[0][0], tops[0][1])["h"]}


def lift(kit, center, radius, keep=None, drop=r"^$", height=4.0, below=1.5, level=None):
    """the level's own pieces around `center` (a cluster the level made), moved to the origin"""
    c = np.asarray(center, float)
    out = []
    for p, m, lv in kit.copies:
        if level and lv != level:
            continue
        q = m[:3, 3]
        if np.hypot(q[0] - c[0], q[2] - c[2]) <= radius and -below < q[1] - c[1] < height \
                and (keep is None or re.search(keep, p)) and not re.search(drop, p):
            out.append((p, T(-c[0], -c[1], -c[2]) @ m))
    return out


def clusters(kit, rx, r=6.0, level=None):
    """the copies of rx grouped where the level puts them together (within r m of each other)"""
    pts = kit.of(rx, level)
    groups = []
    for p, m in pts:
        hit = [g for g in groups if any(np.linalg.norm(m[:3, 3] - q[1][:3, 3]) < r for q in g)]
        if hit:
            g0 = hit[0]
            for g in hit[1:]:
                g0 += g
            groups = [x for x in groups if not any(x is g for g in hit[1:])]
            g0.append((p, m))
        else:
            groups.append([(p, m)])
    return sorted(groups, key=len, reverse=True)


def save_set(recipes, kit, path):
    """writes recipes {name: {kind, desc, pieces}} for blender_build.py: each piece as
    [piece, matrix, game, level], plus the center of a tfrag chunk (tfrag.TKit)"""
    tfrag = getattr(kit, "tfrag", {})
    out = {}
    for k, v in recipes.items():
        rows = []
        for p, m in v["pieces"]:
            rows.append([p, np.asarray(m).round(5).tolist(), *kit.game_of[p]]
                        + ([tfrag[p].round(5).tolist()] if p in tfrag else []))
        out[k] = {**{a: b for a, b in v.items() if a != "pieces"}, "pieces": rows}
    with open(path, "w", encoding="utf-8") as f:
        json.dump(out, f)


# ---------------------------------------------------------------- buildings of bays and corners
def lowest(kit, rx, r=3.0, level=None):
    """the copies of rx with none of them below within r m (the lowest of each stack)"""
    cs = kit.of(rx, level)
    return [(p, m) for p, m in cs
            if not any(np.hypot(*(q[[0, 2], 3] - m[[0, 2], 3])) < r and q[1, 3] < m[1, 3] - 0.5 for _, q in cs)]


def front_of(kit, p, m):
    f = m[:3, :3] @ (kit.A(p)[:3, :3].T @ np.array([0, 0, 1.0]))
    f[1] = 0
    return f / np.linalg.norm(f)


def hyaw(v):
    return math.degrees(math.atan2(v[0], v[2]))


def turned(M0, pos, d_yaw):
    """the copy M0 turned by d_yaw around the vertical and put at pos (its flips, its scale kept)"""
    rot = np.array(M0, float).copy(); rot[:3, 3] = 0
    return T(*pos) @ R(d_yaw) @ rot


class Bays:
    """a level's facades as bays (an anchor every bay has once, with what the game hangs in the bay)
    and corners (an anchor where two facades meet), to make buildings closed on their four sides"""

    def __init__(self, kit, bay_rx, corner_rx, width, skip=r"^$", depth_in=15.0, depth_out=12.0,
                 below=12.0, above=80.0, corner_r=16.0, level=None, max_size=60.0):
        self.kit, self.w = kit, width
        kit.dressings(bay_rx, level=level)          # the anchors' fronts
        bays = lowest(kit, bay_rx, level=level)
        corners = lowest(kit, corner_rx, level=level) if corner_rx else []
        self.ref = float(np.median([m[1, 3] for _, m in bays]))
        B = [(p, m, front_of(kit, p, m)) for p, m in bays]
        skip_rx = re.compile(skip)
        bag_b, bag_c = [[] for _ in B], [[] for _ in corners]
        # the anchors themselves (an upper floor's copies of them stay in the bays)
        anchor_ids = {id(m) for _, m in bays + corners}
        for piece, m, lv in kit.copies:
            if (level and lv != level) or skip_rx.search(piece) or id(m) in anchor_ids \
                    or float(np.max(kit.size(piece, m))) > max_size:
                continue
            q = m[:3, 3]
            best, bd = None, 1e9
            for i, (p, am, f) in enumerate(B):
                d = q - am[:3, 3]
                if not (-below <= d[1] <= above):
                    continue
                w = np.cross([0, 1.0, 0], f)
                along, out = float(np.dot(d, w)), float(np.dot(d, f))
                if abs(along) <= width / 2 + 0.5 and -depth_in <= out <= depth_out and abs(along) < bd:
                    best, bd = ("b", i), abs(along)
            for i, (p, cm) in enumerate(corners):
                d = q - cm[:3, 3]
                if -below <= d[1] <= above:
                    h = float(np.hypot(d[0], d[2]))
                    if h < corner_r and h * 0.8 < bd:
                        best, bd = ("c", i), h * 0.8
            if best:
                k, i = best
                (bag_b if k == "b" else bag_c)[i].append((piece, m))
        self.cols = [(p, m, f, bag) for (p, m, f), bag in zip(B, bag_b)]
        # each corner: where its two facades meet, its diagonal out
        self.corners = []
        for (cp, cm), bag in zip(corners, bag_c):
            c = cm[:3, 3]
            near = sorted(B, key=lambda b: np.linalg.norm(b[1][[0, 2], 3] - c[[0, 2]]))[:8]
            pair = next(((b1, b2) for i, b1 in enumerate(near) for b2 in near[i + 1:] if abs(np.dot(b1[2], b2[2])) < 0.3), None)
            if not pair:
                continue
            (p1, m1, f1), (p2, m2, f2) = pair
            w1, w2 = np.cross([0, 1.0, 0], f1), np.cross([0, 1.0, 0], f2)
            a1, a2 = m1[[0, 2], 3], m2[[0, 2], 3]
            try:
                t = np.linalg.solve(np.array([[w1[0], -w2[0]], [w1[2], -w2[2]]]), a2 - a1)
            except np.linalg.LinAlgError:
                continue
            X2 = a1 + t[0] * w1[[0, 2]]
            e = (abs(t[0]) + abs(t[1])) / 2
            if e > 45:
                continue
            X = np.array([X2[0], self.ref, X2[1]])
            self.corners.append({"p": cp, "m": cm, "X": X, "diag": (f1 + f2) / np.linalg.norm(f1 + f2), "e": e, "bag": bag,
                                 "fronts": (f1, f2)})
        es = [c["e"] for c in self.corners]
        self.e = float(np.median(es)) if es else width / 2
        self.corners = [c for c in self.corners if abs(c["e"] - self.e) < 1.5]

    def column(self, col, pos, front, drop=None, below=None):
        p, M0, f0, bag = col
        dy = hyaw(front) - hyaw(f0)
        base = np.array([pos[0], M0[1, 3] - self.ref + pos[1], pos[2]])
        at = turned(M0, base, dy)
        inv = np.linalg.inv(M0)
        out = [(p, at)]
        for q, m in bag:
            if drop and re.search(drop, q):
                continue
            if below is not None and m[1, 3] - self.ref < below:
                continue
            out.append((q, at @ inv @ m))
        return out

    def corner(self, c, X, diag, drop=None, below=None):
        dy = hyaw(diag) - hyaw(c["diag"])
        rot = R(dy)[:3, :3]
        off = c["m"][:3, 3] - c["X"]
        pos = np.array(X, float) + rot @ off
        at = turned(c["m"], pos, dy)
        inv = np.linalg.inv(c["m"])
        out = [(c["p"], at)]
        for q, m in c["bag"]:
            if drop and re.search(drop, q):
                continue
            if below is not None and m[1, 3] - self.ref < below:
                continue
            out.append((q, at @ inv @ m))
        return out

    def ring(self, nx, nz, rng, pick=None, cpick=None, drop=None, below=None, at=(0, 0, 0)):
        """nx bays along x, nz along z, corners where they meet; pick(side, i) -> a column"""
        hx, hz = (nx - 1) / 2 * self.w + self.e, (nz - 1) / 2 * self.w + self.e
        ax, ay, az = at
        out = []
        for s, (fx, fz), n, h in ((0, (0, 1), nx, hz), (1, (1, 0), nz, hx), (2, (0, -1), nx, hz), (3, (-1, 0), nz, hx)):
            f = np.array([fx, 0.0, fz])
            w = np.cross([0, 1.0, 0], f)
            for i in range(n):
                t = (i - (n - 1) / 2) * self.w
                pos = np.array([ax, ay, az]) + f * h + w * t
                col = pick(s, i) if pick else rng.choice(self.cols)
                out += self.column(col, pos, f, drop, below)
        for k, (sx, sz) in enumerate(((1, 1), (1, -1), (-1, -1), (-1, 1))):
            c = cpick(k) if cpick else rng.choice(self.corners)
            out += self.corner(c, (ax + sx * hx, ay, az + sz * hz), np.array([sx, 0, sz]) / math.sqrt(2), drop, below)
        return out, {"hx": hx, "hz": hz}


# ---------------------------------------------------------------- prefabs made of a set's prefabs
def compose_saved(path, make, levels=None):
    """adds to the saved recipes at `path` the prefabs make(kit, box, moved) returns ({name: recipe},
    entries as saved): box(n) is saved prefab n's box, moved(n, M) its entries with the middle of its
    foot at the origin, then moved by M. kit reads `levels` (by default those of the saved pieces)"""
    with open(path, encoding="utf-8") as f:
        rec = json.load(f)
    kit = Kit(levels or sorted({(e[2], e[3]) for k, v in rec.items() if not k.startswith("_") for e in v["pieces"]}))

    def box(n):
        return kit.box([(e[0], np.array(e[1])) for e in rec[n]["pieces"]])

    def moved(n, M):
        lo, hi = box(n)
        c = np.array([(lo[0] + hi[0]) / 2, lo[1], (lo[2] + hi[2]) / 2])
        return [[e[0], (M @ T(*(-c)) @ np.array(e[1])).round(5).tolist(), *e[2:]] for e in rec[n]["pieces"]]

    added = make(kit, box, moved)
    rec.update(added)
    with open(path, "w", encoding="utf-8") as f:
        json.dump(rec, f)
    return added
