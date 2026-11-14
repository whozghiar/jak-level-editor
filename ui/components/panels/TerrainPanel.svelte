<script lang="ts" module>
  // the pictures of the levels' textures (the protocol's palette?...: u32 width, height, RGBA), read
  // once
  import { fetchBytes } from "../../render/engine";

  const pictures = new Map<string, Promise<ImageBitmap | null>>();
  function picture(
    background: string,
    name: string,
  ): Promise<ImageBitmap | null> {
    const key = `${background}|${name}`;
    let p = pictures.get(key);
    if (!p) {
      p = fetchBytes(
        `palette?background=${encodeURIComponent(background)}&name=${encodeURIComponent(name)}`,
      )
        .then((buf) => {
          const dv = new DataView(buf);
          const w = dv.getUint32(0, true),
            h = dv.getUint32(4, true);
          return w && h
            ? createImageBitmap(
                new ImageData(new Uint8ClampedArray(buf, 8, w * h * 4), w, h),
              )
            : null;
        })
        .catch(() => null);
      pictures.set(key, p);
    }
    return p;
  }
  type Pic = { background: string; name: string } | null | undefined;
  // a texture's picture in a canvas
  function thumb(canvas: HTMLCanvasElement, t: Pic) {
    let shown: Pic = undefined;
    const draw = async (t: Pic) => {
      shown = t;
      const ctx = canvas.getContext("2d")!;
      ctx.clearRect(0, 0, canvas.width, canvas.height);
      const img = t ? await picture(t.background, t.name) : null;
      if (img && shown === t)
        ctx.drawImage(img, 0, 0, canvas.width, canvas.height);
    };
    void draw(t);
    return { update: (t: Pic) => void draw(t) };
  }

  // kept while the tab is closed: the part shown (the ground's brush, the walls, the doors)
  let filter = $state("");
  // the zones opened (their levels' grounds read then), the grounds read: level -> its grounds
  const openZones = $state<Record<string, boolean>>({});
  type Grounds = {
    reading?: boolean;
    failed?: boolean;
    valid?: boolean;
    grounds?: { name: string; background: string }[];
  } | null;
  const grounds = $state<Record<string, Grounds>>({});
  let part = $state<"ground" | "walls" | "doors">("ground");
</script>

<script lang="ts">
  // The Terrain tab: the terrain brush (editor/terrain_tool), on while the tab is open. A ground
  // chosen (one texture of a level's ground: the port has three, three grounds; never a mix), the
  // brush paints it with the level's relief (the details on it are prefabs). The tools: paint,
  // raise, dig, smooth, flatten, erase; the
  // right button raises and digs in all of them.
  import { onMount, type Component } from "svelte";
  import IconBrush from "~icons/mdi/brush";
  import IconRaise from "~icons/mdi/arrow-up-bold";
  import IconDig from "~icons/mdi/arrow-down-bold";
  import IconSmooth from "~icons/mdi/waves";
  import IconFlatten from "~icons/mdi/minus-box";
  import IconErase from "~icons/mdi/eraser";
  import IconGround from "~icons/mdi/terrain";
  import IconWalls from "~icons/mdi/wall";
  import IconDoor from "~icons/mdi/door";
  import WallsSection from "./WallsSection.svelte";
  import { engine } from "../../lib/engine.svelte";
  import { has, t } from "../../lib/i18n";
  import { call, onEngine } from "../../lib/rpc";
  import {
    button,
    check,
    heading,
    input,
    muted,
    range,
    small,
  } from "../common/classes";
  import Tip from "../common/Tip.svelte";

  const s = $derived(engine.state);
  const b = $derived((s.brush ?? {}) as Record<string, any>);
  const active = $derived(s.tool === "terrain");
  const set = (v: Record<string, unknown>) => call("set_brush", v, true);

  // the brush is on while the tab is open on the ground (left: off)
  onMount(() => {
    if (
      part === "ground" &&
      engine.state.document.open &&
      engine.state.tool !== "terrain"
    )
      void call("start_terrain_brush");
    return () => {
      if (engine.state.tool === "terrain") void call("stop_terrain_brush");
    };
  });
  // a tool chosen: the brush on with it
  function tool(mode: string) {
    if (!active) void call("start_terrain_brush").then(() => set({ mode }));
    else set({ mode });
  }
  // the ground, the walls or the doors: the brush off while walls and doors are built
  function show(p: "ground" | "walls" | "doors") {
    part = p;
    if (p !== "ground" && engine.state.tool === "terrain")
      void call("stop_terrain_brush");
    if (p === "ground") {
      if (engine.state.tool === "build") void call("stop_build");
      void call("start_terrain_brush");
    }
  }
  const parts: ["ground" | "walls" | "doors", Component][] = [
    ["ground", IconGround],
    ["walls", IconWalls],
    ["doors", IconDoor],
  ];

  const tools: [string, Component][] = [
    ["paint", IconBrush],
    ["raise", IconRaise],
    ["dig", IconDig],
    ["smooth", IconSmooth],
    ["flatten", IconFlatten],
    ["erase", IconErase],
  ];

  // ---- the level: the game's levels with decor of their own, by zone (data/jak3/level_zones.json)
  const zones = [
    "slums",
    "port",
    "industrial",
    "streets",
    "forest",
    "interiors",
    "haven_far",
    "sewers",
    "mine",
    "temple",
    "spargus",
    "arena",
    "desert",
    "palace",
    "volcano",
    "catacombs",
    "ruins",
    "factory",
    "metalhead",
    "precursor",
    "test",
  ];
  type Level = { name: string; listed: boolean; zone: string };
  let levels = $state<Level[]>([]);
  const libraryRoot = $derived(s.library_root as string);
  $effect(() => {
    void libraryRoot;
    call<{ levels: Level[] }>("list_levels", {}, true).then(
      (r) => (levels = (r?.levels ?? []).filter((l) => l.listed && l.zone)),
    );
  });
  const level = $derived((b.style_level as string) ?? "");
  const zoneOf = (l: string) => levels.find((x) => x.name === l)?.zone ?? "";
  const zoneLabel = (z: string) =>
    has(`level_zone.${z}`) ? t(`level_zone.${z}`) : z;
  const grouped = $derived.by(() => {
    const f = filter.toLowerCase();
    const matches = (l: Level, z: string) =>
      !f ||
      l.name.includes(f) ||
      zoneLabel(z).toLowerCase().includes(f) ||
      !!grounds[l.name]?.grounds?.some((g) => g.name.includes(f));
    return zones
      .map((z) => ({
        zone: z,
        levels: levels.filter((l) => l.zone === z && matches(l, z)),
      }))
      .filter((g) => g.levels.length);
  });

  // ---- the grounds of a zone's levels, read once it is opened (asked again while read)
  async function readGrounds(l: string) {
    grounds[l] =
      (await call<Grounds>("terrain_ground", { level: l }, true)) ?? null;
  }
  $effect(() => {
    for (const g of grouped)
      if (openZones[g.zone])
        for (const l of g.levels)
          if (!(l.name in grounds)) {
            grounds[l.name] = { reading: true };
            void readGrounds(l.name);
          }
  });
  onMount(() =>
    onEngine<any>("jle:changed", () => {
      for (const [l, g] of Object.entries(grounds))
        if (g?.reading) void readGrounds(l);
    }),
  );
  // the zone of the ground chosen, open at first
  let seeded = false;
  $effect(() => {
    if (!seeded && level && levels.length) {
      seeded = true;
      openZones[zoneOf(level)] = true;
    }
  });
  // the ground chosen: its level's, its texture (none given: the level's first)
  const chosen = (l: string, tex: string, i: number) =>
    level === l && (b.floor_texture ? b.floor_texture === tex : i === 0);
  function choose(l: string, tex: string) {
    void set({ style_level: l, floor_texture: tex });
    if (!active) void call("start_terrain_brush");
  }

  const log = Math.log;
  const strong = $derived(
    ["raise", "dig", "smooth", "flatten"].includes(b.mode),
  );
</script>

{#snippet slider(
  key: string,
  value: number,
  lo: number,
  hi: number,
  shown: string,
  logarithmic: boolean,
  apply: (v: number) => void,
  tip?: string,
)}
  <label class="flex items-center gap-2 text-xs">
    <span class="w-20 shrink-0 text-neutral-400">{t(key)}</span>
    <input
      type="range"
      class={range}
      min={logarithmic ? log(lo) : lo}
      max={logarithmic ? log(hi) : hi}
      step={logarithmic ? 0.01 : (hi - lo) / 100}
      value={logarithmic ? log(value) : value}
      oninput={(e) => {
        const v = +(e.currentTarget as HTMLInputElement).value;
        apply(logarithmic ? Math.exp(v) : v);
      }}
    />
    <span class="w-12 shrink-0 text-right text-neutral-300">{shown}</span>
  </label>
  {#if tip}<Tip text={t(tip)} />{/if}
{/snippet}

<div class="flex flex-col gap-1.5 p-3 text-sm">
  {#if !s.document.open}
    <p class="text-neutral-300">{t("build.no_document")}</p>
  {:else}
    <!-- the ground (the brush), the walls (drawn with the mouse), the doors (put in a wall) -->
    <div class="grid grid-cols-3 gap-1.5">
      {#each parts as [p, Icon] (p)}
        <button
          class="flex items-center justify-center gap-1.5 rounded border px-1.5 py-1.5 {part ===
          p
            ? 'border-orange-500 bg-orange-500/15 text-orange-200'
            : 'border-[#2a2a2a] bg-[#0b0b0b] text-neutral-300 hover:border-[#3a3a3a]'}"
          aria-pressed={part === p}
          onclick={() => show(p)}
        >
          <Icon class="text-base" />{t(`terrain.part.${p}`)}
        </button>
        <Tip text={t(`terrain.part.${p}.tip`)} />
      {/each}
    </div>
    {#if part === "walls"}
      <WallsSection />
    {:else if part === "doors"}
      <WallsSection doors />
    {:else}
      <!-- the grounds of the game's levels, by zone: a picture and its texture's name each -->
      <h3 class={heading}>{t("terrain.panel.level")}</h3>
      <Tip text={t("terrain.panel.level.tip")} />
      <input
        class={input}
        placeholder={t("terrain.panel.filter")}
        bind:value={filter}
      />
      <div
        class="flex max-h-[45vh] flex-col overflow-y-auto rounded border border-white/5 bg-[#0b0b0b] py-1"
      >
        {#each grouped as g (g.zone)}
          <details class="px-1" bind:open={openZones[g.zone]}>
            <summary
              class="cursor-pointer rounded px-1 py-0.5 text-neutral-200 hover:bg-white/5"
              >{zoneLabel(g.zone)}
              <span class="text-xs text-neutral-500">{g.levels.length}</span
              ></summary
            >
            {#each g.levels as l (l.name)}
              {@const gr = grounds[l.name]}
              <p class="mt-1 px-1 text-[11px] text-neutral-500">{l.name}</p>
              {#if gr?.grounds?.length}
                <div class="grid grid-cols-3 gap-1 px-1">
                  {#each gr.grounds as p, i (p.name)}
                    <button
                      class="flex flex-col items-center gap-0.5 rounded border p-1 text-center {chosen(
                        l.name,
                        p.name,
                        i,
                      )
                        ? 'border-orange-500 bg-orange-500/15'
                        : 'border-[#2a2a2a] hover:border-[#3a3a3a]'}"
                      title={p.name}
                      aria-pressed={chosen(l.name, p.name, i)}
                      onclick={() => choose(l.name, p.name)}
                    >
                      <canvas
                        class="size-12 rounded bg-black"
                        width="48"
                        height="48"
                        use:thumb={p}
                      ></canvas>
                      <span
                        class="line-clamp-2 text-[10px] break-all text-neutral-300"
                        >{p.name}</span
                      >
                    </button>
                  {/each}
                </div>
              {:else if !gr || gr.reading}
                <p class="{muted} px-1">{t("build.style.reading")}</p>
              {:else}
                <p class="px-1 text-xs text-amber-300">
                  {t("build.style.none")}
                </p>
              {/if}
            {/each}
          </details>
        {/each}
      </div>

      <!-- the tools -->
      <h3 class={heading}>{t("terrain.panel.tools")}</h3>
      <div class="grid grid-cols-6 gap-1">
        {#each tools as [mode, Icon] (mode)}
          <button
            class="flex h-10 items-center justify-center rounded border text-xl {active &&
            b.mode === mode
              ? 'border-orange-500 bg-orange-500/15 text-orange-300'
              : 'border-[#2a2a2a] bg-[#0b0b0b] text-neutral-300 hover:border-[#3a3a3a]'}"
            aria-label={t(`terrain.mode.${mode}`)}
            onclick={() => tool(mode)}
          >
            <Icon />
          </button>
          <Tip text={t(`terrain.mode.${mode}.tip`)} />
        {/each}
      </div>
      <p class={muted}>
        {active ? t(`terrain.panel.how.${b.mode}`) : t("terrain.panel.off")}
      </p>
      {@render slider(
        "terrain.size",
        b.size ?? 4,
        0.5,
        64,
        `${(b.size ?? 4).toFixed(1)} m`,
        true,
        (v) => set({ size: v }),
        "terrain.size.tip",
      )}
      {#if strong}
        {@render slider(
          "terrain.strength",
          b.strength ?? 3,
          0.1,
          20,
          (b.strength ?? 3).toFixed(1),
          true,
          (v) => set({ strength: v }),
          "terrain.strength.tip",
        )}
      {/if}

      <!-- the rest, folded -->
      <details class="mt-2">
        <summary class="cursor-pointer text-xs font-semibold text-neutral-400"
          >{t("terrain.panel.more")}</summary
        >
        <div class="mt-1.5 flex flex-col gap-1.5">
          <label class="flex items-center gap-1.5 text-xs">
            <input
              type="checkbox"
              class={check}
              checked={!!b.relief}
              onchange={(e) =>
                set({ relief: (e.currentTarget as HTMLInputElement).checked })}
            />
            {t("terrain.relief")}
          </label>
          <Tip text={t("terrain.relief.tip")} />
          <label class="flex items-center gap-1.5 text-xs">
            <input
              type="checkbox"
              class={check}
              checked={!!b.magnet}
              onchange={(e) =>
                set({ magnet: (e.currentTarget as HTMLInputElement).checked })}
            />
            {t("terrain.magnet")}
          </label>
          <Tip text={t("terrain.magnet.tip")} />
          {#if b.node}
            <button
              class="{small} self-start"
              onclick={() => call("terrain_start_new")}
              >{t("terrain.start_new")}</button
            >
            <Tip text={t("terrain.start_new.tip")} />
          {:else}
            {@render slider(
              "terrain.cell",
              b.cell ?? 1,
              0.5,
              4,
              `${(b.cell ?? 1).toFixed(1)} m`,
              false,
              (v) => set({ cell: v }),
              "terrain.cell.tip",
            )}
          {/if}
          <!-- hills made at once where the brush is -->
          <p class="mt-1 text-xs font-semibold text-neutral-300">
            {t("terrain.generate")}
          </p>
          {@render slider(
            "terrain.generate.size",
            b.gen_size?.[0] ?? 64,
            8,
            512,
            `${Math.round(b.gen_size?.[0] ?? 64)} m`,
            true,
            (v) => set({ gen_size: [v, v] }),
          )}
          {@render slider(
            "terrain.generate.hills",
            b.hills ?? 12,
            0,
            80,
            `${(b.hills ?? 12).toFixed(0)} m`,
            false,
            (v) => set({ hills: v }),
          )}
          <button
            class="{button} w-full"
            disabled={!level}
            onclick={() => call("terrain_generate")}
            >{t("terrain.generate.go")}</button
          >
          <Tip text={t("terrain.generate.tip")} />
        </div>
      </details>
    {/if}
  {/if}
</div>
