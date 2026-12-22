<template>
  <span class="player" role="group" :aria-label="label" @keydown.stop>
    <audio
      ref="audio"
      :src="src"
      preload="metadata"
      @durationchange="updateTime"
      @timeupdate="updateTime"
      @loadedmetadata="updateTime"
      @play="playing = true"
      @pause="playing = false"
      @ended="playing = false"
      @error="failed = true"
      @playing="failed = false"
    />
    <button
      v-if="!failed"
      type="button"
      class="play"
      :aria-label="playing ? 'Pause' : 'Play'"
      @click="toggle"
    >
      <Pause v-if="playing" :size="16" fill="currentColor" />
      <Play v-else :size="16" class="ml-0.5" fill="currentColor" />
    </button>
    <Music v-else class="mx-2 shrink-0 text-muted-foreground" :size="20" />
    <span class="min-w-0 flex-1">
      <button
        type="button"
        class="flex max-w-full items-center gap-2 font-medium hover:text-action"
        :title="'Open ' + target"
        @click="emit('open')"
      >
        <span class="truncate">{{ label }}</span><ArrowUpRight
          :size="14"
          class="shrink-0 text-muted-foreground"
        />
      </button>
      <span v-if="failed" role="status" class="text-xs text-muted-foreground"
        >Preview unavailable. Open externally.</span
      >
      <span v-else class="flex items-center gap-3 text-xs tabular-nums text-foreground/75">
        <input
          type="range"
          min="0"
          :max="duration || 1"
          step="0.1"
          :disabled="!duration"
          :style="{ '--position': (duration ? (current / duration) * 100 : 0) + '%' }"
          :value="current"
          aria-label="Seek"
          :aria-valuetext="time(current)"
          @input="seek"
        />
        <span class="whitespace-nowrap"
          >{{ time(current) }} / {{ duration ? time(duration) : '–:––' }}</span
        >
      </span>
    </span>
    <button
      v-if="!failed"
      class="grid size-7 place-items-center text-muted-foreground hover:text-action"
      type="button"
      :aria-label="muted ? 'Unmute' : 'Mute'"
      @click="muted = !muted"
    >
      <VolumeX v-if="muted" :size="17" /><Volume2 v-else :size="17" />
    </button>
  </span>
</template>

<script lang="ts" setup>
import { ArrowUpRight, Music, Pause, Play, Volume2, VolumeX } from '@lucide/vue';
import { onBeforeUnmount, ref, useTemplateRef, watch } from 'vue';

defineProps<{ src: string; label: string; target: string }>();
const emit = defineEmits<{ open: [] }>();
const audio = useTemplateRef('audio');
const current = ref(0);
const duration = ref(0);
const playing = ref(false);
const muted = ref(false);
const failed = ref(false);

function time(t: number) {
  return Math.floor(t / 60) + ':' + String(Math.floor(t % 60)).padStart(2, '0');
}
function updateTime() {
  const el = audio.value;
  if (!el) return;
  duration.value = Number.isFinite(el.duration) ? el.duration : 0;
  current.value = el.currentTime;
}
function seek(event: Event) {
  if (audio.value) audio.value.currentTime = (event.target as HTMLInputElement).valueAsNumber;
}
async function toggle() {
  const el = audio.value;
  if (!el) return;
  if (!el.paused) return el.pause();
  try {
    await el.play();
  } catch (e) {
    if ((e as Error).name !== 'AbortError') failed.value = true;
  }
}
watch(muted, (value) => {
  if (audio.value) audio.value.muted = value;
});
onBeforeUnmount(() => {
  audio.value?.pause();
  audio.value?.removeAttribute('src');
});
</script>

<style scoped>
.player {
  display: inline-flex;
  align-items: center;
  gap: 12px;
  width: min(25rem, 100%);
  padding: 10px 12px;
  border-radius: 12px;
  font:
    14px/1.45 system-ui,
    sans-serif;
  background: color-mix(in srgb, var(--action) 7%, var(--background));
  color: var(--foreground);
}
button {
  cursor: pointer;
}
.play {
  display: grid;
  place-items: center;
  width: 36px;
  height: 36px;
  border-radius: 50%;
  color: var(--background);
  background: var(--action);
}
.play:hover {
  filter: brightness(1.12);
}
input[type='range'] {
  flex: 1;
  width: 0;
  min-width: 0;
  height: 20px;
  appearance: none;
  background: linear-gradient(
      to right,
      var(--action) var(--position),
      color-mix(in srgb, var(--action) 34%, transparent) var(--position)
    )
    center / 100% 4px no-repeat;
  cursor: pointer;
}
input[type='range']::-webkit-slider-thumb {
  appearance: none;
  width: 10px;
  height: 10px;
  border-radius: 50%;
  background: var(--action);
}
input[type='range']:disabled {
  opacity: 0.6;
  cursor: default;
}
:is(input, button):focus-visible {
  outline: 2px solid var(--action);
  outline-offset: 3px;
}
</style>
