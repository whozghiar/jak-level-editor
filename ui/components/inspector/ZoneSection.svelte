<script lang="ts">
  // A box of the editor's (io/zones.rs). A water (made from the Gameplay tab: it has a look): only
  // its water, how Jak moves in it and how it looks. A zone: its name and its color (to know it in
  // the view, where its name is written), a few words saying what it is for, and what it does while
  // Jak is in it: a voice line of the game with its hint (heard with its small player), an ambient
  // loop, a music (Jak 3's, or Jak 1's and Jak II's: "jak1-<name>", their game's mark before them),
  // the follow camera, a task closed, the levels loaded and let go.
  // The engine's calls:
  // zone, zone_choices, set_zone (behaviors.rs); one undo step per change, per drag when it ends.
  import { t } from "../../lib/i18n";
  import { call } from "../../lib/rpc";
  import Dropdown from "../common/Dropdown.svelte";
  import { gameOfLevel, levelName } from "../common/GameMark.svelte";
  import SoundPlayer from "../common/SoundPlayer.svelte";
  import Tip from "../common/Tip.svelte";
  import Choice from "./Choice.svelte";
  import DragNumber from "./DragNumber.svelte";
  import { commit, field, heading, live, muted, query } from "./edit.svelte";

  type Zone = {
    water: string;
    look: string;
    sound: string;
    music: string;
    voice: string;
    task: string;
    loads?: string;
    unloads?: string;
    description?: string;
    color?: string;
    camera_distance: number;
    camera_height: number;
  };
  type Choices = {
    musics: string[];
    voices: { name: string; who: string; text: string }[];
    sounds: { name: string; level: string }[];
    looks: { id: string; tint: [number, number, number] }[];
    look: string;
    tasks: string[];
  };

  let { id }: { id: number } = $props();
  const q = query<Zone>("zone", () => ({ id }));
  const z = $derived(q.value);
  const nodeQ = query<{ name: string }>("node", () => ({ id }));
  // a water has a look (set when it is made, kept while it is one)
  const isWater = $derived(!!z && !!(z.water || z.look));
  // the colors offered to know a zone by (the default: purple)
  const swatches = [
    "a855f7",
    "ef4444",
    "f97316",
    "eab308",
    "22c55e",
    "06b6d4",
    "3b82f6",
    "ec4899",
    "f5f5f5",
  ];
  const colorOf = $derived(z?.color || "a855f7");
  function rename(name: string) {
    name = name.trim();
    if (name && nodeQ.value && name !== nodeQ.value.name)
      commit("set_node", { id, name });
  }
  let choices = $state<Choices>({
    musics: [],
    voices: [],
    sounds: [],
    looks: [],
    look: "",
    tasks: [],
  });
  const css = (c: [number, number, number]) =>
    `rgb(${c.map((v) => Math.round(v * 255)).join(" ")})`;
  call<Choices>("zone_choices", {}, true).then((r) => r && (choices = r));
  // the levels it can load or let go: the user's exported levels, then the game's
  type LevelChoice = { name: string; kind: string; project: string };
  let levelChoices = $state<LevelChoice[]>([]);
  call<LevelChoice[]>("zone_level_choices", {}, true).then(
    (r) => r && (levelChoices = r),
  );
  type ListKey = "loads" | "unloads";
  const lists: [ListKey, string, string][] = [
    ["loads", "zone.loads", "zone.loads.tip"],
    ["unloads", "zone.unloads", "zone.unloads.tip"],
  ];
  const listOf = (k: ListKey) => (z?.[k] ?? "").split(" ").filter(Boolean);
  const setList = (k: ListKey, names: string[]) =>
    set({ [k]: names.join(" ") });
  const choiceOf = (name: string) => levelChoices.find((l) => l.name === name);

  function set(change: Partial<Zone>, drag = false) {
    if (!z) return;
    Object.assign(z, change);
    if (drag) live("set_zone", { id, ...change });
    else commit("set_zone", { id, ...change });
  }

  const none = { label: t("zone.none"), value: "" };
  // a voice line: who speaks, its hint (the game's text id, in words)
  const words = (s: string) => s.replaceAll("-", " ");
  const voiceLabel = (v: { name: string; who: string; text: string }) =>
    `${t(`zone.who.${v.who}`)} · ${v.text ? words(v.text) : v.name}`;
  const voiceOf = $derived(choices.voices.find((v) => v.name === z?.voice));
  const row = "flex items-center gap-2";
  const label = "w-24 shrink-0 text-xs text-neutral-400";
</script>

{#if z && isWater}
  <!-- a water: only its water -->
  <h3 class={heading}>{t("zone.water.title")}</h3>
  <div class="flex flex-col gap-1.5 text-sm">
    <span class={label}>{t("zone.water")}</span>
    <Choice
      prefix="zone.water."
      value={z.water || "swim"}
      groups={[[null, ["swim", "wade"]]]}
      onchange={(v) => set({ water: v })}
    />
    <!-- the look of its water: a texture of the game's levels and the color of their water -->
    <span class={label}>{t("zone.look")}</span>
    <div class="flex flex-wrap gap-1.5">
      {#each choices.looks as l (l.id)}
        <button
          type="button"
          class="flex items-center gap-1.5 rounded border px-1.5 py-0.5 text-xs {z.look ===
          l.id
            ? 'border-orange-500 bg-orange-500/15'
            : 'border-[#2a2a2a] bg-[#0b0b0b] hover:border-[#3a3a3a]'}"
          title={t(`zone.look.${l.id}.tip`)}
          onclick={() => set({ look: l.id })}
        >
          <span
            class="inline-block h-3 w-3 rounded-sm border border-white/20"
            style="background: {css(l.tint)}"
          ></span>
          {t(`zone.look.${l.id}`)}{#if l.id === choices.look}<span
              class="text-neutral-500">·&nbsp;{t("zone.look.level")}</span
            >{/if}
        </button>
      {/each}
    </div>
    <Tip text={t("zone.look.tip")} />
    <p class={muted}>{t("zone.water.export")}</p>
  </div>
{:else if z}
  <h3 class={heading}>{t("zone.title")}</h3>
  <Tip text={t("zone.tip")} />
  <div class="flex flex-col gap-1.5 text-sm">
    <!-- its name and its color: written and drawn in the view, to know it -->
    <div class={row}>
      <span class={label}>{t("zone.name")}</span>
      <input
        class="{field} min-w-0 flex-1"
        maxlength="40"
        value={nodeQ.value?.name ?? ""}
        title={t("zone.name.tip")}
        onchange={(e) => rename(e.currentTarget.value)}
        onkeydown={(e) => e.key === "Enter" && e.currentTarget.blur()}
      />
    </div>
    <div class={row}>
      <span class={label}>{t("zone.color")}</span>
      <div class="flex flex-wrap items-center gap-1">
        {#each swatches as c (c)}
          <button
            type="button"
            class="size-5 rounded border {colorOf === c
              ? 'border-orange-400 ring-1 ring-orange-400'
              : 'border-white/20'}"
            style:background={`#${c}`}
            aria-label={`#${c}`}
            aria-pressed={colorOf === c}
            onclick={() => set({ color: c === "a855f7" ? "" : c })}
          ></button>
        {/each}
        <input
          type="color"
          class="size-5 cursor-pointer rounded border border-white/20 bg-transparent p-0"
          value={`#${colorOf}`}
          title={t("zone.color.other")}
          onchange={(e) =>
            set({ color: e.currentTarget.value.replace("#", "") })}
        />
      </div>
    </div>
    <Tip text={t("zone.color.tip")} />
    <!-- what it is for, in a few words -->
    <textarea
      class="{field} min-h-[2.5rem] resize-y"
      rows="2"
      maxlength="300"
      value={z.description ?? ""}
      placeholder={t("zone.description.placeholder")}
      title={t("zone.description.tip")}
      onchange={(e) => set({ description: e.currentTarget.value.trim() })}
    ></textarea>

    <div class={row}>
      <span class={label}>{t("zone.voice")}</span>
      <Dropdown
        class="min-w-0 flex-1"
        items={[
          none,
          ...choices.voices.map((v) => ({
            label: voiceLabel(v),
            value: v.name,
            tip: v.name,
          })),
        ]}
        value={z.voice}
        label={voiceOf ? voiceLabel(voiceOf) : z.voice || none.label}
        filter={t("zone.filter")}
        tip={t("zone.voice.tip")}
        onselect={(v) => set({ voice: v })}
      />
      <SoundPlayer voice={z.voice} />
    </div>
    <div class={row}>
      <span class={label}>{t("zone.sound")}</span>
      <Dropdown
        class="min-w-0 flex-1"
        items={[
          none,
          ...choices.sounds.map((s) => ({
            label: `${words(levelName(s.name))} (${s.level})`,
            value: s.name,
            game: gameOfLevel(s.name),
          })),
        ]}
        value={z.sound}
        label={z.sound ? words(levelName(z.sound)) : none.label}
        filter={t("zone.filter")}
        tip={t("zone.sound.tip")}
        onselect={(v) => set({ sound: v })}
      />
      <SoundPlayer voice={z.sound} kind="sound" />
    </div>
    <div class={row}>
      <span class={label}>{t("zone.music")}</span>
      <Dropdown
        class="min-w-0 flex-1"
        items={[
          none,
          ...choices.musics.map((m) => ({
            label: levelName(m),
            value: m,
            game: gameOfLevel(m),
          })),
        ]}
        value={z.music}
        label={z.music ? levelName(z.music) : none.label}
        filter={t("zone.filter")}
        tip={t("zone.music.tip")}
        onselect={(v) => set({ music: v })}
      />
      <SoundPlayer voice={z.music} kind="music" />
    </div>
    <!-- the follow camera: 0 is the game's own -->
    <div class={row}>
      <span class={label}>{t("zone.camera_distance")}</span>
      <DragNumber
        class="flex-1"
        value={z.camera_distance}
        step={0.25}
        min={0}
        max={200}
        digits={1}
        unit="m"
        oninput={(v) => set({ camera_distance: v }, true)}
        onchange={(v) => set({ camera_distance: v })}
      />
    </div>
    <div class={row}>
      <span class={label}>{t("zone.camera_height")}</span>
      <DragNumber
        class="flex-1"
        value={z.camera_height}
        step={0.25}
        min={0}
        max={200}
        digits={1}
        unit="m"
        oninput={(v) => set({ camera_height: v }, true)}
        onchange={(v) => set({ camera_height: v })}
      />
    </div>
    <Tip text={t("zone.camera.tip")} />
    <!-- a task node of the story, closed when Jak enters -->
    <div class={row}>
      <span class={label}>{t("zone.task")}</span>
      <input
        class="{field} min-w-0 flex-1"
        list="zone-tasks"
        value={z.task}
        placeholder={t("zone.none")}
        onchange={(e) => {
          const v = e.currentTarget.value.trim();
          if (!v || choices.tasks.includes(v)) set({ task: v });
          else e.currentTarget.value = z.task;
        }}
      />
      <datalist id="zone-tasks">
        {#each choices.tasks as name}<option value={name}></option>{/each}
      </datalist>
    </div>
    <Tip text={t("zone.task.tip")} />
    <!-- the levels loaded and let go when Jak enters: a chip each, a list to add one -->
    {#each lists as [key, title, tip] (key)}
      <span class={label}>{t(title)}</span>
      <div class="flex flex-wrap items-center gap-1.5">
        {#each listOf(key) as name (name)}
          <span
            class="flex items-center gap-1 rounded border px-1.5 py-0.5 text-xs {key ===
            'loads'
              ? 'border-green-700/60 bg-green-900/20'
              : 'border-red-700/60 bg-red-900/20'}"
            title={choiceOf(name)?.project || name}
          >
            {name}
            <button
              type="button"
              class="text-neutral-400 hover:text-white"
              aria-label={t("zone.levels.remove", name)}
              title={t("zone.levels.remove", name)}
              onclick={() =>
                setList(
                  key,
                  listOf(key).filter((n) => n !== name),
                )}>×</button
            >
          </span>
        {:else}
          <span class={muted}>{t("zone.none")}</span>
        {/each}
      </div>
      <Dropdown
        class="min-w-0"
        items={levelChoices
          .filter((l) => !listOf(key).includes(l.name))
          .map((l) => ({
            label: l.kind === "custom" ? `${l.name} · ${l.project}` : l.name,
            value: l.name,
            tip: t(
              l.kind === "custom" ? "zone.levels.custom" : "zone.levels.game",
            ),
          }))}
        value=""
        label={t("zone.levels.add")}
        filter={t("zone.filter")}
        onselect={(v) => v && setList(key, [...listOf(key), v])}
      />
      <Tip text={t(tip)} />
    {/each}
    <p class={muted}>{t("zone.export")}</p>
  </div>
{/if}
