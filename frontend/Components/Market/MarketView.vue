<script setup lang="ts">
import { useRosterStore as useRosterStore } from "@/Stores/RosterConfig";
import { storeToRefs } from "pinia";
import { computed, ref } from "vue";
import {
  custom_for_ru,
  MarketRegions,
  offer_custom_copy,
  start_fetch,
} from "@/Utils/MarketDataFetcher";
import Sidebar from "../Common/Sidebar.vue";
import { RouterLink, RouterView, useRoute } from "vue-router";
import RegionSelector from "../Common/RegionSelector.vue";
import { useRuntimeStore } from "@/Stores/RuntimeState";
const runtime = useRuntimeStore();
const DEV = import.meta.env.DEV;
const route = useRoute();

const roster_store = useRosterStore();
const { roster_config, roster_ids } = storeToRefs(roster_store);

const selected_roster_id = ref(roster_ids.value[0]);

const selected_region = computed(
  () => roster_config.value.all_regions[selected_roster_id.value],
);
</script>

<template>
  <Sidebar :width="1315" header="Market & mats">
    <template #sidebar="{ close }">
      <div class="flex flex-col">
        <RouterLink to="materials" class="side-bar-link" @click="close">
          Materials
        </RouterLink>
        <RouterLink v-if="DEV" to="gems" class="side-bar-link" @click="close">
          Gems
        </RouterLink>
      </div>
      <div class="side-bar-item">
        <RegionSelector
          :region="selected_region"
          :region_change="
            (event) => {
              const new_region = (event.target as HTMLSelectElement)
                .value as MarketRegions;
              roster_store.set_region(selected_roster_id, new_region);
              start_fetch(new_region);
            }
          "
          :locked="roster_store.roster_linked(selected_roster_id)"
        />

        <div
          v-if="route.name === 'market-materials'"
          class="mt-2 flex w-full flex-col gap-2 px-2"
        >
          <!-- fixed widths, so fetching does not reflow the panel -->
          <div class="flex flex-row items-center gap-2">
            <button
              :disabled="
                runtime.is_fetching[selected_region] ||
                selected_region === 'Custom'
              "
              @click="() => start_fetch(selected_region, true)"
              class="generic-button w-36! text-center"
            >
              {{
                runtime.is_fetching[selected_region]
                  ? "Fetching..."
                  : "Fetch Market Data"
              }}
            </button>
            <span
              v-if="selected_region !== 'Custom'"
              class="w-14 shrink-0 text-sm"
            >
              {{
                runtime.is_fetching[selected_region]
                  ? ""
                  : runtime.market_fetch_failed[selected_region]
                    ? "Failed"
                    : "✅"
              }}
            </span>
          </div>
          <button
            v-if="selected_region === 'ru' && custom_for_ru().length > 0"
            class="generic-button w-full text-center"
            @click="offer_custom_copy = true"
          >
            Copy prices from Custom
          </button>
          <template v-if="selected_region !== 'Custom'">
            <label class="flex cursor-pointer flex-row items-start gap-2">
              <input
                type="checkbox"
                class="mt-1 shrink-0"
                v-model="roster_config.overwrite_manual_prices"
                @change="() => start_fetch(selected_region)"
              />
              <span>Overwrite manual prices when fetched data is newer</span>
            </label>
            <span class="text-xs text-(--text-muted)">
              {{
                roster_config.overwrite_manual_prices
                  ? "Prices you type are kept until the market reports a newer one."
                  : "Prices you type are kept until you clear them."
              }}
              Clear a box to go back to the market price.
            </span>
          </template>
        </div>
      </div>

      <div
        v-if="roster_ids.length > 1 && route.name === 'market-materials'"
        class="side-bar-item"
      >
        <span class="text-nowrap"> Active Roster: </span>
        <select
          v-model="selected_roster_id"
          class="selector"
          aria-label="Active roster"
        >
          <option
            v-for="roster_id in roster_ids"
            :value="roster_id"
            :key="roster_id"
          >
            {{ roster_store.roster_label(roster_id) }}
          </option>
        </select>
      </div>
    </template>

    <template #main>
      <RouterView v-slot="{ Component }">
        <component :is="Component" :selected_roster_id="selected_roster_id" />
      </RouterView>
    </template>
  </Sidebar>
</template>
