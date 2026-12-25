<script setup lang="ts">
import { storeToRefs } from "pinia";
import { computed, ref } from "vue";
import { useRosterStore } from "@/Stores/RosterConfig";
import { to_upgrade_key } from "@/Utils/KeyedUpgrades";
import { GridConfig } from "@/Utils/GridStyling";
import {
  get_any_overwritten,
  get_optimizer_working,
  get_zero_gold_warning,
  get_relevant_result,
  instruction_rows,
  type InstructionRow as InstructionRowData,
} from "./InstructionUtils";
import InstructionRow from "./InstructionRow.vue";
import QuestionMark from "@/Components/Common/QuestionMark.vue";
import { RouterLink } from "vue-router";
import { get_piece_name, locale_to_fixed } from "@/Utils/Helpers";
import type { Upgrade } from "@/Utils/KeyedUpgrades";
import { useRuntimeStore } from "@/Stores/RuntimeState";
import { PART2 } from "@/Utils/Constants";
const runtime = useRuntimeStore();

const props = defineProps<{
  is_normal: boolean;
}>();

const { active_profile } = storeToRefs(useRosterStore());
const any_overwritten = computed(get_any_overwritten);
const zero_gold_warning = computed(get_zero_gold_warning);
// Part 2: no free taps, so the only order is that of each slot's levels
const part2 = computed(() => active_profile.value.tier === PART2);
const relevant_upgrade_arr = computed(() => {
  const rows = instruction_rows(
    get_relevant_result(any_overwritten.value),
    props.is_normal,
  );
  if (!part2.value) return rows;
  rows.sort(
    ([a], [b]) =>
      a.piece_index - b.piece_index || a.upgrade_index - b.upgrade_index,
  );
  const first = (piece: number) =>
    rows.findIndex(([u]) => u.piece_index === piece);
  return rows.map(([u, special], i): InstructionRowData => [
    u,
    special,
    i - first(u.piece_index),
  ]);
});

const COLLAPSED_COUNT = 10;
const expanded = ref(false);
const shown_upgrade_arr = computed(() =>
  expanded.value
    ? relevant_upgrade_arr.value
    : relevant_upgrade_arr.value.slice(0, COLLAPSED_COUNT),
);

const grid = computed((): GridConfig =>
  props.is_normal && !part2.value
    ? {
        grid_template_columns:
          //  66 px fits Weapon, Shoulder still doesn't fit but whatever
          "minmax(66px, 70px) minmax(70px,100px) minmax(256px, 1fr) max-content",
      }
    : {
        grid_template_columns:
          "minmax(75px, 85px) minmax(256px, 1fr)  max-content",
      },
);

const optimizer_working = computed(get_optimizer_working);
// accessible name of a row, e.g. "Helmet +16" or "Helmet Advanced +0 - 10"
const row_name = (u: Upgrade) =>
  u.is_normal_honing
    ? `${get_piece_name(u)} +${u.upgrade_index + 1}`
    : `${get_piece_name(u)} Advanced +${u.upgrade_index * 10} - ${(u.upgrade_index + 1) * 10}`;
</script>
<template>
  <div class="card-shell w-[1032px]! max-w-full">
    <div class="card-header">
      <div class="card-title">
        {{
          is_normal
            ? "Normal Honing Instructions"
            : "Advanced Honing Instructions"
        }}
        {{ any_overwritten ? "(Not optimized)" : "" }}
        <span
          v-if="!any_overwritten && zero_gold_warning"
          class="bg-(--warning-dark) px-1"
          >{{ zero_gold_warning }}</span
        >

        <span v-if="optimizer_working" class="text-(--text-main)">
          ({{
            locale_to_fixed(runtime.optimizer.est_progress_percentage, 2)
          }}%)</span
        >
      </div>
    </div>

    <div
      class="card-body outer-grid w-full!"
      :style="{
        '--grid-cols': grid.grid_template_columns,
      }"
    >
      <div class="mats-row">
        <span>Upgrade</span>
        <div
          v-if="is_normal && !part2"
          class="flex w-full flex-row justify-center"
        >
          <div class="ml-3 w-min text-wrap">Upgrade order</div>
          <QuestionMark
            position="right"
            text="The purpose of this is to do the Free Taps in the specified order. There are many other equivalent orderings."
          />
        </div>
        <div class="title-nowrap">
          <span>
            Juice
            {{ part2 ? "" : is_normal ? "& book" : "& scroll" }}
            Instructions</span
          >
        </div>
        <div class="title-nowrap">
          <span>
            Progress update {{ is_normal ? "" : "(Not recommended)" }}
          </span>
          <QuestionMark
            v-if="!is_normal"
            text="Auto-cost deduction is unavailable. I suggest only using this to change the starting point if needed."
            position="right"
          />
        </div>
      </div>
      <!-- rows slide to their new place when the optimizer reorders them -->
      <TransitionGroup
        v-if="runtime.optimizer.result && runtime.histogram.result"
        tag="div"
        name="reorder"
        class="contents"
      >
        <div
          v-for="[
            upgrade,
            index_in_special_state,
            perform_order,
          ] in shown_upgrade_arr"
          :key="`instructions-${upgrade.upgrade_index}-${upgrade.piece_index}-${upgrade.is_normal_honing}`"
          class="mats-row instruction-row h-fit!"
          role="group"
          :aria-label="row_name(upgrade)"
        >
          <InstructionRow
            v-if="
              active_profile.keyed_upgrades[
                to_upgrade_key(
                  upgrade.piece_index,
                  upgrade.upgrade_index,
                  upgrade.is_normal_honing,
                  active_profile.tier,
                )
              ]
            "
            :upgrade="upgrade"
            :perform_order="perform_order"
            :special_invalid_index="
              runtime.histogram.result.state_bundle.special_invalid_index
            "
            :index_in_special_state="index_in_special_state"
          />
        </div>
      </TransitionGroup>
    </div>
    <button
      v-if="relevant_upgrade_arr.length > COLLAPSED_COUNT"
      @click="expanded = !expanded"
      class="generic-button mx-auto block w-fit text-(--text-muted)"
    >
      {{
        expanded
          ? "Collapse"
          : `Show all ${relevant_upgrade_arr.length} upgrades`
      }}
    </button>
  </div>
</template>
<style>
.reorder-move {
  transition: transform 0.3s ease;
}
.title-nowrap {
  display: flex;
  width: 100%;
  flex-direction: row;
  flex-wrap: nowrap;
  justify-content: center;
  gap: 0.25rem;
  padding-left: 0.75rem;
  padding-right: 0.75rem;
  white-space: nowrap;
}
</style>
