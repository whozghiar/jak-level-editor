<script lang="ts">
  // Jak II or Jak 1 chosen in a panel before its disc is extracted: why nothing is listed, and its
  // extraction (into <library>/<game>/)
  import { t } from "../../lib/i18n";
  import { windows } from "../../lib/windows.svelte";
  import { primary } from "./classes";

  let { game = "jak2" }: { game?: string } = $props();
</script>

<p class="text-neutral-300">
  {t(game === "jak1" ? "jak1.missing" : "jak2.missing")}
</p>
<button class="{primary} py-2" onclick={() => windows.open("extract", { game })}
  >{t(game === "jak1" ? "jak1.extract" : "jak2.extract")}</button
>
