<script lang="ts" module>
  // the animation chosen, kept from one element to the next (App::m_preview_choice)
  let choice = $state(0);
</script>

<script lang="ts">
  // The inspector's preview of an actor's or a model's animation or effect (ui_preview_inspector,
  // preview.cpp): its animations, the movement its code gives it, broken, its picture's effect, each
  // a play icon that pauses it at the frame reached while it plays (and the restore icon beside it
  // puts the object back as it was), and the repeat icon (played again and again);
  // played in the view (ui/render/preview.svelte.ts), the document left as it is. Mounted by the
  // inspector for an actor or a model: <PreviewSection id={n.id} />
  import { onMount } from "svelte";
  import IconBreak from "~icons/mdi/hammer";
  import IconPause from "~icons/mdi/pause";
  import IconPlay from "~icons/mdi/play";
  import IconRepeat from "~icons/mdi/repeat";
  import IconRepeatOff from "~icons/mdi/repeat-off";
  import IconRestore from "~icons/mdi/restore";
  import { t } from "../../lib/i18n";
  import { call, onEngine } from "../../lib/rpc";
  import {
    pausePreview,
    previewState,
    startPreview,
    stopPreview,
  } from "../../render/preview.svelte";
  import { heading, input } from "../common/classes";
  import Tip from "../common/Tip.svelte";

  let { id }: { id: number; node?: unknown } = $props();

  type Options = {
    section: boolean;
    any: boolean;
    icon: boolean;
    motion: string;
    break: boolean;
    animations: { index: number; name: string; label: string }[];
    playing: boolean;
    loop: boolean;
  };
  let o = $state<Options | null>(null);

  const read = async (node: number) =>
    (o = (await call<Options>("preview_options", { id: node }, true)) ?? null);
  $effect(() => {
    void previewState.node;
    void read(id);
  });
  onMount(() => onEngine("jle:changed", (p) => (!p || p.scene) && read(id)));

  const playing = $derived(!!o?.playing && previewState.node !== 0);
  $effect(() => {
    if (o && o.animations.length)
      choice = Math.min(Math.max(choice, 0), o.animations.length - 1);
  });
  const play = (what: string) =>
    startPreview({ id, what, choice, loop: o?.loop ?? true });
  // a play button: pauses what it plays where it is, plays it on from there
  const toggle = (what: string) =>
    playing && previewState.what === what
      ? pausePreview(!previewState.paused)
      : play(what);
  const setLoop = async (loop: boolean) =>
    (o = (await call<Options>("preview_options", { id, loop }, true)) ?? o);

  const icon =
    "flex h-8 w-9 shrink-0 items-center justify-center rounded border text-lg";
  const idle =
    "border-[#2a2a2a] bg-[#0b0b0b] text-neutral-300 hover:border-[#3a3a3a] hover:bg-[#1a1a1a]";
  const on = "border-orange-500 bg-orange-500/15 text-orange-300";
</script>

{#snippet restore_button(what: string)}
  {#if playing && previewState.what === what}
    <span class="inline-flex"
      ><button
        class="{icon} {idle}"
        aria-label={t("preview.restore")}
        onclick={() => stopPreview()}><IconRestore /></button
      ></span
    >
    <Tip text={t("preview.restore.tip")} placement="left" />
  {/if}
{/snippet}

{#snippet play_button(what: string, label: string, tip: string)}
  {@const now = playing && previewState.what === what}
  <span class="inline-flex"
    ><button
      class="{icon} {now ? on : idle}"
      aria-label={label}
      aria-pressed={now}
      onclick={() => toggle(what)}
    >
      {#if now && !previewState.paused}<IconPause />{:else}<IconPlay />{/if}
    </button></span
  >
  <Tip text={t("preview.icon.tip", label, tip)} placement="left" />
  {@render restore_button(what)}
{/snippet}

{#if o?.section}
  <section class="flex flex-col gap-1.5 text-sm">
    <h3 class={heading}>{t("preview.title")}</h3>
    <Tip guide="preview" placement="left" />
    {#if !o.any}
      <p class="text-xs text-neutral-400">{t("preview.none")}</p>
    {:else}
      {#if o.icon}
        <p class="text-xs text-neutral-400">{t("preview.no_model")}</p>
      {/if}
      {#if o.animations.length}
        <!-- the animation chosen, its play button next to it -->
        <div class="flex items-center gap-1.5">
          <select
            class="{input} min-w-0 flex-1"
            value={choice}
            onchange={(e) => {
              choice = +(e.currentTarget as HTMLSelectElement).value;
              if (playing && previewState.what === "animation")
                play("animation");
            }}
          >
            {#each o.animations as a, i (a.index)}
              <option value={i}>{a.label}</option>
            {/each}
          </select>
          {@render play_button(
            "animation",
            t("preview.play"),
            t("preview.play.tip"),
          )}
        </div>
      {/if}
      <div class="flex flex-wrap items-center gap-1.5">
        {#if o.icon}
          {@render play_button(
            "effect",
            t("preview.effect"),
            t(`preview.motion.${o.motion}`),
          )}
        {/if}
        {#if o.motion && !o.icon}
          {@render play_button(
            "motion",
            t("preview.motion"),
            t(`preview.motion.${o.motion}`),
          )}
        {/if}
        {#if o.break}
          {@const now = playing && previewState.what === "break"}
          <span class="inline-flex"
            ><button
              class="{icon} {now ? on : idle}"
              aria-label={t("preview.break")}
              aria-pressed={now}
              onclick={() => toggle("break")}
            >
              {#if now && !previewState.paused}<IconPause />{:else}<IconBreak
                />{/if}
            </button></span
          >
          <Tip
            text={t(
              "preview.icon.tip",
              t("preview.break"),
              t("preview.break.tip"),
            )}
            placement="left"
          />
          {@render restore_button("break")}
        {/if}
        <!-- played again and again, or once -->
        <span class="inline-flex"
          ><button
            class="{icon} {o.loop ? on : idle}"
            aria-label={t("preview.loop")}
            aria-pressed={o.loop}
            onclick={() => setLoop(!o?.loop)}
          >
            {#if o.loop}<IconRepeat />{:else}<IconRepeatOff />{/if}
          </button></span
        >
        <Tip text={t("preview.loop.tip")} placement="left" />
      </div>
    {/if}
  </section>
{/if}
