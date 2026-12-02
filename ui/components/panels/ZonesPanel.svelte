<script lang="ts">
  // The Zones tab (only the zones are selected while it is open): the level of the project it works
  // on (LevelPicker), a zone created in it, its zones listed (a click selects and frames one), what
  // the zone selected does (ZoneSection: the levels it loads and lets go, the music, the sound, the
  // voice line), the zones shown or hidden, and the game's own regions of the document's levels
  // (shown, left out of the export of a level replaced, made a zone of yours to change it).
  import { onMount } from "svelte";
  import IconEdit from "~icons/mdi/pencil";
  import IconLeaveOut from "~icons/mdi/eye-off-outline";
  import IconPutBack from "~icons/mdi/restore";
  import IconZone from "~icons/mdi/cube-scan";
  import { toggleView } from "../../lib/actions.svelte";
  import { engine } from "../../lib/engine.svelte";
  import { t } from "../../lib/i18n";
  import { call, onEngine } from "../../lib/rpc";
  import {
    refreshRegions,
    regionColors,
    regionLabel,
    regions,
    type Region,
  } from "../../render/regions_overlay.svelte";
  import { viewport } from "../../render/viewport_api";
  import { check, heading, muted } from "../common/classes";
  import { panelDrag } from "../common/panelDrag";
  import Tip from "../common/Tip.svelte";
  import ZoneSection from "../inspector/ZoneSection.svelte";
  import LevelPicker from "./LevelPicker.svelte";

  const s = $derived(engine.state);
  const placing = (name: string) =>
    s.tool === "place" && s.placement?.name === name;

  // the zones of the level chosen
  type Listed = {
    id: number;
    kind: string;
    name: string;
    position: [number, number, number];
    level?: number;
    description?: string;
    color?: string;
  };
  let all = $state<Listed[]>([]);
  const zones = $derived(
    all.filter(
      (p) =>
        p.kind === "zone" && (p.level ?? 0) === (s.document.target_level ?? 0),
    ),
  );
  const readZones = async () =>
    (all = (await call<Listed[]>("gameplay_list", {}, true)) ?? all);
  onMount(() => {
    void readZones();
    return onEngine("jle:changed", readZones);
  });
  // the zone selected (only zones are, in this tab)
  const selectedZone = $derived(
    zones.some((z) => z.id === s.selection.primary) ? s.selection.primary : 0,
  );
  // selected and shown, around it
  async function find(z: Listed) {
    await call("select", { ids: [z.id], mode: "replace" });
    const [x, y, z0] = z.position;
    viewport.frame({ lo: [x - 8, y - 2, z0 - 8], hi: [x + 8, y + 10, z0 + 8] });
  }

  // the game's zones of the document's levels
  const kinds = [
    "sound",
    "voice",
    "water",
    "death",
    "load",
    "continue",
    "camera",
    "other",
  ];
  const customizable = (r: Region) =>
    r.kind === "sound" || r.kind === "voice" || r.kind === "water";
  const listed = $derived(
    regions.list.filter((r) => regions.kinds.includes(r.kind)),
  );
  function showGame(on: boolean) {
    regions.shown = on;
    viewport.requestRedraw();
  }
  function toggleKind(k: string) {
    regions.kinds = regions.kinds.includes(k)
      ? regions.kinds.filter((x) => x !== k)
      : [...regions.kinds, k];
    viewport.requestRedraw();
  }
  function frameRegion(r: Region) {
    const d = Math.max(r.radius, 4);
    const [x, y, z] = r.center;
    viewport.frame({ lo: [x - d, y - d, z - d], hi: [x + d, y + d, z + d] });
  }
  // left out of the export of the level replaced, or kept again
  async function leaveOut(r: Region, out: boolean) {
    await call("set_region_left_out", { level: r.level, id: r.id, out });
    refreshRegions();
  }
  // made a zone of the editor's: it is selected, the inspector changes what it plays
  async function customize(r: Region) {
    await call("region_to_zone", { level: r.level, id: r.id });
    refreshRegions();
    void readZones();
  }
  const css = (c: [number, number, number]) =>
    `rgb(${c.map((v) => Math.round(v * 255)).join(" ")})`;

  const tile =
    "flex items-center gap-2 rounded border px-2 py-1.5 text-left text-sm";
  const idle =
    "border-[#2a2a2a] bg-[#0b0b0b] hover:border-[#3a3a3a] hover:bg-[#1a1a1a]";
  const on = "border-orange-500 bg-orange-500/15";
</script>

<div class="p-3 text-sm">
  {#if !s.document.open}
    <p class="text-neutral-300">{t("build.no_document")}</p>
  {:else}
    <!-- the level its zones go into -->
    <LevelPicker />

    <!-- the zones of the level: create one, find it, what it does -->
    <h3 class={heading}>{t("game.section.zones")}</h3>
    <Tip guide="game_zones" />
    <div class="grid grid-cols-2 gap-1.5">
      <button
        class="{tile} {placing('zone') ? on : idle}"
        onclick={() => call("start_gameplay_placement", { what: "zone" })}
        onpointerdown={(e) =>
          panelDrag(e, t("build.gameplay.zone"), () =>
            call("start_gameplay_placement", { what: "zone", once: true }),
          )}
      >
        <IconZone class="shrink-0 text-base text-violet-400" />
        <span class="truncate">{t("zones.create")}</span>
      </button>
      <Tip text={t("build.gameplay.zone.tip")} />
    </div>
    <label class="mt-2 flex cursor-pointer items-center gap-2 self-start">
      <input
        type="checkbox"
        class={check}
        checked={!!engine.state.view.zones}
        onchange={() => toggleView("zones")}
      />
      {t("game.zones.mine", zones.length)}
    </label>
    <Tip text={t("game.zones.mine.tip")} />
    {#if zones.length}
      <div class="mt-1.5 flex max-h-48 flex-col overflow-y-auto">
        {#each zones as z (z.id)}
          <button
            class="flex items-center gap-1.5 rounded px-1 py-0.5 text-left hover:bg-neutral-700 {z.id ===
            selectedZone
              ? 'bg-orange-500/15 text-white'
              : ''}"
            onclick={() => find(z)}
          >
            <span
              class="inline-block size-2 shrink-0 rounded-full"
              style:background={`#${z.color || "a855f7"}`}
            ></span>
            <span class="shrink-0">{z.name}</span>
            {#if z.description}<span class="truncate text-neutral-400"
                >{z.description}</span
              >{/if}
          </button>
        {/each}
      </div>
    {:else}
      <p class="mt-1 {muted}">{t("zones.none")}</p>
    {/if}

    <!-- what the zone selected does: the levels it loads and lets go, its music, sound, voice -->
    {#if selectedZone}
      <div class="mt-3 rounded border border-white/10 p-2">
        <ZoneSection id={selectedZone} />
      </div>
    {:else}
      <p class="mt-2 {muted}">{t("zones.select")}</p>
    {/if}

    <!-- the game's own zones of the document's levels -->
    <h3 class={heading}>{t("zones.game")}</h3>
    <label class="mt-1 flex cursor-pointer items-center gap-2 self-start">
      <input
        type="checkbox"
        class={check}
        checked={regions.shown}
        onchange={(e) => showGame(e.currentTarget.checked)}
      />
      {t("game.zones.game")}
    </label>
    <Tip text={t("game.zones.game.tip")} />
    {#if regions.shown}
      <!-- which kinds, a color each (as drawn in the view) -->
      <div class="mt-1.5 flex flex-wrap gap-1">
        {#each kinds as k (k)}
          <button
            class="flex items-center gap-1 rounded border px-1.5 py-0.5 text-xs {regions.kinds.includes(
              k,
            )
              ? 'border-orange-500 bg-orange-500/15'
              : 'border-[#2a2a2a] bg-[#0b0b0b] text-neutral-500'}"
            aria-pressed={regions.kinds.includes(k)}
            onclick={() => toggleKind(k)}
          >
            <span
              class="size-2 rounded-full"
              style:background={css(regionColors[k])}
            ></span>
            {t(`game.region.${k}`)}
          </button>
          <Tip text={t(`game.region.${k}.tip`)} />
        {/each}
      </div>
      {#if listed.length}
        <div class="mt-1.5 flex max-h-56 flex-col overflow-y-auto">
          {#each listed as r (`${r.level}:${r.id}`)}
            <div
              class="flex items-center gap-1.5 rounded px-1 py-0.5 hover:bg-neutral-800"
            >
              <button
                class="flex min-w-0 flex-1 items-center gap-1.5 text-left {r.replaced
                  ? 'line-through opacity-50'
                  : ''}"
                title={r.name}
                onclick={() => frameRegion(r)}
              >
                <span
                  class="inline-block size-2 shrink-0 rounded-full"
                  style:background={css(regionColors[r.kind])}
                ></span>
                <span class="shrink-0 text-neutral-400"
                  >{t(`game.region.${r.kind}`)}</span
                >
                <span class="truncate">{regionLabel(r)}</span>
              </button>
              <Tip text={r.script} />
              {#if customizable(r) && !r.replaced}
                <button
                  class="shrink-0 rounded p-0.5 text-neutral-400 hover:bg-white/10 hover:text-orange-300"
                  aria-label={t("game.zones.customize")}
                  onclick={() => customize(r)}><IconEdit /></button
                >
                <Tip text={t("game.zones.customize.tip")} />
              {/if}
              <button
                class="shrink-0 rounded p-0.5 text-neutral-400 hover:bg-white/10 hover:text-orange-300"
                aria-label={t(
                  r.replaced ? "game.zones.put_back" : "game.zones.leave_out",
                )}
                onclick={() => leaveOut(r, !r.replaced)}
                >{#if r.replaced}<IconPutBack />{:else}<IconLeaveOut
                  />{/if}</button
              >
              <Tip
                text={t(
                  r.replaced
                    ? "game.zones.put_back.tip"
                    : "game.zones.leave_out.tip",
                )}
              />
            </div>
          {/each}
        </div>
      {:else}
        <p class="mt-1 {muted}">{t("game.zones.none")}</p>
      {/if}
    {/if}
  {/if}
</div>
