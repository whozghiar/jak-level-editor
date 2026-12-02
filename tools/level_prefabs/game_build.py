"""Builds the game's prefabs (Jak 3, Jak II and Jak 1) in Blender and exports them to the editor's library:

    python game_build.py [id,id | all] [--no-export] [--shots] [--missing] [--workers N]

game_prefabs.json lists each one: its level, its type (house, building, structure, machine,
furniture, nature, misc) and the names of the level's decor nodes it is made of. Blender (open with its
MCP extension on port 9877, as for run_build.py) imports each level once, copies those nodes where
the level has them, gives houses, buildings and structures the body the game left out
(blender_fill.py: sheets made thick, wells roofed), and exports each prefab to
library/prefabricated/game/<game>/<level>/<id>.glb, which the editor's Prefabs panel lists by game,
level and type. The levels a group of prefabs needed are removed from Blender before the next
group's, so that Blender's memory holds one level at a time. --shots writes a picture of each from
three quarters and from above to .cache/level-prefabs/review-game/. --missing builds only those not
exported yet. --workers N builds them in N Blenders without a window at once (blender -b, no MCP:
a few levels each, an hour for all of them with 4)."""
import json, os, subprocess, sys
from collections import defaultdict
from engine import LIB, REPO, WORK
from run_build import BLENDER, blender, locked, reports

HERE = os.path.dirname(os.path.abspath(__file__))
BUILD = os.path.join(HERE, "blender_build.py")
SHOTS = os.path.join(WORK, "review-game")


def run(code):
    out = locked(lambda: blender(code))
    j = out.find("JLE_REPORT")
    if j < 0:
        print("NO REPORT", out[-2000:], flush=True)
        return {}
    return json.loads(out[j + 11:].splitlines()[0])


if __name__ == "__main__":
    args = [a for a in sys.argv[1:] if not a.startswith("--")]
    export, shots = "--no-export" not in sys.argv, "--shots" in sys.argv
    with open(os.path.join(HERE, "game_prefabs.json"), encoding="utf-8") as f:
        prefabs = json.load(f)["prefabs"]
    if args and args[0] != "all":
        want = set(args[0].split(","))
        prefabs = [p for p in prefabs if p["id"] in want]
    if "--missing" in sys.argv:
        prefabs = [p for p in prefabs if not os.path.exists(
            os.path.join(LIB, "prefabricated", "game", p["game"], p["level"], p["id"] + ".glb"))]
    groups = defaultdict(list)      # the prefabs needing the same levels, built together
    for p in prefabs:
        groups[(p["game"], tuple(sorted(p["nodes"])))].append(p)
    if "--workers" in sys.argv:
        n = int(sys.argv[sys.argv.index("--workers") + 1])
        jobs = [[] for _ in range(n)]
        for i, ps in enumerate(sorted(groups.values(), key=len, reverse=True)):
            min(jobs, key=lambda j: sum(len(x) for x in j)).append(ps)
        procs = []
        for k, job in enumerate(jobs):
            build = f"exec(open({BUILD!r}, encoding='utf-8').read())"
            code = "\n".join([f"REPO = {REPO!r}", f"EXPORT = {export}", f"SHOTS = {SHOTS!r}" if shots else "",
                              f"for GAME_PREFABS in {json.dumps(job)}:",
                              f"    DROP_LEVELS = False", f"    {build}", f"    DROP_LEVELS = True", f"    {build}", ""])
            path = os.path.join(WORK, f"_game-worker-{k}.py")
            with open(path, "w", encoding="utf-8") as f:
                f.write(code)
            log = open(os.path.join(WORK, f"_game-worker-{k}.log"), "w", encoding="utf-8")
            procs.append((subprocess.Popen([BLENDER, "-b", "--factory-startup", "--python", path], stdout=log,
                                           stderr=subprocess.STDOUT), log, k))
        for p, log, k in procs:
            p.wait()
            log.close()
            with open(os.path.join(WORK, f"_game-worker-{k}.log"), encoding="utf-8", errors="replace") as f:
                for name, v in reports(f.read()).items():
                    print(f"{name:44s} {v}", flush=True)
        sys.exit()
    for (game, levels), ps in groups.items():
        for i in range(0, len(ps), 4):
            batch = ps[i:i + 4]
            code = (f"REPO = {REPO!r}\nEXPORT = {export}\nGAME_PREFABS = {json.dumps(batch)}\n"
                    + (f"SHOTS = {SHOTS!r}\n" if shots else "")
                    + f"exec(open({BUILD!r}, encoding='utf-8').read())\n")
            for k, v in run(code).items():
                print(f"{game} {'+'.join(levels):24s} {k:44s} {v}", flush=True)
        run(f"REPO = {REPO!r}\nDROP_LEVELS = True\nexec(open({BUILD!r}, encoding='utf-8').read())\n")
