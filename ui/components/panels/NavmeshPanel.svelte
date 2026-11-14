<script lang="ts">
  // The Nav-mesh tab: where the creatures walk (the nav meshes, made for a size of creature in one
  // click, shown over the level) and where the moving objects go (their routes): WalkSection.
  import { engine } from "../../lib/engine.svelte";
  import { t } from "../../lib/i18n";
  import { heading } from "../common/classes";
  import Tip from "../common/Tip.svelte";
  import WalkSection from "./WalkSection.svelte";

  const s = $derived(engine.state);
</script>

<div class="p-3 text-sm">
  {#if !s.document.open}
    <p class="text-neutral-300">{t("build.no_document")}</p>
  {:else}
    <h3 class={heading}>{t("game.section.navmesh")}</h3>
    <Tip guide="walk" />
    <WalkSection />
  {/if}
</div>
