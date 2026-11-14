<script lang="ts" module>
  // one sound at a time in the whole editor: a new one stops the one playing
  let current: HTMLAudioElement | null = null;
</script>

<script lang="ts">
  // A small player of the game's sounds: a play icon (pause while it plays) and the repeat icon
  // (played again and again), read from the game installed: a voice line or a music (their
  // streams, io/voices: the route voice?name=), an ambient loop (its sound bank, io/sound_banks:
  // sound?name=). `voice` "": the icons greyed.
  import { onDestroy } from "svelte";
  import IconPause from "~icons/mdi/pause";
  import IconPlay from "~icons/mdi/play";
  import IconRepeat from "~icons/mdi/repeat";
  import IconRepeatOff from "~icons/mdi/repeat-off";
  import { t } from "../../lib/i18n";
  import { fetchBytes } from "../../render/engine";
  import Tip from "./Tip.svelte";

  let {
    voice = "",
    kind = "voice",
  }: { voice?: string; kind?: "voice" | "sound" | "music" } = $props();

  let audio: HTMLAudioElement | null = null;
  let url = "";
  let playing = $state(false);
  let repeat = $state(false);
  let failed = $state(false);

  function stop() {
    audio?.pause();
    playing = false;
  }
  async function play() {
    if (!voice) return;
    if (!audio || audio.dataset.name !== voice) {
      try {
        const route = kind === "sound" ? "sound" : "voice";
        const bytes = await fetchBytes(
          `${route}?name=${encodeURIComponent(voice)}`,
        );
        if (url) URL.revokeObjectURL(url);
        url = URL.createObjectURL(new Blob([bytes], { type: "audio/wav" }));
        audio = new Audio(url);
        audio.dataset.name = voice;
        audio.onended = () => (playing = false);
        // another sound started: this one paused
        audio.onpause = () => (playing = false);
        failed = false;
      } catch {
        failed = true;
        return;
      }
    }
    if (current && current !== audio) current.pause();
    current = audio;
    audio.loop = repeat;
    audio.currentTime = 0;
    await audio.play();
    playing = true;
  }
  // another sound chosen: the one playing stops
  $effect(() => {
    void voice;
    return stop;
  });
  onDestroy(() => {
    stop();
    if (url) URL.revokeObjectURL(url);
  });

  const off = $derived(!voice);
  const icon =
    "flex size-7 shrink-0 items-center justify-center rounded border text-base disabled:opacity-40";
  const idle =
    "border-[#2a2a2a] bg-[#0b0b0b] text-neutral-300 hover:border-[#3a3a3a]";
  const on = "border-orange-500 bg-orange-500/15 text-orange-300";
</script>

<span class="inline-flex"
  ><button
    class="{icon} {playing ? on : idle}"
    disabled={off}
    aria-label={t(playing ? "sound.pause" : "sound.play")}
    aria-pressed={playing}
    onclick={() => (playing ? stop() : play())}
  >
    {#if playing}<IconPause />{:else}<IconPlay />{/if}
  </button></span
>
<Tip
  text={failed ? t("sound.failed") : t(voice ? "sound.play.tip" : "sound.none")}
/>
<span class="inline-flex"
  ><button
    class="{icon} {repeat ? on : idle}"
    disabled={off}
    aria-label={t("preview.loop")}
    aria-pressed={repeat}
    onclick={() => {
      repeat = !repeat;
      if (audio) audio.loop = repeat;
    }}
  >
    {#if repeat}<IconRepeat />{:else}<IconRepeatOff />{/if}
  </button></span
>
<Tip text={t("preview.loop.tip")} />
