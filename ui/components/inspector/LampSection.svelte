<script lang="ts" module>
  // A lamp's settings (scene/light_bake.rs LampSettings): its color, when it is lit, how far it
  // lights and how strongly
  export type Lamp = {
    color: string;
    radius: number;
    intensity: number;
    when: "night" | "always" | "flicker";
  };
  export const defaultLamp = (): Lamp => ({
    color: "ffd08a",
    radius: 10,
    intensity: 1,
    when: "night",
  });
</script>

<script lang="ts">
  // The settings of a lamp: the one selected (the inspector: each change one undo step, what it
  // lights lit again at once) or those of the lamps placed next (the Lighting tab). A slider sends
  // its value when let go.
  import { t } from "../../lib/i18n";
  import Tip from "../common/Tip.svelte";
  import { range } from "../common/classes";

  let {
    lamp,
    onchange,
  }: { lamp: Lamp; onchange: (patch: Partial<Lamp>) => void } = $props();

  // warm and cold whites, the colors of the game's lamps and neons
  const swatches = [
    "ffd08a",
    "fff4e0",
    "ffe066",
    "ff8c3a",
    "ff4a3a",
    "6aff8a",
    "5aa8ff",
    "c07aff",
  ];
  const whens: Lamp["when"][] = ["night", "always", "flicker"];
  let radius = $state<number | null>(null);
  let intensity = $state<number | null>(null);
  const shownRadius = $derived(radius ?? lamp.radius);
  const shownIntensity = $derived(intensity ?? lamp.intensity);
</script>

<div class="flex flex-col gap-2">
  <!-- its color -->
  <div class="flex flex-wrap items-center gap-1">
    <span class="w-16 shrink-0 text-xs text-neutral-400"
      >{t("light.color")}</span
    >
    {#each swatches as c (c)}
      <button
        class="size-5 rounded-full border-2 {lamp.color === c
          ? 'border-white'
          : 'border-transparent hover:border-neutral-500'}"
        style:background="#{c}"
        aria-label="#{c}"
        onclick={() => onchange({ color: c })}
      ></button>
    {/each}
    <input
      type="color"
      class="h-5 w-7 cursor-pointer rounded border-0 bg-transparent p-0"
      value="#{lamp.color}"
      onchange={(e) => onchange({ color: e.currentTarget.value.slice(1) })}
    />
  </div>
  <!-- when it is lit -->
  <div class="flex items-center gap-1">
    <span class="w-16 shrink-0 text-xs text-neutral-400">{t("light.when")}</span
    >
    {#each whens as w (w)}
      <button
        class="rounded border px-2 py-0.5 text-xs {lamp.when === w
          ? 'border-orange-500 bg-orange-500/15 text-neutral-100'
          : 'border-[#2a2a2a] bg-[#0b0b0b] text-neutral-300 hover:border-[#3a3a3a]'}"
        onclick={() => onchange({ when: w })}>{t(`light.when.${w}`)}</button
      >
    {/each}
    <Tip text={t("light.when.tip")} />
  </div>
  <!-- how far, how strongly -->
  <div class="flex items-center gap-2">
    <span class="w-16 shrink-0 text-xs text-neutral-400"
      >{t("light.radius")}</span
    >
    <input
      type="range"
      class={range}
      min="2"
      max="40"
      step="1"
      value={shownRadius}
      oninput={(e) => (radius = +e.currentTarget.value)}
      onchange={(e) => {
        onchange({ radius: +e.currentTarget.value });
        radius = null;
      }}
    />
    <span class="w-12 shrink-0 text-right text-xs text-neutral-300 tabular-nums"
      >{t("light.meters", shownRadius)}</span
    >
  </div>
  <div class="flex items-center gap-2">
    <span class="w-16 shrink-0 text-xs text-neutral-400"
      >{t("light.intensity")}</span
    >
    <input
      type="range"
      class={range}
      min="0.1"
      max="3"
      step="0.1"
      value={shownIntensity}
      oninput={(e) => (intensity = +e.currentTarget.value)}
      onchange={(e) => {
        onchange({ intensity: +e.currentTarget.value });
        intensity = null;
      }}
    />
    <span class="w-12 shrink-0 text-right text-xs text-neutral-300 tabular-nums"
      >{shownIntensity.toFixed(1)}</span
    >
  </div>
</div>
