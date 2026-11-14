"""The zone of each Jak 3 level with decor of its own, for the terrain brush's level picker:
data/jak3/level_zones.json {level: zone id}, read by the engine's list_levels ("zone").

Source: the table of .claude/skills/skill-zone-design/levels-jak3.md (its rows of kind "zone").

    python tools/gen_level_zones.py
"""
import json, os, re

REPO = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
SRC = os.path.join(REPO, ".claude", "skills", "skill-zone-design", "levels-jak3.md")
OUT = os.path.join(REPO, "data", "jak3", "level_zones.json")

# the table's zone names -> the ids the interface names (lang: zone.<id>)
IDS = {
    "Slums": "slums", "Port": "port", "Industrial zone": "industrial",
    "Streets, farms and HQ": "streets", "Haven Forest": "forest", "Interiors": "interiors",
    "Haven seen from afar": "haven_far", "Sewers": "sewers", "Mar's Eco Mine": "mine",
    "Monk Temple": "temple", "Spargus City": "spargus", "The arena": "arena", "The desert": "desert",
    "Damas' palace": "palace", "Volcano": "volcano", "Catacombs and subrails": "catacombs",
    "Ruins and stadium": "ruins", "War Factory": "factory", "Metal Head city and tower": "metalhead",
    "Precursor core": "precursor", "a test track (Jak 1's textures)": "test",
}


def zones(text):
    out = {}
    for line in text.splitlines():
        m = re.match(r"\| `([a-z0-9-]+)` \| ([^|]+) \| ([^|]+) \|", line)
        if m and m.group(3).strip() == "zone":
            out[m.group(1)] = IDS[m.group(2).strip()]
    return out


if __name__ == "__main__":
    z = zones(open(SRC, encoding="utf-8").read())
    assert z.get("ctysluma") == "slums" and z.get("desertb") == "desert", z
    with open(OUT, "w", encoding="utf-8", newline="\n") as f:
        json.dump(dict(sorted(z.items())), f, indent=1)
        f.write("\n")
    print(len(z), "levels,", len(set(z.values())), "zones ->", OUT)
