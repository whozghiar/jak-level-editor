<script lang="ts" module>
  import { call } from "../../lib/rpc";
  import { windows } from "../../lib/windows.svelte";

  // at the start: which game the level is for. Not at the very first start (the library's window
  // comes first), nor in a session an assistant started (--remote-port), nor with a level open
  Promise.all([
    call<{ chosen: boolean }>("library_setup", {}, true),
    call<{ session: boolean }>("remote_state", {}, true),
    call<{ document: { open: boolean } }>("get_state", {}, true),
  ]).then(([library, remote, state]) => {
    if (library?.chosen && !remote?.session && !state?.document.open)
      windows.open("game_choice", { purpose: "start" });
  });
</script>

<script lang="ts">
  // Which game the level is for (at the start, File > New level): the engine's set_game (the game
  // of the next levels, Prefs::game) or new_level {game}. The last choice is marked; Esc keeps it
  // (and cancels the new level).
  import { engine } from "../../lib/engine.svelte";
  import { games } from "../../lib/games";
  import { t } from "../../lib/i18n";
  import GameMark from "../common/GameMark.svelte";

  let { purpose = "start" }: { purpose?: "start" | "new" } = $props();
  const last = $derived(engine.state.default_game);

  function choose(game: string) {
    windows.close("game_choice");
    void call(purpose === "new" ? "new_level" : "set_game", { game });
  }
</script>

<div class="flex flex-col gap-3 text-sm">
  <p class="text-neutral-300">{t("game_choice.intro")}</p>
  {#each games as g (g.id)}
    {@const chosen = g.id === last}
    <button
      class="flex flex-col gap-1 rounded border p-3 text-left {chosen
        ? 'border-orange-500 bg-orange-500/15'
        : 'border-[#2a2a2a] bg-[#0b0b0b] hover:border-[#3a3a3a]'}"
      disabled={!g.ready}
      onclick={() => choose(g.id)}
    >
      <span
        class="flex items-center gap-2 font-semibold {chosen
          ? 'text-orange-300'
          : 'text-neutral-200'}"
      >
        <GameMark game={g.id} />{g.name}
        {#if chosen}<span class="ml-auto text-xs font-normal text-orange-300"
            >{t("game_choice.last")}</span
          >{/if}
      </span>
      <span class="text-xs text-neutral-400">{t(`game_choice.${g.id}`)}</span>
    </button>
  {/each}
</div>
