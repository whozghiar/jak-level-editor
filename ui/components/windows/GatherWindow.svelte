<script lang="ts">
  // The levels of the document gathered into a project (DocumentLevels' group icon:
  // gather_into_project): a new project named here, or one of the projects there are; the level
  // open and the levels of yours added to it are moved into its folder and linked into it, the
  // game's levels added left as they are; the document is saved first, then the project opened.
  import { onMount } from "svelte";
  import { engine } from "../../lib/engine.svelte";
  import { t } from "../../lib/i18n";
  import { call, toast } from "../../lib/rpc";
  import { windows } from "../../lib/windows.svelte";
  import { button, check, input, muted, primary } from "../common/classes";
  import Dropdown from "../common/Dropdown.svelte";
  import GameMark, { levelName } from "../common/GameMark.svelte";

  type DocLevel = {
    name: string;
    role: string;
    reference: boolean;
    project: string;
  };
  type Listed = { name: string; project?: string; background: string };
  const s = $derived(engine.state);
  // the levels moved (yours, the one open saved as one if it is the game's), the game's left
  const doc = $derived<DocLevel[]>(
    ((s.levels?.document ?? []) as DocLevel[]).filter(
      (l) => l.role === "main" || (l.role === "added" && !l.reference),
    ),
  );
  const mainName = (l: DocLevel) =>
    l.project || `${levelName(s.document.level)}_custom`;
  const moved = $derived(doc.filter((l) => l.role === "main" || l.project));
  const left = $derived(doc.filter((l) => l.role === "added" && !l.project));

  let projects = $state<Listed[]>([]);
  onMount(async () => {
    const r = await call<{ levels: Listed[] }>("list_projects", {}, true);
    projects = (r?.levels ?? []).filter((l) => l.project);
    if (projects.length) chosen = projects[0].background;
  });
  let fresh = $state(true);
  let name = $state("");
  let chosen = $state("");
  let busy = $state(false);

  async function gather() {
    busy = true;
    try {
      await call(
        "gather_into_project",
        fresh ? { name } : { project: chosen },
      );
      windows.close("gather");
    } catch (e) {
      toast(String(e), "error");
    } finally {
      busy = false;
    }
  }
</script>

<p class="mb-2 text-neutral-300">{t("project.gather.text")}</p>
<div class="mb-2 flex flex-col gap-0.5 rounded border border-white/10 p-2">
  {#each moved as l (l.name)}
    <p class="flex items-center gap-1.5">
      <GameMark game="custom" />{l.role === "main" ? mainName(l) : l.project}
    </p>
  {/each}
  {#each left as l (l.name)}
    <p class="flex items-center gap-1.5 text-neutral-500">
      <GameMark level={l.name} />{levelName(l.name)}
      <span class="text-xs">{t("project.gather.left")}</span>
    </p>
  {/each}
</div>
<label class="flex cursor-pointer items-center gap-2">
  <input type="radio" class={check} checked={fresh} onchange={() => (fresh = true)} />
  {t("project.gather.new")}
</label>
{#if fresh}
  <input
    class="{input} mt-1"
    placeholder={t("project.gather.name")}
    bind:value={name}
  />
{/if}
<label class="mt-2 flex cursor-pointer items-center gap-2">
  <input
    type="radio"
    class={check}
    checked={!fresh}
    disabled={!projects.length}
    onchange={() => (fresh = false)}
  />
  {t("project.gather.existing")}
</label>
{#if !fresh}
  <div class="mt-1">
    <Dropdown
      items={projects.map((p) => ({
        label: p.project ?? p.name,
        value: p.background,
      }))}
      value={chosen}
      label={projects.find((p) => p.background === chosen)?.project ?? ""}
      onselect={(v) => (chosen = v)}
    />
  </div>
{/if}
<p class="mt-2 {muted}">{t("project.gather.saved")}</p>
<div class="mt-4 flex justify-end gap-2">
  <button
    class={primary}
    disabled={busy || (fresh ? !name.trim() : !chosen)}
    onclick={gather}>{t("project.gather.button")}</button
  >
  <button class={button} onclick={() => windows.close("gather")}
    >{t("popup.cancel")}</button
  >
</div>
