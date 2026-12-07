<script lang="ts" module>
  import { defaultLamp, type Lamp } from "../inspector/LampSection.svelte";

  // kept from one opening of the tab to the next: the light sources made next, the computation's
  // settings (nothing computed until checked)
  const next = $state<{ lamp: Lamp }>({ lamp: defaultLamp() });
  const bake = $state({
    sun: 0.4,
    corners: 0.5,
    daylight: false,
    lamps: false,
  });
</script>

<script lang="ts">
  // The Lighting tab: the level lit as the game lights it. A sky for a level made from nothing
  // (set_sky); its light sources (a circle facing where it lights: placed by hand or made of the
  // selection, their settings, what is around them lit at once), the game level's own (read from
  // the game installed with the level) listed apart, marked once changed; the light computed from the sun, the sky
  // and the light sources (scene/light_bake.rs: the shadows, the dark corners, every hour of the
  // day; folded, nothing checked); the brightness of what is selected; and the hour and the weather
  // the game view shows (the Game rendering window's).
  import { onMount } from "svelte";
  import IconLamp from "~icons/mdi/lightbulb-on-outline";
  import { engine } from "../../lib/engine.svelte";
  import { t } from "../../lib/i18n";
  import { call, onEngine } from "../../lib/rpc";
  import { viewport } from "../../render/viewport_api";
  import {
    button,
    check,
    heading,
    muted,
    primary,
    range,
  } from "../common/classes";
  import { panelDrag } from "../common/panelDrag";
  import Tip from "../common/Tip.svelte";
  import { commit, live, query } from "../inspector/edit.svelte";
  import LampSection from "../inspector/LampSection.svelte";
  import GameWindow from "../windows/GameWindow.svelte";

  const s = $derived(engine.state);
  const placing = $derived(
    s.tool === "place" && s.placement?.name === "light-lamp",
  );
  const startLamp = (once: boolean) =>
    call("start_gameplay_placement", { what: "lamp", lamp: next.lamp, once });

  // made of the selection: a light source in its middle
  let choosing = $state(false);
  const makeFromSelection = () =>
    call("make_light_source", { lamp: next.lamp }).then(
      () => (choosing = false),
    );
  // the level's light sources: the game's (changed or not), the user's
  type Item = {
    id: number;
    kind: string;
    name: string;
    position: [number, number, number];
    lamp?: Lamp;
    game?: boolean;
    changed?: boolean;
  };
  let lamps = $state<Item[]>([]);
  const read = async () =>
    (lamps = ((await call<Item[]>("gameplay_list", {}, true)) ?? []).filter(
      (i) => i.kind === "lamp",
    ));
  onMount(() => {
    void read();
    return onEngine("jle:changed", read);
  });
  async function find(l: Item) {
    await call("select", { ids: [l.id], mode: "replace" });
    viewport.focus([l.id], 8);
  }
  const gameLamps = $derived(lamps.filter((l) => l.game));
  const yourLamps = $derived(lamps.filter((l) => !l.game));

  // the light computed: the whole level or the selection
  let busy = $state(false);
  let done = $state("");
  let onSelection = $state(false);
  const selected = $derived(s.selection.count);
  async function compute() {
    busy = true;
    done = "";
    const r = await call<{ nodes: number; seconds: number }>("bake_light", {
      ...bake,
      selection: onSelection && selected > 0,
    }).finally(() => (busy = false));
    if (r) done = t("light.done", r.nodes, r.seconds);
  }

  // the brightness of what is selected (the inspector's Light slider)
  const nodeQ = query("node", () =>
    selected ? { id: s.selection.primary } : null,
  );
  const n = $derived(nodeQ.value);
  let brightDrag = $state<number | null>(null);
  const bright = $derived(
    brightDrag ?? Math.round(((n?.extras?.og_brightness as number) ?? 1) * 100),
  );
</script>

<div class="p-3 text-sm">
  {#if !s.document.open}
    <p class="text-neutral-300">{t("build.no_document")}</p>
  {:else}
    <p class={muted}>{t("light.intro")}</p>

    <!-- a level made from nothing has no sky until asked -->
    {#if !s.document.sky}
      <h3 class={heading}>{t("light.section.sky")}</h3>
      <div class="flex items-center gap-1">
        <button
          class="{primary} flex-1"
          onclick={() => call("set_sky", { on: true })}
          >{t("light.sky.make")}</button
        >
        <Tip text={t("light.sky.make.tip")} />
      </div>
    {/if}

    <!-- the light sources -->
    <h3 class={heading}>{t("light.section.lamps")}</h3>
    <Tip guide="lighting" />
    <div class="flex items-center gap-1.5">
      <button
        class="flex flex-1 items-center gap-2 rounded border px-2 py-1.5 text-left text-sm {placing ||
        choosing
          ? 'border-orange-500 bg-orange-500/15'
          : 'border-[#2a2a2a] bg-[#0b0b0b] hover:border-[#3a3a3a] hover:bg-[#1a1a1a]'}"
        onclick={() => (choosing = !choosing)}
      >
        <IconLamp class="shrink-0 text-base text-amber-300" />
        <span class="truncate">{t("light.place")}</span>
      </button>
      <Tip text={t("light.place.tip")} />
    </div>
    {#if choosing || placing}
      <div class="mt-1 ml-3 flex flex-col gap-1">
        <div class="flex items-center gap-1">
          <button
            class="{button} flex-1 text-left {placing
              ? 'border-orange-500 bg-orange-500/15'
              : ''}"
            onclick={() => startLamp(false)}
            onpointerdown={(e) =>
              panelDrag(e, t("light.place"), () => startLamp(true))}
            >{t("light.place.manual")}</button
          >
          <Tip text={t("light.place.manual.tip")} />
        </div>
        <div class="flex items-center gap-1">
          <button
            class="{button} flex-1 text-left"
            disabled={!selected}
            onclick={makeFromSelection}>{t("light.place.selection")}</button
          >
          <Tip text={t("light.place.selection.tip")} />
        </div>
      </div>
    {/if}
    <div class="mt-2">
      <LampSection
        lamp={next.lamp}
        onchange={(p) => {
          next.lamp = { ...next.lamp, ...p };
          if (placing) void startLamp(false);
        }}
      />
    </div>
    {#snippet list(title: string, items: Item[])}
      {#if items.length}
        <p class="mt-2 text-xs text-neutral-400">{title} ({items.length})</p>
        <div class="flex max-h-40 flex-col overflow-y-auto">
          {#each items as l (l.id)}
            <button
              class="flex items-center gap-1.5 rounded px-1 py-0.5 text-left hover:bg-neutral-700"
              onclick={() => find(l)}
            >
              <span
                class="inline-block size-2.5 shrink-0 rounded-full"
                style:background="#{l.lamp?.color ?? 'ffd08a'}"
              ></span>
              <span class="truncate">{l.name}</span>
              {#if l.changed}
                <span
                  class="shrink-0 rounded bg-amber-500/20 px-1 text-[10px] text-amber-300"
                  title={t("light.changed.tip")}>{t("light.changed")}</span
                >
              {/if}
              <span class="ml-auto shrink-0 text-xs text-neutral-400"
                >{t(`light.when.${l.lamp?.when ?? "night"}`)} · {t(
                  "light.meters",
                  l.lamp?.radius ?? 10,
                )}</span
              >
            </button>
          {/each}
        </div>
      {/if}
    {/snippet}
    {@render list(t("light.list.game"), gameLamps)}
    {@render list(t("light.list.yours"), yourLamps)}
    {#if !lamps.length}
      <p class="{muted} mt-2">{t("light.lamps.none")}</p>
    {/if}

    <!-- the light computed: folded, nothing checked -->
    <details class="mt-3">
      <summary class="cursor-pointer text-xs font-semibold text-neutral-300"
        >{t("light.section.compute")}</summary
      >
      <p class="{muted} mt-1">{t("light.compute.folded")}</p>
      <Tip text={t("light.compute.tip")} />
      {#each [["sun", "light.sun"], ["corners", "light.corners"]] as [k, key] (k)}
        <div class="flex items-center gap-2">
          <span class="w-24 shrink-0 text-xs text-neutral-400">{t(key)}</span>
          <input
            type="range"
            class={range}
            min="0"
            max="1"
            step="0.05"
            bind:value={bake[k as "sun" | "corners"]}
          />
          <span
            class="w-9 shrink-0 text-right text-xs text-neutral-300 tabular-nums"
            >{Math.round(bake[k as "sun" | "corners"] * 100)}%</span
          >
        </div>
        <Tip text={t(`${key}.tip`)} />
      {/each}
      <div class="mt-1 flex flex-wrap gap-x-4 gap-y-1">
        <label class="flex cursor-pointer items-center gap-2">
          <input type="checkbox" class={check} bind:checked={bake.daylight} />
          {t("light.daylight")}
        </label>
        <label class="flex cursor-pointer items-center gap-2">
          <input type="checkbox" class={check} bind:checked={bake.lamps} />
          {t("light.lamps")}
        </label>
      </div>
      <div class="mt-1 flex flex-wrap gap-x-4 gap-y-1">
        <label class="flex cursor-pointer items-center gap-2">
          <input
            type="radio"
            class={check}
            checked={!onSelection || !selected}
            onchange={() => (onSelection = false)}
          />
          {t("light.target.all")}
        </label>
        <label
          class="flex items-center gap-2 {selected
            ? 'cursor-pointer'
            : 'opacity-40'}"
        >
          <input
            type="radio"
            class={check}
            disabled={!selected}
            checked={onSelection && !!selected}
            onchange={() => (onSelection = true)}
          />
          {t("light.target.selection", selected)}
        </label>
      </div>
      <div class="mt-2 flex items-center gap-2">
        <button
          class={primary}
          disabled={busy || (!bake.daylight && !bake.lamps)}
          onclick={compute}
          >{busy ? t("light.busy") : t("light.compute")}</button
        >
        {#if done}<span class="text-xs text-green-400">{done}</span>{/if}
      </div>
    </details>

    <!-- the brightness of what is selected -->
    {#if n && (n.kind === "render" || s.selection.group)}
      <h3 class={heading}>{t("light.section.selection")}</h3>
      <div class="flex items-center gap-2">
        <input
          type="range"
          class={range}
          min="25"
          max="250"
          step="5"
          value={bright}
          aria-label={t("inspector.brightness")}
          oninput={(e) => {
            brightDrag = +e.currentTarget.value;
            live("set_brightness", { value: brightDrag / 100 });
          }}
          onchange={(e) =>
            commit("set_brightness", {
              value: +e.currentTarget.value / 100,
            }).then(() => (brightDrag = null))}
        />
        <span class="w-10 text-right text-xs text-neutral-300 tabular-nums"
          >{bright}%</span
        >
      </div>
      <Tip text={t("inspector.brightness.tip")} />
    {/if}

    <!-- the hour and the weather the game view shows -->
    <h3 class={heading}>{t("light.section.time")}</h3>
    <GameWindow />
  {/if}
</div>
