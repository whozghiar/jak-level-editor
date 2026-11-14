<script lang="ts" module>
  import { has as hasKey, t as tr } from "../../lib/i18n";
  // a wall's name (walls.kit.<zone>: "Wooden palisade"), its game shown by a mark on its picture
  export const wallName = (z: string) =>
    hasKey(`walls.kit.${z}`)
      ? tr(`walls.kit.${z}`)
      : hasKey(`prefabs.zone.${z}`)
        ? tr(`prefabs.zone.${z}`)
        : z;
  // the doors (the Terrain tab's Door): the kits whose gate is one, its name walls.door.<zone>
  export const DOORS = ["j3-ctywide"];
  // the game of a zone's kit: "j2-ctygen" -> jak2
  export const wallGame = (z: string) =>
    z.startsWith("j1-") ? "jak1" : z.startsWith("j2-") ? "jak2" : "jak3";
</script>

<script lang="ts">
  // The Terrain tab's Walls: the zones' walls and raised walkways (their kits: editor/ramparts),
  // drawn with the mouse as a strategy game draws them (editor/build_tool): the button held where it
  // starts, the mouse drags it longer, turning aside makes a corner at a right angle, let go: built.
  // A walkway's length gives it its pillars; the Scale mode's arrows (R) make it longer or shorter,
  // with more or fewer of them. `doors`: the Door part, the gates of DOORS put in a wall of their
  // rampart (the Build tool's gate: in place of the wall clicked).
  import { engine } from "../../lib/engine.svelte";
  import { t } from "../../lib/i18n";
  import { call } from "../../lib/rpc";
  import { heading, muted } from "../common/classes";
  import GameMark from "../common/GameMark.svelte";
  import Tip from "../common/Tip.svelte";
  import Thumb from "./Thumb.svelte";

  type Kit = { zone: string; u: number; l: number; h: number };
  type Prefab = { name: string; path: string; mtime: number };

  let { doors = false }: { doors?: boolean } = $props();
  const s = $derived(engine.state);
  let kits = $state<Kit[]>([]);
  let prefabs = $state<Prefab[]>([]);
  $effect(() => {
    void s.catalog?.epoch;
    call<Kit[]>("rampart_kits", {}, true).then((r) => (kits = r ?? []));
    call<{ custom: Prefab[] }>("prefabs", {}, true).then(
      (r) => (prefabs = r?.custom ?? []),
    );
  });
  const walkway = (k: Kit) => k.zone.endsWith("-catwalk");
  const groups = $derived(
    doors
      ? [
          {
            key: "walls.group.doors",
            list: kits.filter((k) => DOORS.includes(k.zone)),
          },
        ]
      : [
          { key: "walls.group.walls", list: kits.filter((k) => !walkway(k)) },
          { key: "walls.group.walkways", list: kits.filter(walkway) },
        ],
  );
  const what = $derived(doors ? "gate" : "wall");
  // its picture: its wall piece (a walkway's: its pillar; a door's: its gate)
  const thumbOf = (k: Kit) => {
    const piece = doors ? "gate" : walkway(k) ? "corner" : "wall";
    const p = prefabs.find((p) => p.name === `prefab-${k.zone}-kit-${piece}`);
    return p ? { kind: "model" as const, path: p.path, stamp: p.mtime } : null;
  };
  const drawing = (k: Kit) =>
    s.tool === "build" && s.build?.what === what && s.build?.kit === k.zone;
  const draw = (k: Kit) =>
    drawing(k)
      ? call("stop_build")
      : call("start_build", { what, kit: k.zone });
</script>

<p class={muted}>{t(doors ? "walls.doors.how" : "walls.how")}</p>
<Tip guide="walls" />
{#each groups as g (g.key)}
  {#if g.list.length}
    <h3 class={heading}>{t(g.key)}</h3>
    <Tip text={t(`${g.key}.tip`)} />
    <div class="grid grid-cols-2 gap-1.5">
      {#each g.list as k (k.zone)}
        <button
          class="flex flex-col items-center gap-1 rounded border p-1.5 text-center text-xs {drawing(
            k,
          )
            ? 'border-orange-500 bg-orange-500/15 text-orange-200'
            : 'border-[#2a2a2a] bg-[#0b0b0b] hover:border-[#3a3a3a]'}"
          aria-pressed={drawing(k)}
          onclick={() => draw(k)}
        >
          <span class="relative">
            <Thumb req={thumbOf(k)} size={72} />
            <span class="absolute top-0.5 left-0.5 rounded bg-black/70">
              <GameMark game={wallGame(k.zone)} />
            </span>
          </span>
          <span class="line-clamp-2"
            >{doors ? t(`walls.door.${k.zone}`) : wallName(k.zone)}</span
          >
        </button>
        <Tip
          text={doors
            ? t(`walls.door.${k.zone}.tip`)
            : t(walkway(k) ? "walls.walkway.tip" : "walls.wall.tip", k.u, k.h)}
        />
      {/each}
    </div>
  {/if}
{/each}
