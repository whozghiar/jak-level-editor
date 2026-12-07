"""Checks that a library holds every version of the games' levels: each DGO the game's extractor
lists (OpenGOAL's levels_to_extract) extracted, and for Jak 3 every layer the story lends a level
(data/jak3/game-data.json story nodes' "borrow": the levels a mission adds to another).

    python tools/check_levels.py [--library library] [--project <jak-project or OpenGOAL data folder>]

The project is where the decompiler's configuration is (decompiler/config/<game>/ntsc_v1/inputs.jsonc).
"""
import argparse, json, os, re, sys

REPO = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
sys.path.insert(0, os.path.join(REPO, "tools"))
import editor_library  # noqa: E402
# DGOs with no level to extract: Jak 1's title screen (the extractor writes no .fr3 for it)
NO_LEVEL = {"TIT.DGO"}


def to_extract(project, game):
    path = os.path.join(project, "decompiler", "config", game, "ntsc_v1", "inputs.jsonc")
    if not os.path.isfile(path):
        return None
    m = re.search(r'"levels_to_extract"\s*:\s*\[(.*?)\]', open(path, encoding="utf-8").read(), re.S)
    return set(re.findall(r'"([A-Z0-9_]+\.DGO)"', m.group(1))) if m else set()


def main():
    a = argparse.ArgumentParser()
    a.add_argument("--library", default=editor_library.library())
    a.add_argument("--project", default=os.path.join(os.path.dirname(REPO), "jak-project"))
    args = a.parse_args()
    bad = 0
    for game in ("jak1", "jak2", "jak3"):
        lib = os.path.join(args.library, game, "library.json")
        if not os.path.isfile(lib):
            print(f"{game}: not extracted")
            continue
        got = {x.upper() for x in json.load(open(lib, encoding="utf-8")).get("levels", [])}
        want = to_extract(args.project, game)
        if want is None:
            print(f"{game}: {len(got)} levels extracted (no configuration in {args.project} to compare)")
            continue
        disc = os.path.join(args.project, "iso_data", game, "DGO")
        on_disc = {x.upper() for x in os.listdir(disc)} if os.path.isdir(disc) else want
        missing = sorted((want & on_disc) - got - NO_LEVEL)
        bad += len(missing)
        print(f"{game}: {len(got)} of {len(want & on_disc - NO_LEVEL)} levels extracted" + (f", missing: {', '.join(missing)}" if missing else ""))
    # Jak 3's story: the layers a mission lends a level
    data = json.load(open(os.path.join(REPO, "data", "jak3", "game-data.json"), encoding="utf-8"))
    lent = {b[2] for n in data["story"]["nodes"] for b in n.get("borrow") or [] if b[2]}
    jak3 = os.path.join(args.library, "jak3")
    if os.path.isdir(jak3):
        missing = sorted(l for l in lent if not os.path.isdir(os.path.join(jak3, l)))
        bad += len(missing)
        print(f"jak3 story: {len(lent) - len(missing)} of {len(lent)} layers lent by missions" + (f", missing: {', '.join(missing)}" if missing else ""))
    sys.exit(1 if bad else 0)


if __name__ == "__main__":
    main()
