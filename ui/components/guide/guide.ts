// What the guide explains (guide_panel.cpp): every tool with its animation, the sections of Every
// tool, the tutorials (F1: Getting started, then one per tool or task, each named, a few steps each).

// The keys guide.<id>.title, .text, .example and .keys (optional); its animation (demos.ts), or none
export const guideDemos: Record<string, string | null> = {
  camera: "camera",
  select: "select",
  box_select: "box_select",
  move: "move",
  rotate: "rotate",
  scale: "scale",
  eraser: null,
  snap: "snap",
  local: "local",
  free_rotate: "free_rotate",
  game_view: null,
  catalog: "place",
  interactive: null,
  models: "place",
  mymodels: null,
  decor: "place",
  jak2: null,
  prefab: "prefab",
  game_prefabs: "prefab",
  custom_prefabs: "prefab",
  bounce: "bounce",
  launch: "launch",
  collision: null,
  collision_tool: null,
  ingame: null,
  surface: null,
  event: null,
  levels: "story",
  story: "story",
  replace: "replace",
  export: null,
  game_test: null,
  place_drag: "place",
  topology: null,
  structures: "grow",
  ramparts: "grow",
  walk: "navmesh",
  route: "route",
  gameplay: "spawn",
  repeat: null,
  preview: null,
  jak2_level: null,
  jak1_level: null,
  textures: null,
  game_zones: null,
  zones: null,
  palette: null,
  projects: null,
  target_game: null,
  coords: null,
  walls: null,
  terrain: null,
  assembly: null,
  groups: null,
  effects: null,
};

// the sections of Every tool
export const guideSections: { key: string; ids: string[] }[] = [
  {
    key: "guide.section.view",
    ids: [
      "camera",
      "select",
      "box_select",
      "assembly",
      "groups",
      "game_view",
      "coords",
    ],
  },
  {
    key: "guide.section.transform",
    ids: [
      "move",
      "rotate",
      "free_rotate",
      "scale",
      "eraser",
      "snap",
      "local",
      "place_drag",
      "topology",
    ],
  },
  {
    key: "guide.section.build",
    ids: [
      "terrain",
      "gameplay",
      "walk",
      "route",
      "zones",
      "game_zones",
      "walls",
      "ramparts",
      "structures",
      "repeat",
      "catalog",
      "interactive",
      "effects",
      "models",
      "mymodels",
      "decor",
      "palette",
      "jak2",
      "prefab",
      "game_prefabs",
      "custom_prefabs",
    ],
  },
  {
    key: "guide.section.behaviors",
    ids: [
      "ingame",
      "collision",
      "collision_tool",
      "surface",
      "event",
      "bounce",
      "launch",
      "textures",
      "preview",
    ],
  },
  {
    key: "guide.section.level",
    ids: [
      "target_game",
      "levels",
      "projects",
      "jak2_level",
      "jak1_level",
      "story",
      "replace",
      "export",
      "game_test",
    ],
  },
];

// What a step's button shows: a window, a tab of the left panel, a section of the inspector...
export type TourAction =
  | "extract"
  | "levels_tab"
  | "terrain_tab"
  | "game_tab"
  | "zones_tab"
  | "navmesh_tab"
  | "catalog_tab"
  | "prefabs_tab"
  | "replace"
  | "export"
  | "game_view"
  | "save"
  | "navmeshes"
  | "settings"
  | "game_window"
  | "manual";

// A step: its id, its animations, its button (the key <prefix><id>.action)
export type TourStep = [id: string, demos: string[], action?: TourAction];

// The tutorials: tuto.<id>.title names one; a step's keys are <prefix><step>.title, .text and .action
// prettier-ignore
export const tutorials: { id: string; prefix: string; steps: TourStep[] }[] = [
  {
    id: "start",
    prefix: "tour.",
    steps: [
      ["extract", [], "extract"],
      ["levels", ["story"], "levels_tab"],
      ["camera", ["camera"]],
      ["select", ["select", "box_select"]],
      ["gizmo", ["move", "rotate", "scale", "snap"]],
      ["terrain", [], "terrain_tab"],
      ["prefabs", ["prefab"], "prefabs_tab"],
      ["resize", ["grow"]],
      ["catalog", ["place"], "catalog_tab"],
      ["game", ["spawn"], "game_tab"],
      ["behaviors", ["bounce", "launch"]],
      ["replace", ["replace"], "replace"],
      ["export", [], "export"],
      ["play", [], "manual"],
    ],
  },
  {
    id: "first_start",
    prefix: "tuto.first_start.",
    steps: [["library", [], "settings"], ["extractor", [], "extract"], ["disc", [], "extract"], ["jak2", []], ["game", []], ["open", [], "levels_tab"]],
  },
  { id: "move", prefix: "tuto.move.", steps: [["select", ["select", "box_select"]], ["drag", ["move"]], ["fine", ["snap"]], ["exact", []]] },
  { id: "rotate", prefix: "tuto.rotate.", steps: [["rings", ["rotate"]], ["free", ["free_rotate"]], ["exact", []]] },
  { id: "scale", prefix: "tuto.scale.", steps: [["axes", ["scale"]], ["exact", []]] },
  { id: "local", prefix: "tuto.local.", steps: [["what", ["local"]], ["when", ["local"]]] },
  { id: "snap", prefix: "tuto.snap.", steps: [["on", ["snap"]], ["steps", ["snap"]], ["place", ["place"]]] },
  { id: "game_view", prefix: "tuto.game_view.", steps: [["what", [], "game_view"], ["hour", [], "game_window"], ["live", []], ["limits", []]] },
  {
    id: "ingame",
    prefix: "tuto.ingame.",
    steps: [["section", []], ["collision", []], ["surface", []], ["event", []], ["more", []], ["jumps", ["bounce", "launch"]], ["props", []]],
  },
  {
    id: "blender",
    prefix: "tuto.blender.",
    steps: [["export", []], ["import", [], "catalog_tab"], ["checks", []], ["collision", []], ["again", [], "catalog_tab"]],
  },
  {
    id: "blender_addon",
    prefix: "tuto.blender_addon.",
    steps: [["what", []], ["install", []], ["measure", []], ["pieces", []], ["export", []], ["place", [], "prefabs_tab"], ["again", []]],
  },
  { id: "collision", prefix: "tuto.collision.", steps: [["show", []], ["pick", []], ["change", []], ["add", []]] },
  { id: "materials", prefix: "tuto.materials.", steps: [["window", []], ["catalog", [], "catalog_tab"], ["light", []]] },
  { id: "catalog", prefix: "tuto.catalog.", steps: [["game", [], "catalog_tab"], ["objects", ["place"]], ["decor", []], ["jak2", []]] },
  { id: "prefabs", prefix: "tuto.prefabs.", steps: [["game", ["prefab"], "prefabs_tab"], ["variant", []], ["mine", ["prefab"]]] },
  { id: "levels", prefix: "tuto.levels.", steps: [["open", ["story"], "levels_tab"], ["add", []], ["projects", []], ["story", ["story"]]] },
  { id: "replace", prefix: "tuto.replace.", steps: [["choose", ["replace"], "replace"], ["align", ["replace"]], ["export", [], "export"]] },
  { id: "save", prefix: "tuto.save.", steps: [["save", [], "save"], ["export", [], "export"], ["navmesh", [], "navmeshes"]] },
  {
    id: "manual",
    prefix: "tuto.manual.",
    steps: [["export", [], "export"], ["jakproject", []], ["copy", []], ["register", []], ["build", []], ["start", []]],
  },
  { id: "place", prefix: "tuto.place.", steps: [["click", ["place"], "catalog_tab"], ["hold", ["place"]], ["turn", ["free_rotate"]]] },
  { id: "topology", prefix: "tuto.topology.", steps: [["enter", []], ["points", []], ["faces", []], ["undo", []]] },
  { id: "preview", prefix: "tuto.preview.", steps: [["play", [], "catalog_tab"], ["motion", []], ["break", []]] },
  { id: "jak2level", prefix: "tuto.jak2level.", steps: [["choose", [], "levels_tab"], ["what", []], ["export", [], "export"]] },
  {
    id: "terrain",
    prefix: "tuto.terrain.",
    steps: [["start", [], "terrain_tab"], ["paint", []], ["shape", []], ["generate", []], ["details", [], "prefabs_tab"]],
  },
  {
    id: "kit",
    prefix: "tuto.kit.",
    steps: [["kit", [], "terrain_tab"], ["walls", []], ["gate", []], ["floor", []], ["resize", ["grow"]], ["erase", []]],
  },
  { id: "assembly", prefix: "tuto.assembly.", steps: [["select", ["select"]], ["prefab", ["prefab"]], ["game", ["prefab"], "prefabs_tab"]] },
  {
    id: "playable",
    prefix: "tuto.playable.",
    steps: [
      ["start", ["spawn"], "game_tab"],
      ["checkpoint", ["spawn"]],
      ["fall", ["spawn"]],
      ["platform", ["route"], "catalog_tab"],
      ["route", ["route"]],
      ["walk", ["navmesh"], "navmesh_tab"],
      ["creature", ["creature"]],
      ["export", [], "export"],
    ],
  },
  {
    id: "zones",
    prefix: "tuto.zones.",
    steps: [["create", [], "zones_tab"], ["what", []], ["game", []]],
  },
];
