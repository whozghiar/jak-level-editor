<script lang="ts" module>
  // kept while the tab is closed (the C++ App's m_levels_filter, m_levels_jak2, m_selected_level):
  // the game whose levels are listed, "jak3", "jak2" or "jak1", or "custom": the user's projects
  let filter = $state("");
  let game = $state("jak3");
  // the game the level is made for, last followed (`game` follows it when it changes)
  let followed = "";
  let selected = $state("");
  // Custom: the projects unfolded
  let unfolded = $state<Record<string, boolean>>({});
</script>

<script lang="ts">
  // The Levels tab (ui_levels_panel, panels.cpp): the levels of the library (Jak 3's, or Jak II's
  // or Jak 1's once extracted: their decor brought into Jak 3), each named with its game's mark
  // (J3, J2, J1), one loaded or added to the document at its place in the game's world; or the
  // user's own levels: the projects (a folder each, its levels inside, unfolded to show them: a
  // project opened whole, or one of its levels alone), then the levels in no project; a project
  // made, a level made in one; below, the document's own levels and settings (DocumentLevels).
  import IconChevronDown from "~icons/mdi/chevron-down";
  import IconChevronRight from "~icons/mdi/chevron-right";
  import IconFolder from "~icons/mdi/folder-outline";
  import IconFolderOpen from "~icons/mdi/folder-open-outline";
  import IconFolderPlus from "~icons/mdi/folder-plus-outline";
  import IconLevelPlus from "~icons/mdi/file-plus-outline";
  import IconOpen from "~icons/mdi/open-in-app";
  import { confirmDiscard } from "../../lib/actions.svelte";
  import { engine } from "../../lib/engine.svelte";
  import { t } from "../../lib/i18n";
  import { call } from "../../lib/rpc";
  import { windows } from "../../lib/windows.svelte";
  import {
    button,
    check,
    input,
    muted,
    primary,
    small,
  } from "../common/classes";
  import Jak2Missing from "../common/Jak2Missing.svelte";
  import Tip from "../common/Tip.svelte";
  import GameMark from "../common/GameMark.svelte";
  import DocumentLevels from "./DocumentLevels.svelte";
  import Thumb from "./Thumb.svelte";

  type Level = {
    name: string;
    dgo: string;
    listed: boolean;
    background: string;
    mtime: number;
    in_document: "open" | "added" | "companion" | "";
    // a project's file: its name ("" a level)
    project?: string;
  };

  const s = $derived(engine.state);
  // the game: Jak 3's levels, or Jak II's / Jak 1's (their decor brought into Jak 3) once extracted
  // (a derived: the Custom label follows the language when it changes)
  const games = $derived([
    { id: "jak3", name: "Jak 3" },
    { id: "jak2", name: "Jak II" },
    { id: "jak1", name: "Jak 1" },
    { id: "custom", name: t("levels.custom") },
  ]);
  const available = (g: string) =>
    g === "jak3" ||
    g === "custom" ||
    (g === "jak2" ? !!s.jak2_available : !!s.jak1_available);
  // the levels of the game the level is made for (the window at the start, the Game menu), until
  // another one is chosen here
  const madeFor = $derived(s.document.open ? s.document.game : s.default_game);
  $effect(() => {
    if (madeFor !== followed) {
      followed = madeFor;
      game = madeFor;
    }
  });
  const custom = $derived(game === "custom");
  const other = $derived(game !== "jak3" && !custom && available(game));
  const listed = $derived(available(game) ? game : "jak3");
  const opening = $derived(!!s.levels?.opening);
  const adding = $derived(!!s.levels?.adding);
  const loading = $derived(opening || adding);

  let levels = $state<Level[]>([]);
  // Custom: the projects' files (their levels are in `levels`, under the project's folder: dgo)
  let projectFiles = $state<Level[]>([]);
  let asked = 0;
  // read again when the game, the library or the document's levels change (the marks)
  // (a value: the effect runs again when it changes, not at each state the engine sends)
  const listKey = $derived(
    JSON.stringify([s.library_root, s.library_empty, s.levels?.document]),
  );
  $effect(() => {
    const args = { game: listed };
    void listKey;
    const n = ++asked;
    const what = listed === "custom" ? "list_projects" : "list_levels";
    call<{ levels: Level[] }>(what, args, true).then((r) => {
      if (r && n === asked) {
        levels = r.levels.filter((l) => l.listed && !l.project);
        projectFiles = r.levels.filter((l) => l.project);
      }
    });
  });

  const shown = $derived.by(() => {
    const f = filter.toLowerCase();
    return levels.filter(
      (l) => !f || l.name.includes(f) || l.dgo.toLowerCase().includes(f),
    );
  });
  const chosen = $derived(levels.find((l) => l.name === selected));

  // Custom: the projects (a folder of levels, its file when it has one), then the levels in none
  type Project = {
    folder: string;
    title: string;
    file: string;
    levels: Level[];
  };
  const projects = $derived.by(() => {
    const out = new Map<string, Project>();
    for (const p of projectFiles)
      out.set(p.name, {
        folder: p.name,
        title: p.project ?? p.name,
        file: p.background,
        levels: [],
      });
    for (const l of shown)
      if (l.dgo) {
        if (!out.has(l.dgo))
          out.set(l.dgo, { folder: l.dgo, title: l.dgo, file: "", levels: [] });
        out.get(l.dgo)!.levels.push(l);
      }
    return [...out.values()].sort((a, b) => a.title.localeCompare(b.title));
  });
  const orphans = $derived(shown.filter((l) => !l.dgo));
  const openProject = (p: Project) =>
    confirmDiscard(() => void call("open_project_file", { path: p.file }));
  const newLevelIn = (p: Project) =>
    confirmDiscard(() =>
      windows.open("new_level", { mode: "level", project: p.file }),
    );

  function load(l: Level) {
    if (custom)
      return confirmDiscard(
        () => void call("open_project_file", { path: l.background }),
      );
    const args = { name: l.name, game: listed };
    confirmDiscard(() => void call("open_level", args));
  }
  function add(l: Level) {
    if (custom) void call("add_project", { path: l.background });
    else void call("add_level", { name: l.name, game: listed });
  }
</script>

{#snippet row(l: Level, inside: boolean)}
  <button
    class="flex w-full items-center gap-2 py-0.5 pr-2 text-left {inside
      ? 'pl-8'
      : 'pl-2'} {l.name === selected
      ? 'bg-orange-500/20 text-white'
      : 'text-neutral-200 hover:bg-white/5'}"
    onclick={() => (selected = l.name)}
    ondblclick={() => !loading && load(l)}
  >
    <GameMark game="custom" />
    <span class="min-w-0 truncate">{l.name}</span>
    {#if l.in_document === "open"}
      <span class="ml-auto shrink-0 text-xs text-green-400"
        >{t("levels.open_mark")}</span
      >
    {:else if l.in_document}
      <span class="ml-auto shrink-0 text-xs text-sky-400"
        >{t("levels.added_mark")}</span
      >
    {/if}
  </button>
{/snippet}

<div class="flex flex-col gap-2 p-3 text-sm">
  {#if s.library_empty}
    <p class="text-neutral-300">{t("levels.no_library")}</p>
    <button class="{primary} py-2.5" onclick={() => windows.open("extract")}
      >{t("levels.extract")}</button
    >
    {#if s.library_root}
      <p class="mt-2 {muted}">{t("levels.folder_empty")}</p>
      <p class="text-xs break-all text-neutral-300">{s.library_root}</p>
    {/if}
  {:else}
    <div class="flex items-center gap-3">
      <span class="text-neutral-400">{t("levels.of")}</span>
      {#each games as g (g.id)}
        <label class="flex cursor-pointer items-center gap-1.5">
          <input
            type="radio"
            class={check}
            name="levels-game"
            checked={game === g.id}
            onchange={() => (game = g.id)}
          />
          {g.name}
        </label>
      {/each}
    </div>
    <Tip
      text={t(
        custom
          ? "levels.custom.tip"
          : game === "jak1"
            ? "levels.jak1.tip"
            : "levels.jak2.tip",
      )}
    />
    {#if !available(game)}
      <Jak2Missing {game} />
    {:else}
      <input
        class={input}
        placeholder={t("levels.filter")}
        bind:value={filter}
      />
      <p class={muted}>{t("levels.count", shown.length, levels.length)}</p>

      {#if custom}
        <div class="flex items-center gap-1.5">
          <button
            class="{small} flex items-center gap-1"
            onclick={() => windows.open("create_project", { mode: "folder" })}
            ><IconFolderPlus class="text-amber-400" />{t(
              "projects.new_folder",
            )}</button
          >
          <Tip text={t("projects.new_folder.tip")} />
        </div>
      {/if}
      <div
        class="h-[38vh] min-h-40 overflow-y-auto rounded border border-white/5 bg-[#0b0b0b] py-1"
      >
        {#if custom}
          {#each projects as p (p.folder)}
            {@const open = !!unfolded[p.folder] || !!filter}
            <div class="flex items-center gap-1 px-1 py-0.5 hover:bg-white/5">
              <button
                class="flex min-w-0 flex-1 items-center gap-1 text-left"
                onclick={() => (unfolded[p.folder] = !unfolded[p.folder])}
              >
                {#if open}<IconChevronDown class="shrink-0" /><IconFolderOpen
                    class="shrink-0 text-amber-400"
                  />{:else}<IconChevronRight class="shrink-0" /><IconFolder
                    class="shrink-0 text-amber-400"
                  />{/if}
                <span class="truncate font-semibold">{p.title}</span>
                <span class="shrink-0 text-xs text-neutral-500"
                  >{p.levels.length}</span
                >
              </button>
              {#if p.file}
                <span class="inline-flex"
                  ><button
                    class="rounded p-0.5 text-neutral-400 hover:bg-white/10 hover:text-orange-300"
                    aria-label={t("projects.open")}
                    disabled={loading}
                    onclick={() => openProject(p)}><IconOpen /></button
                  ></span
                >
                <Tip text={t("projects.open.tip")} />
                <span class="inline-flex"
                  ><button
                    class="rounded p-0.5 text-neutral-400 hover:bg-white/10 hover:text-orange-300"
                    aria-label={t("projects.new_level")}
                    onclick={() => newLevelIn(p)}><IconLevelPlus /></button
                  ></span
                >
                <Tip text={t("projects.new_level.tip")} />
              {/if}
            </div>
            {#if open}
              {#each p.levels as l (l.name)}{@render row(l, true)}{:else}
                <p class="pl-8 text-xs {muted}">{t("projects.empty")}</p>
              {/each}
            {/if}
          {/each}
          <p class="mt-1 px-2 text-xs font-semibold text-neutral-500 uppercase">
            {t("projects.orphans")}
          </p>
          {#each orphans as l (l.name)}{@render row(l, false)}{:else}
            <p class="px-2 text-xs {muted}">{t("projects.orphans.none")}</p>
          {/each}
        {:else}
          {#each shown as l (l.name)}
            <button
              class="flex w-full items-center gap-2 px-2 py-0.5 text-left {l.name ===
              selected
                ? 'bg-orange-500/20 text-white'
                : 'text-neutral-200 hover:bg-white/5'}"
              onclick={() => (selected = l.name)}
              ondblclick={() => !loading && load(l)}
            >
              <GameMark game={custom ? "custom" : listed} />
              <span class="min-w-0 truncate"
                >{#if l.dgo && custom}<span class="text-neutral-500"
                    >{l.dgo} /
                  </span>{/if}{l.name}</span
              >
              {#if l.in_document === "open"}
                <span class="ml-auto shrink-0 text-xs text-green-400"
                  >{t("levels.open_mark")}</span
                >
              {:else if l.in_document}
                <span class="ml-auto shrink-0 text-xs text-sky-400"
                  >{t("levels.added_mark")}</span
                >
              {:else if !custom}
                <span class="ml-auto shrink-0 truncate text-xs text-neutral-500"
                  >{l.dgo}</span
                >
              {/if}
            </button>
          {:else}
            <p class="px-2 {muted}">{t("levels.none_found")}</p>
          {/each}
        {/if}
      </div>

      <!-- the chosen level: a picture and the button that loads it -->
      {#if chosen}
        <div class="flex items-start gap-3">
          <div class="shrink-0 rounded border border-white/5 bg-[#0b0b0b]">
            <Thumb
              req={{
                kind: "level",
                path: chosen.background,
                stamp: chosen.mtime,
              }}
              size={96}
            />
          </div>
          <div class="min-w-0">
            <p class="flex items-center gap-1.5 truncate font-semibold">
              <GameMark game={custom ? "custom" : listed} />{chosen.name}
            </p>
            <p class={muted}>{chosen.dgo}</p>
          </div>
        </div>
      {/if}
      {#if other}
        <p class={muted}>
          {t(game === "jak1" ? "levels.jak1.note" : "levels.jak2.note")}
        </p>
      {:else if !custom}
        <label class="flex cursor-pointer items-center gap-2 self-start">
          <input
            type="checkbox"
            class={check}
            checked={s.load_actors}
            onchange={(e) =>
              call("set_load_actors", { actors: e.currentTarget.checked })}
          />
          {t("levels.with_actors")}
        </label>
        <Tip text={t("levels.with_actors.tip")} />
      {/if}
      <button
        class="{primary} py-2"
        disabled={!chosen || loading}
        onclick={() => chosen && load(chosen)}
      >
        {t(
          opening
            ? "levels.loading"
            : custom
              ? "levels.custom.open"
              : "levels.load",
        )}
      </button>
      <!-- or add it to the document, at its place in the game's world -->
      <span class="flex">
        <button
          class="{button} flex-1"
          disabled={!chosen ||
            loading ||
            !s.document.open ||
            !!chosen.in_document}
          onclick={() => chosen && add(chosen)}
        >
          {t(adding ? "levels.adding" : "levels.add")}
        </button>
      </span>
      <Tip
        text={t(
          chosen?.in_document
            ? "levels.add.in_document"
            : custom
              ? "levels.custom.add.tip"
              : "levels.add.tip",
        )}
      />
      <button class="{small} self-start" onclick={() => windows.open("extract")}
        >{t("levels.extract_more")}</button
      >
    {/if}
  {/if}
  {#if s.document.open}
    <!-- the level open: its levels, the one of the game it replaces, its haze... -->
    <div class="mt-2 border-t border-white/10 pt-2">
      <DocumentLevels />
    </div>
  {/if}
</div>
