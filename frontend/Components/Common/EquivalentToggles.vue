<script setup lang="ts">
import { storeToRefs } from "pinia";
import { useRosterStore } from "@/Stores/RosterConfig";
import {
  EQUIVALENT_NAMES,
  ignored_text,
  type Equivalents,
} from "@/Utils/EquivalentSettings";

// Toggles to ignore gems, battle items, hell keys and brews (saved, global), with what the ones set do.
defineProps<{ keys: (keyof Equivalents)[] }>();
const { roster_config } = storeToRefs(useRosterStore());
</script>

<template>
  <div class="flex flex-col gap-1">
    <div class="flex flex-wrap items-center gap-x-4 gap-y-1">
      <span class="text-(--text-muted)">Ignore</span>
      <label v-for="key in keys" :key="key" class="flex items-center gap-1">
        <input
          v-model="roster_config.ignored_equivalents[key]"
          type="checkbox"
        />
        {{ EQUIVALENT_NAMES[key] }}
      </label>
    </div>
    <span class="w-0 min-w-full text-(--text-muted)">
      {{ ignored_text(keys, roster_config.ignored_equivalents) }}
    </span>
  </div>
</template>
