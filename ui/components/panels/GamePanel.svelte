<script lang="ts">
  // The Gameplay tab (only the gameplay elements are selected while it is open): a button a line
  // to create where Jak starts, comes back, dies and swims, the creatures by their picture (their
  // English names), the level's check (what breaks it in red, what it lacks in grey, a click shows
  // it) and the level's gameplay elements by kind, a click going to them. What is created goes
  // into the level the Zones tab chose. The zones and where creatures walk (the nav meshes) have
  // their own tabs (ZonesPanel, NavmeshPanel).
  import { onMount, type Component } from "svelte";
  import IconCheckpoint from "~icons/mdi/flag-checkered";
  import IconCreature from "~icons/mdi/account-multiple";
  import IconDeath from "~icons/mdi/skull";
  import IconStart from "~icons/mdi/map-marker-radius";
  import IconWater from "~icons/mdi/waves";
  import { engine } from "../../lib/engine.svelte";
  import creatureData from "../../../data/creatures.json";
  import { t } from "../../lib/i18n";
  import { call, onEngine } from "../../lib/rpc";
  import type { ThumbRequest } from "../../render/thumbnails";
  import { viewport } from "../../render/viewport_api";
  import { heading, muted } from "../common/classes";
  import { panelDrag } from "../common/panelDrag";
  import Tip from "../common/Tip.svelte";
  import Thumb from "./Thumb.svelte";

  const s = $derived(engine.state);
  // each marker: its icon, its color in the view (the flags', the zones'), the name the placement
  // shows
  type Marker = [string, Component, string, string];
  const jak: Marker[] = [
    ["start", IconStart, "text-blue-400", "jak-start"],
    ["checkpoint", IconCheckpoint, "text-green-400", "checkpoint"],
    ["death_zone", IconDeath, "text-red-400", "death-zone"],
    ["water", IconWater, "text-sky-400", "water-zone"],
  ];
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
  // `spawn` of data/creatures.json, which the engine checks), by their English name and picture
  type Creature = {
    en: string;
    kind: string;
    spawn?: { type: string };
  };
  const creatures = $derived(
    (
      ((creatureData as Record<string, unknown>)[s.document.game] ??
        []) as Creature[]
    )
      .filter((c) => c.spawn)
      .map((c) => ({ type: c.spawn!.type, name: c.en, kind: c.kind }))
      .sort((a, b) => a.name.localeCompare(b.name)),
  );
  // their models, where the library has them (else the picture of a creature)
  let models = $state<Record<string, string>>({});
  $effect(() => {
    const game = s.document.game;
    call<Record<string, string>>("creature_models", { game }, true).then(
      (m) => (models = m ?? {}),
    );
  });
  const creatureThumb = (type: string): ThumbRequest =>
    models[type]
      ? { kind: "model", path: models[type] }
      : { kind: "icon", etype: type, family: "creature" };
  let chosen = $state("");
  const startCreature = (type: string, once: boolean) => {
    chosen = type;
    return call("start_gameplay_placement", {
      what: "creature",
      creature: type,
      once,
    });
  };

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

  // the level's elements by kind, in this order
  const kinds = [
    "start",
    "checkpoint",
    "death_zone",
    "water",
    "creature",
    "route",
  ];
  const byKind = $derived(
    kinds
      .map((k) => ({ kind: k, items: playable.filter((p) => p.kind === k) }))
      .filter((g) => g.items.length),
  );

  // selected, the camera on it, shining a moment
  async function find(p: Playable) {
    await call("select", { ids: [p.id], mode: "replace" });
    viewport.focus([p.id]);
  }

  const tile =
    "flex w-full items-center gap-2 rounded border px-2 py-1.5 text-left text-sm";
  const idle =
    "border-[#2a2a2a] bg-[#0b0b0b] hover:border-[#3a3a3a] hover:bg-[#1a1a1a]";
  const on = "border-orange-500 bg-orange-500/15";
</script>

{#snippet marker([what, Icon, color, name]: Marker)}
  <div class="flex items-center gap-1">
    <button
      class="{tile} {placing(name) ? on : idle}"
      onclick={() => call("start_gameplay_placement", { what })}
      onpointerdown={(e) =>
        panelDrag(e, t(`build.gameplay.${what}`), () =>
          call("start_gameplay_placement", { what, once: true }),
        )}
    >
      <Icon class="shrink-0 text-base {color}" />
      <span class="truncate">{t(`gameplay.create.${what}`)}</span>
    </button>
    <Tip text={t(`build.gameplay.${what}.tip`)} />
  </div>
{/snippet}

<div class="p-3 text-sm">
  {#if !s.document.open}
    <p class="text-neutral-300">{t("build.no_document")}</p>
  {:else}
    <!-- Jak: where he starts, comes back, dies, swims; one a line -->
    <h3 class={heading}>{t("game.section.jak")}</h3>
    <Tip guide="gameplay" />
    <div class="flex flex-col gap-1.5">
      {#each jak as m (m[0])}{@render marker(m)}{/each}
    </div>

    <!-- the creatures, by their picture -->
    <h3 class={heading}>{t("game.section.creatures")}</h3>
    <Tip text={t("gameplay.creatures.tip")} />
    <div class="grid grid-cols-[repeat(auto-fill,minmax(76px,1fr))] gap-1.5">
      {#each creatures as c (c.type)}
        {@const active = placing("creature-spawn") && chosen === c.type}
        <button
          class="block min-w-0"
          title="{c.name}{c.kind === 'enemy'
            ? ''
            : ` (${t(`creature.kind.${c.kind}`)})`}"
          onclick={() => startCreature(c.type, false)}
          onpointerdown={(e) =>
            panelDrag(e, c.name, () => startCreature(c.type, true))}
        >
          <div
            class="rounded border p-[2px] {active
              ? 'border-orange-500 bg-orange-500/25'
              : 'border-white/5 bg-[#0b0b0b] hover:border-white/25'}"
          >
            <Thumb req={creatureThumb(c.type)} />
          </div>
          <p
            class="truncate text-center text-[11px] leading-4 text-neutral-300"
          >
            {c.name}
          </p>
        </button>
      {/each}
    </div>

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
      {#each byKind as g (g.kind)}
        <p class="mt-2 flex items-center gap-1.5 text-xs text-neutral-400">
          <span class="inline-block size-2 shrink-0 rounded-full {dot[g.kind]}"
          ></span>
          {t(`gameplay.list.${g.kind}`)} ({g.items.length})
        </p>
        <div class="flex max-h-40 flex-col overflow-y-auto">
          {#each g.items as p (p.id)}
            <button
              class="flex items-center gap-1.5 rounded px-1 py-0.5 pl-4 text-left hover:bg-neutral-700"
              onclick={() => find(p)}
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
      {/each}
    {:else}
      <p class="{muted} mt-3">{t("game.panel.empty")}</p>
    {/if}
  {/if}
</div>
