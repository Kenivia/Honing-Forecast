<script setup lang="ts">
import { vTip } from "@/Utils/Tip";
import { computed, ref, watch } from "vue";
import { storeToRefs } from "pinia";
import { useRosterStore } from "@/Stores/RosterConfig";
import { get_icon_bg, get_icon_path } from "@/Utils/Helpers";
import {
  difficulties,
  is_empty,
  PARADISE_CHOICES,
  shown_difficulty,
  worth_color,
  worth_text,
  type Choice,
} from "@/Utils/Choices";
import {
  jobs_left,
  percent_done,
  queue_jobs,
} from "@/WasmInterface/OptimizerJobs";
import Spinner from "@/Components/Common/Spinner.vue";
import EquivalentToggles from "@/Components/Common/EquivalentToggles.vue";
import { named_gold, use_equivalents } from "@/Utils/Equivalents";
import { option_job, type ChoiceJob } from "./ChoiceJobs";

// What each reward of a Paradise run is worth to this character, best first. The game offers three
// of them; the player takes the best of those.
const props = defineProps<{
  base: ChoiceJob;
  no_upgrades: boolean;
  item_level: number;
  baseline_text: string;
  // the reward last added
  taken: string | null;
}>();
const emit = defineEmits<{
  take: [key: string, choice: Choice, option: Record<string, number>];
}>();

const { active_profile: profile } = storeToRefs(useRosterStore());

const MODES = ["Destiny", "Netherworld"];
const LEVELS = [
  "Base",
  ...Array.from({ length: 10 }, (_, i) => `Level ${i + 1}`),
];
// mode and level are saved per character beside the raids' difficulties
const mode = computed(
  () => profile.value.choice_levels["Paradise mode"] ?? MODES[0],
);
const level = computed(
  () => profile.value.choice_levels["Paradise level"] ?? LEVELS[0],
);
const pick = (key: string, value: string) =>
  (profile.value.choice_levels[key] = value);
// indices of the options taken with Wealth
const wealth = ref(new Set<number>());

const group = computed(() => `Paradise: ${mode.value}`);
const members = computed(() =>
  PARADISE_CHOICES.filter((choice) => choice.group === group.value),
);
const item_levels = computed(() => difficulties(members.value));
const shown = computed(() =>
  shown_difficulty(
    item_levels.value,
    props.item_level,
    profile.value.choice_levels[group.value],
  ),
);
const choice = computed(() =>
  members.value.find(
    (x) => x.difficulty === shown.value && x.title === level.value,
  ),
);
watch(choice, () => (wealth.value = new Set()));
// Netherworld has no Wealth
const with_wealth = computed(() =>
  choice.value.wealth
    ? { ...choice.value, options: choice.value.wealth }
    : null,
);
const toggle = (index: number) => {
  const next = new Set(wealth.value);
  if (!next.delete(index)) next.add(index);
  wealth.value = next;
};

const equivalents = use_equivalents(() => props.item_level);
// plus a reward counted as gold (Brilliant gems), taken outside the run
const worth = (name: string, job?: ChoiceJob | null) => {
  const gold = named_gold(name, equivalents.value);
  return !job
    ? gold
    : job.metric === undefined || props.base.metric === undefined
      ? undefined
      : job.metric - props.base.metric + gold;
};
// an empty option is the run without
const rows = computed(() =>
  choice.value.options.map((_, index) => {
    const used =
      with_wealth.value && wealth.value.has(index)
        ? with_wealth.value
        : choice.value;
    const option = used.options[index];
    return {
      index,
      name: choice.value.names[index],
      choice: used,
      option,
      job: is_empty(option)
        ? null
        : option_job(profile.value, props.base, used, index),
    };
  }),
);
// last worth seen per row, so a pending row (e.g. Wealth toggled) keeps its place
let last_worth = new Map<number, number>();
watch(choice, () => (last_worth = new Map()));
// best first, those not run yet last
const sorted = computed(() =>
  rows.value
    .map((row) => {
      const w = worth(row.name, row.job);
      if (w !== undefined) last_worth.set(row.index, w);
      return { ...row, worth: w, rank: w ?? last_worth.get(row.index) };
    })
    .sort((a, b) => (b.rank ?? -Infinity) - (a.rank ?? -Infinity)),
);

// the run without first, then every option, in the data's order
watch(
  () => [props.base, rows.value],
  () => {
    if (props.no_upgrades) return queue_jobs([]);
    if (props.base.metric === undefined) return queue_jobs([props.base]);
    queue_jobs(
      rows.value
        .map((row) => row.job)
        .filter((job) => job && job.metric === undefined),
    );
  },
  { immediate: true },
);
</script>

<template>
  <div class="card-shell w-fit max-w-[min(100%,1032px)] text-sm">
    <div class="card-header gap-4">
      <span class="card-title">Paradise</span>
      <span v-if="jobs_left" class="text-(--text-muted)">
        Optimizing {{ jobs_left }} run{{ jobs_left > 1 ? "s" : "" }}
      </span>
    </div>
    <div class="card-body flex flex-col gap-3">
      <span class="text-(--text-main)">
        What each reward of a Paradise run is worth to this character. You
        should pick whichever ranks higher.
      </span>
      <span
        v-if="no_upgrades"
        class="self-center text-center text-(--warning)"
        role="alert"
      >
        No upgrades are selected for this character, so nothing here is worth
        anything.
      </span>
      <EquivalentToggles :keys="['brilliant']" />
      <div
        class="grid w-fit grid-cols-[auto_auto] items-center gap-x-3 gap-y-1"
      >
        <span class="text-(--text-muted)">Mode</span>
        <div class="flex gap-1" role="group" aria-label="Paradise mode">
          <button
            v-for="name in MODES"
            :key="name"
            class="generic-button"
            :class="{ 'bg-(--gold-muted)!': mode === name }"
            :aria-pressed="mode === name"
            @click="pick('Paradise mode', name)"
          >
            {{ name }}
          </button>
        </div>
        <span class="text-(--text-muted)">Item level</span>
        <div class="flex gap-1" role="group" aria-label="Paradise item level">
          <button
            v-for="difficulty in item_levels"
            :key="difficulty.name"
            class="generic-button"
            :class="{
              'bg-(--gold-muted)!': shown === difficulty.name,
              'text-(--text-very-muted)': difficulty.item_level > item_level,
            }"
            :aria-pressed="shown === difficulty.name"
            @click="pick(group, difficulty.name)"
          >
            {{ difficulty.name }}
          </button>
        </div>
        <span class="text-(--text-muted)">Level</span>
        <div
          class="flex flex-wrap gap-1"
          role="group"
          aria-label="Paradise level"
        >
          <button
            v-for="name in LEVELS"
            :key="name"
            class="generic-button"
            :class="{ 'bg-(--gold-muted)!': level === name }"
            :aria-pressed="level === name"
            @click="pick('Paradise level', name)"
          >
            {{ name }}
          </button>
        </div>
      </div>
      <!-- scrolls on its own on a narrow screen, so the page does not -->
      <div class="overflow-x-auto">
        <div
          class="grid w-max min-w-full grid-cols-[auto_auto_minmax(18rem,auto)] items-center gap-x-4 gap-y-1"
          role="table"
          aria-label="Paradise rewards"
        >
          <!-- <span class="text-(--text-muted)">Reward</span> -->
          <span class="text-(--text-muted)">Gives</span>
          <span></span>
          <span class="text-(--text-muted)">
            <span class="block">Worth</span>
            <!-- <span
              class="block whitespace-nowrap text-(--text-main)"
              aria-label="Baseline"
            >
              Baseline =
              <Spinner
                v-if="!baseline_text"
                class="inline-block h-4 w-4 align-middle"
              />
              <span v-if="!baseline_text" class="text-(--text-muted)">
                {{ Math.round(percent_done(base.hash)) }}%
              </span>
              {{ baseline_text }}
            </span> -->
          </span>
          <div class="col-span-full border-b border-(--border-muted)" />
          <template v-for="row in sorted" :key="row.index">
            <span class="flex flex-wrap items-center gap-x-3">
              <span
                v-for="(amount, label) in row.option"
                :key="label"
                class="flex items-center gap-1"
              >
                <img
                  :src="get_icon_path(label as string)"
                  :style="get_icon_bg(label as string)"
                  class="piece-icon generic-icon h-5 w-5"
                  :alt="label as string"
                />
                {{ amount.toLocaleString("en-US") }}
              </span>

              <span
                v-if="is_empty(row.option)"
                class="w-0 min-w-full truncate text-(--text-main)"
                v-tip.truncated="row.name"
                >{{ row.name }}</span
              >
            </span>
            <label
              v-if="with_wealth"
              class="flex items-center gap-1 text-(--text-muted)"
            >
              <input
                type="checkbox"
                aria-label="Wealth"
                :checked="wealth.has(row.index)"
                @change="toggle(row.index)"
              />
              Wealth
            </label>
            <span v-else></span>
            <div class="flex items-center justify-between gap-3">
              <span
                class="tabular-nums"
                :aria-label="`${row.name} worth`"
                :style="{ color: worth_color(no_upgrades, row.worth) }"
              >
                <Spinner
                  v-if="!no_upgrades && row.worth === undefined"
                  class="inline-block h-4 w-4 align-middle"
                />
                <span
                  v-if="!no_upgrades && row.worth === undefined"
                  class="text-(--text-muted)"
                >
                  {{ Math.round(percent_done(row.job.hash)) }}%
                </span>
                {{ worth_text(no_upgrades, row.worth) }}
              </span>
              <button
                class="generic-button w-28"
                :disabled="is_empty(row.option)"
                v-tip="'Add what it gives'"
                @click="emit('take', row.name, row.choice, row.option)"
              >
                {{ taken === row.name ? "Added ✓" : "Add to budget" }}
              </button>
            </div>
          </template>
        </div>
      </div>
    </div>
  </div>
</template>
