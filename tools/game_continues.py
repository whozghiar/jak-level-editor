"""The continue points of Jak 1's and Jak II's levels (where Jak enters a level and comes back) for
the editor's view: read from a jak-project checkout's goal_src/<game>/engine/level/level-info.gc,
written to data/<game>/continues.json as {"<level>": [{"name", "position": [x, y, z] meters,
"shows": [levels displayed there]}]}. Jak 3's are in data/jak3/game-data.json (tools/gen_game_data).

    python tools/game_continues.py --jak-project "D:/.../jak-project"
"""
import argparse
import json
import os
import re

HERE = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
# one continue point: from its `:name` to the next continue point
POINT = re.compile(r"\(new\s+'static\s+'continue-point\s+:name \"([^\"]+)\"\s+:level '([\w-]+)(.*?)(?=\(new\s+'static\s+'continue-point|\Z)", re.S)
TRANS = re.compile(r":trans\s+\(new\s+'static\s+'vector\s+:x ([-\d.e]+) :y ([-\d.e]+) :z ([-\d.e]+)")
# Jak 1: :lev0 'village1 :disp0 'display; Jak II: (new 'static 'level-buffer-state :name 'ctywide :display? 'display
SHOWN = re.compile(r":(?:lev[01]|name) '([\w-]+)\s+:(?:disp[01]|display\?) '(display|special)")


def continues(source):
    out = {}
    for name, level, body in POINT.findall(source):
        t = TRANS.search(body)
        if not t:
            continue
        x, y, z = (float(v) / 4096.0 for v in t.groups())
        shows = [lev for lev, _ in SHOWN.findall(body)]
        out.setdefault(level, []).append({"name": name, "position": [round(x, 3), round(y, 3), round(z, 3)], "shows": shows})
    return out


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--jak-project", required=True)
    a = ap.parse_args()
    for game in ("jak1", "jak2"):
        src = open(os.path.join(a.jak_project, "goal_src", game, "engine", "level", "level-info.gc"), encoding="utf-8").read()
        data = continues(src)
        assert sum(len(v) for v in data.values()) > 50, game
        out = os.path.join(HERE, "data", game, "continues.json")
        os.makedirs(os.path.dirname(out), exist_ok=True)
        with open(out, "w", encoding="utf-8") as f:
            json.dump(data, f, indent=1, sort_keys=True)
        print(game, len(data), "levels", sum(len(v) for v in data.values()), "continue points ->", out)


if __name__ == "__main__":
    main()
