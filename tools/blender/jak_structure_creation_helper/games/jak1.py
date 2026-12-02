"""Jak 1 (The Precursor Legacy). Sources in the OpenGOAL checkout: goal_src/jak1/engine/collide/pat-h.gc
(surfaces, modes, events), goal_src/jak1/engine/target/target-util.gc (*TARGET-bank*); the editor names
Jak 1's textures jak1-<name> (crates/core/src/editor/levels.rs)."""
GAME, NAME, OP = "jak1", "Jak 1", "jsc1"
IMAGE_PREFIX = "jak1-"
# pat-material, pat-mode, pat-event, in pat-h.gc's order
MATERIALS = ("stone", "ice", "quicksand", "waterbottom", "tar", "sand", "wood", "grass", "pcmetal", "snow", "deepsnow",
             "hotcoals", "lava", "crwood", "gravel", "dirt", "metal", "straw", "tube", "swamp", "stopproj", "rotate",
             "neutral")
MODES = ("ground", "wall", "obstacle")
EVENTS = ("none", "deadly", "endlessfall", "burn", "deadlyup", "burnup", "melt")
# Auto: the first surface whose words the texture's name holds (Jak 1's level textures: bch-beachgrass, snow-icewall, jng-path1-4x4...)
# (`python tools/blender/build_addons.py --measure`): precursor metal its own surface (cit-precursor-metal-floor...),
# a beach's rocks stone, ice not rice (vil-rice), the sages' straw roofs and the hay straw
SURFACE_WORDS = (("pcmetal", ("precursor",)),
                 ("metal", ("metal", "pipe", "steel", "iron", "rivet", "grate", "bolt")),
                 ("grass", ("grass", "moss", "leaf", "bush")),
                 ("stone", ("beachrock",)),
                 ("sand", ("sand", "beach")),
                 ("ice", ("-ice", "icewall")),
                 ("snow", ("snow",)),
                 ("dirt", ("dirt", "mud", "path", "ground")),
                 ("straw", ("straw", "haybale")),
                 ("wood", ("wood", "plank", "log", "bamboo")),
                 ("stone", ("stone", "rock", "brick", "cobl", "marble", "cliff", "wall", "tile", "temple")))
DEFAULT_SURFACE = "wood"
# meters (*TARGET-bank*: jump-height-max, double-jump-height-max, edge-grab-jump-height-max, attack-jump-height-max)
JUMP = {"jump": 3.5, "double": 2.5, "edge_grab": 1.7, "attack": 5.5}
# a step Jak walks up, meters: no constant in the code (collide-shape steps him up); measured in Jak 3's game
# (0.39 m walks, 0.5 m stops him), the same collide code in the three games
STEP = 0.35
# meters one repeat of a texture covers when the game's own is unknown (Cube project, a texture
# not measured): the median of the repeats the index measured on the game's 95 textures named
# *wall* (not blended), `python tools/blender/build_addons.py --measure` (5.0 m)
MPR = 5.0
# the Build panel's own parts when the zone's buildings give none of theirs (meters, outside sizes): a door's and
# a window's width and height, a post's width at its foot, a railing's height; Sandover's, measured on the extracted
# levels' decor (the median of their copies): vil1-hut-door 6.4 x 7.1 m, vil1-windowframe-small 5.1 x 4.2 m,
# vil1-hut-post 0.8 m, vil2-railpost 2.7 m
PARTS = {"DOOR": (6.4, 7.1), "WINDOW": (5.1, 4.2), "POST": 0.8, "RAILING": 2.7}
