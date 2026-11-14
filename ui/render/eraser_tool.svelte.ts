// The eraser in the view (editor/eraser.rs), as a life simulation's sledgehammer: what the cursor
// points at is outlined red with its name by the cursor (a prefab, a structure or a group whole, a
// detail of the ground alone, never the ground); a click takes it away, the button held over
// several takes them all away when let go (one undo step). Escape drops what is marked, then stops
// the eraser. Viewport.svelte attaches it (`attachEraserTool`).

import { engine } from "../lib/engine.svelte";
import { t } from "../lib/i18n";
import { call } from "./engine";
import { byCursor, rgba, textBox } from "./labels";
import type { Vec2 } from "./math";
import { NodeKind } from "./types";
import { viewport } from "./viewport_api";

type Target = { roots: number[]; name: string };

export function attachEraserTool(): () => void {
  const canvas = viewport.canvas!;
  const store = viewport.store;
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
  const active = () => engine.state.tool === "erase";

  let mouse: Vec2 = [0, 0];
  let over = false;
  let pressed = false;
  let hover: Target | null = null;
  // marked while the button is held
  const marked = new Set<number>();

  // the pieces drawn of what goes: outlined red
  function outline() {
    const ids: number[] = [];
    const roots = new Set([...marked, ...(hover?.roots ?? [])]);
    for (const id of roots)
      for (const i of store.subtree(id)) {
        if (ids.length >= 6000) break;
        if (store.nodes.get(i)?.kind === NodeKind.Render) ids.push(i);
      }
    viewport.outlineErase = ids;
    viewport.requestRedraw();
  }

  // the engine's answer for the cursor (one question at a time)
  let asking = false;
  let again = false;
  async function ask() {
    if (asking) return void (again = true);
    asking = true;
    do {
      again = false;
      const { origin, dir } = viewport.rayFromMouse(mouse[0], mouse[1]);
      const r = (await call("erase_target", { origin, dir }).catch(
        () => null,
      )) as Target | null;
      hover = active() && over && r?.roots.length ? r : null;
      if (pressed && hover) for (const id of hover.roots) marked.add(id);
    } while (again);
    asking = false;
    outline();
  }

  function clear() {
    pressed = false;
    hover = null;
    marked.clear();
    outline();
  }

  on(window, "pointermove", (e) => {
    if (!active()) return;
    mouse = viewport.mouse(e);
    over = document.elementFromPoint(e.clientX, e.clientY) === canvas;
    if (viewport.controls?.busy) return;
    if (over || pressed) void ask();
    else if (hover) {
      hover = null;
      outline();
    }
  });

  // pressed in the view (the document's capture phase: before the gizmo and the select tool)
  on(
    document,
    "pointerdown",
    (e) => {
      if (!active() || e.target !== canvas || e.button !== 0 || e.altKey)
        return;
      e.preventDefault();
      e.stopImmediatePropagation();
      canvas.setPointerCapture(e.pointerId);
      mouse = viewport.mouse(e);
      over = true;
      pressed = true;
      for (const id of hover?.roots ?? []) marked.add(id);
      void ask();
    },
    true,
  );
  on(window, "pointerup", (e) => {
    if (e.button !== 0 || !pressed) return;
    pressed = false;
    const ids = [...marked];
    marked.clear();
    if (active() && ids.length)
      call("erase", { ids })
        .catch((err) => console.warn("[eraser]", err))
        .finally(() => void ask());
    else outline();
  });
  // Escape while held: nothing erased (the engine's Escape then stops the tool)
  on(
    window,
    "keydown",
    (e) => {
      if (e.key !== "Escape" || !pressed) return;
      e.preventDefault();
      e.stopImmediatePropagation();
      clear();
    },
    true,
  );

  // what goes, by the cursor
  off.push(
    viewport.addOverlay2d((ctx) => {
      if (!active() || !over) return;
      const n = marked.size
        ? new Set([...marked, ...(hover?.roots ?? [])]).size
        : 0;
      const text = n
        ? t("eraser.marked", n)
        : hover
          ? t("eraser.target", hover.name || "?", hover.roots.length)
          : t("eraser.nothing");
      textBox(
        ctx,
        text,
        byCursor(ctx, text, mouse),
        [6, 4],
        4,
        hover || n ? rgba(70, 12, 10, 215) : rgba(10, 12, 14, 190),
        rgba(240, 236, 236, 245),
      );
    }),
  );

  // the tool stopped: nothing outlined; a cursor of its own while it is on
  off.push(
    $effect.root(() => {
      $effect(() => {
        const on = active();
        canvas.style.cursor = on ? "crosshair" : "";
        if (!on) clear();
      });
    }),
  );

  return () => {
    for (const f of off) f();
    viewport.outlineErase = [];
    canvas.style.cursor = "";
  };
}
