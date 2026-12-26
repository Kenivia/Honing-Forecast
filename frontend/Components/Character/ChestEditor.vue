<script setup lang="ts">
import { computed, ref } from "vue";
import { storeToRefs } from "pinia";
import { useRosterStore } from "@/Stores/RosterConfig";
import {
  BAND_NAMES,
  PART2,
  SPECIAL_LEAP_LABELS,
  TIER_MATERIALS,
} from "@/Utils/Constants";
import ChestPanels from "@/Components/Common/ChestPanels.vue";
import { coin_chest, is_coins, process_chests } from "@/Utils/Chest";

// The chests as stored, both tiers in them: this character's own and its roster's. A chest
// bound to a character goes to the character, any other to the roster.
const store = useRosterStore();
const { active_profile, active_chests, old_coins, roster_config } =
  storeToRefs(store);

const roster_list = () =>
  (roster_config.value.roster_chests[active_profile.value.roster_id] ??= []);
// the list a chest is in and where, if it is in one
function find(key: string) {
  for (const list of [
    active_profile.value.chests,
    roster_config.value.roster_chests[active_profile.value.roster_id] ?? [],
  ]) {
    const index = list.findIndex((chest) => chest.key === key);
    if (index >= 0) return { list, index };
  }
}

// the character's and the roster's Growth Coins, listed in Part 2 even where there are none yet
const coins = computed(() =>
  active_profile.value.tier === PART2
    ? [0, 1].map((band) => {
        const none = coin_chest(band, 0);
        return active_chests.value.find((x) => x.key === none.key) ?? none;
      })
    : [],
);
const chests = computed(() => active_chests.value.filter((x) => !is_coins(x)));
// a choice as the calculator's view has it: more than one option once processed for the tier
const choice = computed(() =>
  chests.value.filter((chest) =>
    process_chests([chest], active_profile.value.tier).some(
      (out) => !is_coins(out) && out.options.length > 1,
    ),
  ),
);
const trivial = computed(() =>
  chests.value.filter((chest) => !choice.value.includes(chest)),
);

function set_count(key: string, event: Event) {
  const input = event.target as HTMLInputElement;
  const value = parseInt(input.value);
  const none = coins.value.find((chest) => chest.key === key && !find(key));
  if (none)
    (none.band ? roster_list() : active_profile.value.chests).push(none);
  const at = find(key);
  if (!at) return;
  if (isFinite(value)) at.list[at.index].count = Math.max(0, value);
  // the box shows what was kept, even when that did not change
  input.value = String(at.list[at.index].count);
}

function remove(key: string) {
  const at = find(key);
  at?.list.splice(at.index, 1);
  if (active_profile.value.forbidden_chests.includes(key))
    store.toggle_forbid(key);
}

const labels = computed(() => [
  ...TIER_MATERIALS[active_profile.value.tier].map((mat) => mat.label),
  ...SPECIAL_LEAP_LABELS.slice(
    active_profile.value.tier,
    active_profile.value.tier + 1,
  ),
]);

// a chest typed in by hand; an option is one material
const fresh_chest = () => ({
  title: "",
  count: 1,
  band: 1,
  options: [{ label: "", amount: "" }],
});
const draft = ref(fresh_chest());
const draft_options = computed(() =>
  draft.value.options.filter(
    (option) => option.label && Number(option.amount) > 0,
  ),
);

function add_chest() {
  const { band } = draft.value;
  (band ? roster_list() : active_profile.value.chests).push({
    key: `added|${crypto.randomUUID()}`,
    title: draft.value.title.trim() || "Added chest",
    band,
    count: Math.max(1, Math.floor(Number(draft.value.count)) || 1),
    options: draft_options.value.map((option) => ({
      [option.label]: Number(option.amount),
    })),
    obtain_all: false,
  });
  draft.value = fresh_chest();
}
</script>

<template>
  <ChestPanels
    :selection="[...coins, ...choice]"
    :obtain_all="trivial"
    :editing="true"
    :forbidden="active_profile.forbidden_chests"
    @count="set_count"
    @remove="remove"
    @forbid="store.toggle_forbid"
  >
    <template #controls><slot name="controls" /></template>
    <span v-if="old_coins" class="text-(--text-muted)">
      + {{ old_coins.toLocaleString() }} Growth Coins from old leapstones,
      shards, books and scrolls
    </span>
    <div class="flex flex-col gap-2 pt-2">
      <div class="font-semibold text-(--text-bright)">Add a chest</div>
      <div class="flex flex-wrap items-center gap-2">
        <input
          v-model="draft.count"
          type="number"
          min="1"
          class="generic-input h-7! w-16 pl-1"
          aria-label="New chest count"
        />
        <input
          v-model="draft.title"
          type="text"
          class="generic-input h-7! w-48 pl-1"
          placeholder="Name (optional)"
          aria-label="New chest name"
        />
        <select
          v-model="draft.band"
          class="selector"
          aria-label="New chest ownership"
        >
          <option v-for="(name, band) in BAND_NAMES" :key="band" :value="band">
            {{ name }}
          </option>
        </select>
      </div>
      <div
        v-for="(option, index) in draft.options"
        :key="index"
        class="flex items-center gap-2"
      >
        <span class="w-4 text-(--text-very-muted)">
          {{ index ? "or" : "" }}
        </span>
        <select
          v-model="option.label"
          class="selector"
          :aria-label="`Option ${index + 1} material`"
        >
          <option value="" disabled>Material</option>
          <option v-for="label in labels" :key="label">
            {{ label }}
          </option>
        </select>
        <input
          v-model="option.amount"
          type="number"
          min="1"
          class="generic-input h-7! w-24 pl-1"
          placeholder="Amount"
          :aria-label="`Option ${index + 1} amount`"
        />
        <button
          v-if="draft.options.length > 1"
          class="generic-button"
          @click="draft.options.splice(index, 1)"
        >
          Remove
        </button>
      </div>
      <div class="flex gap-2">
        <button
          class="generic-button"
          @click="draft.options.push({ label: '', amount: '' })"
        >
          Add option
        </button>
        <button
          class="generic-button"
          :class="{
            'cursor-not-allowed! opacity-50': !draft_options.length,
          }"
          :disabled="!draft_options.length"
          @click="add_chest"
        >
          Add chest
        </button>
      </div>
    </div>
  </ChestPanels>
</template>
