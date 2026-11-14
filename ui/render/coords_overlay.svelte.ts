// The view's coordinates (Viewport.svelte shows them at its top right, its button turns them on):
// the point the cursor is over, in the selected element's frame (its origin, its axes turned with
// it, in meters, its scale left out), or in the world's with nothing selected.

import { engine } from "../lib/engine.svelte";
import { call } from "./engine";
import { col3, dot, normalize, sub, type Vec2, type Vec3 } from "./math";
import { viewport } from "./viewport_api";

// frame: the element's name, null the world's; xyz: null when the cursor is over nothing
export const coords = $state({
  on: false,
  frame: null as string | null,
  xyz: null as Vec3 | null,
});

export function attachCoords(): () => void {
  const canvas = viewport.canvas!;
  let point: Vec3 | null = null;
  let want: Vec2 | null = null;
  let busy = false;
  let name = { id: 0, text: "" };

  // what the cursor is over, one pick at a time (the last position wanted)
  const pick = async () => {
    if (busy) return;
    busy = true;
    try {
      while (want) {
        const at = want;
        want = null;
        point =
          (await viewport.pick(at[0], at[1]).catch(() => null))?.point ?? null;
        viewport.requestRedraw();
      }
    } finally {
      busy = false;
    }
  };
  const move = (e: PointerEvent) => {
    if (!coords.on) return;
    want = viewport.mouse(e);
    void pick();
  };
  const leave = () => {
    point = null;
    viewport.requestRedraw();
  };
  canvas.addEventListener("pointermove", move);
  canvas.addEventListener("pointerleave", leave);

  // a prefab's pieces all turn with it: it is named, not the piece
  const nameOf = (id: number) => {
    if (name.id !== id) {
      name = { id, text: "" };
      call("node", { id })
        .then((n) => {
          if (name.id === id)
            name.text = (n?.group?.prefab ? n.group.name : n?.name) ?? "";
          viewport.requestRedraw();
        })
        .catch(() => {});
    }
    return name.text || "?";
  };

  // read again at each frame drawn: a selection changed or moved draws one
  const off = viewport.addOverlay2d(() => {
    if (!coords.on) return;
    // the primary selected element, else the first selected (one of a prefab's pieces: its origin
    // at the prefab's foot, turned as the prefab)
    const id = engine.state.selection.primary || viewport.store.selection[0];
    const n = id ? viewport.store.nodes.get(id) : undefined;
    let xyz = point;
    if (n && point) {
      const m = viewport.store.world(n);
      const d = sub(point, col3(m, 3));
      xyz = [0, 1, 2].map((c) => dot(d, normalize(col3(m, c)))) as Vec3;
    }
    const frame = n ? nameOf(n.id) : null;
    if (coords.frame !== frame) coords.frame = frame;
    if (String(coords.xyz) !== String(xyz)) coords.xyz = xyz;
  });

  return () => {
    canvas.removeEventListener("pointermove", move);
    canvas.removeEventListener("pointerleave", leave);
    off();
  };
}
