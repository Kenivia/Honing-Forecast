<script setup lang="ts">
import { computed, onUnmounted, shallowRef } from "vue";
import { edits, slots } from "./ScanStore";
import { STATUS_COLORS } from "./ScannerUIutils";

// An always-on-top window over the game (Document Picture-in-Picture), so the scan can be
// followed without the site in view. Opaque and it takes clicks: a browser allows nothing else.
const props = defineProps<{ capturing: boolean; fps: number }>();

// missing on Safari and mobile
const api = (window as any).documentPictureInPicture;
const pip = shallowRef<Window | null>(null);

// only works from a click
async function toggle() {
  if (pip.value) return pip.value.close();
  const win: Window = await api.requestWindow({ width: 300, height: 130 });
  for (const node of document.querySelectorAll("style, link[rel=stylesheet]"))
    win.document.head.append(node.cloneNode(true));
  win.document.title = "Honing Forecast";
  win.addEventListener("pagehide", () => (pip.value = null));
  pip.value = win;
}
onUnmounted(() => pip.value?.close());

const counts = computed(() => {
  const out = { good: 0, hover: 0, reading: 0, error: 0 };
  for (const [key, slot] of slots.value) {
    if (edits.value[key] || slot.status === "Good") out.good++;
    else if (slot.status.startsWith("Need")) out.hover++;
    else if (slot.status === "Pending") out.reading++;
    else if (slot.status === "Error") out.error++;
  }
  return out;
});

const headline = computed(() => {
  const { good, hover, reading, error } = counts.value;
  if (!props.capturing) return { text: "Not capturing" };
  if (!slots.value.size) return { text: "Open your inventory" };
  if (hover)
    return {
      text: `${hover} to hover`,
      color: STATUS_COLORS.NeedHover,
    };
  if (reading) return { text: `Reading ${reading}` };
  if (error)
    return {
      text: `${error} unreadable`,
      color: STATUS_COLORS.Error,
    };
  // only irrelevant slots so far
  if (!good) return { text: "Nothing read yet" };
  return { text: `All ${good} read`, color: STATUS_COLORS.Good };
});
</script>

<template>
  <button
    v-if="api"
    class="generic-button rounded-lg! px-4! py-1.5!"
    @click="toggle"
  >
    {{ pip ? "Close floating window" : "Floating window" }}
  </button>
  <Teleport v-if="pip" :to="pip.document.body">
    <div class="flex h-screen flex-col items-center justify-center gap-1">
      <span class="text-3xl" :style="{ color: headline.color }">
        {{ headline.text }}
      </span>
      <span v-if="capturing" class="text-sm text-(--text-muted)">
        {{ counts.good }} good, {{ counts.error }} errors, {{ fps }} fps scanned
      </span>
    </div>
  </Teleport>
</template>
