#!/usr/bin/env python3
"""The game's textures by what they are used for: which pieces of the decor and which objects of
the extracted levels carry each one, its average color, its alpha, its size and how many meters one
repeat covers. To give every part of a new model the texture the game gives that kind of part.

  python tools/game_textures.py --build                      # index library/<game>/*/ (a few minutes, once)
  python tools/game_textures.py --role railing --level ctysluma
  python tools/game_textures.py --role chair --game jak2
  python tools/game_textures.py --color "#8a5a32" --role wood --level ctysluma
  python tools/game_textures.py --piece lamp --level ctysluma # the pieces named so, and their textures
  python tools/game_textures.py --selftest

Ranking: the level asked first, then the levels sharing its prefix (ctysluma: ctyslumb, ctyslumc),
then the game; within them, how much of the level the texture covers. The index is a cache of the
extracted game, kept in the library (not in git: it describes the game's data):
<library>/textures-index.json.
"""
import argparse, collections, colorsys, glob, io, json, math, os, re, struct, sys

REPO = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
sys.path.insert(0, os.path.join(REPO, "tools"))
import editor_library  # noqa: E402

# a role, the words of a texture's or a piece's name that say it
ROLES = {
    "wood": r"wood|plank|beam|slat|log\b|timber|dirtywood|lath",
    "stone": r"stone|rock|brick|cobl|cobble|marble|sandstone|boulder|pebble|rubble|cliff",
    "plaster": r"plaster|stucco|slumwall|lightwall|wall-plain|slumbase-wall",
    "metal": r"metal|steel|iron|rust|rivet|bolt|plate|sheet|tin|corrug|siding|bracket",
    "pipe": r"pipe|tube|hose|conduit|duct",
    "railing": r"railing|rail-|-rail|banister|balust|fence",
    "roof": r"roof|tile|shingle|awning|thatch|eave",
    "floor": r"floor|ground|grnd|pavmnt|pavement|path|deck|catwalk",
    "door": r"door|gate|hatch",
    "window": r"window|glass|pane|shutter|litwindow",
    "furniture": r"chair|bench|table|bed\b|bed-|shelf|dresser|drawer|stool|cabinet|desk|counter|stall",
    "container": r"crate|barrel|box|bucket|basket|sack|tank|can\b|urn|jar|bottle|cistern",
    "cloth": r"cloth|rug|tent|curtain|sail|banner|flag|clothesline|canvas|blanket|mattress",
    "plant": r"vine|grass|leaf|bush|tree|fern|moss|cattail|shrub|flower|palm|bark",
    "light": r"light|lamp|glow|bulb|lantern|neon|torch|candle",
    "decal": r"stain|blotch|decal|dirt|crack|streak|overlay|grime|graffiti|poster|sign",
    "frame": r"frame|trim|border|rim|edge|band|cap\b|support",
}


def index_path(library):
    return os.path.join(library, "textures-index.json")


def _glb(path):
    with open(path, "rb") as f:
        f.read(12)
        jl, _ = struct.unpack("<II", f.read(8))
        j = json.loads(f.read(jl))
        head = f.read(8)
        b = f.read(struct.unpack("<II", head)[0]) if len(head) == 8 else b""
    return j, b


def _acc(j, b, i, n):
    a = j["accessors"][i]
    bv = j["bufferViews"][a["bufferView"]]
    off = bv.get("byteOffset", 0) + a.get("byteOffset", 0)
    fmt = {5126: "f", 5123: "H", 5125: "I", 5121: "B"}[a["componentType"]]
    size = struct.calcsize(fmt) * n
    st = bv.get("byteStride", size)
    return [struct.unpack_from("<%d%s" % (n, fmt), b, off + k * st) for k in range(a["count"])]


def _piece(name):
    return re.sub(r"(\.mb)?(-\d+)*$", "", name or "")


def color_word(rgb):
    r, g, bb = [c / 255 for c in rgb]
    h, s, v = colorsys.rgb_to_hsv(r, g, bb)
    if v < 0.18:
        return "black"
    if s < 0.16:
        return "white" if v > 0.8 else "grey"
    hue = h * 360
    if hue < 18 or hue >= 340:
        return "red" if s > 0.45 else "brown"
    if hue < 45:
        return "brown" if v < 0.7 or s > 0.5 else "beige"
    if hue < 70:
        return "yellow" if s > 0.4 else "beige"
    if hue < 165:
        return "green"
    if hue < 255:
        return "blue"
    return "purple"


def roles_of(*names):
    text = " ".join(names).lower()
    return sorted(r for r, rx in ROLES.items() if re.search(rx, text))


def scan_glb(path, tex, level, kind):
    """adds what `path` (a level's decor or an object's model) tells of its textures to `tex`"""
    from PIL import Image
    j, b = _glb(path)
    images = j.get("images", [])
    textures = j.get("textures", [])
    mats = j.get("materials", [])
    mat_tex = {}
    for mi, m in enumerate(mats):
        t = m.get("pbrMetallicRoughness", {}).get("baseColorTexture")
        if t is None:
            continue
        img = images[textures[t["index"]]["source"]]
        name = img.get("name") or m.get("name")
        if not name:
            continue
        mat_tex[mi] = name
        e = tex.setdefault(name, {"levels": {}, "pieces": collections.Counter(), "objects": [], "alpha": m.get("alphaMode", "OPAQUE"),
                                  "blend": bool((m.get("extras") or {}).get("og_translucent")), "mpr": [], "size": None, "color": None})
        if e["color"] is None and "bufferView" in img:
            bv = j["bufferViews"][img["bufferView"]]
            data = b[bv.get("byteOffset", 0):bv.get("byteOffset", 0) + bv["byteLength"]]
            try:
                im = Image.open(io.BytesIO(data)).convert("RGBA")
                e["size"] = list(im.size)
                px = [p for p in im.getdata() if p[3] > 8]
                if px:
                    e["color"] = [sum(p[i] for p in px) // len(px) for i in range(3)]
            except Exception:
                pass
    mesh_piece = {}
    for nd in j.get("nodes", []):
        if "mesh" in nd:
            mesh_piece[nd["mesh"]] = _piece(nd.get("name"))
    for mi_, m in enumerate(j.get("meshes", [])):
        piece = mesh_piece.get(mi_, "")
        for p in m["primitives"]:
            name = mat_tex.get(p.get("material"))
            if not name:
                continue
            e = tex[name]
            tris = (j["accessors"][p["indices"]]["count"] if "indices" in p else j["accessors"][p["attributes"]["POSITION"]]["count"]) // 3
            e["levels"][level] = e["levels"].get(level, 0) + tris
            if kind == "object":
                if piece and piece not in e["objects"]:
                    e["objects"].append(piece)
            elif piece:
                e["pieces"][piece] += 1
            # meters per repeat, from a few primitives of each texture
            if len(e["mpr"]) < 6 and "TEXCOORD_0" in p["attributes"] and "indices" in p and tris < 4000:
                P = _acc(j, b, p["attributes"]["POSITION"], 3)
                U = _acc(j, b, p["attributes"]["TEXCOORD_0"], 2)
                I = [x[0] for x in _acc(j, b, p["indices"], 1)]
                a3 = a2 = 0.0
                for k in range(0, len(I) - 2, 3):
                    q, r, s = I[k:k + 3]
                    e1 = [P[r][c] - P[q][c] for c in range(3)]; e2 = [P[s][c] - P[q][c] for c in range(3)]
                    cr = (e1[1] * e2[2] - e1[2] * e2[1], e1[2] * e2[0] - e1[0] * e2[2], e1[0] * e2[1] - e1[1] * e2[0])
                    a3 += math.sqrt(sum(c * c for c in cr)) / 2
                    a2 += abs((U[r][0] - U[q][0]) * (U[s][1] - U[q][1]) - (U[s][0] - U[q][0]) * (U[r][1] - U[q][1])) / 2
                if a2 > 1e-6 and a3 > 0.05:
                    e["mpr"].append(round(math.sqrt(a3 / a2), 2))


def build(library, games=("jak1", "jak2", "jak3")):
    out = {}
    for game in games:
        tex = {}
        root = os.path.join(library, game)
        if not os.path.isdir(root):
            continue
        for level in sorted(os.listdir(root)):
            d = os.path.join(root, level)
            for g in glob.glob(os.path.join(d, "decor", "*.glb")):
                scan_glb(g, tex, level, "decor")
            for g in glob.glob(os.path.join(d, "models", "*.glb")):
                scan_glb(g, tex, level, "object")
        for name, e in tex.items():
            e["pieces"] = [p for p, _ in e["pieces"].most_common(8)]
            e["objects"] = e["objects"][:8]
            mp = sorted(e["mpr"])
            e["mpr"] = mp[len(mp) // 2] if mp else None
            e["color_word"] = color_word(e["color"]) if e["color"] else None
            e["roles"] = roles_of(name, *e["pieces"], *e["objects"])
        out[game] = tex
        print(game, len(tex), "textures")
    out["_roles"] = ROLES        # the role table, for the Blender add-on
    with open(index_path(library), "w", encoding="utf-8") as f:
        json.dump(out, f)
    return out


def hex_rgb(s):
    s = s.lstrip("#")
    return [int(s[i:i + 2], 16) for i in (0, 2, 4)]


def query(idx, game=None, level=None, role=None, color=None, piece=None, alpha=None, n=12):
    rows = []
    for g, tex in idx.items():
        if g.startswith("_") or game and g != game:
            continue
        for name, e in tex.items():
            if role and role not in e.get("roles", []) and not re.search(ROLES.get(role, re.escape(role)), name):
                continue
            if piece and not any(piece in p for p in e["pieces"] + e["objects"]) and piece not in name:
                continue
            if alpha and e["alpha"] != alpha:
                continue
            lv = e["levels"]
            if level:
                prefix = level[:6]
                here = lv.get(level, 0)
                near = sum(v for k, v in lv.items() if k.startswith(prefix) and k != level)
                tier = 0 if here else (1 if near else 2)
                weight = here or near or sum(lv.values()) / 50
            else:
                tier, weight = 0, sum(lv.values())
            named = 0 if not role or re.search(ROLES.get(role, re.escape(role)), name) else 1   # its own name says it
            dist = 0.0
            if color and e.get("color"):
                c, t = e["color"], hex_rgb(color)
                dist = math.sqrt(sum((a - b) ** 2 for a, b in zip(c, t)))
            rows.append((named, tier, dist if color else 0, -weight, g, name, e))
    rows.sort(key=lambda r: (r[0], r[1], r[2], r[3]))
    rows = [r[1:] for r in rows]
    return rows[:n]


def show(rows):
    for tier, dist, w, g, name, e in rows:
        col = "#%02x%02x%02x" % tuple(e["color"]) if e.get("color") else "?"
        where = ", ".join(sorted(e["levels"], key=lambda k: -e["levels"][k])[:4])
        used = ", ".join((e["pieces"] or e["objects"])[:3])
        print(f"{name:44s} {g} {col} {e.get('color_word') or '':6s} {e['alpha']:6s}{' blend' if e['blend'] else '      '} "
              f"{str(e['size']):11s} {e['mpr'] or '?'} m/repeat  in {where}  on {used}")


def selftest():
    assert color_word((140, 90, 50)) == "brown", color_word((140, 90, 50))
    assert color_word((128, 128, 128)) == "grey"
    assert color_word((60, 90, 150)) == "blue"
    assert "railing" in roles_of("city-dirtywood-small", "city-slum-railing-slats-01")
    assert "pipe" in roles_of("city-slum-medpipe-01")
    assert "wood" in roles_of("city-slum-wood-plain") and "furniture" in roles_of("x", "hip-chair-01")
    fake = {"jak2": {"a-wood": {"levels": {"ctysluma": 10}, "pieces": ["p-railing"], "objects": [], "alpha": "OPAQUE", "blend": False,
                                "mpr": 2, "size": [64, 64], "color": [140, 90, 50], "color_word": "brown", "roles": ["railing", "wood"]},
                     "b-metal": {"levels": {"ctyslumb": 50}, "pieces": ["p-pipe"], "objects": [], "alpha": "OPAQUE", "blend": False,
                                 "mpr": 3, "size": [64, 64], "color": [120, 120, 125], "color_word": "grey", "roles": ["pipe", "metal"]}}}
    assert [r[4] for r in query(fake, level="ctysluma", role="railing")] == ["a-wood"]
    assert [r[4] for r in query(fake, level="ctysluma")] == ["a-wood", "b-metal"]          # the level first
    assert [r[4] for r in query(fake, color="#787880")][0] == "b-metal"
    print("selftest ok")


def main():
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    ap.add_argument("--library", default=editor_library.library())
    ap.add_argument("--build", action="store_true")
    ap.add_argument("--game"); ap.add_argument("--level"); ap.add_argument("--role", help="|".join(ROLES))
    ap.add_argument("--color", help="#rrggbb: the nearest first"); ap.add_argument("--piece"); ap.add_argument("--alpha", help="OPAQUE|MASK|BLEND")
    ap.add_argument("-n", type=int, default=12); ap.add_argument("--json", action="store_true"); ap.add_argument("--selftest", action="store_true")
    a = ap.parse_args()
    if a.selftest:
        return selftest()
    idx = build(a.library) if a.build else json.load(open(index_path(a.library), encoding="utf-8"))
    if a.build and not (a.role or a.color or a.piece or a.level):
        return
    rows = query(idx, a.game, a.level, a.role, a.color, a.piece, a.alpha, a.n)
    if a.json:
        print(json.dumps([{"game": r[3], "texture": r[4], **{k: v for k, v in r[5].items() if k != "levels"},
                           "levels": sorted(r[5]["levels"], key=lambda k: -r[5]["levels"][k])[:6]} for r in rows], indent=1))
    else:
        show(rows)


if __name__ == "__main__":
    main()
