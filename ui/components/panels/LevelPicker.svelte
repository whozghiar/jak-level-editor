<script lang="ts">
  // The level of the project the Gameplay and Zones tabs work on (set_target_level): the document's
  // own level, each level added or linked (C: a level of yours, J3/J2/J1: the game's). What is
  // created goes into it, the lists show its elements. With `replaces`, a level of yours chooses
  // the level of the game it replaces (ctyrenew in place of ctysluma: set_level_replaces).
  import { engine } from "../../lib/engine.svelte";
  import { t } from "../../lib/i18n";
  import { call } from "../../lib/rpc";
  import { heading } from "../common/classes";
  import Dropdown from "../common/Dropdown.svelte";
  import GameMark, { levelName } from "../common/GameMark.svelte";
  import Tip from "../common/Tip.svelte";

  let { replaces = false }: { replaces?: boolean } = $props();

  type DocLevel = {
    name: string;
    role: string;
    group: number;
    reference: boolean;
    project: string;
    replaces: string;
  };
  const s = $derived(engine.state);
  // a project's own file holds no level of its own: its levels alone
  const isProject = $derived(!!s.document.project);
  const levels = $derived<DocLevel[]>(
    ((s.levels?.document ?? []) as DocLevel[]).filter(
      (l) =>
        (l.role === "main" && !isProject) ||
        (l.role === "added" && !l.reference),
    ),
  );
  const target = $derived<number>(s.document.target_level ?? 0);
  const chosen = $derived(levels.find((l) => l.group === target) ?? levels[0]);
  // the engine places into the level shown
  $effect(() => {
    if (chosen && chosen.group !== target)
      call("set_target_level", { group: chosen.group });
  });
  // a level's name as the lists show it: yours by their project's name
  const label = (l: DocLevel) =>
    l.project || levelName(l.role === "main" ? s.document.level : l.name);
  const mark = (l: DocLevel) => (l.project ? "custom" : undefined);

  // the game's levels it may replace (the Replace section's list)
  let choices = $state<string[]>([]);
  $effect(() => {
    void [chosen?.group, s.document.level];
    if (!replaces) return;
    call<{ levels: string[] } | null>("replace_info", {}, true).then(
      (r) => (choices = r?.levels ?? []),
    );
  });
  const own = $derived(!!chosen && (chosen.group === 0 || !!chosen.project));
</script>

<h3 class={heading}>{t("project.level")}</h3>
<Tip text={t("project.level.tip")} />
<Dropdown
  items={levels.map((l) => ({ label: label(l), value: String(l.group) }))}
  value={String(chosen?.group ?? 0)}
  label={chosen ? label(chosen) : ""}
  onselect={(g) => call("set_target_level", { group: +g })}
/>
{#if chosen}
  <p class="mt-1 flex items-center gap-1.5 text-xs text-neutral-400">
    <GameMark
      game={mark(chosen)}
      level={chosen.role === "main" ? s.document.level : chosen.name}
    />
    {#if chosen.replaces}{t(
        "project.replaces",
        chosen.replaces,
      )}{:else if chosen.project}{t("project.own_level")}{:else}{t(
        "project.game_level",
      )}{/if}
  </p>
{/if}
{#if replaces && chosen && own}
  <div class="mt-1.5 flex items-center gap-1.5 text-sm">
    <span class="shrink-0 text-neutral-400">{t("project.replaces.label")}</span>
    <div class="min-w-0 flex-1">
      <Dropdown
        items={[
          { label: t("replace.none_chosen"), value: "" },
          ...[...new Set([chosen.replaces, ...choices].filter(Boolean))].map(
            (l) => ({ label: l, value: l }),
          ),
        ]}
        value={chosen.replaces}
        label={chosen.replaces || t("replace.none_chosen")}
        onselect={(l) =>
          call("set_level_replaces", { group: chosen.group, level: l })}
      />
    </div>
    <Tip text={t("project.replaces.tip")} />
  </div>
{/if}
