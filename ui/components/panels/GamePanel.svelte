<script lang="ts">
  // The Gameplay tab (only the gameplay elements are selected while it is open): the level of the
  // project it works on (LevelPicker: what is created goes into it, and the level of the game it
  // replaces), Jak (where he starts, the checkpoints, the falls to death), the creatures, the water
  // he swims in, the level's check (what breaks it in red, what it lacks in grey, a click shows
  // it) and the list of the level's gameplay elements to find and change them. The zones
  // and where creatures walk (the nav meshes) have their own tabs (ZonesPanel, NavmeshPanel).
  import { onMount, type Component } from "svelte";
  import IconCheckpoint from "~icons/mdi/flag-checkered";
  import IconCreature from "~icons/mdi/account-multiple";
  import IconDeath from "~icons/mdi/skull";
  import IconStart from "~icons/mdi/map-marker-radius";
  import IconWater from "~icons/mdi/waves";
  import { toggleView } from "../../lib/actions.svelte";
  import { engine } from "../../lib/engine.svelte";
  import creatureData from "../../../data/creatures.json";
  import { language, t } from "../../lib/i18n";
  import { call, onEngine } from "../../lib/rpc";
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

  // a creature's spawn point (its type): those a level of the document's game can place (the
  // `spawn` of data/creatures.json, which the engine checks), by name, an animal's or a boss's
  // said
  type Creature = {
    en: string;
    fr: string;
    kind: string;
    spawn?: { type: string };
  };
  const creatures = $derived(
    (
      ((creatureData as Record<string, unknown>)[s.document.game] ??
        []) as Creature[]
    )
      .filter((c) => c.spawn)
      .map((c) => {
        const name = language() === "fr" ? c.fr : c.en;
        const hint =
          c.kind === "enemy" ? "" : ` (${t(`creature.kind.${c.kind}`)})`;
        return { value: c.spawn!.type, label: name + hint };
      })
      .sort((a, b) => a.label.localeCompare(b.label)),
  );
  let chosen = $state("");
  // the one chosen, else the game's most common foe (Jak 1's babak, the others' grunt), else its first
  const creature = $derived(
    creatures.find((c) => c.value === chosen) ??
      creatures.find((c) => c.value === "grunt" || c.value === "babak") ??
      creatures[0],
  );
  const startCreature = (once: boolean) =>
    call("start_gameplay_placement", {
      what: "creature",
      creature: creature?.value,
      once,
    });

  // what makes the level playable, to find it again
  type Playable = {
    id: number;
    kind: string;
    name: string;
    position: [number, number, number];
    stranded?: boolean;
    level?: number;
    points?: number;
  };
  let all = $state<Playable[]>([]);
  // the gameplay elements of the level chosen (the zones: their own tab)
  const playable = $derived(
    all.filter(
      (p) =>
        p.kind !== "zone" &&
        p.kind !== "lamp" &&
        (p.level ?? 0) === (s.document.target_level ?? 0),
    ),
  );
  const readPlayable = async () =>
    (all = (await call<Playable[]>("gameplay_list", {}, true)) ?? all);
  onMount(() => {
    void readPlayable();
    return onEngine("jle:changed", readPlayable);
  });
  // the level's check: what breaks it (red), what it lacks (grey), each with what it is about. A
  // level replacing one of the game's keeps the game's start and continue points.
  type Problem = { red: boolean; text: string; p?: Playable };
  const problems = $derived.by(() => {
    const out: Problem[] = [];
    const of = (k: string) => playable.filter((p) => p.kind === k);
    const own = !s.document.replaces;
    const starts = of("start");
    if (own && !starts.length)
      out.push({ red: true, text: t("check.no_start") });
    if (starts.length > 1)
      out.push({ red: false, text: t("check.starts", starts.length) });
    for (const p of playable.filter((p) => p.stranded))
      out.push({ red: true, text: t("check.stranded", p.name), p });
    for (const p of of("route").filter((p) => (p.points ?? 0) < 2))
      out.push({ red: false, text: t("check.route_short", p.name), p });
    if (own && !of("checkpoint").length)
      out.push({ red: false, text: t("check.no_checkpoint") });
    if (own && !of("death_zone").length)
      out.push({ red: false, text: t("check.no_death") });
    return out;
  });
  const reds = $derived(problems.filter((p) => p.red).length);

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
          panelDrag(e, creature?.label ?? "", () => startCreature(true))}
      >
        <IconCreature class="shrink-0 text-base text-orange-400" />
        <span class="truncate">{t("build.gameplay.kind.creature")}</span>
      </button>
      <Tip text={t("build.gameplay.creature.tip")} />
      <div class="min-w-0 flex-1">
        <Dropdown
          items={creatures}
          value={creature?.value ?? ""}
          label={creature?.label ?? ""}
          onselect={(c) => (chosen = c)}
        />
      </div>
    </div>

    <!-- the water -->
    <h3 class={heading}>{t("game.section.water")}</h3>
    <div class="grid grid-cols-2 gap-1.5">{@render marker(water)}</div>

    <!-- the level's check -->
    <h3 class={heading}>
      {t("check.title")}
      {#if reds}<span class="ml-1 text-red-400">{reds}</span>{/if}
      {#if problems.length > reds}<span class="ml-1 text-neutral-400"
          >{problems.length - reds}</span
        >{/if}
    </h3>
    <Tip text={t("check.tip")} />
    {#if problems.length}
      <div class="flex flex-col">
        {#each problems as pb, i (i)}
          <button
            class="rounded px-1 py-0.5 text-left {pb.red
              ? 'text-red-300'
              : 'text-neutral-400'} {pb.p
              ? 'hover:bg-neutral-700'
              : 'cursor-default'}"
            onclick={() => pb.p && find(pb.p)}>{pb.text}</button
          >
        {/each}
      </div>
    {:else}
      <p class="px-1 text-green-400">{t("check.ok")}</p>
    {/if}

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
