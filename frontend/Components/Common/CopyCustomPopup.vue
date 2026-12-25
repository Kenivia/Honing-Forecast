<script setup lang="ts">
// Offers the prices typed under Custom to RU: when a roster goes from Custom to RU, and by button on the market page.
import Popup from "./Popup.vue";
import { computed } from "vue";
import { useRosterStore } from "@/Stores/RosterConfig";
import {
  copy_custom_to_ru,
  custom_for_ru,
  offer_custom_copy,
  parse_sources,
} from "@/Utils/MarketDataFetcher";

// the same columns twice, so the buttons sit under theirs with or without a scrollbar
const GRID =
  "grid w-120 max-w-full grid-cols-[1fr_8rem_8rem] gap-x-3 overflow-y-auto text-center text-sm [scrollbar-gutter:stable]";
const rows = computed(() => (offer_custom_copy.value ? custom_for_ru() : []));
// the age of RU's oldest fetched price; null until one is fetched
const age = computed(() => {
  const [, response] =
    useRosterStore().roster_config.latest_market_data.ru ?? [];
  const times = Object.values(parse_sources(response ?? [])).map((x) => x.at);
  if (!times.length) return null;
  const days = Math.floor((Date.now() - Math.min(...times)) / 86_400_000);
  return `${days} day${days === 1 ? "" : "s"}`;
});
function copy() {
  copy_custom_to_ru();
  offer_custom_copy.value = false;
}
</script>

<template>
  <Popup
    :show_popup="offer_custom_copy && rows.length > 0"
    label="Copy Custom prices to RU"
    @close_popup="offer_custom_copy = false"
  >
    <span class="pb-1 text-xl font-bold">Use your Custom prices for RU?</span>
    <span class="max-w-120 pb-3 text-sm text-(--text-muted)"
      >RU has its own market prices now<template v-if="age"
        >, but they are {{ age }} out of date</template
      >. Your Custom prices stay as they are.</span
    >
    <div :class="GRID" class="mb-3 max-h-[50vh] gap-y-1">
      <span class="text-left font-bold">Material</span>
      <span class="font-bold">Custom</span>
      <span class="font-bold">RU {{ age ? `${age} ago` : "now" }}</span>
      <template v-for="{ key, custom, ru } in rows" :key="key">
        <span class="text-left">{{ key }}</span>
        <span>{{ custom.toLocaleString() }}</span>
        <span class="text-(--text-muted)">{{ ru.toLocaleString() }}</span>
      </template>
    </div>
    <div :class="GRID">
      <button
        class="generic-button col-start-2 text-(--achieved)!"
        @click="copy"
      >
        Use Custom
      </button>
      <button class="generic-button" @click="offer_custom_copy = false">
        Keep RU
      </button>
    </div>
  </Popup>
</template>
