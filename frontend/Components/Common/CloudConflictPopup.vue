<script setup lang="ts">
// Another device's cloud save and this one both have changes the other lacks (Utils/CloudSync.ts); closing it asks
// again on the next sync.
import Popup from "./Popup.vue";
import { useTimeAgo } from "@vueuse/core";
import { storeToRefs } from "pinia";
import { useRosterStore } from "@/Stores/RosterConfig";
import { cloud_conflict, resolve_conflict } from "@/Utils/CloudSync";

const { roster_ids, roster_config } = storeToRefs(useRosterStore());
const saved_ago = useTimeAgo(() => cloud_conflict.value?.saved_at ?? 0);
const count = (n: number, word: string) => `${n} ${word}${n === 1 ? "" : "s"}`;
</script>

<template>
  <Popup
    :show_popup="cloud_conflict !== null"
    label="Choose a save"
    @close_popup="cloud_conflict = null"
  >
    <template v-if="cloud_conflict">
      <span class="pb-3"
        >Device {{ cloud_conflict.n }} has changes this device doesn't, and this
        device has changes it doesn't. Which save do you want to keep?</span
      >
      <div class="grid grid-cols-[auto_auto] gap-x-6 gap-y-1 pb-3 text-sm">
        <span class="font-bold">Device {{ cloud_conflict.n }}</span>
        <span
          >saved {{ saved_ago }},
          {{ count(cloud_conflict.summary.rosters, "roster") }},
          {{ count(cloud_conflict.summary.chars, "character") }}</span
        >
        <span class="font-bold">This device</span>
        <span
          >{{ count(roster_ids.length, "roster") }},
          {{ count(roster_config.profiles.length, "character") }}</span
        >
      </div>
      <span class="annotation pb-4"
        >The save you don't pick is kept under "Saves overwritten by conflict"
        on Roster setup's Save files tab.</span
      >
      <div class="flex flex-row gap-2">
        <button class="generic-button flex-1" @click="resolve_conflict(true)">
          Load Device {{ cloud_conflict.n }}'s save
        </button>
        <button class="generic-button flex-1" @click="resolve_conflict(false)">
          Keep this device's
        </button>
      </div>
    </template>
  </Popup>
</template>
