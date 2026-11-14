"""Haven's outer wall (ctywide, Jak 3), the wall around the city: 4 prefabs.

    python recipes_citywall.py -> .cache/level-prefabs/recipes-citywall.json

ctywide builds it in bays of 99 m: a foot (citywide-citywall-back-bottom) between two pillars, then
a middle and a top band 25 m and 49 m up. wall() repeats the bay as the level does, the high version
with all three, the low one with the foot alone. Seen from the city (+z)."""
from engine import *
K = Kit([("jak3", "ctywide")])
W = "citywide-citywall-back-"


def wall(bays, high=True):
    """`bays` bays of the wall along +x, each piece at the offsets ctywide gives it, a pillar closing the end"""
    out = []
    for i in range(bays):
        x = i * 99.0
        out.append((W + "bottom", T(x, 0, 0)))
        out.append((W + "bottom-pillar", T(x - 51.1, 0, 0)))
        if high:
            out.append((W + "mid-optimized", T(x - 51.1, 25.0, 5.3)))
            out.append((W + "top-optimized", T(x - 51.1, 49.0, 8.8)))
    out.append((W + "bottom-pillar", T(bays * 99.0 - 51.1, 0, 0)))
    return out


R_ = {
    "haven-city-wall": dict(kind="wall", desc="One bay of the wall around Haven, 100 m long and 100 m high, seen from the city", pieces=wall(1)),
    "haven-city-wall-long": dict(kind="wall", desc="Three bays of the wall around Haven, 300 m", pieces=wall(3)),
    "haven-city-wall-low": dict(kind="wall", desc="The foot of Haven's wall, one bay: 26 m high, pillars 39 m", pieces=wall(1, False)),
    "haven-city-wall-low-long": dict(kind="wall", desc="The foot of Haven's wall, three bays", pieces=wall(3, False)),
}
save_set(R_, K, recipes_path("citywall"))
for k, v in R_.items():
    print(k, len(v["pieces"]))
