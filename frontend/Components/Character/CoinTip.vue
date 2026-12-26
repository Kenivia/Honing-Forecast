<script setup lang="ts">
import { storeToRefs } from "pinia";
import { computed } from "vue";
import { useRosterStore } from "@/Stores/RosterConfig";
import { is_coins, process_chests } from "@/Utils/Chest";
import { COIN, COIN_RATES, PART2 } from "@/Utils/Constants";
import { get_icon_bg, get_icon_path } from "@/Utils/Helpers";

// How chests are converted in Part 2, and the Growth Coins from each source this character has.
const { allowed_chests, old_coins_by_label, processed_chests } =
  storeToRefs(useRosterStore());

// shards are rated by the thousand
const rate_text = (label: string) => {
  const per = label === "Shards" ? 1000 : 1;
  const rates = [...new Set(COIN_RATES[label])].map((x) => x * per);
  return rates.join(" / ") + (per > 1 ? " per 1,000" : "");
};
const all = computed(() => processed_chests.value.find(is_coins)?.coins ?? 0);
const typed = computed(() =>
  allowed_chests.value
    .filter(is_coins)
    .reduce((sum, chest) => sum + chest.count, 0),
);
const from_chests = computed(
  () =>
    process_chests(
      allowed_chests.value.filter((chest) => !is_coins(chest)),
      PART2,
    ).find(is_coins)?.coins ?? 0,
);
const rows = computed(() =>
  [
    ...Object.keys(COIN_RATES).map((label) => ({
      label,
      icon: label,
      rate: rate_text(label),
      coins: old_coins_by_label.value[label] ?? 0,
    })),
    { label: "Chests", icon: "", rate: "", coins: from_chests.value },
    { label: "Typed in", icon: COIN, rate: "", coins: typed.value },
  ].filter((row) => row.coins > 0),
);
</script>

<template>
  <div class="flex flex-col gap-1">
    <span>
      We convert the content as if they're opened, the game might convert
      differently if you don't open.
    </span>
    <template v-if="all">
      <span>Your Growth Coins come from:</span>
      <div
        class="grid min-w-full grid-cols-[auto_auto_1fr] items-center gap-x-4 gap-y-1 whitespace-nowrap"
      >
        <span class="text-(--text-muted)">Source</span>
        <span class="text-(--text-muted)">Each (bound / tradable)</span>
        <span class="text-right text-(--text-muted)">Coins</span>
        <template v-for="row in rows" :key="row.label">
          <span class="flex items-center gap-1.5">
            <img
              v-if="row.icon"
              :src="get_icon_path(row.icon)"
              :style="get_icon_bg(row.icon)"
              alt=""
              class="piece-icon h-5 w-5"
            />
            {{ row.label }}
          </span>
          <span>{{ row.rate }}</span>
          <span class="text-right">{{ row.coins.toLocaleString() }}</span>
        </template>
        <span class="col-span-2">Total</span>
        <span class="text-right">{{ all.toLocaleString() }}</span>
      </div>
      <span v-if="old_coins_by_label.Shards">
        The rate of loose shards isn't official, but 3 coins per 1,000 shards
        (same as pouches) seems to match what Benji & Wineblue received
      </span>
    </template>
  </div>
</template>
