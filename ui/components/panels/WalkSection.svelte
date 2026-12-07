<script lang="ts">
  // The Nav-mesh tab's body: Create a nav mesh (its tools over the view, navmesh_tool and
  // NavmeshPalette: a rectangle over the ground, a floor clicked, the eraser; the creature's size);
  // the level's own, read from the game installed with the level, and yours listed apart, a click
  // going to one (the inspector makes it again or it is deleted); cleared; the Nav meshes window
  // for every setting; and how a moving object is given its route.
  import { onMount } from "svelte";
  import IconNavmesh from "~icons/mdi/vector-polyline";
  import { ui } from "../../lib/actions.svelte";
  import { engine } from "../../lib/engine.svelte";
  import { t } from "../../lib/i18n";
  import { call, onEngine } from "../../lib/rpc";
  import { viewport } from "../../render/viewport_api";
  import { windows } from "../../lib/windows.svelte";
  import { button, muted } from "../common/classes";
  import Tip from "../common/Tip.svelte";

  type Mesh = {
    id: number;
    name: string;
    polys: number;
    area: number;
    game: boolean;
    problem: string | null;
  };
  type NavState = {
    busy: boolean;
    nodes: number[];
    meshes: Mesh[];
    area: number;
  };

  let st = $state<NavState>();
  const refresh = async () =>
    (st = (await call<NavState>("navmesh_state", {}, true)) ?? st);
  onMount(() => {
    void refresh();
    const offs = [
      onEngine("jle:changed", refresh),
      onEngine("jle:progress", (j) => j?.id === "navmesh" && refresh()),
    ];
    return () => offs.forEach((off) => off());
  });
  const busy = $derived(!!st?.busy || !!engine.jobs["navmesh"]);

  async function find(m: Mesh) {
    await call("select", { ids: [m.id], mode: "replace" });
    viewport.focus([m.id], 10);
  }
  const game = $derived(st?.meshes.filter((m) => m.game) ?? []);
  const yours = $derived(st?.meshes.filter((m) => !m.game) ?? []);
  async function clear() {
    if (!yours.length) return;
    await call("select", { ids: yours.map((m) => m.id), mode: "replace" });
    await call("delete_selection");
  }
</script>

<p class={muted}>
  {st?.nodes.length
    ? t("walk.made", st.nodes.length, Math.round(st.area))
    : t("walk.none")}
</p>
<div class="mt-1.5 flex flex-col gap-1.5">
  <div class="flex items-center gap-1">
    <button
      class="flex flex-1 items-center justify-center gap-1.5 rounded border px-2 py-1.5 text-sm {ui.navCreate
        ? 'border-orange-500 bg-orange-500/15 text-orange-200'
        : 'border-[#2a2a2a] bg-[#0b0b0b] hover:border-[#3a3a3a] hover:bg-[#1a1a1a]'}"
      aria-pressed={ui.navCreate}
      onclick={() => {
        ui.navCreate = !ui.navCreate;
        ui.navPalette = true;
      }}
    >
      <IconNavmesh class="text-sky-300" />
      {t(ui.navCreate ? "walk.create.on" : "walk.create")}
    </button>
    <Tip text={t("walk.create.tip")} />
  </div>
  {#if busy}<p class="text-orange-300">{t("walk.making")}</p>{/if}
  <div class="flex flex-wrap gap-1.5">
    {#if yours.length}
      <button class={button} disabled={busy} onclick={clear}
        >{t("walk.clear")}</button
      >
    {/if}
    <button class={button} onclick={() => windows.open("navmesh")}
      >{t("walk.settings")}</button
    >
  </div>
</div>
{#snippet list(title: string, tip: string, meshes: Mesh[])}
  {#if meshes.length}
    <p class="mt-2 text-xs text-neutral-400">{title} ({meshes.length})</p>
    <Tip text={tip} />
    <div class="flex max-h-40 flex-col overflow-y-auto">
      {#each meshes as m (m.id)}
        <button
          class="flex items-center gap-1.5 rounded px-1 py-0.5 text-left hover:bg-neutral-700"
          onclick={() => find(m)}
        >
          <span class="truncate">{m.name}</span>
          <span class="ml-auto shrink-0 text-xs text-neutral-500"
            >{t("walk.polys", m.polys)}</span
          >
          {#if m.problem}
            <span class="shrink-0 text-amber-400" title={m.problem}>!</span>
          {/if}
        </button>
      {/each}
    </div>
  {/if}
{/snippet}
{@render list(t("walk.list.game"), t("walk.list.game.tip"), game)}
{@render list(t("walk.list.yours"), t("walk.list.yours.tip"), yours)}
<p class="mt-2 font-semibold text-neutral-300">{t("route.title")}</p>
<Tip guide="route" />
<p class={muted}>{t("route.how")}</p>
