<script lang="ts">
  // An icon of the inspector's bars: a click does what it says (turns it on or off, or opens its
  // menu), the mouse over it says what it is in a few words (its whole explanation is in the
  // guide's entry `guide`), and the small arrow next to it opens its menu: the choices, each with
  // what it does. Orange while it is on.
  import { tick, type Component, type Snippet } from "svelte";
  import IconDown from "~icons/mdi/chevron-down";
  import { t } from "../../lib/i18n";
  import Tip from "./Tip.svelte";

  let {
    icon: Icon,
    label,
    tip,
    on = false,
    disabled = false,
    onclick,
    menu,
  }: {
    icon: Component;
    label: string;
    tip: string;
    on?: boolean;
    disabled?: boolean;
    // none: the icon opens the menu
    onclick?: () => void;
    menu?: Snippet;
  } = $props();

  let open = $state(false);
  let box: HTMLDivElement;
  let panel = $state<HTMLDivElement>();
  let at = $state({ left: 0, top: 0, bottom: 0, up: false, max: 400 });
  const WIDTH = 300;

  function toggle() {
    if (open) return void (open = false);
    const r = box.getBoundingClientRect();
    const below = innerHeight - r.bottom;
    const up = below < 260 && r.top > below;
    at = {
      left: Math.max(8, Math.min(r.left, innerWidth - WIDTH - 8)),
      top: r.bottom + 4,
      bottom: innerHeight - r.top + 4,
      up,
      max: Math.min(520, (up ? r.top : below) - 12),
    };
    open = true;
    tick().then(() => panel?.focus());
  }

  const cell =
    "flex h-8 items-center justify-center border text-lg disabled:pointer-events-none disabled:opacity-40";
  const look = $derived(
    on
      ? "border-orange-500 bg-orange-500/15 text-orange-300"
      : "border-[#2a2a2a] bg-[#0b0b0b] text-neutral-300 hover:border-[#3a3a3a] hover:bg-[#1a1a1a]",
  );
</script>

<svelte:window
  onpointerdown={(e) =>
    open &&
    !panel?.contains(e.target as Node) &&
    !box.contains(e.target as Node) &&
    (open = false)}
  onkeydowncapture={(e) =>
    open && e.key === "Escape" && (e.preventDefault(), (open = false))}
/>

<div class="inline-flex" bind:this={box}>
  <button
    class="{cell} {look} w-9 {menu ? 'rounded-l' : 'rounded'}"
    aria-label={label}
    aria-pressed={onclick ? on : undefined}
    {disabled}
    onclick={() => (onclick ? onclick() : toggle())}><Icon /></button
  >
  {#if menu}
    <button
      class="{cell} {look} w-4 rounded-r border-l-0 text-xs {open
        ? 'text-orange-300'
        : ''}"
      aria-label={t("icon.menu", label)}
      aria-expanded={open}
      {disabled}
      onclick={toggle}><IconDown /></button
    >
  {/if}
</div>
{#if !open}<Tip text={t("icon.tip", label, tip)} />{/if}

{#if open && menu}
  <div
    bind:this={panel}
    tabindex="-1"
    role="dialog"
    aria-label={label}
    class="fixed z-[90] flex flex-col overflow-y-auto rounded-md border border-white/10 bg-[#101010] p-2 text-sm text-neutral-200 shadow-xl shadow-black/60 outline-none"
    style:left="{at.left}px"
    style:width="{WIDTH}px"
    style:top={at.up ? undefined : `${at.top}px`}
    style:bottom={at.up ? `${at.bottom}px` : undefined}
    style:max-height="{at.max}px"
  >
    <p
      class="mb-1.5 text-xs font-semibold tracking-wide text-orange-400 uppercase"
    >
      {label}
    </p>
    {@render menu()}
  </div>
{/if}
