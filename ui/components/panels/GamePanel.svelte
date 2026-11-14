<script lang="ts">
  // The Gameplay tab (only the gameplay elements are selected while it is open): the level of the
  // project it works on (LevelPicker: what is created goes into it, and the level of the game it
  // replaces), Jak (where he starts, the checkpoints, the falls to death), the creatures, the water
  // he swims in, and the list of the level's gameplay elements to find and change them. The zones
  // and where creatures walk (the nav meshes) have their own tabs (ZonesPanel, NavmeshPanel).
  import { onMount, type Component } from "svelte";
  import IconCheckpoint from "~icons/mdi/flag-checkered";
  import IconCreature from "~icons/mdi/account-multiple";
  import IconDeath from "~icons/mdi/skull";
  import IconStart from "~icons/mdi/map-marker-radius";
  import IconWater from "~icons/mdi/waves";
  import { toggleView } from "../../lib/actions.svelte";
  import { engine } from "../../lib/engine.svelte";
  import { t } from "../../lib/i18n";
  import { call, onEngine } from "../../lib/rpc";
  import {
    regions,
    showLoadsAndContinues,
  } from "../../render/regions_overlay.svelte";
  import { viewport } from "../../render/viewport_api";
  import { check, heading, muted } from "../common/classes";
  import Dropdown from "../common/Dropdown.svelte";
  import { panelDrag } from "../common/panelDrag";
  import Tip from "../common/Tip.svelte";
  import LevelPicker from "./LevelPicker.svelte";

  const s = $derived(engine.state);
  // each marker: its icon, its color in the view (the flags', the zones'), the name the placement
  // shows
  type Marker = [string, Component, string, string];
  const jak: Marker[] = [
    ["start", IconStart, "text-blue-400", "jak-start"],
    ["checkpoint", IconCheckpoint, "text-green-400", "checkpoint"],
    ["death_zone", IconDeath, "text-red-400", "death-zone"],
  ];
  const water: Marker = ["water", IconWater, "text-sky-400", "water-zone"];
  const dot: Record<string, string> = {
    start: "bg-blue-500",
    checkpoint: "bg-green-500",
    death_zone: "bg-red-500",
    water: "bg-sky-500",
    zone: "bg-violet-500",
    creature: "bg-orange-500",
    route: "bg-yellow-400",
  };
  const placing = (name: string) =>
    s.tool === "place" && s.placement?.name === name;

  // a creature's spawn point (its type)
  const creatures = ["grunt", "kg-grunt", "flitter", "roboguard"];
  let creature = $state("grunt");
  const startCreature = (once: boolean) =>
    call("start_gameplay_placement", { what: "creature", creature, once });

  // what makes the level playable, to find it again
  type Playable = {
    id: number;
    kind: string;
    name: string;
    position: [number, number, number];
    stranded?: boolean;
    level?: number;
  };
  let all = $state<Playable[]>([]);
  // the gameplay elements of the level chosen (the zones: their own tab)
  const playable = $derived(
    all.filter(
      (p) =>
        p.kind !== "zone" && (p.level ?? 0) === (s.document.target_level ?? 0),
    ),
  );
  const readPlayable = async () =>
    (all = (await call<Playable[]>("gameplay_list", {}, true)) ?? all);
  onMount(() => {
    void readPlayable();
    return onEngine("jle:changed", readPlayable);
  });
  // selected and shown, 6 m around it
  async function find(p: Playable) {
    await call("select", { ids: [p.id], mode: "replace" });
    const [x, y, z] = p.position;
    viewport.frame({ lo: [x - 3, y - 1, z - 3], hi: [x + 3, y + 3, z + 3] });
  }

  const tile =
    "flex items-center gap-2 rounded border px-2 py-1.5 text-left text-sm";
  const idle =
    "border-[#2a2a2a] bg-[#0b0b0b] hover:border-[#3a3a3a] hover:bg-[#1a1a1a]";
  const on = "border-orange-500 bg-orange-500/15";
</script>

{#snippet marker([what, Icon, color, name]: Marker)}
  <button
    class="{tile} {placing(name) ? on : idle}"
    onclick={() => call("start_gameplay_placement", { what })}
    onpointerdown={(e) =>
      panelDrag(e, t(`build.gameplay.${what}`), () =>
        call("start_gameplay_placement", { what, once: true }),
      )}
  >
    <Icon class="shrink-0 text-base {color}" />
    <span class="truncate">{t(`build.gameplay.${what}`)}</span>
  </button>
  <Tip text={t(`build.gameplay.${what}.tip`)} />
{/snippet}

<div class="p-3 text-sm">
  {#if !s.document.open}
    <p class="text-neutral-300">{t("build.no_document")}</p>
  {:else}
    <!-- the level its elements go into -->
    <LevelPicker replaces />
    <label class="mt-2 flex cursor-pointer items-center gap-2 self-start">
      <input
        type="checkbox"
        class={check}
        checked={!!s.view.gameplay}
        onchange={() => toggleView("gameplay")}
      />
      {t("gameplay.shown")}
    </label>
    <Tip text={t("menu.view.gameplay.tip")} />
    <label class="mt-1 flex cursor-pointer items-center gap-2 self-start">
      <input
        type="checkbox"
        class={check}
        checked={regions.shown && regions.kinds.includes("continue")}
        onchange={(e) => showLoadsAndContinues(e.currentTarget.checked)}
      />
      {t("gameplay.game_points")}
    </label>
    <Tip text={t("gameplay.game_points.tip")} />

    <!-- Jak: where he starts, comes back, dies -->
    <h3 class={heading}>{t("game.section.jak")}</h3>
    <Tip guide="gameplay" />
    <div class="grid grid-cols-2 gap-1.5">
      {#each jak as m (m[0])}{@render marker(m)}{/each}
    </div>

    <!-- the creatures -->
    <h3 class={heading}>{t("game.section.creatures")}</h3>
    <div class="flex items-center gap-1.5">
      <button
        class="{tile} {placing('creature-spawn') ? on : idle} shrink-0"
        onclick={() => startCreature(false)}
        onpointerdown={(e) =>
          panelDrag(e, t(`creature.${creature}`), () => startCreature(true))}
      >
        <IconCreature class="shrink-0 text-base text-orange-400" />
        <span class="truncate">{t("build.gameplay.kind.creature")}</span>
      </button>
      <Tip text={t("build.gameplay.creature.tip")} />
      <div class="min-w-0 flex-1">
        <Dropdown
          items={creatures.map((c) => ({
            label: t(`creature.${c}`),
            value: c,
          }))}
          value={creature}
          label={t(`creature.${creature}`)}
          onselect={(c) => (creature = c)}
        />
      </div>
    </div>

    <!-- the water -->
    <h3 class={heading}>{t("game.section.water")}</h3>
    <div class="grid grid-cols-2 gap-1.5">{@render marker(water)}</div>


    {#if playable.length}
      <h3 class={heading}>{t("build.gameplay.list")}</h3>
      <Tip text={t("build.gameplay.list.tip")} />
      <div class="flex max-h-48 flex-col overflow-y-auto">
        {#each playable as p (p.id)}
          <button
            class="flex items-center gap-1.5 rounded px-1 py-0.5 text-left hover:bg-neutral-700"
            onclick={() => find(p)}
          >
            <span
              class="inline-block size-2 shrink-0 rounded-full {dot[p.kind] ??
                ''}"
            ></span>
            <span class="text-neutral-400"
              >{t(`build.gameplay.kind.${p.kind}`)}</span
            >
            <span class="truncate">{p.name}</span>
            {#if p.stranded}
              <span
                class="shrink-0 text-amber-400"
                title={t("build.gameplay.stranded.tip")}
                >{t("build.gameplay.stranded")}</span
              >
            {/if}
          </button>
        {/each}
      </div>
    {:else}
      <p class="{muted} mt-3">{t("game.panel.empty")}</p>
    {/if}
  {/if}
</div>
