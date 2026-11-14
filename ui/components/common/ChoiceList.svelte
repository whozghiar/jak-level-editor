<script lang="ts">
  // The choices of an icon's menu (IconMenu): each with what it does under it, the one chosen in
  // orange; in groups (a title key, or null). Keys: <prefix><option> and <prefix><option>.tip.
  import { t } from "../../lib/i18n";

  let {
    prefix,
    value,
    groups,
    onchange,
  }: {
    prefix: string;
    value: string;
    groups: [string | null, string[]][];
    onchange: (v: string) => void;
  } = $props();
</script>

<div class="flex flex-col">
  {#each groups as [group, options]}
    {#if group}<p
        class="mt-1.5 mb-0.5 border-b border-white/10 px-1 text-xs font-semibold text-neutral-400"
      >
        {t(group)}
      </p>{/if}
    {#each options as o}
      <button
        type="button"
        class="block w-full rounded px-1.5 py-1 text-left hover:bg-white/5 {o ===
        value
          ? 'bg-orange-500/15'
          : ''}"
        aria-pressed={o === value}
        onclick={() => o !== value && onchange(o)}
      >
        <span
          class="text-sm {o === value ? 'text-orange-300' : 'text-neutral-200'}"
          >{t(prefix + o)}</span
        >
        <span class="block pl-3 text-xs text-neutral-500"
          >{t(`${prefix}${o}.tip`)}</span
        >
      </button>
    {/each}
  {/each}
</div>
