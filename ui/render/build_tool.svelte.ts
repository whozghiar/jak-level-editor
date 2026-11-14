// The Build tool in the view (editor/build_tool.rs): walls, gates, watchtowers, floors, ceilings and
// stairs of a zone's kit, built the way a strategy game or a life simulation builds them. The left
// button held where a wall (a floor, stairs) starts, the mouse drags it, let go: built; a click on a
// rampart's wall with the gate (on a corner with the watchtower) puts it in their place. What it
// would build is drawn see-through (the engine's `build_hover`), with what it says by the cursor;
// R turns stairs and a piece on its own, Escape drops a drag (then stops the tool). A kit piece
// dragged from the Prefabs panel is built where it is dropped.
// Viewport.svelte attaches it (`attachBuildTool`).

import { engine } from "../lib/engine.svelte";
import { call } from "./engine";
import { byCursor, rgba, textBox } from "./labels";
import type { Mat4, Vec2 } from "./math";
import type { MeshEntry } from "./scene_store";
import { viewport } from "./viewport_api";

type Hover = {
  pieces: { mesh: number; version: number; matrix: Mat4 }[];
  label: string;
  ok: boolean;
  pressed: boolean;
};

export function attachBuildTool(): () => void {
  const canvas = viewport.canvas!;
  const off: (() => void)[] = [];
  const on = <K extends keyof WindowEventMap>(
    t: EventTarget,
    type: K,
    fn: (e: WindowEventMap[K]) => void,
    capture = false,
  ) => {
    t.addEventListener(type, fn as EventListener, capture);
    off.push(() => t.removeEventListener(type, fn as EventListener, capture));
  };
  const active = () => engine.state.tool === "build";

  let mouse: Vec2 = [0, 0];
  let over = false;
  let pressed = false;
  // a drag from a panel going on
  let panel = false;
  let hover: Hover | null = null;
  // the meshes drawn, kept while they are (by uid)
  const kept = new Map<number, MeshEntry>();

  function keep(h: Hover | null) {
    const want = new Map((h?.pieces ?? []).map((p) => [p.mesh, p.version]));
    for (const [uid] of kept)
      if (!want.has(uid)) {
        viewport.store.releaseMesh(uid);
        kept.delete(uid);
      }
    for (const [uid, version] of want)
      if (!kept.has(uid))
        kept.set(uid, viewport.store.retainMesh(uid, version));
  }

  // the engine's answer for the cursor (one question at a time, the last position asked again
  // when it moved meanwhile)
  let asking = false;
  let again = false;
  async function ask(name = "build_hover") {
    if (asking && name === "build_hover") return void (again = true);
    asking = true;
    do {
      again = false;
      const r = (await call(name as "build_hover", ray()).catch(
        () => null,
      )) as Hover | null;
      name = "build_hover";
      hover = r && (over || pressed) ? r : null;
      keep(hover);
    } while (again);
    asking = false;
    viewport.requestRedraw();
  }

  // the cursor's ray, as the engine takes it
  const ray = () => {
    const { origin, dir } = viewport.rayFromMouse(mouse[0], mouse[1]);
    return { origin, dir };
  };

  function moved(e: PointerEvent | MouseEvent) {
    const r = canvas.getBoundingClientRect();
    mouse = [e.clientX - r.left, e.clientY - r.top];
    over = document.elementFromPoint(e.clientX, e.clientY) === canvas;
  }

  on(window, "pointermove", (e) => {
    if (!active() && !panel) return;
    moved(e);
    viewport.hovered = 0;
    if (over || pressed) void ask();
    else if (hover) {
      hover = null;
      keep(null);
      viewport.requestRedraw();
    }
  });

  // the button down where it starts (in the capture phase, before the select tool)
  on(
    canvas,
    "pointerdown",
    (e) => {
      if (!active() || panel || e.button !== 0 || e.altKey) return;
      e.stopImmediatePropagation();
      moved(e);
      pressed = true;
      canvas.setPointerCapture(e.pointerId);
      void ask("build_press");
    },
    true,
  );
  on(window, "pointerup", (e) => {
    if (e.button !== 0 || !pressed) return;
    pressed = false;
    if (!active()) return;
    moved(e);
    call("build_release", ray())
      .then(() => void ask())
      .catch((err) => console.warn("[build]", err));
  });

  // a kit's piece dragged from the Prefabs panel: built where it is dropped
  on(window, "jle:panel-drag" as keyof WindowEventMap, (e) => {
    const what = (e as CustomEvent).detail;
    if (what === "start") {
      panel = true;
      return;
    }
    if ((what !== "end" && what !== "cancel") || !panel) return;
    panel = false;
    if (!active()) return;
    if (what === "end" && over)
      call("build_release", ray()).catch((err) => console.warn("[build]", err));
    else void call("stop_build");
    hover = null;
    keep(null);
    viewport.requestRedraw();
  });

  // what it would build, see-through: blue, red when it builds nothing
  off.push(
    viewport.addOverlay((r, rs) => {
      if (!active() || !hover) return;
      const tint: [number, number, number, number] = hover.ok
        ? [0.35, 0.75, 1, 0.25]
        : [1, 0.4, 0.35, 0.25];
      for (const p of hover.pieces) {
        const m = kept.get(p.mesh);
        if (m?.data)
          r.drawMesh(
            m,
            p.matrix,
            viewport.store.materials,
            viewport.store,
            rs,
            tint,
            0.7,
          );
      }
      r.flush(true);
    }),
  );
  // what it says, by the cursor
  off.push(
    viewport.addOverlay2d((ctx) => {
      if (!active() || !hover?.label || !(over || pressed)) return;
      textBox(
        ctx,
        hover.label,
        byCursor(ctx, hover.label, mouse),
        [6, 4],
        4,
        rgba(10, 12, 14, 190),
        rgba(230, 232, 236, 240),
      );
    }),
  );

  // the tool stopped: nothing drawn; its kit's meshes read, its way turned: asked again
  off.push(
    $effect.root(() => {
      $effect(() => {
        const b = engine.state.build as Record<string, unknown> | null;
        void b?.meshes;
        void b?.yaw;
        void b?.what;
        void b?.storey;
        if (!active()) {
          hover = null;
          pressed = false;
          keep(null);
        } else if (over) void ask();
        viewport.requestRedraw();
      });
    }),
  );

  return () => {
    for (const f of off) f();
    keep(null);
  };
}
