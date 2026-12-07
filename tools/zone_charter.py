#!/usr/bin/env python3
"""What a level's decor is made of, measured: the numbers behind a zone's design charter
(.claude/skills/skill-zone-design). Reads <library>/<game>/<level>/decor/<level>-background.glb:

- its background (tfrag: walls, floors, big masses), its pieces (tie: prototypes and their copies)
  and its small props (shrub): triangles, how big a triangle is, how often a piece is reused;
- its pieces by kind (wall, roof, frame, pipe, window, door, lamp, sign, railing, trim, plant,
  prop, wear...): how many, their triangles and size;
- its textures: image size, average color, the share of the surface each covers, meters per
  repeat on the faces;
- its light (the vertex colors the game baked): brightness and tint.

    python tools/zone_charter.py --game jak2 ctysluma ctygena ...   # a table per level (markdown)
    python tools/zone_charter.py --game jak2 --json out.json ctysluma
    python tools/zone_charter.py --selftest
"""
import argparse
import colorsys
import io
import json
import math
import os
import re
import struct
import sys
from collections import Counter, defaultdict

HERE = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
sys.path.insert(0, os.path.join(HERE, "tools"))
import editor_library  # noqa: E402
LIB = editor_library.library()

# a piece's kind by the words of its name (the first that matches)
KINDS = [
    ("wear", r"stain|decal|blotch|streak|dirt-patch|crack|graffiti|puddle|scorch|grime"),
    ("plant", r"vine|plant|tree|grass|bush|leaf|flower|shrub|cattail|weed|moss|hedge|cabbage|marrow"),
    ("lamp", r"lamp|light|neon|bulb|lantern"),
    ("sign", r"sign|banner|poster|flag|logo|praxis|billboard"),
    ("window", r"window|pane|shutter"),
    ("door", r"door|gate|arch|portal|entry"),
    ("roof", r"roof|awning|canopy|shingle|slat|tarp"),
    ("pipe", r"pipe|tube|duct|vent|chimney|cable|wire|hose|drain"),
    ("railing", r"rail|fence|balust|grate|grill|bars"),
    ("stairs", r"stair|step|ladder|ramp"),
    ("frame", r"beam|post|pillar|column|support|brace|girder|strut|frame|truss|stud|bracket|joist"),
    ("trim", r"trim|bevel|cap|edge|border|rim|cornice|ledge|lip|band|corner|gapfill|filler|half-cylinder"),
    ("prop", r"crate|barrel|box|can|bucket|cart|stand|stall|table|chair|bench|bottle|sack|basket|pot|jar|tank|bin|statue|fountain"),
    ("guard", r"turret|gun|cannon|security|sentry"),
    ("water", r"canal|water|bridge|dock|pier|quay|seawall|sea-wall"),
    ("wall", r"wall|facade|panel|block|plate|siding|brick|stone|plaster|slab|base|tower|building|house|bldg|hut|shack"),
    ("ground", r"ground|floor|cobble|street|road|path|pavement|tile|dirt|sand"),
]


def kind_of(name):
    n = name.lower()
    for k, rx in KINDS:
        if re.search(rx, n):
            return k
    return "other"


def piece_name(name):
    """a node's piece: its name without the copy number (city-slum-roof-01.mb-581 -> city-slum-roof-01)"""
    if ".mb" in name:
        return re.sub(r"\.mb(-\d+)?$", "", name)
    return re.sub(r"-\d+$", "", name)


# --- glTF reading ---------------------------------------------------------------------------------

COMP = {5120: ("b", 1), 5121: ("B", 1), 5122: ("h", 2), 5123: ("H", 2), 5125: ("I", 4), 5126: ("f", 4)}
NCOMP = {"SCALAR": 1, "VEC2": 2, "VEC3": 3, "VEC4": 4}


class Glb:
    def __init__(self, path):
        b = open(path, "rb").read()
        n = struct.unpack_from("<I", b, 12)[0]
        self.j = json.loads(b[20:20 + n])
        off = 20 + n
        # a level with no decor of its own has no binary chunk
        ln = struct.unpack_from("<I", b, off)[0] if len(b) >= off + 8 else 0
        self.bin = b[off + 8:off + 8 + ln]

    def view(self, i):
        v = self.j["bufferViews"][i]
        o = v.get("byteOffset", 0)
        return self.bin[o:o + v["byteLength"]]

    def acc(self, i):
        a = self.j["accessors"][i]
        fmt, size = COMP[a["componentType"]]
        nc = NCOMP[a["type"]]
        v = self.j["bufferViews"][a["bufferView"]]
        o = v.get("byteOffset", 0) + a.get("byteOffset", 0)
        stride = v.get("byteStride", size * nc)
        out = []
        norm = a.get("normalized", False)
        scale = {5121: 255.0, 5123: 65535.0, 5120: 127.0, 5122: 32767.0}.get(a["componentType"], 1.0)
        for k in range(a["count"]):
            t = struct.unpack_from("<" + fmt * nc, self.bin, o + k * stride)
            if norm:
                t = tuple(x / scale for x in t)
            out.append(t if nc > 1 else t[0])
        return out


def mat4(nd):
    if "matrix" in nd:
        m = nd["matrix"]
        return [[m[c * 4 + r] for c in range(4)] for r in range(4)]
    t = nd.get("translation", [0, 0, 0])
    s = nd.get("scale", [1, 1, 1])
    x, y, z, w = nd.get("rotation", [0, 0, 0, 1])
    r = [[1 - 2 * (y * y + z * z), 2 * (x * y - z * w), 2 * (x * z + y * w)],
         [2 * (x * y + z * w), 1 - 2 * (x * x + z * z), 2 * (y * z - x * w)],
         [2 * (x * z - y * w), 2 * (y * z + x * w), 1 - 2 * (x * x + y * y)]]
    return [[r[i][0] * s[0], r[i][1] * s[1], r[i][2] * s[2], t[i]] for i in range(3)] + [[0, 0, 0, 1]]


def mul(a, b):
    return [[sum(a[i][k] * b[k][j] for k in range(4)) for j in range(4)] for i in range(4)]


def scale_of(m):
    return [math.sqrt(sum(m[r][c] ** 2 for r in range(3))) for c in range(3)]


def sub(a, b):
    return (a[0] - b[0], a[1] - b[1], a[2] - b[2])


def cross(a, b):
    return (a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0])


def norm(a):
    return math.sqrt(a[0] ** 2 + a[1] ** 2 + a[2] ** 2)


def image_info(g, i):
    """(width, height, average r g b 0..1) of image i"""
    data = g.view(g.j["images"][i]["bufferView"])
    w, h = struct.unpack(">II", data[16:24])
    try:
        from PIL import Image
        im = Image.open(io.BytesIO(data)).convert("RGBA").resize((16, 16))
        px = [p for p in im.get_flattened_data() if p[3] > 32] or list(im.get_flattened_data())
        # the game's images are at half their brightness (128 is white: the PS2's scale)
        avg = tuple(min(1.0, 2 * sum(p[c] for p in px) / len(px) / 255.0) for c in range(3))
    except Exception:
        avg = (0.5, 0.5, 0.5)
    return w, h, avg


def median(v):
    v = sorted(v)
    return v[len(v) // 2] if v else 0


def pct(v, q):
    v = sorted(v)
    return v[min(len(v) - 1, int(len(v) * q))] if v else 0


def hex_of(c):
    return "#%02x%02x%02x" % tuple(max(0, min(255, int(x * 255))) for x in c)


def hue_word(c):
    h, l, s = colorsys.rgb_to_hls(*c)
    if s < 0.12 or l < 0.08:
        return "grey" if 0.2 < l < 0.8 else ("black" if l <= 0.2 else "white")
    names = [(10, "red"), (45, "orange-brown"), (65, "yellow"), (160, "green"), (200, "cyan"), (255, "blue"),
             (290, "purple"), (335, "magenta"), (360, "red")]
    d = h * 360
    for lim, nm in names:
        if d <= lim:
            return nm
    return "red"


# --- the measures ---------------------------------------------------------------------------------

def measure(path):
    g = Glb(path)
    j = g.j
    nodes = j["nodes"]
    parent = {}
    for i, nd in enumerate(nodes):
        for c in nd.get("children", []):
            parent[c] = i
    world = {}

    def wm(i):
        if i in world:
            return world[i]
        m = mat4(nodes[i])
        if i in parent:
            m = mul(wm(parent[i]), m)
        world[i] = m
        return m

    def root_of(i):
        while i in parent:
            i = parent[i]
        return nodes[i].get("name", "")

    tex_of_mat = {}
    for mi, m in enumerate(j.get("materials", [])):
        t = m.get("pbrMetallicRoughness", {}).get("baseColorTexture")
        if t is not None:
            tex_of_mat[mi] = j["textures"][t["index"]]["source"]
    images = {}
    mesh_cache = {}

    def mesh_stats(mi):
        """triangles, local bbox, per texture: (area m2 local, uv area), light sum"""
        if mi in mesh_cache:
            return mesh_cache[mi]
        tris, lo, hi = 0, [1e9] * 3, [-1e9] * 3
        per_tex = defaultdict(lambda: [0.0, 0.0, 0])
        light = [0.0, 0.0, 0.0, 0.0]
        for p in j["meshes"][mi]["primitives"]:
            pos = g.acc(p["attributes"]["POSITION"])
            idx = g.acc(p["indices"]) if "indices" in p else list(range(len(pos)))
            uv = g.acc(p["attributes"]["TEXCOORD_0"]) if "TEXCOORD_0" in p["attributes"] else None
            col = g.acc(p["attributes"]["COLOR_0"]) if "COLOR_0" in p["attributes"] else None
            tex = tex_of_mat.get(p.get("material"), -1)
            for q in pos:
                for k in range(3):
                    lo[k] = min(lo[k], q[k]); hi[k] = max(hi[k], q[k])
            for t in range(0, len(idx) - 2, 3):
                a, b, c = idx[t], idx[t + 1], idx[t + 2]
                area = norm(cross(sub(pos[b], pos[a]), sub(pos[c], pos[a]))) / 2
                tris += 1
                e = per_tex[tex]
                e[0] += area
                e[2] += 1
                if uv:
                    ua, ub, uc = uv[a], uv[b], uv[c]
                    e[1] += abs((ub[0] - ua[0]) * (uc[1] - ua[1]) - (uc[0] - ua[0]) * (ub[1] - ua[1])) / 2
                if col:
                    cc = [(col[a][k] + col[b][k] + col[c][k]) / 3 for k in range(3)]
                    for k in range(3):
                        light[k] += cc[k] * area
                    light[3] += area
        size = [hi[k] - lo[k] for k in range(3)] if tris else [0, 0, 0]
        mesh_cache[mi] = (tris, size, dict(per_tex), light)
        return mesh_cache[mi]

    groups = {"tfrag": [0, 0.0, 0], "tie": [0, 0.0, 0], "shrub": [0, 0.0, 0]}  # triangles, area, nodes
    tex_area = defaultdict(float)
    tex_uv = defaultdict(float)
    light = [0.0] * 4
    pieces = defaultdict(lambda: {"triangles": 0, "instances": 0, "size": [0, 0, 0], "group": ""})
    lo, hi = [1e9] * 3, [-1e9] * 3
    for i, nd in enumerate(nodes):
        if "mesh" not in nd:
            continue
        root = root_of(i)
        grp = "tfrag" if "-tfrag" in root else "tie" if "-tie" in root else "shrub" if "-shrub" in root else None
        if grp is None:
            continue
        m = wm(i)
        s = scale_of(m)
        k2 = s[0] * s[1] if True else 1  # area scale, close enough for near-uniform scales
        tris, size, per_tex, lt = mesh_stats(nd["mesh"])
        groups[grp][0] += tris
        groups[grp][2] += 1
        for t, (area, uva, n) in per_tex.items():
            a = area * (s[0] * s[1] * s[2]) ** (2 / 3)
            groups[grp][1] += a
            tex_area[t] += a
            tex_uv[t] += uva
        for k in range(3):
            light[k] += lt[k] * (s[0] * s[1] * s[2]) ** (2 / 3)
        light[3] += lt[3] * (s[0] * s[1] * s[2]) ** (2 / 3)
        tx, ty, tz = m[0][3], m[1][3], m[2][3]
        if grp == "tfrag":
            for k, v in enumerate((tx, ty, tz)):
                pass
        if grp != "tfrag":
            name = piece_name(nd.get("name", ""))
            p = pieces[name]
            p["triangles"] = tris
            p["instances"] += 1
            p["size"] = [round(size[k] * s[k], 2) for k in range(3)]
            p["group"] = grp
        for k, v in enumerate((tx, ty, tz)):
            lo[k] = min(lo[k], v); hi[k] = max(hi[k], v)

    total_area = sum(tex_area.values()) or 1.0
    textures = []
    for t, area in sorted(tex_area.items(), key=lambda kv: -kv[1]):
        if t < 0:
            continue
        if t not in images:
            images[t] = image_info(g, t)
        w, h, avg = images[t]
        repeat = math.sqrt(area / tex_uv[t]) if tex_uv[t] > 1e-6 else 0
        textures.append({"name": j["images"][t].get("name", str(t)), "share": round(area / total_area, 4),
                         "px": [w, h], "color": hex_of(avg), "hue": hue_word(avg),
                         "m_per_repeat": round(repeat, 2)})
    # the level's palette: the textures' colors by surface, by hue
    hues = Counter()
    for t in textures:
        hues[t["hue"]] += t["share"]
    kinds = defaultdict(lambda: {"pieces": 0, "copies": 0, "triangles": [], "size": []})
    for name, p in pieces.items():
        k = kinds[kind_of(name)]
        k["pieces"] += 1
        k["copies"] += p["instances"]
        k["triangles"].append(p["triangles"])
        k["size"].append(max(p["size"]))
    # the light: 0.5 lights a texture as it is (the PS2's scale), shown here as 1
    lc = [2 * light[k] / light[3] for k in range(3)] if light[3] else [0, 0, 0]
    tie_tris = [p["triangles"] for p in pieces.values() if p["group"] == "tie"]
    return {
        "triangles": {g_: v[0] for g_, v in groups.items()},
        "area_m2": {g_: round(v[1]) for g_, v in groups.items()},
        "m2_per_triangle": {g_: round(v[1] / v[0], 2) if v[0] else 0 for g_, v in groups.items()},
        "extent_m": [round(hi[k] - lo[k]) for k in range(3)],
        "pieces": len(pieces),
        "copies": sum(p["instances"] for p in pieces.values()),
        "piece_triangles": {"median": median(tie_tris), "p90": pct(tie_tris, 0.9), "max": max(tie_tris or [0])},
        "kinds": {k: {"pieces": v["pieces"], "copies": v["copies"], "triangles_median": median(v["triangles"]),
                      "triangles_p90": pct(v["triangles"], 0.9), "size_median_m": round(median(v["size"]), 1)}
                  for k, v in sorted(kinds.items(), key=lambda kv: -kv[1]["copies"])},
        "textures": textures[:24],
        "texture_count": len(textures),
        "texture_px_median": median([t["px"][0] for t in textures]),
        "palette": {h: round(v, 3) for h, v in hues.most_common(8)},
        "light": {"rgb": [round(x, 3) for x in lc], "hex": hex_of([min(1, x) for x in lc]),
                  "luminance": round(0.299 * lc[0] + 0.587 * lc[1] + 0.114 * lc[2], 3), "hue": hue_word(lc)},
        "top_pieces": sorted(({"name": n, **p} for n, p in pieces.items()), key=lambda p: -p["instances"])[:20],
    }


def markdown(level, m):
    t = m["triangles"]
    out = [f"### {level}", "",
           f"- extent {m['extent_m'][0]} x {m['extent_m'][2]} m, {m['extent_m'][1]} m high; "
           f"background {t['tfrag']} triangles ({m['m2_per_triangle']['tfrag']} m2 each), "
           f"pieces {t['tie']} triangles over {m['copies']} copies of {m['pieces']} pieces "
           f"(a piece: {m['piece_triangles']['median']} triangles median, {m['piece_triangles']['p90']} p90), "
           f"small props {t['shrub']}",
           f"- light baked {m['light']['hex']} ({m['light']['hue']}, {m['light']['luminance']} of a texture's own brightness)",
           "- palette by surface: " + ", ".join(f"{h} {round(v * 100)}%" for h, v in m["palette"].items()),
           f"- {m['texture_count']} textures, {m['texture_px_median']} px median",
           "", "| kind | pieces | copies | triangles (median / p90) | size m |", "|---|---|---|---|---|"]
    for k, v in m["kinds"].items():
        out.append(f"| {k} | {v['pieces']} | {v['copies']} | {v['triangles_median']} / {v['triangles_p90']} | {v['size_median_m']} |")
    out += ["", "| texture | surface | px | color | m per repeat |", "|---|---|---|---|---|"]
    for x in m["textures"][:14]:
        out.append(f"| `{x['name']}` | {round(x['share'] * 100, 1)}% | {x['px'][0]}x{x['px'][1]} | {x['color']} {x['hue']} | {x['m_per_repeat']} |")
    out += ["", "most copied: " + ", ".join(f"`{p['name']}` x{p['instances']} ({p['triangles']} tris)" for p in m["top_pieces"][:10]), ""]
    return "\n".join(out)


def selftest():
    assert kind_of("city-slum-roof-woodslats-01") == "roof"
    assert kind_of("ctyn-pillar-small-plain") == "frame"
    assert kind_of("city-slum-window-stain-01") == "wear"
    assert piece_name("city-slum-roof-woodslats-01.mb-581") == "city-slum-roof-woodslats-01"
    assert piece_name("ctyn-brown-red-4") == "ctyn-brown-red"
    assert hue_word((0.6, 0.3, 0.2)) == "orange-brown" and hue_word((0.5, 0.5, 0.52)) == "grey"
    print("ok")


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("levels", nargs="*")
    ap.add_argument("--game", default="jak2")
    ap.add_argument("--json")
    ap.add_argument("--selftest", action="store_true")
    a = ap.parse_args()
    if a.selftest:
        return selftest()
    all_ = {}
    for lv in a.levels:
        path = os.path.join(LIB, a.game, lv, "decor", f"{lv}-background.glb")
        if not os.path.exists(path):
            print(f"no {path}", file=sys.stderr)
            continue
        m = measure(path)
        all_[lv] = m
        print(markdown(lv, m))
        sys.stdout.flush()
    if a.json:
        json.dump(all_, open(a.json, "w"), indent=1)


if __name__ == "__main__":
    main()
