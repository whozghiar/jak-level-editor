"""The fortress's two prefabs finished in the editor, after `run_build.py fortress all`:

    python editor.py start; python fortress_finish.py; python editor.py stop

- custom_j3_fortress_exterior gets its gate's door: the fortress's own (gungame-door: Jak 3's gun
  course door, Jak II's fort-entry-gate), where Jak II puts it; the editor's export makes it open when
  Jak comes (io/behaviors.rs);
- custom_j3_fortress_interior gets its nav meshes (where the game's creatures walk), made by the
  editor over its rooms' floors.
Each is placed in the private editor (editor.py), its additions made, then saved as the prefab again.
The editor recenters what it saves: the prefab's origin is set back to the one both share, and its
asset extras (what the Prefabs panel lists) are Blender's."""
import json, os, shutil, struct, sys
import numpy as np
import editor
from engine import LIB, P, WORK

CUSTOM = os.path.join(LIB, "prefabricated", "custom")
DOOR = ("gungame-door", [-30.038, 1.398, 185.64])           # its middle, its foot; facing +z (recipes' GATE_DOOR)
ROOMS = {"min": [-168.0, -2.0, 46.0], "max": [76.0, 12.0, 188.0]}  # the inside's floors


def read(path):
    data = open(path, "rb").read()
    jl = struct.unpack("<I", data[12:16])[0]
    return data, json.loads(data[20:20 + jl]), jl


def write(path, data, j, jl):
    js = json.dumps(j, separators=(",", ":")).encode()
    js += b" " * ((4 - len(js) % 4) % 4)
    rest = data[20 + jl:]
    with open(path, "wb") as f:
        f.write(data[:8] + struct.pack("<I", 20 + len(js) + len(rest)) + struct.pack("<I", len(js)) + b"JSON" + js + rest)


def positions(path):
    j, _ = P.read_glb(path)
    return {n.get("name", ""): m[:3, 3] for n, m in P.world_nodes(j)}


def finish(name, add, note):
    """`name` placed alone, `add(roots)` -> the ids it adds, all saved back as the custom prefab"""
    path = os.path.join(CUSTOM, name + ".glb")
    _, j0, _ = read(path)
    if j0["asset"]["extras"]["jle_prefab"].get("finished"):
        sys.exit(f"{name} is finished already: build it again in Blender first")
    reference = os.path.join(WORK, name + ".blender.glb")      # Blender's: the origin's reference
    shutil.copyfile(path, reference)
    meta = j0["asset"]["extras"]["jle_prefab"]
    editor.call("new_level", {"discard_changes": True})
    editor.loaded()
    placed = editor.call("place", {"kind": "prefab", "name": name, "position": [0, 0, 0]})
    ids = [e["id"] for e in placed["nodes"]]
    ids += add(ids)
    r = editor.call("create_prefab", {"ids": ids, "name": name + "-finished", "min_size": 0})
    saved = os.path.join(LIB, "prefabricated", name + "-finished.glb")
    print(name, "saved", os.path.exists(saved), "left out", r.get("left_out"))
    a, b = positions(reference), positions(saved)
    key = next(k for k in a if k in b and k)
    shift = b[key] - a[key]
    data, j, jl = read(saved)
    for i in j["scenes"][j.get("scene", 0)]["nodes"]:
        n = j["nodes"][i]
        if "matrix" in n:
            n["matrix"][12] -= shift[0]; n["matrix"][13] -= shift[1]; n["matrix"][14] -= shift[2]
        else:
            t = n.get("translation", [0.0, 0.0, 0.0])
            n["translation"] = [t[0] - shift[0], t[1] - shift[1], t[2] - shift[2]]
    meta["description"] += note
    meta["finished"] = True
    j.setdefault("asset", {}).setdefault("extras", {})["jle_prefab"] = meta
    write(path, data, j, jl)
    os.remove(saved)
    print(name, "origin set back by", np.round(-shift, 3))


def door(_):
    d = editor.call("place", {"kind": "object", "name": DOOR[0], "position": DOOR[1], "yaw_deg": 0})
    return [e["id"] for e in d["nodes"]]


def navmeshes(_):
    r = editor.call("generate_navmesh", {"region": ROOMS})
    meshes = r.get("meshes", [])
    print("nav meshes:", len(meshes), [m.get("name") for m in meshes][:8], "problems:",
          [m.get("problem") for m in meshes if m.get("problem")])
    return [m["id"] for m in meshes]


if __name__ == "__main__":
    which = sys.argv[1:] or ["exterior", "interior"]
    if "exterior" in which:
        finish("custom_j3_fortress_exterior", door,
               ". Its gate's door, the fortress's own (gungame-door), opens when Jak comes")
    if "interior" in which:
        finish("custom_j3_fortress_interior", navmeshes,
               ". Nav meshes over its floors: the game's creatures walk its rooms")
