<script lang="ts">
  // The inspector's Structure (editor/structures): a wall, a floor, a house of a level's own
  // pieces, a rampart of a zone's kit (editor/ramparts), stairs (editor/stairs). Its size is the
  // view's: the orange arrows on its ends, sides and top (editor/stretch) make it longer, wider or
  // higher with more of its pieces. Here: what it is, a rampart's piece clicked made a gate or a
  // watchtower; under "More settings" (`more`), its look (wear, windows, another draw, its stairs).
  import { has, t } from "../../lib/i18n";
  import { wallName } from "../panels/WallsSection.svelte";
  import Tip from "../common/Tip.svelte";
  import { button, check, heading, muted, query, send } from "./edit.svelte";

  let { id, more = false }: { id: number; more?: boolean } = $props();

  type Structure = {
    kind: "wall" | "floor" | "house" | "rampart" | "stairs";
    level: string;
    size: [number, number, number];
    floors: number;
    roof: string;
    wear: number;
    seed: number;
    windows: boolean;
    group: number;
    // a rampart's
    kit: string;
    gates: number[];
    towers: number[];
    module?: [number, number, number, number];
    bays?: number;
    corners?: number;
    turns?: number[];
    closed?: boolean;
    picked?: {
      piece: "corner" | "wall" | "gate" | "tower";
      index: number;
    } | null;
    // stairs': their flight (a piece of the game, else their kit's stairs), how many
    piece?: string;
    flights?: number;
    across?: number;
    game_stairs?: { level: string; piece: string }[];
  };
  const q = query<Structure | null>("structure_info", () =>
    id ? { id } : null,
  );
  const st = $derived(q.value);
  let busy = $state(false);

  // made again with what changed
  async function set(args: Record<string, unknown>) {
    busy = true;
    await send("set_structure", { id, ...args });
    busy = false;
  }
  // a rampart: its module
  const U = $derived(st?.module?.[0] ?? 1);
  const Tw = $derived(st?.module?.[1] ?? 0);
  const zoneName = wallName;
  const stairsLabel = (piece: string) =>
    !piece
      ? t("build.stairs.kit")
      : has(`stairs.game.${piece}`)
        ? t(`stairs.game.${piece}`)
        : piece;
  const toggle = (list: number[], i: number) =>
    list.includes(i) ? list.filter((x) => x !== i) : [...list, i];

  const wears: [string, number][] = [
    ["build.house.wear.none", 0],
    ["build.house.wear.some", 0.5],
    ["build.house.wear.lots", 1],
  ];
</script>

{#if st && !more}
  <h3 class={heading}>{t(`structure.kind.${st.kind}`)}</h3>
  <p class={muted}>{t("structure.handles.hint")}</p>
  {#if st.kind === "rampart"}
    <!-- the piece clicked: a wall made a gate and back (a watchtower made a corner again) -->
    {#if st.picked && st.picked.piece !== "corner"}
      {@const pk = st.picked}
      <span class="mt-1 inline-flex"
        ><button
          class={button}
          disabled={busy}
          onclick={() =>
            pk.piece === "wall" || pk.piece === "gate"
              ? set({ gates: toggle(st.gates, pk.index) })
              : set({ towers: toggle(st.towers, pk.index) })}
          >{t(`structure.rampart.make.${pk.piece}`)}</button
        ></span
      >
    {:else}
      <p class="{muted} mt-1">{t("structure.rampart.pick")}</p>
    {/if}
  {/if}
{:else if st && st.kind === "rampart"}
  <p class={muted}>
    {t("structure.rampart.text", zoneName(st.kit), U, Tw, st.module?.[2] ?? 0)}
    {t("structure.rampart.count", st.bays ?? 0, st.corners ?? 0)}
  </p>
  <Tip guide="ramparts" />
  <div class="mt-1 flex flex-wrap gap-1">
    <button class={button} disabled={busy} onclick={() => set({ towers: [] })}
      >{t("structure.rampart.towers_none")}</button
    >
  </div>
{:else if st && st.kind === "stairs"}
  <p class={muted}>
    {t(
      "structure.stairs.text",
      st.flights ?? 1,
      st.across ?? 1,
      st.piece ? stairsLabel(st.piece) : zoneName(st.kit),
    )}
  </p>
  <div class="mt-1 flex items-center gap-2">
    <span class="w-24 text-neutral-400" title={t("build.stairs.flight.tip")}
      >{t("build.stairs.flight")}</span
    >
    <select
      class="flex-1 rounded border border-[#2a2a2a] bg-[#0b0b0b] px-1 py-0.5 text-xs"
      disabled={busy}
      value={st.piece ? `${st.level}|${st.piece}` : ""}
      onchange={(e) => {
        const v = e.currentTarget.value;
        if (!v) return void set({ kit: st.kit, piece: "" });
        const [level, piece] = v.split("|");
        void set({ level, piece });
      }}
    >
      {#if st.kit}<option value="">{t("build.stairs.kit")}</option>{/if}
      {#each st.game_stairs ?? [] as g (g.piece)}
        <option value={`${g.level}|${g.piece}`}>{stairsLabel(g.piece)}</option>
      {/each}
    </select>
  </div>
{:else if st}
  <p class={muted}>{t("structure.text", st.level)}</p>
  <Tip guide="structures" />
  <div class="mt-1 flex flex-col gap-1">
    <div class="flex items-center gap-2">
      <span class="w-24 text-neutral-400">{t("build.house.wear")}</span>
      {#each wears as [label, w] (w)}
        <button
          class="rounded border px-1.5 py-0.5 text-xs {st.wear === w
            ? 'border-orange-500 bg-orange-500/15'
            : 'border-[#2a2a2a] bg-[#0b0b0b]'}"
          disabled={busy}
          onclick={() => set({ wear: w })}>{t(label)}</button
        >
      {/each}
    </div>
    {#if st.kind === "wall"}
      <label class="flex cursor-pointer items-center gap-2">
        <input
          type="checkbox"
          class={check}
          checked={st.windows}
          disabled={busy}
          onchange={(e) => set({ windows: e.currentTarget.checked })}
        />
        {t("structure.windows")}
      </label>
    {/if}
    <span class="inline-flex"
      ><button
        class={button}
        disabled={busy}
        onclick={() => set({ seed: st.seed + 1 })}
        >{t("structure.another")}</button
      ></span
    >
    <Tip text={t("structure.another.tip")} />
  </div>
{/if}
