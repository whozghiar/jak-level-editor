"""A level's tfrag: the meshes that are not ties (in Jak II's village1, Sandover's huts' walls, the
undersides of their roofs, their floors and spires). Each chunk is one mesh at its world place, its
vertices in a buffer shared with the others, so its real bounds come from the vertices its indices
use. TKit is a Kit that holds them too, as pieces named after their nodes ('vil-wallplaster-244') at
T(their center); blender_build.py moves their mesh back around that center. tie_tris counts a tie
piece's triangles (the recipes print them)."""
import os
import numpy as np
from engine import P, LIB, Kit, T, cached


def tfrag_chunks(game, level):
    """{chunk's node name: (its world min, max, its triangles)}, the tfrag of a level"""
    return cached(f"tfrag-{game}-{level}", lambda: _chunks(game, level))


def _chunks(game, level):
    j, b = P.read_glb(os.path.join(LIB, game, level, "decor", f"{level}-background.glb"))
    out, pos_cache = {}, {}
    for n, m in P.world_nodes(j):
        name = n.get("name", "")
        if ".mb" in name or "collision" in name:
            continue
        pts, tris = [], 0
        for prim in j["meshes"][n["mesh"]]["primitives"]:
            ai = prim["attributes"]["POSITION"]
            if ai not in pos_cache:
                pos_cache[ai] = P.accessor(j, b, ai)
            v = pos_cache[ai]
            if "indices" in prim:
                idx = P.accessor(j, b, prim["indices"]).astype(int).ravel()
                tris += len(idx) // 3
                v = v[np.unique(idx)]
            pts.append(v)
        v = np.vstack(pts)
        v = (m @ np.c_[v, np.ones(len(v))].T).T[:, :3]
        out[name] = (v.min(0), v.max(0), tris)
    return out


def tie_tris(game, level):
    """{tie piece: its triangles}"""
    return cached(f"tietris-{game}-{level}", lambda: _tie_tris(game, level))


def _tie_tris(game, level):
    j, b = P.read_glb(os.path.join(LIB, game, level, "decor", f"{level}-background.glb"))
    out = {}
    for n, m in P.world_nodes(j):
        name = n.get("name", "")
        if ".mb" not in name:
            continue
        p = P.piece_name(name)
        if p in out:
            continue
        t = 0
        for prim in j["meshes"][n["mesh"]]["primitives"]:
            a = j["accessors"][prim["indices"]] if "indices" in prim else j["accessors"][prim["attributes"]["POSITION"]]
            t += a["count"] // 3
        out[p] = t
    return out


BIG = 60.0


class TKit(Kit):
    """a Kit with the levels' tfrag chunks (under BIG m) among its pieces"""

    def __init__(self, levels):
        super().__init__(levels)
        self.tfrag = {}
        for game, level in levels:
            for name, (lo, hi, tris) in tfrag_chunks(game, level).items():
                if float(np.max(hi - lo)) > BIG:
                    continue                  # level-wide meshes (the beach, the sea floor)
                c = (lo + hi) / 2
                self.bounds[name] = (lo - c, hi - c)
                self.game_of[name] = (game, level)
                self.tfrag[name] = c
                self.copies.append((name, T(*c), level))
