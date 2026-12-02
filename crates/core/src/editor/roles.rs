//! What a part of a level's decor is for, by its name (a window, a stain, a roof plate...): the
//! variants of the game's buildings vary each role as the game does (editor/variant).

/// What a part of a level's decor is for, on a building
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Role {
  Window,
  /// a window's glass, set in its frame
  Glass,
  /// a shade over a window
  Shade,
  Door,
  Doorframe,
  Pipe,
  /// a pipe's ring or bracket
  PipeRing,
  /// stains, scorch marks, bullet holes, broken plaster: wear on a wall
  Wear,
  /// plates, slats, panels laid on a roof
  Roof,
  Chimney,
  Awning,
  Sign,
  Lamp,
  Vine,
  /// what stands out of a wall: the industrial zone's bulges, Spargus' wall panels and armor
  /// plates, the slums' fortress bumps
  Relief,
  /// what stands up a wall's joints: the industrial facades' joints, Spargus' wall joints, the
  /// slums' fortress columns, Haven's corner joints and seam covers
  Column,
  /// metal, wood and stone beams
  Beam,
  /// what lies on a floor and stands out of it: vents, grates, small rocks
  GroundDetail,
  /// what is painted on a floor: dirt patches, pebbles
  GroundDecal,
  /// a level's building blocks (facades): their textures are its buildings'
  Facade,
}

/// the words of a part's name that give its role (the first matching), and those that rule it out
const K_ROLES: &[(Role, &[&str], &[&str])] = &[
  (
    Role::Wear,
    &[
      "stain",
      "blotch",
      "scorch",
      "bullet-hole",
      "plaster-broken",
      "brick-showing",
      "overlay-",
      "wall-broken",
      "rebar",
      "decal",
      "tribal-marking",
    ],
    &["ground", "dirt"],
  ),
  (Role::Glass, &["window-glass"], &["door"]),
  (Role::Shade, &["window-shade"], &["door"]),
  (
    Role::Window,
    &["window-frame", "slum-window"],
    &["door", "stain"],
  ),
  (Role::Doorframe, &["doorframe"], &["windowframe"]),
  (Role::Door, &["door"], &["window", "frame", "large"]),
  (
    Role::PipeRing,
    &[
      "pipe-ring",
      "pipe-bracket",
      "medpipe-ring",
      "smallpipe-ring",
      "tinypipe-ring",
    ],
    &["big"],
  ),
  (
    Role::Pipe,
    &[
      "smallpipe-straight",
      "joint-medpipe-01",
      "wascity-pipe-01",
      "tinypipe-straight",
    ],
    &[],
  ),
  (
    Role::Roof,
    &["roof-"],
    &[
      "blocker",
      "structure",
      "spine",
      "support",
      "squashed",
      "corner",
    ],
  ),
  (Role::Chimney, &["chimney"], &["hires"]),
  (Role::Awning, &["awning"], &["pole"]),
  (Role::Sign, &["hangsign"], &[]),
  (Role::Lamp, &["wall-lamp", "slum-lamp", "buldge-lamp"], &[]),
  (Role::Vine, &["wallvine"], &[]),
  (
    Role::Relief,
    &[
      "deco-bigbuldge",
      "deco-lilbuldge",
      "wallbuldge",
      "wall-bump",
      "wall-outer-panel",
      "armor-plate",
    ],
    &["broken", "light", "lamp", "top"],
  ),
  (
    Role::Column,
    &[
      "joint-bot",
      "joint-top",
      "wall-column",
      "outer-joint",
      "corner-joint",
      "seam-cover",
    ],
    &["ground", "cap", "bigpipe", "medpipe"],
  ),
  (
    Role::Beam,
    &["beam"],
    &["twisted", "bridgebeam", "tapered-large", "poke"],
  ),
  (
    Role::GroundDetail,
    &[
      "ground-vent",
      "bigvent",
      "base-vent",
      "vent-frame",
      "vent-bars",
      "ground-rocks-small",
      "groundlamp",
    ],
    &[],
  ),
  (
    Role::GroundDecal,
    &["dirt-patch", "dirt-straight", "dirt-pebbles"],
    &[],
  ),
  (
    Role::Facade,
    &["facade"],
    &["deco", "inside", "minaret", "round", "steps"],
  ),
];

/// never on a house: broken, cut or other versions of a part, the ground's
const K_NEVER: &[&str] = &[
  "blasted",
  "hires",
  "collision",
  "fallen",
  "palace",
  "onintent",
  "stadium",
  "canal",
  "-parts",
  "-piece",
];

pub fn role_of(name: &str) -> Option<Role> {
  let n = name.to_lowercase();
  let n = n.strip_suffix(".mb").unwrap_or(&n);
  if K_NEVER.iter().any(|w| n.contains(w)) {
    return None;
  }
  K_ROLES
    .iter()
    .find(|(_, any, none)| any.iter().any(|w| n.contains(w)) && !none.iter().any(|w| n.contains(w)))
    .map(|r| r.0)
}
