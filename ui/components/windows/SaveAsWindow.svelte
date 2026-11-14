<script lang="ts">
  // A name for a folder of <library>/projects (the save popup of ui_windows, panels.cpp), by `mode`:
  // "save" the document's (props { name }: save's ask_name), "project" a new project opened
  // (Projects > New project: new_project), "folder" a new project made apart from the document
  // (Levels > Custom: create_project), "level" a new level made in the project `project` (its
  // file: new_level_in_project). The path it would take and whether something is there already
  // come from the engine (project_save_path), the folder's rules being its own.
  import { onMount } from "svelte";
  import { t } from "../../lib/i18n";
  import { call, toast } from "../../lib/rpc";
  import { windows } from "../../lib/windows.svelte";
  import { button, input, muted, primary } from "../common/classes";

  type Mode = "save" | "project" | "folder" | "level";
  let {
    name: initial = "",
    mode = "save",
    project = "",
  }: { name?: string; mode?: Mode; project?: string } = $props();
  // svelte-ignore state_referenced_locally (one kind of window for its life)
  const id = {
    save: "save_as",
    project: "new_project",
    folder: "create_project",
    level: "new_level",
  }[mode];
  // svelte-ignore state_referenced_locally (the name proposed when it opens)
  let name = $state(initial);
  let field: HTMLInputElement;
  let target = $state({ folder: "", path: "", exists: false });

  onMount(() => {
    field.focus();
    field.select();
  });

  $effect(() => {
    const asked = name;
    call<typeof target>("project_save_path", { name: asked }, true).then(
      (r) => {
        if (!r || asked !== name) return;
        // a level of a project: in the project's folder
        if (mode === "level" && project) {
          const dir = project.replace(/[\\/][^\\/]*$/, "");
          const path = `${dir}/${r.folder}/${r.folder}.glb`;
          target = { ...r, path, exists: false };
        } else target = r;
      },
    );
  });

  async function saveAs() {
    if (!target.folder) return;
    windows.close(id);
    // a failure is logged by the engine (log.save_failed) and shown
    try {
      if (mode === "save") await call("save_project_as", { name });
      else if (mode === "project") await call("new_project", { name });
      else if (mode === "folder") await call("create_project", { name });
      else await call("new_level_in_project", { project, name });
    } catch (e) {
      toast(String(e), "error");
    }
  }
  const texts: Record<Mode, [string, string]> = {
    save: ["save.text", "save.button"],
    project: ["project.new.text", "project.new.button"],
    folder: ["project.new.text", "project.new.button"],
    level: ["project.level_new.text", "project.level_new.button"],
  };
</script>

<p class="mb-3 text-neutral-300">{t(texts[mode][0])}</p>
<label class="flex items-center gap-2">
  <span class="shrink-0 text-neutral-400">{t("save.name")}</span>
  <input
    bind:this={field}
    class={input}
    bind:value={name}
    onkeydown={(e) => e.key === "Enter" && saveAs()}
  />
</label>
{#if target.folder}
  <p class="mt-2 break-all {muted}">{target.path}</p>
  {#if target.exists}<p class="mt-1 text-xs text-amber-300">
      {t(mode === "save" ? "save.exists" : "project.exists", target.folder)}
    </p>{/if}
{/if}
<div class="mt-4 flex justify-end gap-2">
  <button
    class={primary}
    disabled={!target.folder || (mode !== "save" && target.exists)}
    onclick={saveAs}>{t(texts[mode][1])}</button
  >
  <button class={button} onclick={() => windows.close(id)}
    >{t("popup.cancel")}</button
  >
</div>
