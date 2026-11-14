"""Studies a level before writing its recipes:

    python study.py inventory <game> <level> [n]       its n biggest pieces: copies, role, size (scaled, median)
    python study.py overview <game> <level> <regex> [k] pictures around k copies of the pieces matching regex
    python study.py look <name> x y z [dist] [height] [yaw]   a picture of a point of the open level

overview and look use the private editor (python editor.py start); their pictures go to
.cache/level-prefabs/study/. Read them to see how the level builds: its modules, how its floors
stack, its corners and roofs, what its streets hold."""
import collections, math, os, sys
import numpy as np
from engine import Level, P, WORK, scale_of, yaw_of

OUT = os.path.join(WORK, "study")


def inventory(game, level, n=70):
    L = Level(level, game)
    by = collections.defaultdict(list)
    for p, m in L.copies:
        by[p].append(m)
    rows = []
    for p, ms in by.items():
        size = L.size(p) * np.median([scale_of(m) for m in ms], axis=0)
        rows.append((float(size[0] * size[2] + size[1] * max(size[0], size[2])), p, len(ms), size.round(1).tolist(), P.role_of(p)))
    rows.sort(reverse=True)
    print(level, game, len(L.copies), "copies", len(by), "pieces")
    for _, p, c, s, r in rows[:n]:
        print(f"{c:5d} {r:8s} {p:52s} {s}")


def overview(game, level, rx, k=3):
    import editor
    if editor.call("get_status").get("document", {}).get("level") != level:
        editor.call("open_level", {"name": level, "discard_changes": True, **({"game": "jak2"} if game == "jak2" else {})})
        editor.loaded()
    cs = Level(level, game).of(rx)
    out = []
    for i, (p, m) in enumerate(cs[::max(1, len(cs) // k)][:k]):
        c = m[:3, 3]
        for j, a in enumerate((35, 215)):   # its front three-quarter, then its back
            a = math.radians(a + yaw_of(m))
            editor.call("set_camera", {"position": [c[0] + 70 * math.sin(a), c[1] + 25, c[2] + 70 * math.cos(a)], "look_at": c.tolist()})
            f = os.path.join(OUT, f"ov-{level}-{i}-{j}.png")
            editor.call("capture_view", {"width": 800, "height": 500}, image=f)
            out.append(f)
    print(" ".join(out))


def look(name, x, y, z, d=35.0, h=15.0, yaw=30.0):
    import editor
    a = math.radians(yaw)
    editor.call("set_camera", {"position": [x + d * math.sin(a), y + h, z + d * math.cos(a)], "look_at": [x, y, z]})
    f = os.path.join(OUT, f"{name}.png")
    editor.call("capture_view", {"width": 800, "height": 500}, image=f)
    print(f)


if __name__ == "__main__":
    cmd, a = sys.argv[1], sys.argv[2:]
    if cmd == "inventory":
        inventory(a[0], a[1], *map(int, a[2:3]))
    elif cmd == "overview":
        overview(a[0], a[1], a[2], *map(int, a[3:4]))
    elif cmd == "look":
        look(a[0], *map(float, a[1:]))
