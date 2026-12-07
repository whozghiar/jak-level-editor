// The Nav-mesh tab's Create a nav mesh in the view (its palette: NavmeshPalette.svelte): "area",
// a surface: a rectangle dragged over the ground makes the nav meshes inside it (the engine's
// generate_navmesh, editor/export.rs); "path", points clicked one after another make a strip along
// them when it is done (double-click or Enter: navmesh_path); "erase", a click on a nav mesh deletes
// it. The rectangle and the path are drawn as they are made, what a click does is said by the
// cursor. Escape stops a drag or a path, then closes the tools. Viewport.svelte attaches it
// (`attachNavmeshTool`).

import { ui } from "../lib/actions.svelte";
import { engine } from "../lib/engine.svelte";
import { t } from "../lib/i18n";
import { call } from "./engine";
import { byCursor, rgba, textBox } from "./labels";
import { packRgba, type Vec2, type Vec3 } from "./math";
import { NodeKind } from "./types";
import { viewport } from "./viewport_api";

export type NavTool = "area" | "path" | "erase";
export const navTool = $state({ tool: "area" as NavTool });

/** On while the Nav-mesh tab's Create a nav mesh is: the view's clicks are its tools'. */
export const navCreating = () =>
  ui.navCreate &&
  engine.state.document.open &&
  engine.state.tool === "select" &&
  ui.leftTab === "navmesh";

// how far above and under the ground a rectangle reaches
const kHeight = 8;
// how wide a path is (the engine's navmesh_path)
const kPathWidth = 4;

export function attachNavmeshTool(): () => void {
  const canvas = viewport.canvas!;
  const off: (() => void)[] = [];
  const on = <K extends keyof WindowEventMap>(
    target: EventTarget,
    type: K,
    fn: (e: WindowEventMap[K]) => void,
    capture = false,
  ) => {
    target.addEventListener(type, fn as EventListener, capture);
    off.push(() =>
      target.removeEventListener(type, fn as EventListener, capture),
    );
  };

  let mouse: Vec2 = [0, 0];
  let over = false;
  // the rectangle: its corner pressed, the one under the cursor
  let start: Vec3 | null = null;
  let end: Vec3 | null = null;
  let pressed = false;
  // where the button went down on the ground (the engine answers after it may be released)
  let pressPick: Promise<Vec3 | null> | null = null;
  // the nav mesh under the cursor (erase)
  let hovered: { id: number; name: string } | null = null;
  // the path's points clicked so far, the ground under the cursor
  let path: Vec3[] = [];
  let under: Vec3 | null = null;

  const ground = (m: Vec2) =>
    viewport
      .pick(m[0], m[1], { actors: false, navmesh: false })
      .catch(() => null);

  // the nav mesh under a point of the view: its id, 0 for none
  async function navmeshAt(m: Vec2): Promise<number> {
    const hit = await viewport
      .pick(m[0], m[1], { render: false, actors: false, navmesh: true })
      .catch(() => null);
    return hit && viewport.store.nodes.get(hit.node)?.kind === NodeKind.NavMesh
      ? hit.node
      : 0;
  }
  async function hover(m: Vec2) {
    if (navTool.tool !== "erase") return void (hovered = null);
    const id = await navmeshAt(m);
    if (id === (hovered?.id ?? 0)) return;
    const n = id
      ? ((await call("node", { id }).catch(() => null)) as {
          name?: string;
        } | null)
      : null;
    hovered = id ? { id, name: n?.name ?? "" } : null;
    viewport.requestRedraw();
  }

  function make(region: { min: Vec3; max: Vec3 }) {
    void call("generate_navmesh", { region, keep_selected: false }).catch((e) =>
      console.warn("[navmesh]", e),
    );
  }
  // the path done: its strip, then a new path
  function finishPath() {
    const points = path;
    path = [];
    viewport.requestRedraw();
    if (points.length >= 2)
      void call("navmesh_path", { points, width: kPathWidth }).catch((e) =>
        console.warn("[navmesh]", e),
      );
  }

  on(
    document,
    "pointerdown",
    (e) => {
      if (
        !navCreating() ||
        e.target !== canvas ||
        e.button !== 0 ||
        e.altKey ||
        viewport.controls?.busy
      )
        return;
      e.preventDefault();
      e.stopImmediatePropagation();
      canvas.setPointerCapture(e.pointerId);
      mouse = viewport.mouse(e);
      pressed = true;
      start = end = null;
      if (navTool.tool === "erase") {
        void navmeshAt(mouse).then(async (id) => {
          if (!id) return;
          await call("select", { ids: [id], mode: "replace" });
          await call("delete_selection");
          hovered = null;
          void hover(mouse);
        });
        return;
      }
      pressPick = ground(mouse).then((hit) => {
        const p = hit?.point ?? null;
        if (pressed && p) {
          start = p;
          end ??= p;
        }
        viewport.requestRedraw();
        return p;
      });
    },
    true,
  );
  on(window, "pointermove", (e) => {
    if (!navCreating()) return;
    mouse = viewport.mouse(e);
    over = document.elementFromPoint(e.clientX, e.clientY) === canvas;
    if (pressed && navTool.tool === "area")
      void ground(mouse).then((hit) => {
        if (pressed && hit) end = hit.point;
        viewport.requestRedraw();
      });
    else if (navTool.tool === "path" && path.length && over)
      void ground(mouse).then((hit) => {
        under = hit?.point ?? null;
        viewport.requestRedraw();
      });
    else if (over) void hover(mouse);
    viewport.requestRedraw();
  });
  on(window, "pointerup", (e) => {
    if (e.button !== 0 || !pressed) return;
    pressed = false;
    const at = pressPick;
    pressPick = start = end = null;
    viewport.requestRedraw();
    if (!navCreating() || !at) return;
    // the corner let go, asked now (the drag's last answers may still be on their way)
    const to =
      navTool.tool === "area"
        ? ground(viewport.mouse(e)).then((h) => h?.point ?? null)
        : Promise.resolve(null);
    void Promise.all([at, to]).then(([a, b]) => a && release(a, b ?? a));
  });
  // the button let go: a rectangle dragged from `a` to `b`, else a point of the path
  function release(a: Vec3, b: Vec3) {
    const wide = Math.abs(a[0] - b[0]) > 1 && Math.abs(a[2] - b[2]) > 1;
    if (navTool.tool === "area" && wide)
      make({
        min: [
          Math.min(a[0], b[0]),
          Math.min(a[1], b[1]) - kHeight,
          Math.min(a[2], b[2]),
        ],
        max: [
          Math.max(a[0], b[0]),
          Math.max(a[1], b[1]) + kHeight,
          Math.max(a[2], b[2]),
        ],
      });
    else if (navTool.tool === "path") {
      path = [...path, a];
      under = a;
    }
    viewport.requestRedraw();
  }
  // a double-click ends the path
  on(
    document,
    "dblclick",
    (e) => {
      if (!navCreating() || e.target !== canvas || navTool.tool !== "path")
        return;
      e.preventDefault();
      e.stopImmediatePropagation();
      finishPath();
    },
    true,
  );
  on(
    window,
    "keydown",
    (e) => {
      if (!navCreating()) return;
      const drawing = navTool.tool === "path" && path.length > 0;
      if (e.key === "Enter" && drawing) finishPath();
      else if (e.key === "Backspace" && drawing) path = path.slice(0, -1);
      else if (e.key !== "Escape") return;
      else if (pressed) {
        pressed = false;
        pressPick = start = end = null;
      } else if (drawing) path = [];
      else ui.navCreate = false;
      e.preventDefault();
      e.stopImmediatePropagation();
      viewport.requestRedraw();
    },
    true,
  );

  // the path: a strip along its points and to the cursor
  off.push(
    viewport.addOverlay((rd) => {
      if (!navCreating() || navTool.tool !== "path" || !path.length) return;
      const pts = under ? [...path, under] : path;
      const edge = packRgba(0.2, 0.85, 1, 1);
      const fill = packRgba(0.2, 0.85, 1, 0.18);
      for (let i = 0; i + 1 < pts.length; i++) {
        const [a, b] = [pts[i], pts[i + 1]];
        const len = Math.hypot(b[0] - a[0], b[2] - a[2]);
        if (len < 0.1) continue;
        const sx = (-(b[2] - a[2]) / len) * (kPathWidth / 2);
        const sz = ((b[0] - a[0]) / len) * (kPathWidth / 2);
        const c: Vec3[] = [
          [a[0] + sx, a[1] + 0.1, a[2] + sz],
          [b[0] + sx, b[1] + 0.1, b[2] + sz],
          [b[0] - sx, b[1] + 0.1, b[2] - sz],
          [a[0] - sx, a[1] + 0.1, a[2] - sz],
        ];
        rd.line(c[0], c[1], edge);
        rd.line(c[2], c[3], edge);
        rd.tri(c[0], c[1], c[2], fill);
        rd.tri(c[0], c[2], c[3], fill);
      }
      rd.flush(false);
    }),
  );
  // the rectangle on the ground
  off.push(
    viewport.addOverlay((rd) => {
      if (!navCreating() || navTool.tool !== "area" || !start || !end) return;
      const y = Math.max(start[1], end[1]) + 0.1;
      const c: Vec3[] = [
        [start[0], y, start[2]],
        [end[0], y, start[2]],
        [end[0], y, end[2]],
        [start[0], y, end[2]],
      ];
      const color = packRgba(0.2, 0.85, 1, 1);
      for (let i = 0; i < 4; i++) rd.line(c[i], c[(i + 1) % 4], color);
      const fill = packRgba(0.2, 0.85, 1, 0.18);
      rd.tri(c[0], c[1], c[2], fill);
      rd.tri(c[0], c[2], c[3], fill);
      rd.flush(false);
    }),
  );
  // what a click does, by the cursor
  off.push(
    viewport.addOverlay2d((ctx) => {
      if (!navCreating() || !over) return;
      const text =
        navTool.tool === "erase"
          ? hovered
            ? t("navtool.erase.target", hovered.name)
            : t("navtool.erase.nothing")
          : navTool.tool === "path" && path.length
            ? t("navtool.path.next", path.length)
            : t(`navtool.${navTool.tool}.hint`);
      textBox(
        ctx,
        text,
        byCursor(ctx, text, mouse),
        [6, 4],
        4,
        rgba(10, 12, 14, 190),
        rgba(236, 240, 240, 245),
      );
    }),
  );
  off.push(
    $effect.root(() => {
      $effect(() => {
        const creating = navCreating();
        canvas.style.cursor = creating ? "crosshair" : "";
        if (!creating || navTool.tool !== "path") path = [];
        if (!creating) {
          pressed = false;
          start = end = hovered = under = null;
          viewport.requestRedraw();
        }
      });
    }),
  );

  return () => {
    for (const f of off) f();
    canvas.style.cursor = "";
  };
}
