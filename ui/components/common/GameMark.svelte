<script lang="ts" module>
  // the game of a level as the document names it: "jak1-jungle", "jak2-ctyslumb", "ctysluma"
  export const gameOfLevel = (level: string) =>
    level.startsWith("jak1-")
      ? "jak1"
      : level.startsWith("jak2-")
        ? "jak2"
        : "jak3";
  // its name without the game's prefix
  export const levelName = (level: string) => level.replace(/^jak[12]-/, "");
</script>

<script lang="ts">
  import { t } from "../../lib/i18n";
  // The mark of the game a level comes from, before its name: J1 (Jak and Daxter), J2 (Jak II), J3
  // (Jak 3), a color each, C a level of the user's ("custom": a project); `game`, or the game of
  // `level` (its prefix).
  let { game, level }: { game?: string; level?: string } = $props();
  const g = $derived(game ?? gameOfLevel(level ?? ""));
  const look: Record<string, [string, string]> = {
    jak1: ["J1", "border-emerald-500/50 text-emerald-300"],
    jak2: ["J2", "border-sky-500/50 text-sky-300"],
    jak3: ["J3", "border-orange-500/50 text-orange-300"],
    custom: ["C", "border-fuchsia-500/50 text-fuchsia-300"],
  };
  const names: Record<string, string> = {
    jak1: "Jak and Daxter",
    jak2: "Jak II",
    jak3: "Jak 3",
  };
  const title = $derived(
    g === "custom" ? t("levels.custom_mark.tip") : names[g],
  );
</script>

<span
  class="shrink-0 rounded border px-1 text-[10px] leading-4 font-semibold {look[
    g
  ]?.[1] ?? ''}"
  {title}>{look[g]?.[0] ?? "?"}</span
>
