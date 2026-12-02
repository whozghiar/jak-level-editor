<script lang="ts">
  // What the game does with an element of the decor (ui_decor_behavior, behavior_panel.cpp), as a
  // bar of icons (IconMenu: a click turns it on or off, the arrow opens its choices): its collision
  // and its kind, the sound of Jak's steps on it, what touching it does to him, a bounce, a launch.
  // Every selected piece of decor gets what is set here: the same on every one, one undo step for a
  // change, one per drag (when it ends). The engine's calls: decor_behavior, set_decor_behavior
  // (behaviors.rs).
  import IconBounce from "~icons/mdi/arrow-up-bold-circle-outline";
  import IconBreak from "~icons/mdi/package-variant-remove";
  import IconCollision from "~icons/mdi/cube-outline";
  import IconNoCollision from "~icons/mdi/cube-off-outline";
  import IconEffect from "~icons/mdi/fire";
  import IconLaunch from "~icons/mdi/rocket-launch";
  import IconMotion from "~icons/mdi/rotate-3d-variant";
  import IconSteps from "~icons/mdi/shoe-print";
  import { t } from "../../lib/i18n";
  import ChoiceList from "../common/ChoiceList.svelte";
  import IconMenu from "../common/IconMenu.svelte";
  import Tip from "../common/Tip.svelte";
  import DragNumber from "./DragNumber.svelte";
  import {
    check,
    commit,
    field,
    heading,
    live,
    muted,
    query,
    small,
  } from "./edit.svelte";

  type Collision = {
    set: boolean;
    kind: string;
    material: string;
    event: string;
    mode: string;
    noedge: boolean;
    nocamera: boolean;
    noentity: boolean;
    nolineofsight: boolean;
  };
  type Decor = {
    targets: number[];
    collision: Collision;
    bounce: { set: boolean; height: number };
    launch: {
      set: boolean;
      distance: number;
      height: number;
      yaw: number;
      time: number;
    };
    default: "game" | "see_through" | "small" | "shape";
    motion: Motion;
    break: Break;
    // a prop of Jak 1 (its model is the library's): it can move and break in the game
    prop: boolean;
    motion_default: Motion | null;
  };
  type Motion = {
    set: boolean;
    axis: string;
    turn: number;
    sway: number;
    period: number;
    animation: number;
  };
  type Break = {
    set: boolean;
    strength: string;
    contents: string;
    count: number;
  };

  let { id }: { id: number } = $props();
  const q = query<Decor>("decor_behavior", () => ({ id }));
  const d = $derived(q.value);

  // the same on every target; `drag`: shown at once, the undo step when the drag ends
  function write(drag = false) {
    if (!d) return;
    const args = {
      ids: d.targets,
      collision: d.collision.set ? d.collision : null,
      bounce: d.bounce.set ? d.bounce : null,
      launch: d.launch.set ? d.launch : null,
      motion: d.motion.set ? d.motion : null,
      break: d.break.set ? d.break : null,
    };
    if (drag) live("set_decor_behavior", args);
    else commit("set_decor_behavior", args);
  }

  function setCollision(change: Partial<Collision>) {
    if (!d) return;
    Object.assign(d.collision, change, { set: true });
    write();
  }

  // its kind of collision, in one choice: its shape, the box around it, an invisible wall, none
  const setKind = (kind: string) => setCollision({ kind });
  // a prop of Jak 1: how it moves, how it breaks (io/prop_actors.rs); all zero: still
  function setMotion(change: Partial<Motion>) {
    if (!d) return;
    Object.assign(d.motion, change, { set: true });
    write();
  }
  function setBreak(change: Partial<Break>) {
    if (!d) return;
    Object.assign(d.break, change, { set: true });
    write();
  }
  const moving = (m: Motion) =>
    m.set && (m.turn !== 0 || m.sway !== 0 || m.animation !== 0);
  const motionFields = [
    { k: "turn", step: 1, min: -720, max: 720, digits: 0, unit: "deg/s" },
    { k: "sway", step: 0.5, min: 0, max: 90, digits: 1, unit: "deg" },
    { k: "period", step: 0.1, min: 0.2, max: 60, digits: 1, unit: "s" },
    { k: "animation", step: 0.05, min: 0, max: 10, digits: 2, unit: "x" },
  ] as const;
  const contents = [
    "default",
    "none",
    "orbs",
    "health",
    "eco-pills",
    "eco-yellow",
    "eco-red",
    "eco-blue",
    "eco-green",
  ];

  // what it is now, in words: its collision, what Jak walks on, what it does to him
  function summary(on: boolean, status: string): string {
    if (!d || !on || !d.collision.set) return status;
    const c = d.collision;
    const parts = [status, t(`decor.material.${c.material}`)];
    if (c.event !== "none") parts.push(t(`decor.event.${c.event}`));
    return parts.join(" · ");
  }

  const flags = ["noedge", "nocamera", "noentity", "nolineofsight"] as const;
  const materials: [string | null, string[]][] = [
    [
      "decor.material.group.sound",
      [
        "stone",
        "metal",
        "wood",
        "grass",
        "dirt",
        "sand",
        "snow",
        "deepsnow",
        "straw",
        "crwood",
        "pcmetal",
        "hotcoals",
        "lava",
        "tar",
        "swamp",
        "rotate",
        "neutral",
      ],
    ],
    [
      "decor.material.group.move",
      ["ice", "gravel", "quicksand", "tube", "waterbottom"],
    ],
    ["decor.material.group.special", ["stopproj"]],
  ];
  const events: [string | null, string[]][] = [
    [null, ["none"]],
    ["decor.event.group.hurt", ["deadly", "burn", "deadlyup", "burnup"]],
    ["decor.event.group.death", ["endlessfall", "melt"]],
  ];
  const launchFields = [
    { k: "distance", step: 0.2, min: 0, max: 500, digits: 1, unit: "m" },
    { k: "height", step: 0.1, min: -200, max: 200, digits: 1, unit: "m" },
    { k: "yaw", step: 1, min: -180, max: 180, digits: 0, unit: "deg" },
    { k: "time", step: 0.02, min: 0.2, max: 10, digits: 2, unit: "s" },
  ] as const;
  const row = "flex items-center gap-2";
  const subtle = "mt-2 border-t border-white/10 pt-2";
  const label =
    "w-32 shrink-0 text-xs leading-tight break-words text-neutral-400";
</script>

{#if d}
  {@const c = d.collision}
  <!-- its collision: yes or no; by default what the export gives it (the game's own, made from its
       shape, or none: a small piece, a surface seen through) -->
  {@const defaultOn = d.default === "game" || d.default === "shape"}
  {@const on = c.set ? c.kind !== "none" : defaultOn}
  {@const kind = !on
    ? "none"
    : c.set && (c.kind === "box" || c.kind === "invisible")
      ? c.kind
      : "shape"}
  {@const status = t(
    !c.set
      ? `decor.collision.${d.default}`
      : !on
        ? "decor.collision.off"
        : c.kind === "invisible"
          ? "decor.collision.invisible_on"
          : c.kind === "box"
            ? "decor.collision.box_on"
            : "decor.collision.on",
  )}
  <h3 class={heading}>{t("decor.title")}</h3>
  <Tip guide="ingame" />
  <div class="flex flex-wrap items-center gap-1.5">
    <!-- the collision: a click turns it on or off, the arrow chooses its kind -->
    <IconMenu
      icon={on ? IconCollision : IconNoCollision}
      label={t("decor.collision")}
      tip={t("decor.icon.collision.tip")}
      {on}
      onclick={() =>
        setKind(on ? "none" : c.kind === "invisible" ? "invisible" : "shape")}
    >
      {#snippet menu()}
        <p class="{muted} mb-1">{status}</p>
        <ChoiceList
          prefix="decor.kind."
          value={kind}
          groups={[[null, ["shape", "box", "invisible", "none"]]]}
          onchange={setKind}
        />
        {#if on}
          <div class={subtle}>
            <p class="text-xs text-neutral-400">{t("decor.mode")}</p>
            <ChoiceList
              prefix="decor.mode."
              value={c.mode}
              groups={[[null, ["auto", "ground", "wall", "obstacle"]]]}
              onchange={(mode) => setCollision({ mode })}
            />
            {#each flags as key}
              <label class="mt-1 flex items-center gap-2">
                <input
                  type="checkbox"
                  class={check}
                  checked={c[key]}
                  onchange={(e) =>
                    setCollision({ [key]: e.currentTarget.checked })}
                />
                {t(`decor.flag.${key}`)}
              </label>
              <p class="pl-5 {muted}">{t(`decor.flag.${key}.tip`)}</p>
            {/each}
          </div>
        {/if}
        {#if c.set}
          <div class={subtle}>
            <button
              class={small}
              onclick={() => {
                d.collision = { ...c, set: false };
                write();
              }}
            >
              {t("decor.collision.reset")}
            </button>
          </div>
        {/if}
      {/snippet}
    </IconMenu>
    <!-- the sound of Jak's steps on it, the dust, for a few how he moves -->
    <IconMenu
      icon={IconSteps}
      label={t("decor.material")}
      tip={t(on ? "decor.icon.steps.tip" : "decor.icon.needs_collision")}
      on={on && c.set && c.material !== "stone"}
      disabled={!on}
    >
      {#snippet menu()}
        <ChoiceList
          prefix="decor.material."
          value={c.material}
          groups={materials}
          onchange={(material) => setCollision({ material })}
        />
      {/snippet}
    </IconMenu>
    <!-- what touching it does to Jak -->
    <IconMenu
      icon={IconEffect}
      label={t("decor.event")}
      tip={t(on ? "decor.icon.effect.tip" : "decor.icon.needs_collision")}
      on={on && c.event !== "none"}
      disabled={!on}
    >
      {#snippet menu()}
        <ChoiceList
          prefix="decor.event."
          value={c.event}
          groups={events}
          onchange={(event) => setCollision({ event })}
        />
      {/snippet}
    </IconMenu>
    <!-- what it does to Jak on top of it: a bounce, a launch -->
    <IconMenu
      icon={IconBounce}
      label={t("decor.bounce")}
      tip={t("decor.icon.bounce.tip")}
      on={d.bounce.set}
      onclick={() => {
        d.bounce.set = !d.bounce.set;
        write();
      }}
    >
      {#snippet menu()}
        <div class={row}>
          <span class={label}>{t("decor.bounce.height")}</span>
          <DragNumber
            value={d.bounce.height}
            step={0.1}
            min={0.5}
            max={200}
            digits={1}
            unit="m"
            oninput={(h) => {
              d.bounce.height = h;
              d.bounce.set = true;
              write(true);
            }}
            onchange={(h) => {
              d.bounce.height = h;
              d.bounce.set = true;
              write();
            }}
          />
        </div>
        <p class="mt-1 {muted}">{t("guide.bounce.example")}</p>
      {/snippet}
    </IconMenu>
    <IconMenu
      icon={IconLaunch}
      label={t("decor.launch")}
      tip={t("decor.icon.launch.tip")}
      on={d.launch.set}
      onclick={() => {
        d.launch.set = !d.launch.set;
        write();
      }}
    >
      {#snippet menu()}
        <div class="flex flex-col gap-1">
          {#each launchFields as f}
            <div class={row}>
              <span class={label}>{t(`decor.launch.${f.k}`)}</span>
              <DragNumber
                value={d.launch[f.k]}
                step={f.step}
                min={f.min}
                max={f.max}
                digits={f.digits}
                unit={f.unit}
                oninput={(v) => {
                  d.launch[f.k] = v;
                  d.launch.set = true;
                  write(true);
                }}
                onchange={(v) => {
                  d.launch[f.k] = v;
                  d.launch.set = true;
                  write();
                }}
              />
            </div>
          {/each}
        </div>
        <p class="mt-1 {muted}">{t("decor.launch.values.tip")}</p>
      {/snippet}
    </IconMenu>
    {#if d.prop}
      <!-- a prop of Jak 1: it turns, swings or plays its animation; it breaks -->
      <IconMenu
        icon={IconMotion}
        label={t("decor.motion")}
        tip={t("decor.icon.motion.tip")}
        on={moving(d.motion)}
        onclick={() =>
          moving(d.motion)
            ? setMotion({ turn: 0, sway: 0, animation: 0 })
            : setMotion(
                d.motion_default ?? {
                  axis: "y",
                  turn: 30,
                  sway: 0,
                  animation: 0,
                },
              )}
      >
        {#snippet menu()}
          <div class="flex flex-col gap-1">
            <div class={row}>
              <span class={label}>{t("decor.motion.axis")}</span>
              {#each ["x", "y", "z"] as a}
                <button
                  class="{small} {d.motion.axis === a ? 'text-orange-300' : ''}"
                  aria-pressed={d.motion.axis === a}
                  onclick={() => setMotion({ axis: a })}
                  >{a.toUpperCase()}</button
                >
              {/each}
            </div>
            {#each motionFields as f}
              <div class={row}>
                <span class={label}>{t(`decor.motion.${f.k}`)}</span>
                <DragNumber
                  value={d.motion[f.k]}
                  step={f.step}
                  min={f.min}
                  max={f.max}
                  digits={f.digits}
                  unit={f.unit}
                  oninput={(v) => {
                    d.motion[f.k] = v;
                    d.motion.set = true;
                    write(true);
                  }}
                  onchange={(v) => setMotion({ [f.k]: v })}
                />
              </div>
            {/each}
          </div>
          <p class="mt-1 {muted}">{t("decor.motion.tip")}</p>
        {/snippet}
      </IconMenu>
      <IconMenu
        icon={IconBreak}
        label={t("decor.break")}
        tip={t("decor.icon.break.tip")}
        on={d.break.set && d.break.strength !== "none"}
        onclick={() =>
          setBreak({
            strength:
              d.break.set && d.break.strength !== "none" ? "none" : "wood",
          })}
      >
        {#snippet menu()}
          <ChoiceList
            prefix="decor.break.strength."
            value={d.break.strength}
            groups={[[null, ["wood", "iron", "steel", "darkeco"]]]}
            onchange={(strength) => setBreak({ strength })}
          />
          <div class="{subtle} flex flex-col gap-1">
            <div class={row}>
              <span class={label}>{t("decor.break.contents")}</span>
              <select
                class="{field} flex-1"
                value={d.break.contents}
                onchange={(e) => setBreak({ contents: e.currentTarget.value })}
              >
                {#each contents as c}<option value={c}
                    >{t(`decor.break.contents.${c}`)}</option
                  >{/each}
              </select>
            </div>
            <div class={row}>
              <span class={label}>{t("decor.break.count")}</span>
              <DragNumber
                value={d.break.count}
                step={1}
                min={0}
                max={50}
                digits={0}
                unit=""
                onchange={(count) => setBreak({ count })}
              />
            </div>
          </div>
        {/snippet}
      </IconMenu>
    {/if}
  </div>
  <!-- in words: what it is now -->
  <p class="mt-1 {muted}">{summary(on, status)}</p>
{/if}
