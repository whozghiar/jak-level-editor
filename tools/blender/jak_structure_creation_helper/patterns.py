"""How the game builds, level by level: its buildings (the game's prefabs, rebuilt in Blender by
tools/level_prefabs/game_build.py into <library>/prefabricated/game/<game>/<level>/) measured part by
part, to build new ones the same way. For each
building: its size, its triangles, the game's pieces it is made of (prototypes, by role: facade,
roof, beam, window...), where they sit, how much they lean and change in size from one copy to the
next; for each texture: the surface it covers, facing which way, how many meters one repeat covers,
and whether it repeats over the part (tiled) or is laid once on it (fitted: a door, a window).

  python tools/game_buildings.py --build                  # <library>/building-patterns.json (a minute)
  python tools/game_buildings.py --level ctysluma         # a level's pattern, in words
  python tools/game_buildings.py --markdown <file.md>     # every level's, for the skills
  python tools/game_buildings.py --level ctysluma --compare <prefab.glb>  # unlike the level's buildings?
  python tools/game_buildings.py --selftest

The patterns describe the game's data: they stay in the library, out of git, like the texture index.
The game's prefabs are built first (tools/level_prefabs/game_build.py).
Part of the add-on (Blender's Python has numpy), so that Blender measures them without the
repository; tools/game_buildings.py runs it from the command line."""
import argparse, collections, json, math, os, re, struct, sys

import numpy as np

# the repository, when the add-on runs from it (tools/blender/<add-on>/): its data/ and library/
REPO = os.path.dirname(os.path.dirname(os.path.dirname(os.path.dirname(os.path.abspath(__file__)))))
# the types of the game's prefabs that are buildings (game_prefabs.json: house, building, structure, machine...)
TYPES = {"house", "building", "structure", "machine"}

# what a piece of a building is, from its name (the first that matches)
ROLES = [
    ("wear", r"blotch|stain|streak|dirt|grime|crack|showing-through|overlay|decal|soot|scorch|broken|damage-"),
    ("plant", r"vine|grass|cattail|bush|tree|leaf|fern|palm|flower|plant|moss|weed|reed"),
    ("wire", r"wire|cable|clothesline|rope|chain"),
    ("window", r"window|glass|shutter|pane\b|panes|bars"),
    ("door", r"(?<!out)door(?!frame)|gate|hatch"),   # not outdoor: Sandover's vil1-outdoor-light
    ("frame", r"frame|trim|border|lintel|sill"),
    ("roof", r"roof|shingle|tile|thatch|eave|gutter"),
    ("awning", r"awning|canopy|tarp|cloth|banner|flag|curtain|tent|sail"),
    ("pipe", r"pipe|tube|duct|vent|hose|exhaust|chimney"),
    ("railing", r"rail|fence|balust|banister"),
    ("stairs", r"stair|step|ladder|rung|ramp"),
    ("beam", r"beam|joist|rafter|brace|strut|girder|truss|plank|board|slat"),
    ("post", r"post|pole|pillar|column|stilt|support|stake|leg"),
    ("light", r"lamp|light|lantern|torch|bulb|neon"),
    ("sign", r"sign|poster|billboard"),
    ("spike", r"spike|horn|tusk|tooth|claw"),
    ("prop", r"crate|barrel|box|cart|sack|pot|jar|bucket|chair|table|bench|basket|urn|tank|can-|transformer"),
    ("facade", r"facade|building|bldg|house|wall|tower|block|panel|armor|plate|base|side|corner|arch"),
]


def role_of(name):
    n = re.sub(r"\.mb(-\d+)?$|-\d+$", "", name.lower())
    for role, rx in ROLES:
        if re.search(rx, n):
            return role
    return "other"


def piece_name(node_name):
    """the game's piece a node is a copy of: 'city-slum-window-01.mb-12' -> 'city-slum-window-01' (Blender's
    '.003' of a name met twice left out too, as core.piece_name does)"""
    return re.sub(r"(\.mb)?-\d+$", "", re.sub(r"\.\d{3}$", "", node_name)).removesuffix(".mb")


# ------------------------------------------------------------------------------------------------ glb
def read_glb(path):
    with open(path, "rb") as f:
        data = f.read()
    jl = struct.unpack_from("<I", data, 12)[0]
    j = json.loads(data[20:20 + jl])
    off = 20 + jl
    b = data[off + 8:off + 8 + struct.unpack_from("<I", data, off)[0]] if off < len(data) else b""
    return j, b


_DT = {5120: np.int8, 5121: np.uint8, 5122: np.int16, 5123: np.uint16, 5125: np.uint32, 5126: np.float32}
_N = {"SCALAR": 1, "VEC2": 2, "VEC3": 3, "VEC4": 4}


def accessor(j, b, i):
    a = j["accessors"][i]
    bv = j["bufferViews"][a["bufferView"]]
    dt, n = np.dtype(_DT[a["componentType"]]), _N[a["type"]]
    start = bv.get("byteOffset", 0) + a.get("byteOffset", 0)
    stride = bv.get("byteStride", 0) or dt.itemsize * n
    raw = np.frombuffer(b, dtype=np.uint8, count=stride * (a["count"] - 1) + dt.itemsize * n, offset=start)
    out = np.lib.stride_tricks.as_strided(raw, shape=(a["count"], dt.itemsize * n), strides=(stride, 1))
    out = np.ascontiguousarray(out).view(dt).reshape(a["count"], n).astype(np.float64)
    if a.get("normalized"):
        out /= float(np.iinfo(dt).max)
    return out


def node_matrix(n):
    if "matrix" in n:
        return np.array(n["matrix"], dtype=np.float64).reshape(4, 4).T
    t = np.array(n.get("translation", [0, 0, 0]), dtype=np.float64)
    x, y, z, w = n.get("rotation", [0, 0, 0, 1])
    r = np.array([[1 - 2 * (y * y + z * z), 2 * (x * y - z * w), 2 * (x * z + y * w)],
                  [2 * (x * y + z * w), 1 - 2 * (x * x + z * z), 2 * (y * z - x * w)],
                  [2 * (x * z - y * w), 2 * (y * z + x * w), 1 - 2 * (x * x + y * y)]])
    m = np.eye(4)
    m[:3, :3] = r * np.array(n.get("scale", [1, 1, 1]), dtype=np.float64)
    m[:3, 3] = t
    return m


def world_nodes(j):
    """(node, its world matrix) for every node with a mesh"""
    out = []

    def walk(i, parent):
        n = j["nodes"][i]
        m = parent @ node_matrix(n)
        if "mesh" in n:
            out.append((n, m))
        for c in n.get("children", []):
            walk(c, m)

    roots = j["scenes"][j.get("scene", 0)]["nodes"] if j.get("scenes") else range(len(j["nodes"]))
    for i in roots:
        walk(i, np.eye(4))
    return out


# ------------------------------------------------------------------------------------------------ a building
def measure_building(path):
    """{size, triangles, instances, pieces, by_role, textures, pieces_detail} of one prefab of the game"""
    j, b = read_glb(path)
    mats = [m.get("name", "") for m in j.get("materials", [])]
    meshes = {}  # mesh index -> [(texture, positions, uvs, triangles)]
    for mi, mesh in enumerate(j["meshes"]):
        prims = []
        for p in mesh["primitives"]:
            if p.get("mode", 4) != 4 or "POSITION" not in p["attributes"]:
                continue
            pos = accessor(j, b, p["attributes"]["POSITION"])
            idx = accessor(j, b, p["indices"]).astype(np.int64).reshape(-1, 3) if "indices" in p else \
                np.arange(len(pos)).reshape(-1, 3)
            uv = accessor(j, b, p["attributes"]["TEXCOORD_0"]) if "TEXCOORD_0" in p["attributes"] else None
            tex = re.sub(r"^jak[12]-", "", mats[p["material"]]) if "material" in p else ""
            prims.append((tex, pos, uv, idx))
        meshes[mi] = prims
    # each piece's front, in its own axes: where its faces turn, weighted by their area (a facade
    # module, open behind, turns them out of its building)
    fronts = {}
    for mi, prims in meshes.items():
        acc, tot = np.zeros(3), 0.0
        for _, pos, _, idx in prims:
            cr = np.cross(pos[idx[:, 1]] - pos[idx[:, 0]], pos[idx[:, 2]] - pos[idx[:, 0]])
            acc += cr.sum(0) / 2
            tot += 0.5 * np.linalg.norm(cr, axis=1).sum()
        fronts[mi] = (acc / tot).round(3).tolist() if tot else [0.0, 0.0, 0.0]
    inst = []
    tex = collections.defaultdict(lambda: collections.Counter())
    lo, hi = np.full(3, np.inf), np.full(3, -np.inf)
    for n, m in world_nodes(j):
        name = piece_name(n.get("name", ""))
        if name.startswith(("jle-", "JSC_")):
            continue                    # what Blender added: the roofs it closed, the collision
        role = role_of(name)
        tris, area = 0, 0.0
        plo, phi = np.full(3, np.inf), np.full(3, -np.inf)
        for t, pos, uv, idx in meshes.get(n["mesh"], []):
            w = pos @ m[:3, :3].T + m[:3, 3]
            plo, phi = np.minimum(plo, w.min(0)), np.maximum(phi, w.max(0))
            a, c, d = w[idx[:, 0]], w[idx[:, 1]], w[idx[:, 2]]
            cr = np.cross(c - a, d - a)
            ar = 0.5 * np.linalg.norm(cr, axis=1)
            keep = ar > 1e-6
            if not keep.any():
                continue
            nrm = cr[keep] / (2 * ar[keep, None])
            ar = ar[keep]
            tris += int(keep.sum())
            area += float(ar.sum())
            s = tex[t]
            s["area"] += float(ar.sum())
            s["tris"] += int(keep.sum())
            s["wall"] += float(ar[np.abs(nrm[:, 1]) < 0.5].sum())
            s["top"] += float(ar[nrm[:, 1] >= 0.5].sum())
            s["bottom"] += float(ar[nrm[:, 1] <= -0.5].sum())
            if uv is not None:
                u0, u1, u2 = uv[idx[keep, 0]], uv[idx[keep, 1]], uv[idx[keep, 2]]
                uva = 0.5 * np.abs((u1[:, 0] - u0[:, 0]) * (u2[:, 1] - u0[:, 1]) - (u2[:, 0] - u0[:, 0]) * (u1[:, 1] - u0[:, 1]))
                ok = uva > 1e-9
                if ok.any():
                    mpr = np.sqrt(ar[ok] / uva[ok])  # meters one repeat of the image covers
                    s["mpr_sum"] += float((mpr * ar[ok]).sum())
                    s["mpr_w"] += float(ar[ok].sum())
                    # which image axis climbs the wall (v up: the image stands as drawn)
                    wl = ok & (np.abs(nrm[:, 1]) < 0.5)
                    if wl.any():
                        e1, e2 = (c - a)[keep][wl], (d - a)[keep][wl]
                        du1, du2 = (u1 - u0)[wl], (u2 - u0)[wl]
                        det = du1[:, 0] * du2[:, 1] - du2[:, 0] * du1[:, 1]
                        g = np.abs(det) > 1e-12
                        if g.any():
                            dpdv = (-du2[g, 0, None] * e1[g] + du1[g, 0, None] * e2[g]) / det[g, None]
                            dpdu = (du2[g, 1, None] * e1[g] - du1[g, 1, None] * e2[g]) / det[g, None]
                            vy = np.abs(dpdv[:, 1]) / (np.linalg.norm(dpdv, axis=1) + 1e-9)
                            uy = np.abs(dpdu[:, 1]) / (np.linalg.norm(dpdu, axis=1) + 1e-9)
                            s["v_up"] += float(ar[wl][g][vy > uy].sum())
                            s["axis_w"] += float(ar[wl][g].sum())
                span = np.ptp(uv[np.unique(idx)], axis=0) if len(idx) else np.zeros(2)
                if span[0] <= 1.05 and span[1] <= 1.05:
                    s["fitted"] += float(ar.sum())
                s["uv_w"] += float(ar.sum())
            s["role_" + role] += float(ar.sum())
        if not np.isfinite(plo).all():
            continue
        lo, hi = np.minimum(lo, plo), np.maximum(hi, phi)
        up = m[:3, :3] @ np.array([0.0, 1.0, 0.0])
        sc = np.linalg.norm(m[:3, :3], axis=0)
        tilt = math.degrees(math.acos(max(-1.0, min(1.0, abs(up[1]) / (np.linalg.norm(up) + 1e-12)))))
        mlo = np.min([pos.min(0) for _, pos, _, _ in meshes.get(n["mesh"], [])], axis=0)
        mhi = np.max([pos.max(0) for _, pos, _, _ in meshes.get(n["mesh"], [])], axis=0)
        inst.append({"piece": name, "role": role, "tris": tris, "area": area, "lo": plo, "hi": phi, "front": fronts[n["mesh"]],
                     "scale": sc, "tilt": tilt, "rot": m[:3, :3] / np.maximum(sc, 1e-9), "local": (mlo, mhi)})
    if not inst:
        return None
    size = hi - lo
    by_role = collections.defaultdict(lambda: {"instances": 0, "triangles": 0, "area": 0.0, "pieces": set(),
                                               "heights": [], "tilts": []})
    pieces = collections.defaultdict(lambda: {"role": "", "copies": 0, "triangles": 0, "size": None, "scales": []})
    for i in inst:
        r = by_role[i["role"]]
        r["instances"] += 1
        r["triangles"] += i["tris"]
        r["area"] += i["area"]
        r["pieces"].add(i["piece"])
        r["heights"].append(float(((i["lo"][1] + i["hi"][1]) / 2 - lo[1]) / max(size[1], 1e-6)))
        r["tilts"].append(i["tilt"])
        p = pieces[i["piece"]]
        p["role"], p["copies"], p["triangles"], p["front"] = i["role"], p["copies"] + 1, i["tris"], i["front"]
        p["size"] = (i["hi"] - i["lo"]).round(2).tolist()
        p["scales"].append(i["scale"])
    # where each copy sits: its foot's height in the building, the side it faces (its own axis
    # pointing out of the building), how far it is turned from that side, whether it is on the edge
    centre = (lo + hi) / 2
    places = collections.defaultdict(list)
    centres = np.array([(i["lo"] + i["hi"]) / 2 for i in inst])
    for k, i in enumerate(inst):
        c = centres[k]
        d = np.array([c[0] - centre[0], 0.0, c[2] - centre[2]])
        edge = min(c[0] - lo[0], hi[0] - c[0], c[2] - lo[2], hi[2] - c[2]) / max(min(size[0], size[2]), 1e-6)
        # out of the building: towards its nearest side, the nearer the surer
        gaps = {(-1, 0): c[0] - lo[0], (1, 0): hi[0] - c[0], (0, -1): c[2] - lo[2], (0, 1): hi[2] - c[2]}
        side_n = min(gaps, key=gaps.get)
        weight = max(0.0, 1.0 - gaps[side_n] / max(0.5 * min(size[0], size[2]), 1e-6))
        d = np.array([side_n[0], 0.0, side_n[1]])
        out = i["rot"].T @ d
        axes = {"+x": out[0], "-x": -out[0], "+z": out[2], "-z": -out[2]}
        axis = max(axes, key=axes.get)
        wa = i["rot"] @ {"+x": [1, 0, 0], "-x": [-1, 0, 0], "+z": [0, 0, 1], "-z": [0, 0, -1]}[axis]
        side = np.array([1.0, 0, 0]) if abs(d[0]) / max(size[0], 1e-6) > abs(d[2]) / max(size[2], 1e-6) else np.array([0, 0, 1.0])
        turn = math.degrees(math.acos(min(1.0, abs(float(np.dot(wa, side))) / (np.linalg.norm(wa) + 1e-9))))
        close = np.nonzero(np.linalg.norm(centres - c, axis=1) < 1.0)[0]
        near = [inst[j]["piece"] for j in close if j != k and inst[j]["piece"] != i["piece"]]
        places[i["piece"]].append({"foot": float((i["lo"][1] - lo[1]) / max(size[1], 1e-6)), "axis": axis, "weight": weight,
                                   "turn": turn, "edge": edge, "with": near, "local": i["local"]})
    return {
        "places": places,
        "size": size.round(2).tolist(),
        "triangles": int(sum(i["tris"] for i in inst)),
        "instances": len(inst),
        "pieces": len(pieces),
        "by_role": {k: {"instances": v["instances"], "triangles": v["triangles"], "area": round(v["area"], 1),
                        "pieces": sorted(v["pieces"]), "height": round(float(np.median(v["heights"])), 2),
                        "tilt": round(float(np.median(v["tilts"])), 1)} for k, v in by_role.items()},
        "piece_detail": {k: {"role": v["role"], "copies": v["copies"], "triangles": v["triangles"], "size": v["size"],
                             "front": v["front"],
                             "scale": np.mean(v["scales"], 0).round(2).tolist(),
                             "scale_spread": float(np.std(v["scales"], 0).mean().round(3)) if v["copies"] > 1 else 0.0}
                         for k, v in pieces.items()},
        "textures": {t: dict(s) for t, s in tex.items()},
    }


def building_copies(path):
    """the copies a building of the game is made of: [(piece, role, 4x4 matrix as rows)], in the
    game's axes around the prefab's pivot (the bottom middle of the building)"""
    j, _ = read_glb(path)
    return [(piece_name(n.get("name", "")), role_of(piece_name(n.get("name", ""))), m.round(5).tolist())
            for n, m in world_nodes(j)]


# ------------------------------------------------------------------------------------------------ the levels
def slug(name):
    out = ""
    for c in name.lower():
        if c.isascii() and c.isalnum():
            out += c
        elif out and not out.endswith("-"):
            out += "-"
    return out.rstrip("-") or "prefab"


def game_prefabs(library, game):
    """(path, what it says it is) of each of the game's prefabs: <library>/prefabricated/game/<game>/
    <level>/*.glb, their asset extras' jle_prefab {name, game, level, type, description}"""
    for folder, _, files in sorted(os.walk(os.path.join(library, "prefabricated", "game", game))):
        for f in sorted(files):
            if f.endswith(".glb"):
                path = os.path.join(folder, f)
                try:
                    j, _ = read_glb(path)
                except (OSError, ValueError, struct.error) as e:   # being written, or broken: the others measured
                    print("skipped", path, e)
                    continue
                meta = j.get("asset", {}).get("extras", {}).get("jle_prefab", {})
                yield path, dict(meta, level=meta.get("level") or os.path.basename(folder))


def build(library, games=("jak3", "jak2", "jak1"), out_path=None):
    out = {"_about": "the game's buildings measured by the add-on's patterns.py (the game's data: not in git)"}
    root = os.path.join(library, "prefabricated", "game")
    for game in games:
        levels = collections.defaultdict(list)
        for path, meta in game_prefabs(library, game):
            if meta.get("type") not in TYPES:
                continue
            m = measure_building(path)
            if m:
                m.update(name=meta.get("name", os.path.basename(path)[:-4]), category=meta["type"],
                         file=os.path.relpath(path, root).replace(os.sep, "/"))
                levels[meta["level"]].append(m)
        out[game] = {lv: summarize(bs) for lv, bs in sorted(levels.items())}
        print(game, sum(len(v) for v in levels.values()), "buildings in", len(levels), "levels")
    out_path = out_path or os.path.join(library, "building-patterns.json")
    with open(out_path, "w", encoding="utf-8") as f:
        json.dump(out, f, indent=1)
    print("written", out_path)
    return out


def summarize(buildings):
    """a level's pattern from its buildings"""
    tex = collections.defaultdict(collections.Counter)
    for b in buildings:
        for t, s in b["textures"].items():
            tex[t].update(s)
    textures = {}
    for t, s in sorted(tex.items(), key=lambda x: -x[1]["area"]):
        if s["area"] < 1.0:
            continue
        roles = {k[5:]: v for k, v in s.items() if k.startswith("role_")}
        textures[t] = {
            "role": max(roles, key=roles.get) if roles else "other",
            "area": round(s["area"], 1),
            "triangles": s["tris"],
            "faces": {k: round(s[k] / s["area"], 2) for k in ("wall", "top", "bottom")},
            "meters_per_repeat": round(s["mpr_sum"] / s["mpr_w"], 2) if s["mpr_w"] else None,
            "fitted": round(s["fitted"] / s["uv_w"], 2) if s["uv_w"] else None,
            "image_upright": round(s["v_up"] / s["axis_w"], 2) if s["axis_w"] else None,
        }
    pieces = {}
    for b in buildings:
        for k, v in b["piece_detail"].items():
            p = pieces.setdefault(k, {"role": v["role"], "triangles": v["triangles"], "size": v["size"], "front": v["front"],
                                      "copies": 0, "buildings": 0, "scale": v["scale"], "scale_spread": 0.0,
                                      "file": b["file"]})
            p["copies"] += v["copies"]
            p["buildings"] += 1
            p["scale_spread"] = max(p["scale_spread"], v["scale_spread"])
            p.setdefault("_places", []).extend(b["places"][k])
            p.setdefault("_per", []).append(v["copies"])
            p.setdefault("_scales", []).append(v["scale"])
    for k, p in pieces.items():
        pl = p.pop("_places")
        lo_, hi_ = pl[0]["local"]
        p["local_size"] = (np.array(hi_) - np.array(lo_)).round(2).tolist()
        p["local_min"] = np.array(lo_).round(2).tolist()
        feet = np.array([x["foot"] for x in pl])
        p["foot"] = np.quantile(feet, [0.1, 0.5, 0.9]).round(2).tolist()
        axes = collections.Counter()
        for x in pl:
            axes[x["axis"]] += x["weight"]
        axes = collections.Counter({k: round(v, 2) for k, v in axes.items() if v > 0})
        p["faces"] = dict(axes)
        p["faces_out"] = axes.most_common(1)[0][0] if axes else None
        p["faces_out_share"] = round(axes.most_common(1)[0][1] / max(sum(axes.values()), 1e-9), 2) if axes else 0
        p["on_edge"] = round(float(np.mean([x["edge"] < 0.25 for x in pl])), 2)
        p["turn"] = round(float(np.median([x["turn"] for x in pl])), 1)
        p["per_building"] = round(float(np.median(p.pop("_per"))), 1)
        sc = np.array(p.pop("_scales"))
        p["scale_range"] = [sc.min(0).round(2).tolist(), sc.max(0).round(2).tolist()]
        w = collections.Counter(n for x in pl for n in set(x["with"]))
        p["with"] = [n for n, c in w.most_common(3) if c >= 0.5 * len(pl)]
    roles = collections.defaultdict(lambda: {"instances": [], "triangles": [], "height": [], "tilt": [], "pieces": set()})
    for b in buildings:
        for k, v in b["by_role"].items():
            r = roles[k]
            r["instances"].append(v["instances"])
            r["triangles"].append(v["triangles"])
            r["height"].append(v["height"])
            r["tilt"].append(v["tilt"])
            r["pieces"].update(v["pieces"])
    med = lambda v: round(float(np.median(v)), 2) if len(v) else 0
    sizes = np.array([b["size"] for b in buildings])
    facade = [2 * (b["size"][0] + b["size"][2]) * b["size"][1] for b in buildings]
    return {
        "buildings": [{k: b[k] for k in ("name", "category", "file", "size", "triangles", "instances", "pieces")}
                      for b in buildings],
        "size": {"median": np.median(sizes, 0).round(1).tolist(), "min": sizes.min(0).round(1).tolist(),
                 "max": sizes.max(0).round(1).tolist()},
        "triangles": {"median": int(np.median([b["triangles"] for b in buildings])),
                      "per_m2_of_facade": round(float(np.median([b["triangles"] / max(f, 1) for b, f in
                                                                 zip(buildings, facade)])), 2),
                      "per_m2_of_facade_max": round(float(max(b["triangles"] / max(f, 1) for b, f in
                                                              zip(buildings, facade))), 2)},
        "instances": int(np.median([b["instances"] for b in buildings])),
        "pieces": int(np.median([b["pieces"] for b in buildings])),
        "roles": {k: {"per_building": med(v["instances"]), "triangles": med(v["triangles"]),
                      "height": med(v["height"]), "tilt": med(v["tilt"]), "pieces": sorted(v["pieces"])[:12]}
                  for k, v in sorted(roles.items(), key=lambda x: -sum(x[1]["instances"]))},
        "kit": dict(sorted(pieces.items(), key=lambda x: -x[1]["copies"])),
        "textures": textures,
    }


# ------------------------------------------------------------------------------------------------ in words
def describe(game, level, p, n_pieces=4, n_tex=8):
    s, t = p["size"]["median"], p["triangles"]
    lines = [f"### {level} ({ {'jak1': 'Jak 1', 'jak2': 'Jak II'}.get(game, 'Jak 3')}, {len(p['buildings'])} buildings: "
             + ", ".join(sorted({b['category'] for b in p['buildings']})) + ")", "",
             f"- Size: {s[0]:g} x {s[2]:g} m, {s[1]:g} m high (median); from {p['size']['min'][1]:g} to "
             f"{p['size']['max'][1]:g} m high.",
             f"- Budget: {t['median']} triangles a building (median), {t['per_m2_of_facade']} per m2 of facade; "
             f"{p['instances']} copies of {p['pieces']} of the game's pieces."]
    for role, r in list(p["roles"].items())[:9]:
        kit = p["kit"]
        ps = [k for k in kit if kit[k]["role"] == role][:n_pieces]
        desc = ", ".join(f"`{k}` ({kit[k]['size'][0]:g} x {kit[k]['size'][1]:g} x {kit[k]['size'][2]:g} m, "
                         f"{kit[k]['triangles']} tris" + (", sizes vary" if kit[k]['scale_spread'] > 0.05 else "") + ")"
                         for k in ps)
        lean = f", leaning {r['tilt']:g} deg" if role in ("facade", "post") and r["tilt"] >= 2 else ""
        lines.append(f"- {role}: {r['per_building']:g} a building at {round(r['height'] * 100)} % of its height"
                     f"{lean}, {r['triangles']:g} tris: {desc}")
    tl = []
    for name, x in list(p["textures"].items())[:n_tex]:
        how = "laid once (fitted)" if (x["fitted"] or 0) >= 0.6 else (
            f"repeated every {x['meters_per_repeat']:g} m" if x["meters_per_repeat"] else "repeated")
        face = max(x["faces"], key=x["faces"].get)
        up = "" if x["image_upright"] is None or face != "wall" else (
            ", image upright" if x["image_upright"] >= 0.6 else ", image on its side" if x["image_upright"] <= 0.4 else "")
        tl.append(f"`{name}` ({x['role']}, {face}s, {how}{up})")
    lines.append("- Textures, the most used first: " + "; ".join(tl) + ".")
    return "\n".join(lines)


def markdown(patterns):
    out = []
    for game in ("jak3", "jak2"):
        for level, p in patterns.get(game, {}).items():
            out.append(describe(game, level, p))
    return "\n\n".join(out) + "\n"


def too_dense(tris, size, pattern, level):
    """`tris` drawn over a whole `size` (x, height, z, meters) far denser than the level's buildings:
    what to say, else None"""
    per = tris / max(2 * (size[0] + size[2]) * size[1], 1)
    usual, usual_per = pattern["triangles"]["median"], pattern["triangles"]["per_m2_of_facade"]
    densest = pattern["triangles"].get("per_m2_of_facade_max", usual_per)
    if per > max(1.5 * usual_per, 1.1 * densest):
        return (f"{tris} triangles drawn, {per:.2f} per m2 of facade: {level}'s buildings have {usual_per} "
                f"({usual} a building), {densest} the densest: fewer, larger faces, the details as the game's pieces")
    return None


def compare(path, pattern, level):
    """what a prefab made for `level` (in Blender, by an assistant) does unlike the level's buildings:
    its triangles, the textures the level's buildings never wear, those it repeats where the game lays
    them once; lines of text, [] when it follows them"""
    m = measure_building(path)
    if not m:
        return [f"{path}: nothing drawn"]
    out = []
    s = m["size"]
    drawn = collections.defaultdict(collections.Counter)
    for t, x in m["textures"].items():
        if "collision" not in t:
            drawn[re.sub(r"\.\d{3}$", "", t)].update(x)
    note = too_dense(sum(x["tris"] for x in drawn.values()), s, pattern, level)
    if note:
        out.append(note)
    known = set(pattern["textures"])
    foreign = sorted(t for t in drawn if re.sub(r"^jle-|^jak[12]-|-decal$", "", t) not in known)
    if foreign:
        out.append(f"textures {level}'s buildings never wear: {', '.join(foreign[:8])}")
    for t, x in drawn.items():
        rule = pattern["textures"].get(re.sub(r"^jle-|^jak[12]-|-decal$", "", t))
        if rule and (rule["fitted"] or 0) >= 0.6 and x.get("uv_w") and x.get("fitted", 0) / x["uv_w"] < 0.5:
            out.append(f"{t}: repeated, where the game lays it once on a face")
    return out


def selftest():
    assert role_of("city-slum-roof-woodslats-01.mb") == "roof"
    assert role_of("city-slum-facade-bottom-24w-12h-01.mb-3") == "facade"
    assert role_of("city-slum-blotch-withstreaks-01.mb") == "wear"
    assert role_of("wascity-window-glass-litwindow-01.mb") == "window"
    assert role_of("city-slum-doorframe-01.mb") == "frame"
    assert piece_name("city-slum-window-01.mb-12") == "city-slum-window-01"
    assert piece_name("city-slum-woodbeam-small-01.mb-306.003") == "city-slum-woodbeam-small-01"
    assert slug("Slum building (two floors)") == "slum-building-two-floors"
    # a quad 2 x 2 m, its image repeated twice: one repeat every 1 m, upright, tiled
    m = np.eye(4)
    assert np.allclose(node_matrix({"translation": [1, 2, 3]})[:3, 3], [1, 2, 3])
    assert np.allclose(m, node_matrix({}))
    # 1.0 a m2 of facade usual, 2.0 the densest: a 10 m cube (400 m2 of facade) passes under 880 triangles
    pat = {"triangles": {"median": 400, "per_m2_of_facade": 1.0, "per_m2_of_facade_max": 2.0}}
    assert too_dense(800, (10, 10, 10), pat, "x") is None and "per m2" in too_dense(1000, (10, 10, 10), pat, "x")
    print("selftest ok")


def main():
    # the command line runs from the repository: the editor's library (Blender's add-on never gets here)
    sys.path.insert(0, os.path.join(REPO, "tools"))
    import editor_library
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    ap.add_argument("--library", default=editor_library.library())
    ap.add_argument("--build", action="store_true")
    ap.add_argument("--level")
    ap.add_argument("--game", default="")
    ap.add_argument("--markdown")
    ap.add_argument("--compare", metavar="PREFAB", help="a prefab made for --level, checked against its buildings")
    ap.add_argument("--selftest", action="store_true")
    a = ap.parse_args()
    if a.selftest:
        return selftest()
    path = os.path.join(a.library, "building-patterns.json")
    if a.build or not os.path.isfile(path):
        pat = build(a.library)
    else:
        with open(path, encoding="utf-8") as f:
            pat = json.load(f)
    if a.level and not a.compare:
        for game in ([a.game] if a.game else ("jak3", "jak2")):
            if a.level in pat.get(game, {}):
                print(describe(game, a.level, pat[game][a.level], n_pieces=6, n_tex=12))
    if a.compare:
        game = a.game or next(g for g in ("jak3", "jak2") if a.level in pat.get(g, {}))
        notes = compare(a.compare, pat[game][a.level], a.level)
        print("\n".join(notes) if notes else f"like {a.level}'s buildings")
    if a.markdown:
        with open(a.markdown, "w", encoding="utf-8") as f:
            f.write(markdown(pat))
        print("written", a.markdown)


if __name__ == "__main__":
    sys.exit(main())
