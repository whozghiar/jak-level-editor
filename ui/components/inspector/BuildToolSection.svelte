<script lang="ts">
  // The inspector while the Build tool runs (editor/build_tool: a zone's kit piece picked in the
  // Prefabs tab, built with the mouse): what it builds, the stairs' flight and width, how to use it.
  import { engine } from "../../lib/engine.svelte";
  import { has, t } from "../../lib/i18n";
  import { wallName } from "../panels/WallsSection.svelte";
  import { call } from "../../lib/rpc";
  import { button, heading, muted } from "../common/classes";
  import Dropdown from "../common/Dropdown.svelte";
  import DragNumber from "./DragNumber.svelte";

  const s = $derived(engine.state);
  const building = $derived(
    s.build as {
      what: string;
      kit: string;
      storey: number;
      stairs?: { piece: string; level: string; width: number };
    } | null,
  );
  const zoneLabel = wallName;

  // the game's stairs a flight can be (editor/stairs)
  type GameStairs = { level: string; piece: string };
  let gameStairs = $state<GameStairs[]>([]);
  $effect(() => {
    void s.catalog?.epoch;
    call<GameStairs[]>("game_stairs", {}, true).then(
      (r) => (gameStairs = r ?? []),
    );
  });
  const stairs = $derived(
    building?.stairs ?? { piece: "", level: "", width: 0 },
  );
  const stairsLabel = (piece: string) =>
    !piece
      ? t("build.stairs.kit")
      : has(`stairs.game.${piece}`)
        ? t(`stairs.game.${piece}`)
        : piece;
</script>

{#if building}
  <h3 class={heading}>{t(`build.tool.${building.what}`)}</h3>
  <p class="text-neutral-300">{zoneLabel(building.kit)}</p>
  {#if building.what === "stairs"}
    <div class="mt-1 flex items-center gap-1">
      <span class="w-14 text-neutral-400" title={t("build.stairs.flight.tip")}
        >{t("build.stairs.flight")}</span
      >
      <Dropdown
        items={[
          { label: t("build.stairs.kit"), value: "" },
          ...gameStairs.map((g) => ({
            label: stairsLabel(g.piece),
            value: `${g.level}|${g.piece}`,
          })),
        ]}
        value={stairs.piece ? `${stairs.level}|${stairs.piece}` : ""}
        label={stairsLabel(stairs.piece)}
        onselect={(v) => {
          const [level, piece] = v ? v.split("|") : ["", ""];
          void call("set_build", { stairs_piece: piece, stairs_level: level });
        }}
      />
    </div>
    <div class="flex items-center gap-1">
      <span class="w-14 text-neutral-400" title={t("build.stairs.width.tip")}
        >{t("build.stairs.width")}</span
      >
      <DragNumber
        class="flex-1"
        value={stairs.width}
        step={0.5}
        min={0}
        max={120}
        digits={1}
        unit="m"
        onchange={(v) => void call("set_build", { stairs_width: v })}
      />
    </div>
  {/if}
  <p class="{muted} my-1">{t(`build.tool.${building.what}.how`)}</p>
  <div>
    <button class={button} onclick={() => call("stop_build")}
      >{t("inspector.placing.stop")}</button
    >
  </div>
{/if}
