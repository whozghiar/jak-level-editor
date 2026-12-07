<script lang="ts">
  // The palette of Create a nav mesh (the Nav-mesh tab's), at the left of the view: its tools
  // (render/navmesh_tool: a surface dragged over the ground, a path clicked point by point, the
  // eraser) and what the one chosen does; folded to a button, the tools stay on.
  import IconArea from "~icons/mdi/selection-drag";
  import IconClose from "~icons/mdi/close";
  import IconEraser from "~icons/mdi/eraser";
  import IconFold from "~icons/mdi/chevron-left";
  import IconPath from "~icons/mdi/map-marker-path";
  import IconNavmesh from "~icons/mdi/vector-polyline";
  import { ui } from "../../lib/actions.svelte";
  import { engine } from "../../lib/engine.svelte";
  import { t } from "../../lib/i18n";
  import { navTool, type NavTool } from "../../render/navmesh_tool.svelte";

  const busy = $derived(!!engine.jobs["navmesh"]);
  const tools: [NavTool, typeof IconArea][] = [
    ["area", IconArea],
    ["path", IconPath],
    ["erase", IconEraser],
  ];

  const idle = "border-[#2a2a2a] bg-[#0b0b0b] hover:border-[#3a3a3a]";
  const on = "border-orange-500 bg-orange-500/15 text-orange-200";
</script>

{#if ui.navPalette}
  <div
    class="flex w-56 flex-col gap-1.5 rounded border border-[#2a2a2a] bg-[#0b0b0b]/90 p-2 text-xs text-neutral-200"
    role="toolbar"
    aria-label={t("navtool.title")}
  >
    <div class="flex items-center gap-1.5">
      <IconNavmesh class="text-sky-300" />
      <span class="font-semibold">{t("navtool.title")}</span>
      <button
        class="ml-auto rounded p-0.5 text-neutral-400 hover:bg-white/10"
        aria-label={t("navtool.fold")}
        title={t("navtool.fold")}
        onclick={() => (ui.navPalette = false)}><IconFold /></button
      >
      <button
        class="rounded p-0.5 text-neutral-400 hover:bg-white/10"
        aria-label={t("navtool.close")}
        title={t("navtool.close")}
        onclick={() => (ui.navCreate = false)}><IconClose /></button
      >
    </div>
    <div class="grid grid-cols-3 gap-1">
      {#each tools as [id, Icon] (id)}
        <button
          class="flex flex-col items-center gap-0.5 rounded border px-1 py-1 {navTool.tool ===
          id
            ? on
            : idle}"
          aria-pressed={navTool.tool === id}
          onclick={() => (navTool.tool = id)}
        >
          <Icon class="text-base" />
          {t(`navtool.${id}`)}
        </button>
      {/each}
    </div>
    <p class="text-neutral-400">{t(`navtool.${navTool.tool}.about`)}</p>
    {#if busy}<p class="text-orange-300">{t("walk.making")}</p>{/if}
  </div>
{:else}
  <button
    class="flex items-center gap-1.5 self-start rounded border border-[#2a2a2a] bg-[#0b0b0b]/90 px-2 py-1 text-xs text-neutral-200 hover:border-orange-500"
    title={t("navtool.unfold")}
    onclick={() => (ui.navPalette = true)}
  >
    <IconNavmesh class="text-sky-300" />
    {t("navtool.title")}
    {#if busy}<span class="text-orange-300">…</span>{/if}
  </button>
{/if}
