<script setup lang="ts">
import { storeToRefs } from "pinia";
import { computed } from "vue";
import { useRosterStore } from "@/Stores/RosterConfig";
import { useRuntimeStore } from "@/Stores/RuntimeState";
import {
  MATERIALS,
  PART2,
  PART2_SOURCES,
  RUST_LABELS,
} from "@/Utils/Constants";
import { get_icon_bg, get_icon_path } from "@/Utils/Helpers";

// The price of one of each material the upgrades use (all
// of them in Part 2, which has few). In the Part 2 preview also the Serca materials each is made
// from, unless the region's market already sells the new ones.
const { active_profile, active_effective_prices, in_preview } =
  storeToRefs(useRosterStore());

const runtime = useRuntimeStore();
const used = (label: string) =>
  active_profile.value.tier === PART2 ||
  runtime.histogram.result?.avg_used[label] > 0;

const rows = computed(() =>
  RUST_LABELS[active_profile.value.tier]
    .filter(
      (label) =>
        label !== "Gold" &&
        MATERIALS[label] &&
        used(label) &&
        active_effective_prices.value[label] > 0 &&
        active_profile.value.bound_budgets.enabled[label] !== false,
    )
    .map((label) => ({
      label,
      from: in_preview.value
        ? (PART2_SOURCES[label] ?? [])
            .filter(([source]) => MATERIALS[source].tiers.includes(1))
            .map(([source, ratio]) => `${ratio} ${source}`)
            .join(" or ")
        : "",
      price: active_effective_prices.value[label].toLocaleString("en-US", {
        maximumFractionDigits: 2,
      }),
    })),
);
</script>

<template>
  <div class="flex flex-col gap-1">
    <span v-if="active_profile.part1 && !in_preview">
      New materials are at their actual KR market prices
    </span>
    <span v-if="in_preview">
      Prices of new materials are based on the prices of equivalent existing
      materials
    </span>
    <div
      v-if="rows.length"
      class="grid min-w-full items-center gap-x-4 gap-y-1 whitespace-nowrap"
      :class="in_preview ? 'grid-cols-[auto_auto_1fr]' : 'grid-cols-[auto_1fr]'"
    >
      <span class="text-(--text-muted)">Material</span>
      <span v-if="in_preview" class="text-(--text-muted)"> Made from </span>
      <span class="text-right text-(--text-muted)">Gold each</span>
      <template v-for="row in rows" :key="row.label">
        <span class="flex items-center gap-1.5">
          <img
            :src="get_icon_path(row.label)"
            :style="get_icon_bg(row.label)"
            alt=""
            class="piece-icon h-5 w-5"
          />
          {{ row.label }}
        </span>
        <span v-if="in_preview">{{ row.from }}</span>
        <span class="text-right text-(--gold)">{{ row.price }}</span>
      </template>
    </div>
    <span v-if="in_preview">
      Only coins from leaps, shards, books, scrolls and special leaps are
      included, there may be more sources of coins
    </span>
  </div>
</template>
