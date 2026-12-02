<script lang="ts" module>
  // kept while the tab is closed (the C++ panel's statics)
  let game = $state(""); // "" Jak 3's, "jak2", "jak1"
  let level = $state("");
  let category = $state("");
  let search = $state("");
  let zone = $state("");
  let customSearch = $state("");
  let gameOpen = $state(true);
  let customOpen = $state(true);
  let mineOpen = $state(true);
</script>

<script lang="ts">
  // The Prefabs tab (ui_prefabs_panel, panels.cpp): the game's prefabs (its assemblies, baked from
  // the extracted levels by the recipes of data/prefabs/, <prefabs>/game/), by game, level, type and name; the custom
  // ones (new prefabs in a level's style, <prefabs>/custom/), by zone; the user's own, made of the
  // selection. A click places copies (then a click in the view), a drag into the view places one;
  // the user's can be deleted.
  import IconDown from "~icons/mdi/chevron-down";
  import IconRight from "~icons/mdi/chevron-right";
  import { engine } from "../../lib/engine.svelte";
  import { gameName } from "../../lib/games";
  import { has, t } from "../../lib/i18n";
  import { call } from "../../lib/rpc";
  import { windows } from "../../lib/windows.svelte";
  import { check, input, muted, primary } from "../common/classes";
  import Dropdown from "../common/Dropdown.svelte";
  import { panelDrag } from "../common/panelDrag";
  import Tip from "../common/Tip.svelte";
  import Thumb from "./Thumb.svelte";
  import ThumbGrid from "./ThumbGrid.svelte";

  type Prefab = {
    name: string;
    path: string;
    mtime: number;
    kind: string;
    category: string;
    description: string;
    game: string;
    level: string;
  };

  const s = $derived(engine.state);
  let list = $state<{
    folder: string;
    mine: Prefab[];
    game: Prefab[];
    custom: Prefab[];
    library: boolean;
    // the recipes being baked from the user's games, those waiting for a game not extracted
    baking: { done: number; total: number } | null;
    waiting: { count: number; games: string[] };
  } | null>(null);
  let asked = 0;
  // back from another program (Blender exported a prefab): the folder read again
  let focused = $state(0);
  // (a value: the effect runs again when it changes, not at each state the engine sends)
  const listKey = $derived(
    JSON.stringify([s.catalog?.epoch, s.library_root, focused]),
  );
  $effect(() => {
    void listKey;
    const n = ++asked;
    call("prefabs", {}, true).then((r) => {
      if (n === asked) list = r ?? null;
    });
  });

  const matches = (p: Prefab, f: string) =>
    !f ||
    p.name.toLowerCase().includes(f) ||
    p.description.toLowerCase().includes(f);

  // the game's: Jak 3's, Jak II's or Jak 1's (those the library has), a level, a type, a search
  const gameNames: Record<string, string> = {
    "": "Jak 3",
    jak2: "Jak II",
    jak1: "Jak 1",
  };
  const games = $derived(
    Object.keys(gameNames).filter((g) =>
      (list?.game ?? []).some((p) => p.game === g),
    ),
  );
  const chosenGame = $derived(games.includes(game) ? game : (games[0] ?? ""));
  const ofGame = $derived(
    (list?.game ?? []).filter((p) => p.game === chosenGame),
  );
  const levels = $derived([...new Set(ofGame.map((p) => p.level))].sort());
  const chosenLevel = $derived(levels.includes(level) ? level : "");
  const categories = $derived([
    ...new Set(
      ofGame
        .filter((p) => !chosenLevel || p.level === chosenLevel)
        .map((p) => p.category),
    ),
  ]);
  const chosenCategory = $derived(
    categories.includes(category) ? category : "",
  );
  const shown = $derived.by(() => {
    const f = search.toLowerCase();
    return ofGame.filter(
      (p) =>
        (!chosenLevel || p.level === chosenLevel) &&
        (!chosenCategory || p.category === chosenCategory) &&
        matches(p, f),
    );
  });
  const typeName = (c: string) =>
    has(`prefabs.type.${c}`) ? t(`prefabs.type.${c}`) : c;

  // the custom ones: a zone (the game and level that inspired them), a search
  const zones = $derived(
    [...new Set((list?.custom ?? []).map((p) => p.category))].sort(),
  );
  const chosenZone = $derived(zones.includes(zone) ? zone : "");
  const zoneName = (z: string) =>
    has(`prefabs.zone.${z}`) ? t(`prefabs.zone.${z}`) : z;
  const customShown = $derived.by(() => {
    const f = customSearch.toLowerCase();
    return (list?.custom ?? []).filter(
      (p) => (!chosenZone || p.category === chosenZone) && matches(p, f),
    );
  });

  const pl = $derived(s.tool === "place" ? s.placement : null);
  const place = (p: Prefab, once: boolean) =>
    call("start_prefab_placement", { path: p.path, name: p.name, once });
  const req = (p: Prefab) => ({
    kind: "model" as const,
    path: p.path,
    stamp: p.mtime,
  });

  // the user's prefab's menu (right click)
  let menu = $state<{ p: Prefab; x: number; y: number } | null>(null);
  function remove(p: Prefab) {
    menu = null;
    call("delete_prefab", { path: p.path });
  }
</script>

<!-- Esc closes the menu (before the editor's key: select nothing); back in the window, the list
     read again -->
<svelte:window
  onfocus={() => focused++}
  onpointerdown={(e) =>
    menu &&
    !(e.target as HTMLElement).closest?.(".prefab-menu") &&
    (menu = null)}
  onkeydowncapture={(e) =>
    menu && e.key === "Escape" && (e.preventDefault(), (menu = null))}
/>

{#snippet cellBody(p: Prefab)}
  <div
    class="rounded border p-[2px] {pl?.path === p.path
      ? 'border-orange-500 bg-orange-500/25'
      : 'border-white/5 bg-[#0b0b0b] hover:border-white/25'}"
  >
    <Thumb req={req(p)} size={96} />
  </div>
  <p class="truncate text-center text-[11px] leading-4 text-neutral-300">
    {p.name}
  </p>
{/snippet}

{#snippet placeable(p: Prefab, tip: string)}
  <button
    class="block w-full"
    onclick={() => place(p, false)}
    onpointerdown={(e) => panelDrag(e, p.name, () => void place(p, true))}
  >
    {@render cellBody(p)}
  </button>
  <Tip text={tip} placement="right" />
{/snippet}

{#snippet header(open: boolean, key: string, toggle: () => void, guide: string)}
  <button
    class="flex w-full items-center gap-1 rounded bg-white/5 px-2 py-1 text-left font-semibold text-neutral-200 hover:bg-white/10"
    onclick={toggle}
  >
    {#if open}<IconDown />{:else}<IconRight />{/if}
    {t(key)}
  </button>
  <Tip {guide} />
{/snippet}

<div class="flex h-full flex-col gap-2 p-3 text-sm">
  {#if !list?.folder}
    <p class="text-neutral-300">{t("prefabs.no_library")}</p>
  {:else}
    {#if list.baking}
      <p class={muted}>
        {t("prefabs.baking", list.baking.done, list.baking.total)}
      </p>
    {/if}
    {#if list.waiting?.count}
      <p class={muted}>
        {t(
          "prefabs.waiting",
          list.waiting.count,
          list.waiting.games.map(gameName).join(", "),
        )}
      </p>
    {/if}
    <!-- the game's: its assemblies, made from the extracted levels by their recipes -->
    {@render header(
      gameOpen,
      "prefabs.game",
      () => (gameOpen = !gameOpen),
      "game_prefabs",
    )}
    {#if gameOpen}
      {#if !list.game.length}
        <p class={muted}>{t("prefabs.game.empty")}</p>
      {/if}
      {#if games.length > 1}
        <div class="flex items-center gap-3">
          <span class="text-neutral-400">{t("catalog.game")}</span>
          {#each games as g (g)}
            <label class="flex cursor-pointer items-center gap-1.5">
              <input
                type="radio"
                class={check}
                name="prefab-game"
                checked={chosenGame === g}
                onchange={() => ((game = g), (level = category = ""))}
              />
              {gameNames[g]}
            </label>
          {/each}
        </div>
      {/if}
      {#if levels.length}
        <Dropdown
          items={[
            { label: t("catalog.all_levels"), value: "" },
            ...levels.map((l) => ({ label: l, value: l })),
          ]}
          value={chosenLevel}
          label={chosenLevel || t("catalog.all_levels")}
          filter={t("catalog.filter")}
          onselect={(v) => (level = v)}
        />
      {/if}
      {#if categories.length}
        <Dropdown
          items={[
            { label: t("prefabs.game.all"), value: "" },
            ...categories.map((c) => ({ label: typeName(c), value: c })),
          ]}
          value={chosenCategory}
          label={chosenCategory
            ? typeName(chosenCategory)
            : t("prefabs.game.all")}
          onselect={(v) => (category = v)}
        />
      {/if}
      <input
        class={input}
        placeholder={t("prefabs.search")}
        bind:value={search}
      />
      <p class={muted}>{t("catalog.count", shown.length, ofGame.length)}</p>
      <ThumbGrid
        items={shown}
        size={96}
        height={customOpen || mineOpen ? 330 : undefined}
        reset={[chosenGame, chosenLevel, chosenCategory, search]}
      >
        {#snippet cell(p: Prefab)}
          {@render placeable(
            p,
            [
              p.name,
              `${typeName(p.category)} - ${p.game ? `${gameNames[p.game] ?? p.game}, ` : ""}${p.level}`,
              p.description,
              t("prefabs.cell_tip"),
            ]
              .filter(Boolean)
              .join("\n"),
          )}
        {/snippet}
      </ThumbGrid>
    {/if}

    <!-- the custom ones: new prefabs in a level's style, by zone -->
    {@render header(
      customOpen,
      "prefabs.custom",
      () => (customOpen = !customOpen),
      "custom_prefabs",
    )}
    {#if customOpen}
      {#if !list.custom.length}
        <p class={muted}>{t("prefabs.custom.empty")}</p>
      {:else}
        <Dropdown
          items={[
            { label: t("prefabs.custom.all"), value: "" },
            ...zones.map((z) => ({ label: zoneName(z), value: z })),
          ]}
          value={chosenZone}
          label={chosenZone ? zoneName(chosenZone) : t("prefabs.custom.all")}
          onselect={(v) => (zone = v)}
        />
        <input
          class={input}
          placeholder={t("prefabs.search")}
          bind:value={customSearch}
        />
        <p class={muted}>
          {t("catalog.count", customShown.length, list.custom.length)}
        </p>
        <ThumbGrid
          items={customShown}
          size={96}
          height={mineOpen ? 330 : undefined}
          reset={[chosenZone, customSearch]}
        >
          {#snippet cell(p: Prefab)}
            {@render placeable(
              p,
              [
                p.name,
                zoneName(p.category),
                p.description,
                t("prefabs.cell_tip"),
              ]
                .filter(Boolean)
                .join("\n"),
            )}
          {/snippet}
        </ThumbGrid>
      {/if}
    {/if}

    <!-- the user's own -->
    {@render header(
      mineOpen,
      "prefabs.mine",
      () => (mineOpen = !mineOpen),
      "prefab",
    )}
    {#if mineOpen}
      <span class="block">
        <button
          class="{primary} w-full py-2"
          disabled={!s.selection.count}
          onclick={() => windows.open("new_prefab")}
        >
          {t("prefabs.create")}
        </button>
      </span>
      <Tip text={t("prefabs.create.tip")} />
      {#if !list.mine.length}<p class={muted}>{t("prefabs.empty")}</p>{/if}
      <ThumbGrid items={list.mine} size={96}>
        {#snippet cell(p: Prefab)}
          <button
            class="block w-full"
            onclick={() => place(p, false)}
            onpointerdown={(e) =>
              panelDrag(e, p.name, () => void place(p, true))}
            oncontextmenu={(e) => (
              e.preventDefault(),
              (menu = { p, x: e.clientX, y: e.clientY })
            )}
          >
            {@render cellBody(p)}
          </button>
          <Tip text={`${p.name}\n${t("prefabs.cell_tip")}`} placement="right" />
        {/snippet}
      </ThumbGrid>
    {/if}
  {/if}
</div>

{#if menu}
  {@const p = menu.p}
  <div
    class="prefab-menu fixed z-[95] min-w-44 rounded-md border border-white/10 bg-[#101010] py-1 text-sm shadow-xl shadow-black/60"
    style:left="{menu.x}px"
    style:top="{menu.y}px"
  >
    <p class="px-3 py-1 text-xs text-neutral-500">{p.name}</p>
    <button
      class="block w-full px-3 py-1 text-left hover:bg-white/10"
      onclick={() => ((menu = null), place(p, false))}
      >{t("prefabs.place")}</button
    >
    <button
      class="block w-full px-3 py-1 text-left text-red-300 hover:bg-white/10"
      onclick={() => remove(p)}>{t("prefabs.delete")}</button
    >
  </div>
{/if}
