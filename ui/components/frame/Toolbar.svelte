<script lang="ts">
  // The toolbar (ui_toolbar in panels.cpp): the gizmo's modes, the eraser, Snap and its steps, the
  // try in the game, undo / redo. The rest is in the menus (Edit: Local, the collision tool, the topology), the
  // inspector (duplicate, delete, a prefab) and the keys.
  import { onMount, type Component } from "svelte";
  import IconChevronDown from "~icons/mdi/chevron-down";
  import IconEraser from "~icons/mdi/eraser";
  import IconPlay from "~icons/mdi/play";
  import IconMove from "~icons/mdi/cursor-move";
  import IconMagnet from "~icons/mdi/magnet";
  import IconRedo from "~icons/mdi/redo";
  import IconScale from "~icons/mdi/resize";
  import IconRotate from "~icons/mdi/rotate-3d-variant";
  import IconUndo from "~icons/mdi/undo";
  import { engine, type GizmoMode } from "../../lib/engine.svelte";
  import {
    gameTest,
    gameTestTip,
    refreshGameTest,
    testInGame,
    watchGameTest,
  } from "../../lib/game_test.svelte";
  import { t } from "../../lib/i18n";
  import { call } from "../../lib/rpc";
  import Tip from "../common/Tip.svelte";

  const s = $derived(engine.state);
  const gt = $derived(gameTest.state);

  onMount(watchGameTest);
  // a document opened or closed: a try can start or not
  $effect(() => {
    void s.document.open;
    refreshGameTest();
  });
  const snap = $derived(s.gizmo.snap);

  function gizmo(mode: GizmoMode) {
    call("stop_placement");
    call("set_gizmo", { mode });
  }

  let stepsOpen = $state(false);
  let steps: HTMLElement;
  const setSnap = (k: string, value: number) =>
    call("set_gizmo", { snap: { [k]: value } });

  const btn =
    "flex h-8 items-center gap-1.5 rounded border px-2 text-sm whitespace-nowrap disabled:cursor-not-allowed disabled:opacity-40";
  const idle =
    "border-[#2a2a2a] bg-[#0b0b0b] text-neutral-200 enabled:hover:border-[#3a3a3a] enabled:hover:bg-[#1a1a1a]";
  const active = "border-orange-500 bg-orange-500/15 text-orange-300";
  const field =
    "w-20 rounded border border-[#2a2a2a] bg-[#0b0b0b] px-2 py-0.5 text-right text-sm text-neutral-200 focus:border-orange-500 focus:outline-none";
</script>

<svelte:window
  onpointerdown={(e) =>
    stepsOpen && !steps.contains(e.target as Node) && (stepsOpen = false)}
/>

{#snippet button(
  Icon: Component,
  label: string,
  run: () => void,
  opts: {
    on?: boolean;
    enabled?: boolean;
    guide?: string;
    tip?: string;
    short?: boolean;
  },
)}
  <span class="inline-flex">
    <button
      class="{btn} {opts.on ? active : idle}"
      disabled={opts.enabled === false}
      aria-label={label}
      onclick={run}
    >
      <Icon class="text-base" /><span
        class={opts.short ? "max-2xl:hidden" : "max-xl:hidden"}>{label}</span
      >
    </button>
  </span>
  <Tip guide={opts.guide} text={opts.tip} />
{/snippet}

{#snippet toggle(
  Icon: Component,
  label: string,
  on: boolean,
  run: () => void,
  guide: string,
)}
  <span class="inline-flex">
    <button
      class="{btn} {on ? active : idle}"
      aria-pressed={on}
      aria-label={label}
      onclick={run}
    >
      <Icon class="text-base" /><span class="max-xl:hidden">{label}</span>
    </button>
  </span>
  <Tip {guide} />
{/snippet}

<div
  class="relative z-[35] flex h-11 shrink-0 items-center gap-1.5 border-b border-white/5 bg-[#101010] px-2"
>
  {@render button(IconMove, t("toolbar.move"), () => gizmo("translate"), {
    on: s.tool !== "erase" && s.gizmo.mode === "translate",
    guide: "move",
  })}
  {@render button(IconRotate, t("toolbar.rotate"), () => gizmo("rotate"), {
    on: s.tool !== "erase" && s.gizmo.mode === "rotate",
    guide: "rotate",
  })}
  {@render button(IconScale, t("toolbar.scale"), () => gizmo("scale"), {
    on: s.tool !== "erase" && s.gizmo.mode === "scale",
    guide: "scale",
  })}
  {@render button(
    IconEraser,
    t("toolbar.eraser"),
    () => call(s.tool === "erase" ? "stop_eraser" : "start_eraser"),
    { on: s.tool === "erase", enabled: s.document.open, guide: "eraser" },
  )}

  <div class="mx-1 h-6 border-l border-neutral-800"></div>
  <div bind:this={steps} class="relative flex">
    {@render toggle(
      IconMagnet,
      t("toolbar.snap"),
      snap.enabled,
      () => call("set_gizmo", { snap: { enabled: !snap.enabled } }),
      "snap",
    )}
    <span class="inline-flex">
      <button
        class="{btn} {idle} ml-0.5 px-1"
        aria-label={t("toolbar.snap.steps")}
        onclick={() => (stepsOpen = !stepsOpen)}
      >
        <IconChevronDown />
      </button>
    </span>
    <Tip text={t("toolbar.snap.steps.tip")} />
    {#if stepsOpen}
      <!-- the steps of the snap: the grid of modular building (walls of 4 m on a 0.5 m grid...) -->
      <div
        class="absolute top-full left-0 mt-1 w-max rounded-md border border-white/10 bg-[#101010] p-3 text-sm shadow-xl shadow-black/60"
      >
        <p class="mb-2 text-xs text-neutral-500">{t("toolbar.snap.steps")}</p>
        {#each [{ k: "translate", key: "toolbar.snap.move", min: 0.05, max: 64, step: 0.05, unit: "m", presets: [0.1, 0.25, 0.5, 1, 2, 4] }, { k: "rotate_deg", key: "toolbar.snap.turn", min: 1, max: 180, step: 1, unit: "deg", presets: [5, 15, 45, 90] }, { k: "scale", key: "toolbar.snap.scale", min: 0.01, max: 10, step: 0.01, unit: "", presets: [] }] as f}
          <div class="mb-1.5 flex items-center gap-1.5">
            <input
              type="number"
              class={field}
              min={f.min}
              max={f.max}
              step={f.step}
              value={Math.round((snap as any)[f.k] * 100) / 100}
              onchange={(e) => {
                const n = +e.currentTarget.value;
                if (n >= f.min && n <= f.max) setSnap(f.k, n);
              }}
            />
            <span class="w-24 text-neutral-300">{f.unit} {t(f.key)}</span>
            {#each f.presets as p}
              <button
                class="rounded bg-white/5 px-1.5 text-xs hover:bg-orange-500/30"
                onclick={() => setSnap(f.k, p)}>{p}</button
              >
            {/each}
          </div>
        {/each}
        <p class="mt-2 max-w-72 text-xs text-neutral-500">
          {t("toolbar.snap.keys")}
        </p>
      </div>
    {/if}
  </div>

  <div class="mx-1 h-6 border-l border-neutral-800"></div>
  {@render button(IconPlay, t("toolbar.test"), testInGame, {
    enabled: !!gt?.available && !gt.busy,
    on: !!gt?.busy,
    tip: gameTestTip(),
    short: true,
  })}
  <div class="mx-1 h-6 border-l border-neutral-800"></div>
  {@render button(IconUndo, t("toolbar.undo"), () => call("undo"), {
    enabled: s.history.can_undo,
    tip: s.history.undo_label || t("toolbar.undo"),
    short: true,
  })}
  {@render button(IconRedo, t("toolbar.redo"), () => call("redo"), {
    enabled: s.history.can_redo,
    tip: s.history.redo_label || t("toolbar.redo"),
    short: true,
  })}
</div>
