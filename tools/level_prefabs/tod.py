"""The game's lighting of a prefab's pieces, as their levels have it, written into the prefab:

    python tod.py <prefab.glb>        (blender_build.py calls add_tod after each export)

A level's decor keeps its light in each node's extras `og_tod`: `palette`, an accessor of 8 RGBA
colors per light color (the 8 times of day the game mixes), and `index`, per primitive an accessor of
each vertex's color in it (crates/core/src/io/extraction/decor.rs). Blender drops them: a node that
blender_build.py tagged `jle_src` ({game, level, piece, at, center}) gets them back, its vertices
matched to the source node's by position and UV (the source's nearest instance to `at` for a tie, the
chunk itself for tfrag, `center` its offset), the palette cut to the colors it uses."""
import json, os, struct, sys
import numpy as np

_here = os.path.dirname(os.path.abspath(__file__))
if _here not in sys.path:
    sys.path.insert(0, _here)
import importlib.util
REPO = os.path.dirname(os.path.dirname(_here))
_spec = importlib.util.spec_from_file_location(
    "patterns", os.path.join(REPO, "tools", "blender", "jak_structure_creation_helper", "patterns.py"))
P = importlib.util.module_from_spec(_spec); _spec.loader.exec_module(P)
sys.path.insert(0, os.path.join(REPO, "tools"))
import editor_library  # noqa: E402
LIB = editor_library.library()
_LEVELS = {}


def _level(game, level):
    """the decor of a level: (json, bin, {piece: [(node, world matrix)]}) of its nodes with og_tod"""
    if (game, level) not in _LEVELS:
        j, b = P.read_glb(os.path.join(LIB, game, level, "decor", f"{level}-background.glb"))
        by = {}
        for n, m in P.world_nodes(j):
            if "og_tod" in n.get("extras", {}):
                name = n.get("name", "")
                by.setdefault(name, []).append((n, m))
                if ".mb" in name:
                    by.setdefault(P.piece_name(name), []).append((n, m))
        _LEVELS[game, level] = (j, b, by)
    return _LEVELS[game, level]


def _key(p, uv):
    return tuple(np.round(p, 3)) + tuple(np.round(uv, 3))


def _source_table(j, b, n, m, tfrag):
    """{(position, uv): color index} and positions, indices of a source node (positions in its mesh's
    coordinates, a tfrag chunk's in the world's)"""
    table, pts, cols = {}, [], []
    for prim, acc in zip(j["meshes"][n["mesh"]]["primitives"], n["extras"]["og_tod"]["index"]):
        pos = P.accessor(j, b, prim["attributes"]["POSITION"])
        if tfrag:
            pos = (m @ np.c_[pos, np.ones(len(pos))].T).T[:, :3]
        uv = P.accessor(j, b, prim["attributes"]["TEXCOORD_0"]) if "TEXCOORD_0" in prim["attributes"] else np.zeros((len(pos), 2))
        idx = P.accessor(j, b, acc)[:, 0].astype(np.int64)
        used = np.unique(P.accessor(j, b, prim["indices"]).astype(np.int64)) if "indices" in prim else np.arange(len(pos))
        for i in used:
            table.setdefault(_key(pos[i], uv[i]), idx[i])
        pts.append(pos[used]); cols.append(idx[used])
    return table, np.vstack(pts), np.concatenate(cols)


def add_tod(path):
    """og_tod written for the nodes of the prefab at `path` tagged jle_src: [nodes, vertices found by
    position and UV, vertices given their nearest's]"""
    with open(path, "rb") as f:
        data = f.read()
    jl = struct.unpack_from("<I", data, 12)[0]
    j = json.loads(data[20:20 + jl])
    off = 20 + jl
    b = data[off + 8:off + 8 + struct.unpack_from("<I", data, off)[0]]
    out = bytearray(b)

    def put(raw, comp, typ, count):
        while len(out) % 4:
            out.append(0)
        j["bufferViews"].append({"buffer": 0, "byteOffset": len(out), "byteLength": len(raw)})
        out.extend(raw)
        j["accessors"].append({"bufferView": len(j["bufferViews"]) - 1, "componentType": comp, "type": typ, "count": count})
        return len(j["accessors"]) - 1

    done, exact, near, tables = 0, 0, 0, {}
    for n in j["nodes"]:
        src = n.get("extras", {}).pop("jle_src", None)
        if not src or "mesh" not in n:
            continue
        sj, sb, by = _level(src["game"], src["level"])
        cands = by.get(src["piece"], [])
        if not cands:
            continue
        tfrag = src.get("center") is not None
        at = np.asarray(src["at"], float)
        sn, sm = min(cands, key=lambda c: np.linalg.norm(c[1][:3, 3] - at)) if not tfrag else cands[0]
        tk = (src["game"], src["level"], id(sn))
        if tk not in tables:
            tables[tk] = _source_table(sj, sb, sn, sm, tfrag)
        table, pts, cols = tables[tk]
        shift = np.asarray(src["center"], float) if tfrag else np.zeros(3)
        per_prim = []
        for prim in j["meshes"][n["mesh"]]["primitives"]:
            pos = P.accessor(j, bytes(out), prim["attributes"]["POSITION"]) + shift
            uv = P.accessor(j, bytes(out), prim["attributes"]["TEXCOORD_0"]) if "TEXCOORD_0" in prim["attributes"] else np.zeros((len(pos), 2))
            c = np.empty(len(pos), np.int64)
            for i in range(len(pos)):
                k = table.get(_key(pos[i], uv[i]))
                c[i] = k if k is not None else cols[np.argmin(((pts - pos[i]) ** 2).sum(1))]   # the nearest
            found = sum(table.get(_key(pos[i], uv[i])) is not None for i in range(len(pos)))
            exact += found
            near += len(pos) - found
            per_prim.append(c)
        used = np.unique(np.concatenate(per_prim))
        pal = P.accessor(sj, sb, sn["extras"]["og_tod"]["palette"]).astype(np.uint8).reshape(-1, 8, 4)[used]
        remap = {int(u): i for i, u in enumerate(used)}
        tod = {k: v for k, v in sn["extras"]["og_tod"].items() if k not in ("palette", "index")}
        tod["palette"] = put(pal.tobytes(), 5121, "VEC4", len(used) * 8)
        tod["index"] = [put(np.array([remap[int(x)] for x in c], np.uint16).tobytes(), 5123, "SCALAR", len(c)) for c in per_prim]
        n.setdefault("extras", {})["og_tod"] = tod
        done += 1
    j["buffers"][0]["byteLength"] = len(out)
    while len(out) % 4:
        out.append(0)
    js = json.dumps(j, separators=(",", ":")).encode()
    js += b" " * ((4 - len(js) % 4) % 4)
    with open(path, "wb") as f:
        f.write(struct.pack("<III", 0x46546C67, 2, 12 + 8 + len(js) + 8 + len(out)))
        f.write(struct.pack("<II", len(js), 0x4E4F534A) + js)
        f.write(struct.pack("<II", len(out), 0x004E4942) + bytes(out))
    return [done, exact, near]


if __name__ == "__main__":
    for p in sys.argv[1:]:
        print(p, add_tod(p), "nodes lit as their levels")
