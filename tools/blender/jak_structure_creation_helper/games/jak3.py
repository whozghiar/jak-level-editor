"""Jak 3. Sources in the OpenGOAL checkout: goal_src/jak3/engine/collide/pat-h.gc (surfaces, modes,
events), goal_src/jak3/engine/target/target-util.gc (*TARGET-bank*); the editor keeps Jak 3's texture names
as they are (crates/core/src/io/jak2_import.rs prefixes only Jak II's)."""
GAME, NAME, OP = "jak3", "Jak 3", "jsc3"
IMAGE_PREFIX = ""
# pat-material, pat-mode, pat-event, in pat-h.gc's order
MATERIALS = ("unknown", "ice", "quicksand", "waterbottom", "tar", "sand", "wood", "grass", "pcmetal", "snow", "deepsnow",
             "hotcoals", "lava", "crwood", "gravel", "dirt", "metal", "straw", "tube", "swamp", "stopproj", "rotate",
             "neutral", "stone", "crmetal", "carpet", "grmetal", "shmetal", "hdwood", "squish", "mhshroom", "forest", "mhswamp", "dmaker")
MODES = ("ground", "wall", "obstacle", "halfpipe")
EVENTS = ("none", "deadly", "endlessfall", "burn", "deadlyup", "burnup", "melt", "slide", "lip", "lipramp", "shock",
          "shockup", "hide", "rail", "slippery", "drag", "waterfloor", "hang", "fry", "slime")
# Auto: the first surface whose words the texture's name holds (Haven's and Spargus' textures)
SURFACE_WORDS = (("pcmetal", ("precursor",)),
                 ("metal", ("metal", "pipe", "tube", "steel", "iron", "rust", "rivet", "bracket", "siding", "awning", "canister",
                            "tmet", "plate", "side-support", "furnace", "barrel-metal", "grate")),
                 ("stone", ("stone", "rock", "brick", "cobl", "marble", "sandstone", "rubble", "slumbase", "slumwall",
                            "plaster", "stucco", "ditch", "ground", "pavmnt", "pavement", "concrete", "cement", "tile", "cliff",
                            "lightwall", "wall-plain", "tomb", "temple")),
                 # before dirt: city-dirtywood is wood
                 ("wood", ("wood", "plank", "bark", "crate")),
                 ("grass", ("grass", "moss", "leaf")),
                 ("dirt", ("dirt", "mud", "soil")),
                 ("sand", ("sand",)),
                 ("snow", ("snow",)))
DEFAULT_SURFACE = "wood"
# meters (*TARGET-bank*: jump-height-max, double-jump-height-max, edge-grab-jump-height-max, attack-jump-height-max)
JUMP = {"jump": 3.5, "double": 2.5, "edge_grab": 1.7, "attack": 6.5}
# a step Jak walks up, meters: no constant in the code (collide-shape steps him up); measured in Jak 3's game
# (0.39 m walks, 0.5 m stops him), the same collide code in the three games
STEP = 0.35
# meters one repeat of a texture covers when the game's own is unknown (Cube project, a texture
# not measured): the median of the repeats the index measured on the game's 289 textures named
# *wall* (not blended), `python tools/blender/build_addons.py --measure` (4.47 m Jak II, 5.58 m Jak 3)
MPR = 5.6
# the Build panel's own parts when the zone's buildings give none of theirs (meters, outside sizes): a door's and
# a window's width and height, a post's width at its foot, a railing's height; Haven's slums' (building-patterns.json:
# city-slum-door-01 4.5 x 7.5 m and city-slum-window-01 3.8 x 5 m, each in its frame; city-slum-railing-slats-01 2 m)
PARTS = {"DOOR": (5.7, 8.1), "WINDOW": (4.55, 5.65), "POST": 1.7, "RAILING": 2.15}
