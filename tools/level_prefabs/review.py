"""Looks at a set's exported prefabs in the private editor (start it first: python editor.py start):

    python review.py <set> [name,name]

Places each prefab in a new level, 40 m apart, photographs it from its front three-quarter, and
puts the pictures side by side: .cache/level-prefabs/review/<set>/<name>.png and
sheet-<set>.png (sheet-<set>-small.png two thirds the size). Look at every picture: fragments,
floating pieces, neighbours' pieces, gaps at corners and mirrored modules are to be fixed or dropped."""
import json, math, os, sys
import numpy as np
from PIL import Image, ImageDraw
import editor
from engine import Kit, WORK, custom_name, recipes_path
from tfrag import TKit


def sheet(out, cols, imgs):
    """the pictures in a grid, each labelled by its file name"""
    ims = [Image.open(p).convert("RGB") for p in imgs]
    w, h = max(i.width for i in ims), max(i.height for i in ims)
    rows = (len(ims) + cols - 1) // cols
    S = Image.new("RGB", (cols * w, rows * (h + 18)), (30, 30, 30))
    d = ImageDraw.Draw(S)
    for k, (p, im) in enumerate(zip(imgs, ims)):
        x, y = (k % cols) * w, (k // cols) * (h + 18)
        S.paste(im, (x, y + 18))
        d.text((x + 4, y + 3), os.path.basename(p)[:70], fill=(255, 255, 255))
    S.save(out)
    S.resize((S.width * 2 // 3, S.height * 2 // 3)).save(out.replace(".png", "-small.png"))


if __name__ == "__main__":
    s = sys.argv[1]
    with open(recipes_path(s), encoding="utf-8") as f:
        rec = json.load(f)
    names = sys.argv[2].split(",") if len(sys.argv) > 2 else [k for k in rec if not k.startswith("_")]
    entries = [e for n in names for e in rec[n]["pieces"]]
    levels = sorted({(e[2], e[3]) for e in entries if len(e) > 3}) or [("jak3", rec.get("_level", s))]
    K = (TKit if any(len(e) > 4 for e in entries) else Kit)(levels)   # a tfrag chunk's box needs TKit
    out = os.path.join(WORK, "review", s)
    os.makedirs(out, exist_ok=True)
    editor.call("new_level", {"discard_changes": True})
    editor.loaded()
    x, files = 0.0, []
    for n in names:
        lo, hi = K.box([(e[0], np.array(e[1])) for e in rec[n]["pieces"]])
        size = hi - lo
        w = max(size[0], size[2])
        pos = [x + w / 2 + 10, 0.0, 0.0]
        x += w + 40
        editor.call("place", {"kind": "prefab", "name": custom_name(s, n), "position": pos})
        editor.call("select", {"ids": []})
        d = max(0.5 * float(np.linalg.norm(size)) / math.tan(math.radians(22)) * 0.55, 6.0)
        a, e = math.radians(28), math.radians(16)
        look = [pos[0], size[1] * 0.42, pos[2]]
        editor.call("set_camera", {"position": [look[0] + d * math.sin(a) * math.cos(e), look[1] + d * math.sin(e),
                                                look[2] + d * math.cos(a) * math.cos(e)], "look_at": look})
        f = os.path.join(out, f"{custom_name(s, n)}.png")
        editor.call("capture_view", {"width": 640, "height": 420}, image=f)
        files.append(f)
    sheet(os.path.join(WORK, f"sheet-{s}.png"), 5, files)
    print("ok", len(files), os.path.join(WORK, f"sheet-{s}-small.png"))
