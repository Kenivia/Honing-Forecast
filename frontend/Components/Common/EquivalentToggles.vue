<script setup lang="ts">
import { storeToRefs } from "pinia";
import { useRosterStore } from "@/Stores/RosterConfig";
import { EQUIVALENT_NAMES, type Equivalents } from "@/Utils/EquivalentSettings";

// Toggles for what gems, battle items, hell keys and brews count as (saved, global), with what each means.
defineProps<{ keys: (keyof Equivalents)[] }>();
const { roster_config } = storeToRefs(useRosterStore());

const GOLD: (keyof Equivalents)[] = ["gems", "brilliant", "battle_items"];
</script>

<template>
  <div class="flex flex-col gap-1">
    <div class="flex flex-wrap items-center gap-x-4 gap-y-1">
      <span class="text-(--text-muted)">Count</span>
      <label v-for="key in keys" :key="key" class="flex items-center gap-1">
        <input
          type="checkbox"
          :checked="roster_config.equivalents[key]"
          @change="
            roster_config.equivalents[key] = (
              $event.target as HTMLInputElement
            ).checked
          "
        />
        {{ EQUIVALENT_NAMES[key] }}
      </label>
    </div>
    <span
      v-if="keys.some((key) => GOLD.includes(key))"
      class="w-0 min-w-full text-(--text-muted)"
    >
      Gems and battle items count as tradable gold at the market's price (a gem
      as a Lv. 10 of the cheaper kind / 3 per level below), though bound ones
      can't be sold and the gold isn't really there.
    </span>
    <span
      v-if="keys.includes('hell_keys') || keys.includes('brews')"
      class="w-0 min-w-full text-(--text-muted)"
    >
      Hell keys and brews count as the materials they give on average (a key's
      chest picked in a fixed order; a brew is one unrested Kurzan Front / Chaos
      Rift run).
    </span>
  </div>
</template>
