// The games of the series. A level is made for one of them (the window at the start, File > New
// level, the menu bar's Game menu: the engine's LevelSettings::game), and its export follows it:
// Jak 3 gets everything the editor makes; Jak and Daxter and Jak II get the decor, its collision,
// the start and the checkpoints, for their own level builders (io/game_export/other_games.rs).
// `ready`: a level can be made and exported for it (the Game menu lets it be chosen; a game not
// ready shows "Work in progress"). Jak II's levels were played in the game; Jak 1's were built by
// its builder and their definition compiled, not played (no Jak 1 installed). `extractable`: its
// disc is extracted into <library>/<id>/ (its levels' decor placeable in any level).
export const games = [
  { id: "jak1", name: "Jak and Daxter", ready: true, extractable: true },
  { id: "jak2", name: "Jak II", ready: true, extractable: true },
  { id: "jak3", name: "Jak 3", ready: true, extractable: true },
] as const;

export type GameId = (typeof games)[number]["id"];

/** The name of a game ("jak2": "Jak II"), Jak 3's for anything else. */
export const gameName = (id: string): string =>
  (games.find((g) => g.id === id) ?? games[2]).name;
