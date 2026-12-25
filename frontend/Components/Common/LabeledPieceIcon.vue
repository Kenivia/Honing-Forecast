<script setup lang="ts">
import { get_piece_bg, get_piece_icon, rarity_bg } from "@/Utils/Helpers";
import type { Grade } from "@/Utils/Part2";
import { vTip } from "@/Utils/Tip";

defineProps<{
  piece: string;
  class_name: string;
  tier: number;
  level: number;
  sidereal_level?: number | null;
  grade?: Grade | null; // of Part 2 gear
}>();
</script>
<template>
  <div
    class="inline-flex w-full items-center justify-end gap-1.5 text-right text-sm text-(--text-muted)"
  >
    <span class="text-(--text-muted)">{{ piece }}</span>
    <div
      class="relative h-6.75 w-6.75 shrink-0"
      v-tip="
        grade &&
        `${grade.rarity[0].toUpperCase()}${grade.rarity.slice(1)} gear, Refine Lv. ${grade.polish}, item level ${grade.ilevel}`
      "
    >
      <img
        :src="get_piece_icon(piece, class_name, tier, sidereal_level)"
        :alt="piece"
        :style="
          grade
            ? rarity_bg(grade.rarity)
            : get_piece_bg(piece, level, sidereal_level != null)
        "
        class="generic-icon piece-icon h-6.75 w-6.75"
      />
      <span
        v-if="grade"
        class="absolute right-0 bottom-0 rounded-sm bg-black/70 px-0.5 text-[9px] leading-none text-(--text-bright)"
        >{{ grade.polish }}</span
      >
    </div>
  </div>
</template>
