<script lang="ts" module>
  // "More settings" open or folded, kept from one element to the next
  let more = $state(false);
</script>

<script lang="ts">
  // The inspector, on the right while something is selected or a tool shows its settings
  // (ui_inspector, ui_node_inspector in panels.cpp): the tool going on; else what the selection is,
  // a few actions, and only what matters for its kind (what an object does in the game, a zone's
  // effects, a structure (its size is the view's stretch handles), a nav mesh); the rest (where it is exactly, its surfaces, its
  // collision, its mesh) folded under "More settings". A field dragged is shown at once and makes
  // one undo step when let go (set_node {live}, then without it).
  import { onMount, type Component } from "svelte";
  import IconDuplicate from "~icons/mdi/content-duplicate";
  import IconDelete from "~icons/mdi/delete";
  import IconGroup from "~icons/mdi/group";
  import IconPrefab from "~icons/mdi/package-variant-plus";
  import IconUngroup from "~icons/mdi/ungroup";
  import { engine } from "../../lib/engine.svelte";
  import { t } from "../../lib/i18n";
  import { call } from "../../lib/rpc";
  import { windows } from "../../lib/windows.svelte";
  import Tip from "../common/Tip.svelte";
  import BehaviorPanel from "./BehaviorPanel.svelte";
  import LampSection from "./LampSection.svelte";
  import DecorBehavior from "./DecorBehavior.svelte";
  import DragNumber from "./DragNumber.svelte";
  import NavMeshSection from "./NavMeshSection.svelte";
  import PreviewSection from "./PreviewSection.svelte";
  import SurfacePanel from "./SurfacePanel.svelte";
  import ZoneSection from "./ZoneSection.svelte";
  import {
    button,
    check,
    commit,
    followChanges,
    heading,
    live,
    muted,
    query,
    small,
  } from "./edit.svelte";

  type Vec3 = [number, number, number];

  onMount(followChanges);

  const s = $derived(engine.state);
  const open = $derived(s.document.open);
  const count = $derived(s.selection.count);
  const primary = $derived(count ? s.selection.primary : 0);
  const nodeQ = query("node", () => (primary ? { id: primary } : null));
  const infoQ = query("inspector", () => (open ? { id: primary } : null));
  const n = $derived(primary ? nodeQ.value : null);
  const info = $derived(infoQ.value);

  // the Light slider: its value while dragged, else the element's (percent)
  let brightDrag = $state<number | null>(null);
  const bright = $derived(
    brightDrag ?? Math.round(((n?.extras?.og_brightness as number) ?? 1) * 100),
  );

  // the scale field keeps the proportions (the C++ m_scale_uniform: kept from one element to the next)
  let uniform = $state(true);

  // what it is, in a word
  const isRender = $derived(n?.kind === "render");
  const isActor = $derived(n?.kind === "actor");
  // a lamp of the level (scene/light_bake.rs): its settings, no behavior of the game
  const isLamp = $derived(isActor && n?.extras?.etype === "light-lamp");
  const isZone = $derived(!!n?.extras?.og_zone);
  const isTerrain = $derived(!!n?.extras?.og_terrain_grid);
  const what = $derived(
    !n
      ? ""
      : isZone
        ? n.extras.og_zone.water || n.extras.og_zone.look
          ? "inspector.what.water"
          : "inspector.what.zone"
        : isLamp
          ? "inspector.what.lamp"
          : isTerrain
            ? "inspector.what.terrain"
            : info?.group?.prefab
              ? "inspector.what.prefab"
              : info?.group
                ? "inspector.what.group"
                : isActor
                  ? "inspector.what.actor"
                  : n.kind === "navmesh"
                    ? "kind.navmesh"
                    : n.kind === "collision"
                      ? "kind.collision"
                      : isRender
                        ? "inspector.what.decor"
                        : "kind.group",
  );
  const title = $derived(info?.group ? info.group.name : (n?.name ?? ""));

  const undoOf = {
    position: "undo.move",
    rotation: "undo.rotate",
    scale: "undo.scale",
  };
  type Key = keyof typeof undoOf;
  // where it is: a value of the three dragged (shown at once) or let go, typed (one undo step)
  let dragStart: Vec3 | null = null;
  function setAxis(key: Key, i: number, v: number, drag: boolean) {
    if (!n) return;
    const before: Vec3 = dragStart ?? ([...n[key]] as Vec3);
    if (drag) dragStart = before;
    let out = [...n[key]] as Vec3;
    out[i] = v;
    if (key === "scale") {
      // the value changed gives the ratio of the three
      if (uniform && before[i] > 0)
        out = before.map((x) => x * (v / before[i])) as Vec3;
      out = out.map((x) => Math.max(x, 0.01)) as Vec3;
    }
    n[key] = out;
    if (drag) live("set_node", { id: n.id, [key]: out });
    else {
      dragStart = null;
      commit("set_node", { id: n.id, [key]: out, label: undoOf[key] });
    }
  }
  const axes: {
    key: Key;
    label: string;
    step: number;
    digits: number;
    unit: string;
    min?: number;
    max?: number;
  }[] = [
    {
      key: "position",
      label: "inspector.position",
      step: 0.05,
      digits: 2,
      unit: "",
    },
    {
      key: "rotation",
      label: "inspector.rotation",
      step: 0.5,
      digits: 0,
      unit: "deg",
    },
    {
      key: "scale",
      label: "inspector.scale",
      step: 0.01,
      digits: 2,
      unit: "",
      min: 0.01,
      max: 100,
    },
  ];
  const actorScaled = $derived(
    isActor && (n?.scale as Vec3 | undefined)?.some((x) => x !== 1),
  );

  // the actions of the card: [icon, label, run, shown]; a nav mesh is neither copied nor made a
  // prefab (the Nav-mesh tab makes them)
  const isNavmesh = $derived(n?.kind === "navmesh");
  const actions = $derived<[Component, string, () => void, boolean][]>([
    [
      IconDuplicate,
      "inspector.duplicate",
      () => call("duplicate_selection"),
      !isNavmesh,
    ],
    [
      IconPrefab,
      "inspector.create_prefab",
      () => windows.open("new_prefab"),
      !isNavmesh,
    ],
    [
      IconGroup,
      "group.make",
      () =>
        windows.open("new_group", {
          name: t("group.default_name", (info?.groups ?? 0) + 1),
        }),
      !info?.group && (info?.roots ?? 0) >= 2,
    ],
    [
      IconUngroup,
      "group.ungroup",
      () => info?.group && call("ungroup", { id: info.group.id }),
      !!info?.group,
    ],
    [IconDelete, "inspector.delete", () => call("delete_selection"), true],
  ]);
</script>

<div class="flex flex-col p-3 text-sm text-neutral-200">
  {#if s.tool === "place"}
    <h3 class={heading}>{t("inspector.placing")}</h3>
    <p class="break-words">{s.placement?.name ?? ""}</p>
    {#if s.placement?.kind === "prefab"}
      <!-- the same building, its details varied as the game varies them (editor/variant) -->
      <div class="my-1 flex flex-wrap items-center gap-2">
        <button
          class={button}
          onclick={() =>
            call("vary_placement", {
              variant: ((s.placement?.variant as number) ?? 0) + 1,
            })}>{t("inspector.placing.another")}</button
        >
        <label class="flex items-center gap-1">
          <input
            type="checkbox"
            checked={!!s.placement?.mirror}
            onchange={(e) =>
              call("vary_placement", { mirror: e.currentTarget.checked })}
          />{t("inspector.placing.mirror")}
        </label>
        <Tip text={t("inspector.placing.variant.tip")} />
      </div>
    {/if}
    <p class="{muted} my-1">{t("inspector.placing.help")}</p>
    <div>
      <button class={button} onclick={() => call("stop_placement")}
        >{t("inspector.placing.stop")}</button
      >
    </div>
  {/if}

  {#if n}
    <!-- the card: what it is, its name, what can be done with it -->
    <div class="flex flex-col gap-0.5 {s.tool === 'place' ? 'mt-4' : 'mt-1'}">
      <span class="text-xs tracking-wide text-orange-400 uppercase"
        >{t(what)}</span
      >
      <p class="text-base font-semibold break-words text-neutral-100">
        {count > 1 && !info?.group
          ? t("inspector.selected_count", count)
          : title}
      </p>
    </div>
    <div class="mt-2 flex gap-1">
      {#each actions.filter((a) => a[3]) as [Icon, label, run] (label)}
        <span class="inline-flex"
          ><button
            class="flex h-8 w-9 items-center justify-center rounded border border-[#2a2a2a] bg-[#0b0b0b] text-lg text-neutral-300 hover:border-[#3a3a3a] hover:bg-[#1a1a1a]"
            aria-label={t(label)}
            onclick={run}><Icon /></button
          ></span
        >
        <Tip text={t(label)} />
      {/each}
    </div>
    {#if info?.group && !info.group.whole}
      <button
        class="{small} mt-1.5 self-start"
        onclick={() =>
          info?.group && call("select_group", { id: info.group.id })}
        >{t("group.select_all")}</button
      >
    {/if}

    <!-- what matters for its kind -->
    {#if isLamp}
      <div class="mt-3">
        <LampSection
          lamp={{
            ...{ color: "ffd08a", radius: 10, intensity: 1, when: "night" },
            ...(n.extras.og_lamp ?? {}),
          }}
          onchange={(p) => commit("set_lamp", { id: n!.id, ...p })}
        />
      </div>
      {#if info?.game_lamp_changed != null}
        <!-- a light source of the game's level: back as the game has it -->
        <span class="mt-2 inline-flex self-start"
          ><button
            class={button}
            disabled={!info.game_lamp_changed}
            onclick={() => commit("reset_lamp", { id: n!.id })}
            >{t("light.lamp.reset")}</button
          ></span
        >
        <Tip text={t("light.lamp.reset.tip")} />
      {/if}
      <p class="{muted} mt-2">{t("light.lamp.hint")}</p>
    {:else if isActor}
      <BehaviorPanel id={n.id} />
    {/if}
    {#if isZone}
      <ZoneSection id={n.id} />
    {/if}
    {#if n.kind === "navmesh"}
      <NavMeshSection id={n.id} />
    {/if}
    {#if isTerrain}
      <p class="{muted} mt-3">{t("inspector.terrain.hint")}</p>
    {/if}
    {#if n.extras?.og_shape?.kind === "box" && !info?.group}
      <!-- a zone, the death zone, water: resized with the view's arrows (editor/stretch) -->
      <p class="{muted} mt-3">{t("inspector.box.hint")}</p>
    {/if}
    {#if !isZone && !isActor && (isRender || info?.group)}
      <!-- its light against the level's: dragged, shown at once; let go, one undo step -->
      <div class="mt-3 flex items-center gap-2">
        <span class="w-16 shrink-0 text-xs text-neutral-400"
          >{t("inspector.brightness")}</span
        >
        <input
          type="range"
          class="min-w-0 flex-1 accent-orange-500"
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
        <Tip text={t("inspector.brightness.tip")} />
      </div>
    {/if}
    <!-- what it does in the game, its textures, its preview: icons -->
    {#if !isZone && isRender && n.mesh && !n.actor}
      <DecorBehavior id={n.id} />
    {/if}
    {#if !isZone}
      <SurfacePanel node={n} textures />
    {/if}
    <div class="mt-3"><PreviewSection id={n.id} node={n} /></div>

    <!-- the rest, folded -->
    <details class="mt-4" bind:open={more}>
      <summary
        class="cursor-pointer text-xs font-semibold tracking-wide text-neutral-400 uppercase"
        >{t("inspector.more")}</summary
      >
      <div class="mt-2 flex flex-col">
        {#if isActor}
          <p class={muted}>
            {t("inspector.type", n.actor?.etype || n.extras?.etype || "?")}
          </p>
        {/if}
        <!-- where it is -->
        <div class="flex flex-col gap-1">
          {#each axes as a}
            <div class="flex items-center gap-1">
              {#each [0, 1, 2] as i}
                <DragNumber
                  value={n[a.key][i]}
                  step={a.step}
                  min={a.min}
                  max={a.max}
                  digits={a.digits}
                  unit={a.unit}
                  oninput={(v) => setAxis(a.key, i, v, true)}
                  onchange={(v) => setAxis(a.key, i, v, false)}
                />
              {/each}
              <span class="w-16 shrink-0 truncate text-xs text-neutral-400"
                >{t(a.label)}</span
              >
            </div>
          {/each}
        </div>
        <div class="mt-1 flex flex-wrap items-center gap-x-4 gap-y-1">
          <label class="flex items-center gap-1.5">
            <input type="checkbox" class={check} bind:checked={uniform} />
            {t("inspector.scale.uniform")}
          </label>
          <Tip text={t("inspector.scale.uniform.tip")} />
          {#if isRender}
            <!-- locked: clicks go through it to what is on it (the ground is, from the start) -->
            <label class="flex items-center gap-1.5">
              <input
                type="checkbox"
                class={check}
                checked={n.locked}
                onchange={(e) =>
                  commit("set_node", {
                    id: n.id,
                    locked: e.currentTarget.checked,
                  })}
              />
              {t("inspector.locked")}
            </label>
            <Tip text={t("inspector.locked.tip")} />
          {/if}
        </div>
        {#if actorScaled}
          <p class="mt-1 text-xs text-amber-300">
            {t("inspector.scale.actor")}
          </p>
        {/if}

        {#if !isZone}
          <SurfacePanel node={n} />
        {/if}

        {#if isRender && n.mesh}
          <h3 class={heading}>{t("inspector.mesh")}</h3>
          <p class="break-all">{n.mesh.name}</p>
          <p class={muted}>{t("inspector.triangles", n.mesh.triangles)}</p>
          {#if info && info.copies > 1}<p class={muted}>
              {t("inspector.copies", info.copies)}
            </p>{/if}
          <!-- a zone is a box: no assembly -->
          <div class="mt-1 flex flex-wrap gap-1.5" class:hidden={isZone}>
            <button
              class={small}
              onclick={() => call("select_assembly", { id: n.id })}
              >{t("inspector.select_assembly")}</button
            >
            <Tip text={t("menu.edit.select_assembly.tip")} />
          </div>
        {/if}
      </div>
    </details>
  {/if}
</div>
