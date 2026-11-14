// Stretch handles in the view (editor/stretch.rs), as a life simulation or a strategy game's editor
// has them, in the Scale mode (R) for every element: a structure (a wall, a floor, a house, stairs, a
// rampart of a kit) shows orange arrows on its ends, its sides and its top (made again with more or
// fewer of its pieces), a zone or a box its sides (resized), anything else its width, depth and
// height (scaled along that side). The scale gizmo is not drawn then. One dragged shows the structure at its new size, its
// box and the size by the cursor (whole steps); let go, the engine builds it again with more or
// fewer of its pieces, the other side where it was. Escape drops the drag.
// Viewport.svelte attaches it (`attachStretchTool`).

import { engine } from "../lib/engine.svelte";
import { t } from "../lib/i18n";
import { call } from "./engine";
import { byCursor, rgba, textBox } from "./labels";
import {
  add,
  dot,
  inverse,
  matMul,
  mul,
  point,
  scale,
  sub,
  translate,
  type Mat4,
  type Vec2,
  type Vec3,
} from "./math";
import { viewport } from "./viewport_api";

type Handle = {
  what: string;
  at: Vec3;
  dir: Vec3;
  size: number;
  step: number;
  min: number;
  max: number;
  axis: number; // -1: an end of a rampart drawn
  side: number;
};
type Info = {
  group: number;
  roots: number[];
  frame: number[];
  lo: Vec3;
  hi: Vec3;
  handles: Handle[];
};

const kRadius = 11;
const kPick = 15;

// the size a handle pulled `by` meters gets: whole steps, within its bounds
const pulled = (h: Handle, by: number) => {
  const v = Math.round((h.size + by) / h.step) * h.step;
  return Math.min(Math.max(v, h.min), h.max);
};

// what it says: "Length 18.0 m", "3 floors"
const words = (h: Handle, size: number) =>
  h.what === "floors"
    ? t("stretch.floors", Math.round(size / h.step))
    : t(`stretch.${h.what}`, size);

export function attachStretchTool(): () => void {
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

  let info: Info | null = null;
  let mouse: Vec2 = [0, 0];
  let hot = -1;
  // the drag: its handle, where along it the mouse took it, the size it gets
  let drag: { index: number; t0: number; size: number } | null = null;
  let stopAnimating: (() => void) | null = null;

  const scaling = () =>
    engine.state.tool === "select" && engine.state.gizmo.mode === "scale";
  const shown = () =>
    !!info &&
    scaling() &&
    !viewport.controls?.busy &&
    !viewport.gizmo?.gizmo.active();

  // where along the handle's line the mouse points (meters from its spot): the nearest point of
  // the line to the mouse's ray
  function along(h: Handle, m: Vec2): number {
    const { origin, dir } = viewport.rayFromMouse(m[0], m[1]);
    const w = sub(h.at, origin);
    const b = dot(h.dir, dir),
      dd = dot(dir, dir),
      uu = dot(h.dir, h.dir);
    const den = uu * dd - b * b;
    if (Math.abs(den) > 1e-4)
      return (b * dot(dir, w) - dd * dot(h.dir, w)) / den;
    // the line seen end-on: by the pixels along it
    const p = viewport.project(h.at),
      q = viewport.project(add(h.at, h.dir));
    if (!p || !q) return 0;
    const s: Vec2 = [q[0] - p[0], q[1] - p[1]];
    const ppm = Math.hypot(s[0], s[1]) || 1;
    return ((m[0] - p[0]) * s[0] + (m[1] - p[1]) * s[1]) / (ppm * ppm);
  }

  // the handle under the mouse (-1: none)
  function under(m: Vec2): number {
    if (!shown()) return -1;
    let best = -1,
      bd = kPick;
    info!.handles.forEach((h, i) => {
      const p = viewport.project(h.at);
      if (!p) return;
      const d = Math.hypot(p[0] - m[0], p[1] - m[1]);
      if (d < bd) [best, bd] = [i, d];
    });
    return best;
  }

  // its box at a handle's new size, in its frame: [lo, hi]
  function grownBox(h: Handle, size: number): [Vec3, Vec3] {
    const lo: Vec3 = [...info!.lo],
      hi: Vec3 = [...info!.hi];
    if (h.axis >= 0) {
      if (h.side > 0) hi[h.axis] += size - h.size;
      else lo[h.axis] -= size - h.size;
    }
    return [lo, hi];
  }

  // the structure at its new size: stretched along the handle's axis from its other side (the
  // engine builds it with more of its pieces when let go)
  function stretchPreview(h: Handle, size: number) {
    if (h.axis < 0) return;
    const f = new Float32Array(info!.frame) as Mat4;
    const a = h.axis;
    const [lo, hi] = grownBox(h, size);
    const was = info!.hi[a] - info!.lo[a];
    const s: Vec3 = [1, 1, 1];
    s[a] = was > 1e-3 ? (hi[a] - lo[a]) / was : 1;
    const fixed: Vec3 = [0, 0, 0];
    fixed[a] = h.side > 0 ? lo[a] : hi[a];
    const m = matMul(
      f,
      matMul(
        translate(fixed),
        matMul(scale(s), matMul(translate(mul(fixed, -1)), inverse(f))),
      ),
    );
    const worlds = new Map<number, Mat4>();
    for (const id of info!.roots) {
      const n = viewport.store.nodes.get(id);
      // from where it is (not where the last preview drew it)
      if (n) worlds.set(id, matMul(m, n.world));
    }
    viewport.store.setPreview(worlds);
  }

  // the corners of its box at a handle's new size, in the world
  function corners(h: Handle, size: number): Vec3[] {
    const f = new Float32Array(info!.frame) as Mat4;
    const [lo, hi] = grownBox(h, size);
    const out: Vec3[] = [];
    for (const x of [lo[0], hi[0]])
      for (const y of [lo[1], hi[1]])
        for (const z of [lo[2], hi[2]]) out.push(point(f, [x, y, z]));
    return out;
  }

  async function ask() {
    const s = engine.state;
    const id = s.document.open && scaling() ? s.selection.primary : 0;
    const r = id
      ? ((await call("stretch_handles", { id }).catch(() => null)) as
          (Info & { reading?: boolean }) | null)
      : null;
    if (r?.reading) {
      setTimeout(() => void ask(), 600);
      return;
    }
    if (drag) return; // asked again once let go
    info = r?.handles?.length ? r : null;
    hot = under(mouse);
    viewport.stretching = hot >= 0;
    viewport.requestRedraw();
  }

  off.push(
    $effect.root(() => {
      $effect(() => {
        const s = engine.state;
        void s.selection.hash;
        void s.selection.primary;
        void s.history.revision;
        void s.tool;
        void s.gizmo.mode;
        void ask();
      });
    }),
  );

  // before the gizmo and the select tool (the document's capture phase: after the window's)
  on(
    document,
    "pointerdown",
    (e) => {
      if (e.target !== canvas || e.button !== 0 || e.altKey) return;
      mouse = viewport.mouse(e);
      const i = under(mouse);
      if (i < 0) return;
      e.preventDefault();
      e.stopImmediatePropagation();
      canvas.setPointerCapture(e.pointerId);
      const h = info!.handles[i];
      drag = { index: i, t0: along(h, mouse), size: h.size };
      viewport.stretching = true;
      stopAnimating = viewport.animate();
    },
    true,
  );
  on(window, "pointermove", (e) => {
    mouse = viewport.mouse(e);
    if (drag && info) {
      const h = info.handles[drag.index];
      const size = pulled(h, along(h, mouse) - drag.t0);
      if (size !== drag.size) {
        drag.size = size;
        stretchPreview(h, size);
      }
      viewport.requestRedraw();
      return;
    }
    const i = e.target === canvas ? under(mouse) : -1;
    if (i !== hot) {
      hot = i;
      // a handle pointed at: what is under it is not (its name would cover the handle's size)
      viewport.stretching = i >= 0;
      canvas.style.cursor = i >= 0 ? "grab" : "";
      viewport.requestRedraw();
    }
  });
  const finish = async (apply: boolean) => {
    const d = drag,
      i = info;
    drag = null;
    stopAnimating?.();
    stopAnimating = null;
    viewport.stretching = hot >= 0;
    if (d && i && apply && d.size !== i.handles[d.index].size) {
      try {
        await call("stretch", {
          id: engine.state.selection.primary,
          handle: d.index,
          size: d.size,
        });
        await viewport.store.refresh();
      } catch (err) {
        console.warn("[stretch]", err);
      }
    }
    viewport.store.setPreview(null);
    void ask();
  };
  on(window, "pointerup", (e) => {
    if (e.button !== 0 || !drag) return;
    void finish(true);
  });
  on(
    window,
    "keydown",
    (e) => {
      if (e.key !== "Escape" || !drag) return;
      e.preventDefault();
      e.stopImmediatePropagation();
      void finish(false);
    },
    true,
  );

  // the handles: orange discs with an arrow along the way they pull; the box at its new size and
  // the size by the cursor while one is dragged
  off.push(
    viewport.addOverlay2d((ctx) => {
      if (!info || (!shown() && !drag)) return;
      const d = drag;
      if (d) {
        const h = info.handles[d.index];
        const c = corners(h, d.size).map((w) => viewport.project(w));
        ctx.save();
        ctx.strokeStyle = rgba(255, 170, 60, 230);
        ctx.lineWidth = 1.5;
        ctx.setLineDash([6, 4]);
        for (const [a, b] of [
          [0, 1],
          [2, 3],
          [4, 5],
          [6, 7],
          [0, 2],
          [1, 3],
          [4, 6],
          [5, 7],
          [0, 4],
          [1, 5],
          [2, 6],
          [3, 7],
        ]) {
          const p = c[a],
            q = c[b];
          if (!p || !q) continue;
          ctx.beginPath();
          ctx.moveTo(p[0], p[1]);
          ctx.lineTo(q[0], q[1]);
          ctx.stroke();
        }
        // a rampart's end: its wall from where it ended to where it goes
        if (h.axis < 0) {
          const p = viewport.project(h.at),
            q = viewport.project(add(h.at, mul(h.dir, d.size - h.size)));
          if (p && q) {
            ctx.setLineDash([]);
            ctx.lineWidth = 4;
            ctx.beginPath();
            ctx.moveTo(p[0], p[1]);
            ctx.lineTo(q[0], q[1]);
            ctx.stroke();
          }
        }
        ctx.restore();
      }
      info.handles.forEach((h, i) => {
        const at =
          d && d.index === i ? add(h.at, mul(h.dir, d.size - h.size)) : h.at;
        const p = viewport.project(at),
          q = viewport.project(add(at, h.dir));
        if (!p) return;
        let u: Vec2 = q ? [q[0] - p[0], q[1] - p[1]] : [1, 0];
        const l = Math.hypot(u[0], u[1]) || 1;
        u = [u[0] / l, u[1] / l];
        const lit = i === hot || d?.index === i;
        const r = lit ? kRadius + 2 : kRadius;
        ctx.beginPath();
        ctx.arc(p[0], p[1], r, 0, Math.PI * 2);
        ctx.fillStyle = lit ? rgba(255, 214, 90) : rgba(249, 115, 22);
        ctx.fill();
        ctx.lineWidth = 2;
        ctx.strokeStyle = rgba(20, 20, 20, 220);
        ctx.stroke();
        // a double arrow along its way
        const a = r - 4;
        const tip = (s: number): Vec2 => [
          p[0] + u[0] * a * s,
          p[1] + u[1] * a * s,
        ];
        ctx.strokeStyle = rgba(255, 255, 255);
        ctx.fillStyle = rgba(255, 255, 255);
        ctx.lineWidth = 2;
        ctx.beginPath();
        ctx.moveTo(...tip(-1));
        ctx.lineTo(...tip(1));
        ctx.stroke();
        for (const s of [1, -1]) {
          const [x, y] = tip(s);
          const [nx, ny] = [-u[1], u[0]];
          ctx.beginPath();
          ctx.moveTo(x + u[0] * s * 2, y + u[1] * s * 2);
          ctx.lineTo(x - u[0] * s * 4 + nx * 4, y - u[1] * s * 4 + ny * 4);
          ctx.lineTo(x - u[0] * s * 4 - nx * 4, y - u[1] * s * 4 - ny * 4);
          ctx.fill();
        }
      });
      // the size by the cursor: dragged, or the handle pointed at
      const i = d ? d.index : hot;
      if (i >= 0) {
        const h = info.handles[i];
        const text = d
          ? words(h, d.size)
          : `${words(h, h.size)}\n${t("stretch.hint")}`;
        textBox(
          ctx,
          text,
          byCursor(ctx, text, mouse),
          [6, 4],
          4,
          rgba(10, 12, 14, 200),
          rgba(236, 238, 242, 245),
        );
      }
    }),
  );

  return () => {
    for (const f of off) f();
    canvas.style.cursor = "";
  };
}
