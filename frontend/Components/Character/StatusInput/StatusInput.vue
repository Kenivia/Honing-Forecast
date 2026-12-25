<script setup lang="ts">
import TickboxGrid from "./TickboxGrid.vue";
import { computed } from "vue";
import { storeToRefs } from "pinia";
import { check_revert_ilevel_ok } from "@/Utils/Helpers";
import TierConvertButton from "@/Components/Common/TierConvertButton.vue";
import { useRosterStore } from "@/Stores/RosterConfig";
import Uwuowo from "@/Components/Common/Uwuowo/Uwuowo.vue";
import SignInHint from "@/Components/Common/Uwuowo/SignInHint.vue";
import QuestionMark from "@/Components/Common/QuestionMark.vue";
import HoverTip from "@/Components/Common/HoverTip.vue";
import RoleToggle from "@/Components/Character/RoleToggle.vue";
import { bands_editing } from "@/Components/Character/MaterialDist/LeftoverBands.vue";
import { ilevel } from "@/Utils/HoningUtil.js";
import { PART2, sells_part2 } from "@/Utils/Constants";
import { apply_results } from "@/Components/Common/Uwuowo/ApplyResults.js";
import {
  change_tier,
  toggle_preview,
  tier_label,
  tier_tooltip,
  tier_warning,
} from "./StatusInputUtil.js";

const roster_store = useRosterStore();
const { active_profile, active_region, in_preview } = storeToRefs(roster_store);

// Part 2 is what this region plays, not a preview
const part2_out = computed(() => sells_part2(active_region.value));

const TITLES = ["T4", "Serca", "Part 2 preview"];
// the slots with no old piece of their own, and the one their new gear comes from
const INHERITS = [
  ["Necklace", "Helmet"],
  ["Earring 1", "Shoulder"],
  ["Earring 2", "Chest"],
  ["Ring 1", "Pants"],
  ["Ring 2", "Gloves"],
  ["Bracelet", "Weapon"],
  ["Relic", "Weapon"],
  ["Seal", "Weapon"],
  ["Belt", "Weapon (honing starts at +0)"],
];

function scroll_to_bands() {
  bands_editing.value = true;
  const el = document.getElementById("leftover-bands")!;
  el.scrollIntoView({ behavior: "smooth", block: "center" });
  // flash twice once the scroll has mostly settled
  el.animate(
    [
      { backgroundColor: "transparent" },
      { backgroundColor: "var(--bg-very-bright)" },
      { backgroundColor: "transparent" },
    ],
    { duration: 500, delay: 300, iterations: 2, easing: "ease-in-out" },
  );
}
</script>

<template>
  <div
    class="flex w-fit max-w-[calc(min(100%,1032px))] flex-row flex-wrap items-start justify-center gap-2.5"
  >
    <div class="card-shell">
      <div class="card-header gap-2">
        <span class="card-title"
          >Normal Honing{{
            part2_out ? "" : ` (${TITLES[active_profile.tier]})`
          }}</span
        >
        <button
          v-if="!part2_out"
          class="generic-button py-0 text-sm"
          :class="
            !active_profile.part1 &&
            'border-(--text-void)! bg-(--free-tap)! text-(--text-void)! hover:bg-(--free-tap-bright)!'
          "
          @click="toggle_preview(active_profile)"
        >
          {{
            active_profile.part1
              ? `Back to ${TITLES[active_profile.part1.tier]}`
              : "Preview Part 2"
          }}
        </button>
        <TierConvertButton
          v-if="active_profile.tier !== PART2"
          compact
          :labelText="tier_label(active_profile)"
          :tooltipText="tier_tooltip(active_profile)"
          :checkEligibility="
            () => check_revert_ilevel_ok(active_profile) === true
          "
          @change-tier="() => change_tier(active_profile)"
          :show-tooltip-only-on-disabled="false"
          :warning="tier_warning(active_profile)"
        />
      </div>

      <TickboxGrid grid_type="normal" />
      <div
        v-if="in_preview"
        class="flex items-center justify-between px-4 pb-2 text-sm text-(--text-muted)"
      >
        <!-- as wide as the grid's names and icons, the mark centred under the icons -->
        <div class="flex w-27.5 justify-end pr-1.5">
          <HoverTip class="question-mark" placement="right" :max-width="420">
            <template #tip>
              Rarity and polish level of the converted piece is shown on the
              icon
              <div
                class="mt-1 grid w-max grid-cols-[auto_auto] gap-x-6 whitespace-nowrap"
              >
                <span class="text-(--text-muted)">Slot</span>
                <span class="text-(--text-muted)">Inherits from</span>
                <template v-for="[slot, piece] in INHERITS" :key="slot">
                  <span>{{ slot }}</span>
                  <span>{{ piece }}</span>
                </template>
              </div>
            </template>
          </HoverTip>
        </div>
        <span
          >Note that after the update, honing level will no longer contribute
          item level.</span
        >
      </div>
    </div>

    <div v-if="active_profile.tier == 0" class="card-shell w-fit max-w-full">
      <div class="card-header">
        <span class="card-title">Advanced Honing</span>
      </div>

      <TickboxGrid grid_type="adv" />
    </div>
    <div class="card-shell w-fit max-w-full p-2">
      <Uwuowo
        :profile="active_profile"
        :region_change="roster_store.active_region_change"
        :region="active_region"
        :apply="
          (result, _name, class_name) =>
            apply_results(active_profile, result, false, class_name)
        "
      />
      <SignInHint v-if="!['kr', 'ru'].includes(active_region)" />

      <div class="flex flex-col">
        <div
          v-if="active_profile.tier === PART2"
          class="flex items-center gap-1 text-(--achieved)"
        >
          <span
            >{{ part2_out ? "Ilevel" : "Ilevel after the transfer" }}:
            {{ ilevel(active_profile, "achieved") }}</span
          >
          <QuestionMark>
            The average of your 16 slots after conversion.
          </QuestionMark>
        </div>
        <label
          v-if="active_profile.tier !== PART2"
          class="text-no-wrap text-(--achieved)"
          >Achieved ilevel: {{ ilevel(active_profile, "achieved") }}</label
        >
        <label
          v-if="active_profile.tier !== PART2"
          class="text-no-wrap text-(--pending)"
          >Pending ilevel: {{ ilevel(active_profile, "pending") }}</label
        >
        <label
          v-if="active_profile.tier !== PART2"
          class="control-panel-checkbox-row border-0!"
        >
          <input disabled type="checkbox" class="cursor-not-allowed" />
          <span class="text-(--text-muted)"
            >September expresses have no honing discount</span
          >
        </label>
        <label
          v-if="active_profile.tier == 0"
          class="control-panel-checkbox-row border-0!"
        >
          <input disabled checked type="checkbox" class="cursor-not-allowed" />
          <span class="text-(--text-muted)"
            >All adv honing now have x2 grace</span
          >
        </label>
      </div>
      <div class="my-1 flex flex-row items-center gap-2">
        <span>Treat as: </span>
        <RoleToggle role="group" aria-label="Treat as" />
        <QuestionMark>
          This controls how we value leftover materials, find out more
          <button
            class="underline hover:text-(--text-bright)"
            @click="scroll_to_bands"
          >
            here</button
          >. You can have multiple 'main's
        </QuestionMark>
      </div>
    </div>
  </div>
</template>
