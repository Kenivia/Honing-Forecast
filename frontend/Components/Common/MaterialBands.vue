<script setup lang="ts">
import { BAND_COLORS, BAND_NAMES } from "@/Utils/Constants";
import { get_icon_bg, get_icon_path } from "@/Utils/Helpers";
import MaterialCell from "./MaterialCell.vue";

// Amounts of materials per ownership band, read-only, with "+N <text>" lines beside them. The slot is the top left
// corner, `band` what follows a band's name.
defineProps<{
  name: string;
  labels: string[];
  materials: Record<string, number[]>;
  plus: (label: string, band: number) => { amount: number; text: string }[];
}>();
</script>

<template>
  <div
    class="card-shell outer-grid"
    role="group"
    :aria-label="name"
    :style="{ '--grid-cols': '200px repeat(3, 230px)' }"
  >
    <div class="mats-row h-fit! border-b border-(--border-main)">
      <div class="flex justify-end gap-1 pr-2 text-sm"><slot /></div>
      <span
        v-for="(band_name, band) in BAND_NAMES"
        :key="band"
        class="flex items-center gap-2"
        :style="{ color: `var(${BAND_COLORS[band]})` }"
      >
        {{ band_name }}
        <slot name="band" :band="band" />
      </span>
    </div>
    <div
      v-for="label in labels"
      :key="label"
      class="mats-row"
      role="group"
      :aria-label="label"
    >
      <span
        class="flex items-center justify-end gap-1.5 pr-2 text-right text-[13px] text-(--text-muted)"
      >
        {{ label }}
        <img
          :src="get_icon_path(label)"
          :style="get_icon_bg(label)"
          class="piece-icon generic-icon h-8.5 w-8.5"
          :alt="label"
        />
      </span>
      <MaterialCell
        v-for="(band_name, band) in BAND_NAMES"
        :key="band"
        :input_column="{ [label]: materials[label]?.[band] ?? 0 }"
        :label="label"
        :aria_name="`${label} ${band_name}`"
        :input_color="BAND_COLORS[band]"
        :input_width="100"
        :justify_left="true"
        :plus="plus(label, band)"
      />
    </div>
  </div>
</template>
