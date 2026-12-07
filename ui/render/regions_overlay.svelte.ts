// The game's own zones of the document's levels over the view (editor/regions.rs): their spheres
// and the faces Jak crosses, a color per what they do (an ambient loop, a voice line, water, a fall
// to death, the loading of the levels around, the camera), their name near the camera. Read as soon
// as a level is opened and again when the document changes (the Zones tab lists them); drawn with
// the zones (View > Zones, the check box over the view, the Zones tab while it is open). The levels'
// continue points are flags, as the start and checkpoints placed in the editor (blue where Jak
// starts, green his checkpoints), shown with the gameplay elements (View > Gameplay elements).

import { engine } from "../lib/engine.svelte";
import { has, t } from "../lib/i18n";
import { call } from "./engine";
import { rgba, textBox } from "./labels";
import { add, length, packRgba, sub, type Vec3 } from "./math";
import type { Renderer } from "./renderer";
import { viewport } from "./viewport_api";

export type Region = {
  level: string;
  tree: string;
  id: number;
  shape: string;
  kind: string;
  name: string;
  script: string;
  center: Vec3;
  radius: number;
  quads: Vec3[][];
  replaced: boolean;
};

// the game's zones of the document's levels, and which kinds are drawn
export const regions = $state({
  kinds: ["sound", "voice", "water", "death", "load", "continue"] as string[],
  list: [] as Region[],
});

// their colors: r, g, b
export const regionColors: Record<string, [number, number, number]> = {
  sound: [0.65, 0.45, 1],
  voice: [1, 0.6, 0.85],
  water: [0.3, 0.7, 1],
  death: [1, 0.25, 0.2],
  load: [0.35, 0.9, 0.5],
  camera: [1, 0.85, 0.2],
  // the continue points: where Jak starts (blue) and comes back (green), as editor/arrange's flags
  continue: [0.2, 0.9, 0.3],
  start: [0.15, 0.45, 1],
  other: [0.7, 0.7, 0.7],
};

let key = "";
async function read(k: string) {
  const r: Region[] | null = await call("level_regions", {}).catch(() => null);
  if (k !== key) return;
  regions.list = r ?? [];
  viewport.requestRedraw();
}

/** Asked again (a region made a zone). */
export function refreshRegions() {
  key = "";
  viewport.requestRedraw();
}

// the continue points with the gameplay elements, the other regions with the zones
const flags = () => !!engine.state.view?.gameplay;
const zones = () => !!engine.state.view?.zones;
const shown = (r: Region) =>
  !r.replaced &&
  (r.kind === "continue" ? flags() : zones() && regions.kinds.includes(r.kind));
// a continue point where Jak enters the level (its name says start), else one he comes back to
const starts = (r: Region) => r.name.includes("start");

/** A region's name in words: a continue point of the game ("ctyindb-bbush-2") said as what it is
 * and the words of its name ("Checkpoint · side mission 2"), the level's name left out; the others
 * as the game names them. */
export function regionLabel(r: Region): string {
  if (r.kind !== "continue") return r.name || r.kind;
  const rest = r.name.startsWith(`${r.level}-`)
    ? r.name.slice(r.level.length + 1)
    : r.name;
  const words = rest
    .split("-")
    .filter((w) => w && w !== "start" && w !== "checkpoint")
    .map((w) => (has(`continue.word.${w}`) ? t(`continue.word.${w}`) : w));
  const kind = t(starts(r) ? "continue.start" : "continue.checkpoint");
  return words.length ? `${kind} · ${words.join(" ")}` : kind;
}

// a flag as editor/arrange's marker_mesh: a pole 2.4 m high, its cloth 1 x 0.6 m, a ring at its foot
function flag(rd: Renderer, at: Vec3, color: number) {
  const pole = packRgba(0.35, 0.35, 0.35, 1);
  rd.line(at, add(at, [0, 2.4, 0]), pole);
  const [a, b, c, d] = [
    add(at, [0.06, 2.05, 0]),
    add(at, [0.06, 1.45, 0]),
    add(at, [1.06, 1.45, 0]),
    add(at, [1.06, 2.05, 0]),
  ];
  rd.tri(a, b, c, color);
  rd.tri(a, c, d, color);
  rd.circle(at, [1, 0, 0], [0, 0, 1], 0.8, color);
}

function draw(rd: Renderer) {
  if (!engine.state.document.open) return;
  const k = `${engine.state.history.revision}:${JSON.stringify(engine.state.levels?.document ?? [])}`;
  if (k !== key) {
    key = k;
    void read(k);
  }
  if (!(zones() || flags())) return;
  const cam = viewport.camera.pos;
  for (const r of regions.list) {
    if (!shown(r)) continue;
    const kind = r.kind === "continue" && starts(r) ? "start" : r.kind;
    const [cr, cg, cb] = regionColors[kind] ?? regionColors.other;
    const color = packRgba(cr, cg, cb, 0.9);
    if (r.kind === "continue") {
      if (length(sub(r.center, cam)) < 800) flag(rd, r.center, color);
    } else if (r.quads.length) {
      for (const q of r.quads)
        for (let i = 0; i < 4; i++) rd.line(q[i], q[(i + 1) % 4], color);
    } else if (length(sub(r.center, cam)) < r.radius + 600) {
      rd.circle(r.center, [1, 0, 0], [0, 0, 1], r.radius, color);
      rd.circle(r.center, [1, 0, 0], [0, 1, 0], r.radius, color, 32);
      rd.circle(r.center, [0, 0, 1], [0, 1, 0], r.radius, color, 32);
    }
  }
  rd.flush(true, true);
}

// their names near the camera
function names(ctx: CanvasRenderingContext2D) {
  if (!(zones() || flags()) || !engine.state.document.open) return;
  const cam = viewport.camera.pos;
  const [w, h] = viewport.size();
  let drawn = 0;
  for (const r of regions.list) {
    if (drawn > 60 || !shown(r) || length(sub(r.center, cam)) > 180) continue;
    const s = viewport.project(
      add(r.center, [0, r.kind === "continue" ? 2.8 : 0.5, 0]),
    );
    if (!s || s[0] < 0 || s[1] < 0 || s[0] > w || s[1] > h) continue;
    const kind = r.kind === "continue" && starts(r) ? "start" : r.kind;
    const [cr, cg, cb] = regionColors[kind] ?? regionColors.other;
    textBox(
      ctx,
      regionLabel(r),
      s,
      [3, 1],
      3,
      rgba(10, 12, 14, 170),
      rgba(cr * 255, cg * 255, cb * 255),
    );
    drawn++;
  }
}

/** Its passes in the viewport's frame; returns what removes them. */
export function attachRegionsOverlay(): () => void {
  const offs = [
    viewport.addOverlay((r) => draw(r)),
    viewport.addOverlay2d(names),
  ];
  return () => {
    offs.forEach((f) => f());
    key = "";
  };
}
