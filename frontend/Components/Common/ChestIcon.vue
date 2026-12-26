<script setup lang="ts">
import { vTip } from "@/Utils/Tip";
import { computed } from "vue";
import { type Chest, is_coins } from "@/Utils/Chest";
import { COIN } from "@/Utils/Constants";
import { get_icon_bg, get_icon_path, rarity_bg } from "@/Utils/Helpers";
import { chest_art } from "@/Utils/ChestArt";

// A stack's art, its title on hover; a chest without known art shows its title.
const props = defineProps<{ chest: Chest }>();

// icon@rarity; older saves have no rarity
const parts = computed(() =>
  props.chest.icons?.map((entry) => entry.split("@")),
);
const srcs = computed(() => parts.value?.map(([icon]) => chest_art(icon)));
</script>

<template>
  <img
    v-if="is_coins(chest)"
    :src="get_icon_path(COIN)"
    :style="get_icon_bg(COIN)"
    class="piece-icon generic-icon h-8 w-8"
    :alt="chest.title"
    v-tip="chest.title"
  />
  <span
    v-else-if="srcs?.length && srcs.every(Boolean)"
    class="flex items-center gap-0.5"
    v-tip="chest.title"
  >
    <img
      v-for="(src, i) in srcs"
      :key="i"
      :src="src"
      :style="rarity_bg(parts![i][1])"
      class="piece-icon generic-icon h-8 w-8"
      :alt="chest.title"
    />
  </span>
  <span v-else>{{ chest.title }}</span>
</template>
