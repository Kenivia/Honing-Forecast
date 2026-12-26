<script setup lang="ts">
import {
  ALL_LABELS,
  JUICE_RANGES,
  MATERIALS,
  NUM_BASE_MATS,
  PART2,
  RUST_LABELS,
  sources_of,
  ANNOTATION_COLORS,
  ANNOTATION_POSITIONS,
  ANNOTATION_LABELS,
  SPECIAL_LEAP_LABELS,
  // cheapest_bundles, // Est. gold value column
} from "@/Utils/Constants";
import {
  has_upgrades_in_range,
  locale_to_fixed,
  metric_to_text,
} from "@/Utils/Helpers";
import MaterialCell from "@/Components/Common/MaterialCell.vue";
import MaterialGraph from "@/Components/Character/MaterialDist/MaterialGraph.vue";
import GoldDist from "@/Components/Character/MaterialDist/GoldDist.vue";
import LeftoverBands from "@/Components/Character/MaterialDist/LeftoverBands.vue";
import QuestionMark from "@/Components/Common/QuestionMark.vue";
import { storeToRefs } from "pinia";
import { useRosterStore } from "@/Stores/RosterConfig";
import { computed, ref } from "vue";
import { input_column_to_num } from "@/Utils/InputColumn";
import {
  start_all_workers,
  start_eval_hist,
} from "@/Components/Character/CharWorkerUtils";
import { GridConfig } from "@/Utils/GridStyling";
import { useMediaQuery } from "@vueuse/core";
import Popup from "@/Components/Common/Popup.vue";
import { useRuntimeStore } from "@/Stores/RuntimeState";
import { chest_gains } from "@/Utils/Chest";
import { snap_owned } from "./GraphData";
import {
  annotations_shown,
  owned_lines,
  special_graph_data,
  t4_gains as t4_gains_of,
} from "./DistLines";
const runtime = useRuntimeStore();

const { active_profile } = storeToRefs(useRosterStore());
const {
  roster_config,
  active_roster_mats_owned,
  active_tradable_mats_owned,
  in_preview,
  processed_chests,
  // active_mats_prices, // Est. gold value column
} = storeToRefs(useRosterStore());
const histogram_result = computed(() => runtime.histogram.result);

// Rust keys every material result by label, so these are read straight through.
const tier = computed(() => active_profile.value.tier);
const set_special_budget = (val: string) => {
  active_profile.value.special_budget.values[
    SPECIAL_LEAP_LABELS[active_profile.value.tier]
  ] = val;
};
const zeroes = (): Record<string, number> =>
  Object.fromEntries(ALL_LABELS[tier.value].map((label) => [label, 0]));

// what the chests give under the chest states the histogram last evaluated
const gains = computed(() =>
  chest_gains(
    processed_chests.value,
    runtime.histogram.result?.state_bundle.chest_states,
  ),
);
const gain = (label: string, band: number) => gains.value[label]?.[band] ?? 0;

// the three owned columns, as numbers
const owned = computed(
  () =>
    [
      active_profile.value.bound_budgets,
      active_roster_mats_owned.value,
      active_tradable_mats_owned.value,
    ].map((column) => input_column_to_num(column)) as [
      Record<string, number>,
      Record<string, number>,
      Record<string, number>,
    ],
);
// what a Serca character's T4 adds to each band, as Rust counts it
const t4_gains = computed(() =>
  t4_gains_of(
    tier.value,
    owned.value,
    active_profile.value.bound_budgets.enabled,
    input_column_to_num(active_profile.value.special_budget),
  ),
);
const t4_gain = (label: string, band: number) =>
  t4_gains.value[label]?.[band] ?? 0;
// shown only when there is any
const t4_line = (amount: number) => {
  if (amount <= 0) return [];
  return tier.value === PART2
    ? [{ amount, text: "(old)", color: "var(--free-tap-bright)" }]
    : [{ amount, text: "(T4)" }];
};

// what each band under the shown one holds (stock, chests, T4), one line per band
const LOWER_TAGS = [
  { text: "(Char)", color: "var(--bound)" },
  { text: "(Roster)", color: "var(--roster)" },
];
const lower_lines = (label: string, band: number) => {
  const lines = LOWER_TAGS.slice(0, band).map((tag, b) => ({
    ...tag,
    amount: owned.value[b][label] + gain(label, b) + t4_gain(label, b),
  }));
  // the preview has the old stock's line too, and a fourth does not fit
  const shown =
    in_preview.value && lines.length === 2
      ? [
          {
            text: "(Bound)",
            color: "var(--bound)",
            amount: lines[0].amount + lines[1].amount,
          },
        ]
      : lines;
  return shown.filter((line) => line.amount > 0);
};

// This is average mats cost (not gold)
const average_breakdown = computed(
  () => runtime.histogram.result?.avg_used ?? zeroes(),
);
// plan 0 is always ALL_WORTHLESS, so this is gold actually handed to the market;
// Gold's row is net of tradable gold owned, so it is shown gross like the total
const gold_breakdown = computed(() => {
  const per_mat: Record<string, number> | undefined =
    runtime.histogram.result?.gold_per_plan[0];
  if (per_mat === undefined) return zeroes();
  return Object.fromEntries(
    Object.entries(per_mat).map(([label, x]) => {
      if (label === "Gold") x -= runtime.histogram.result.tradable_gold;
      return [label, x >= 0 ? 0 : -x];
    }),
  );
});
const histogram_chances = computed(() => {
  const per_mat: Record<string, number[]> | undefined =
    runtime.histogram.result?.chance_within;
  if (per_mat === undefined) return zeroes();
  return Object.fromEntries(
    Object.entries(per_mat).map(([label, bands]) => [
      label,
      bands[active_profile.value.chance_band],
    ]),
  );
});

// nobody has old materials left once Part 2 is out
const show_sources = computed(
  () =>
    roster_config.value.show_all_rows &&
    (tier.value !== PART2 || in_preview.value),
);
const visibleRows = computed(() =>
  ALL_LABELS[tier.value]
    .map((label) => ({
      label,
      row: RUST_LABELS[tier.value].indexOf(label),
      color: MATERIALS[label].color,
    }))
    .filter(({ label, row }) => {
      if (row < NUM_BASE_MATS || tier.value === PART2) return true;
      if (label === "Lava's Breath" || label === "Glacier's Breath")
        return true;
      if (roster_config.value.show_all_rows) return true;
      if (average_breakdown.value[label] > 0.0) return true;
      // a juice row only shows when an upgrade in its range is wanted
      const range = JUICE_RANGES[label];
      return (
        active_profile.value.tier === 0 &&
        range !== undefined &&
        has_upgrades_in_range(active_profile.value, ...range)
      );
    })
    // show all also lists what converts into a row, input only, above it
    .flatMap((r) => {
      const sources = show_sources.value ? sources_of(r.label) : [];
      return [
        ...sources.map(({ label }) => ({ ...r, label, source: true })),
        { ...r, source: false },
      ];
    }),
);
const special_source = computed(() =>
  roster_config.value.show_all_rows
    ? MATERIALS[SPECIAL_LEAP_LABELS[tier.value]]?.from?.label
    : undefined,
);

const tickbox_tooltip = `Untick the box if you don't plan on buying that material from the market.`;
// Est. gold value column, shelved for now (Calculator core/Optimizer.md, "Marginal value")
// const marginal_tooltip = `The market price per bundle below which the optimizer would use more of this juice or book. "<" means it still didn't at that price, "-" not even for free.`;

// // from the last finished optimizer result; faded while a newer one is on its way
// // [price per unit, found]
// const marginal = computed<Record<string, [number, boolean]>>(
//   () => runtime.marginal.result ?? {},
// );
// // per market bundle, using whichever bundle is currently cheapest per unit
// const marginal_bundle = computed(() =>
//   cheapest_bundles(input_column_to_num(active_mats_prices.value)),
// );
// // integers, but at least 2 significant figures
// const marginal_text = (label: string) => {
//   const [price, found] = marginal.value[label];
//   if (!found && price === 0) return "-";
//   const x = price * marginal_bundle.value[label];
//   const digits =
//     x === 0 ? 0 : Math.max(0, 1 - Math.floor(Math.log10(Math.abs(x))));
//   const text = x.toLocaleString("en-US", {
//     minimumFractionDigits: digits,
//     maximumFractionDigits: digits,
//   });
//   return (found ? "~" : "<") + text;
// };
// const marginal_stale = computed(
//   () =>
//     runtime.marginal.status === "busy" || runtime.optimizer.status === "busy",
// );
// <span style="color:var(--text-muted)">(it also disable selling this mat)</span>`

// Plan 0 credits nothing, so it is the gross spend; plan 1 is the user's, which is what
// the optimizer minimises. The gap between them is what the leftovers are worth. Both are net
// of tradable gold owned; the total is shown gross.
const total_gold = computed(
  () =>
    runtime.histogram.result?.metric_per_plan[0] -
    runtime.histogram.result?.tradable_gold,
);

const leftover_credit = computed(
  () =>
    runtime.histogram.result?.metric_per_plan[0] -
    runtime.histogram.result?.metric_per_plan[1],
);
const any_credited = computed(() =>
  active_profile.value.band_values.some((v) => v !== "Worthless"),
);

// parallel to chance_band, which also picks the owned column shown
const CHANCE_TEXTS = ["Char-Bound", "Roster-Bound", "Tradable"].map(
  (band) =>
    `Chance to succeed all upgrades before running out of ${band} material.`,
);
const CHANCE_COLORS = ["var(--bound)", "var(--roster)", "var(--tradable)"];
const OWNED_TITLES = ["Bound mats", "Roster mats", "Tradable"];
const OWNED_LABELS = ["bound", "roster", "tradable"];
const OWNED_ARIA = ["Bound owned", "Roster bound owned", "Tradable owned"];

const selected_chance_color = computed(
  () => CHANCE_COLORS[active_profile.value.chance_band],
);
const owned_column = computed(
  () =>
    [
      active_profile.value.bound_budgets,
      active_roster_mats_owned.value,
      active_tradable_mats_owned.value,
    ][active_profile.value.chance_band],
);

function change_chance_band(event: Event) {
  active_profile.value.chance_band = Number(
    (event.target as HTMLSelectElement).value,
  );
  start_eval_hist();
}

const enabled_annotations = computed(() =>
  annotations_shown(active_profile.value.chance_band),
);

// per label: the average, then the owned total up to each band (null where untraded)
const lines = computed(() => {
  const traded = [
    active_profile.value.bound_budgets,
    active_roster_mats_owned.value,
    active_tradable_mats_owned.value,
  ].map((column) => column.enabled);
  const out: Record<string, (number | null)[]> = {};
  for (const label of ALL_LABELS[tier.value]) {
    out[label] = owned_lines(
      average_breakdown.value[label],
      owned.value.map((column) => column[label]),
      [0, 1, 2].map((band) => gain(label, band) + t4_gain(label, band)),
      traded.map((enabled) => enabled[label]),
    );
  }
  return out;
});
const annotation_values = computed(() =>
  Object.fromEntries(
    Object.entries(lines.value).map(([label, values]) => [
      label,
      values.filter((_, i) => enabled_annotations.value[i]),
    ]),
  ),
);

// the chance column's hover card, worded like the graph's
const percent_html = (chance: number | null) =>
  `<b style="color: var(--text-bright);">${chance === null ? "…" : locale_to_fixed(chance * 100, 2) + "%"}</b>`;
function chance_tip(label: string): string | null {
  const band = active_profile.value.chance_band;
  const owned_total = lines.value[label]?.[1 + band];
  if (owned_total == null) return null;
  const amount = `<b style="color: ${selected_chance_color.value};">${Math.ceil(owned_total).toLocaleString("en-US")}</b>`;
  if (label !== "Gold" || band !== 2)
    return `${percent_html(histogram_chances.value[label])} chance to use<br>≤ ${amount} ${label}`;
  // tradable gold: the raw cost alone, then with the mats and juice bought, once known
  const result = runtime.histogram.result;
  const overall =
    result.state_bundle.upgrade_arr.length === 0
      ? 1
      : (result.gold_dist?.within_budget ?? null);
  return `${percent_html(histogram_chances.value[label])} chance that the raw gold cost<br>≤ ${amount} gold<br>${percent_html(overall)} chance that the overall gold cost<br>≤ ${amount} gold`;
}

const special_data = computed(() => {
  const bundle = runtime.histogram.result?.state_bundle;
  return bundle
    ? special_graph_data(bundle, roster_config.value.cumulative_graph)
    : null;
});

// Each graph's point nearest the shown owned line becomes it, at the chance column's value.
const shown_owned = (label: string) =>
  lines.value[label]?.[1 + active_profile.value.chance_band];
const snapped = computed(() =>
  Object.fromEntries(
    ALL_LABELS[tier.value].map((label) => [
      label,
      snap_owned(
        histogram_result.value?.cum_percentiles?.[label] ?? [],
        shown_owned(label),
        histogram_chances.value[label],
      ),
    ]),
  ),
);

// The owned amount is in the band's colour; an end nearest it keeps its place and adds it.
function hover_annotation(x, _y, cy, label, color, is_last): string {
  const owned_x = shown_owned(label);
  const { data, index } = snapped.value[label];
  if (x === owned_x)
    return use_text(x, cy, selected_chance_color.value, is_last, label);
  const text = use_text(x, cy, color, is_last, label);
  const at = is_last ? data.length - 1 : x === data[0]?.[0] ? 0 : -2;
  return index === at
    ? `${text}<br>${use_text(owned_x, histogram_chances.value[label], selected_chance_color.value, false, label)}`
    : text;
}
function use_text(x, cy, color, is_last, material_type): string {
  let place = is_last
    ? 3
    : Math.min(
        10,
        Math.max(
          3,
          Math.ceil(
            cy < 0.5
              ? Math.min(3, Math.abs(Math.log10(cy)))
              : Math.abs(Math.log10(1 - cy)),
          ),
        ),
      );

  return `<b style="color: var(--text-bright);">${(cy * 100).toPrecision(place)}%</b> chance to use<br>≤ <b style="color: ${color};">${Math.ceil(x).toLocaleString("en-US")}</b> ${material_type}`;
}
function special_hover_annotation(x, y, cy, _material_type, color): string {
  const cumulative = roster_config.value.cumulative_graph;
  const p = cumulative ? cy : y;
  const pieces = x - 1;
  let place =
    p >= 1
      ? 3
      : Math.min(
          10,
          Math.max(
            Math.ceil(
              p < 0.5
                ? Math.min(3, Math.abs(Math.log10(p)))
                : Math.abs(Math.log10(1 - p)),
            ),
            3,
          ),
        );
  return `<b style="color: var(--text-bright);">${(p * 100).toPrecision(place)}%</b> chance to free tap<br>${cumulative ? "at least" : "exactly"} <b style="color: ${color};">${pieces}</b> piece${pieces === 1 ? "" : "s"}`;
}

const show_special_guide = ref(false);

const grid: GridConfig = {
  grid_template_columns:
    "minmax(260px, 320px) minmax(70px, 90px) minmax(110px, 120px) minmax(110px, 120px) 350px",
  // with the Est. gold value column:
  // "minmax(260px, 320px) minmax(90px, 110px) minmax(70px, 90px) minmax(110px, 120px) minmax(110px, 120px) 350px",
};

const is924Narrow = useMediaQuery("(max-width: 924px)"); // this turns out to be the width where the checkboxes overlap the labels
</script>

<template>
  <div class="card-shell">
    <div class="card-header">
      <div class="flex items-center gap-8">
        <div class="card-title">Costs distribution</div>

        <span
          v-if="
            tier !== PART2 &&
            roster_config.show_suggestions &&
            roster_config.snapshots.length === 0
          "
          class="text-sm!"
        >
          Input automatically with the
          <RouterLink
            :to="{ name: 'char-scanner' }"
            class="text-(--gold)! underline!"
          >
            Screen Scanner</RouterLink
          >!</span
        >
      </div>
    </div>
    <div
      class="card-body outer-grid pt-0! pb-2!"
      :style="{
        '--grid-cols': grid.grid_template_columns,
      }"
    >
      <div class="mats-row h-fit! items-end! border-b-(--border-main)!">
        <div class="flex flex-row items-end justify-between">
          <QuestionMark :text="tickbox_tooltip" class="mb-1.5 self-end!" />
          <div class="relative mr-19 w-fit">
            <select
              aria-label="Chance column"
              class="selector w-fit"
              :value="active_profile.chance_band"
              :style="{ color: selected_chance_color }"
              @change="change_chance_band"
            >
              <option
                v-for="(text, band) in OWNED_TITLES"
                :key="band"
                :value="band"
                :style="{ color: CHANCE_COLORS[band] }"
              >
                {{ text }}
              </option>
            </select>
          </div>
        </div>
        <!-- <div class="flex flex-col items-end text-(--gold)">
          <span>Est. gold</span>
          <div class="flex flex-row items-end gap-1">
            <span>value</span>
            <QuestionMark :text="marginal_tooltip" class="mb-1" />
          </div>
        </div> -->
        <div class="flex flex-row items-end justify-end gap-1">
          <QuestionMark
            :text="CHANCE_TEXTS[active_profile.chance_band]"
            class="mb-1.5 self-end!"
          />
        </div>
        <span class="text-right text-(--average)">Average</span>
        <div class="flex flex-row content-end">
          <span class="w-full basis-full text-right text-nowrap text-(--gold)"
            >Avg Gold used</span
          >
          <span
            class="w-0 basis-0 origin-right transform-[translateY(4px)] pl-px text-left text-xs text-(--text-very-muted)"
            >(tradable)</span
          >
        </div>

        <!-- <span class="text-(--text-muted)">Hover graph for details!</span> -->
        <label class="flex flex-row justify-end gap-1">
          <input v-model="roster_config.cumulative_graph" type="checkbox" />
          <span>Cumulative graph</span>
        </label>
        <!-- <span v-if="customLeftovers">Left</span> -->
      </div>
      <div v-if="runtime.histogram.result" class="contents">
        <template
          v-for="{ label, row, color, source } in visibleRows"
          :key="`graph-${label}`"
        >
          <div
            v-if="source"
            class="mats-row"
            role="group"
            :aria-label="label"
            :class="{
              disabled: !active_profile.bound_budgets.enabled[label],
            }"
          >
            <MaterialCell
              :input_column="owned_column"
              :tick_column="active_profile.bound_budgets"
              :label="label"
              :show_label="true"
              :aria_name="OWNED_ARIA[active_profile.chance_band]"
              :input_color="selected_chance_color"
              :setter="
                (val) => {
                  owned_column.values[label] = val;
                }
              "
              :callback="() => start_all_workers()"
              :hide_label="is924Narrow"
              :band_label="OWNED_LABELS[active_profile.chance_band]"
              :plus="[]"
            />
            <div class="col-span-4"></div>
          </div>
          <div
            v-else
            class="mats-row"
            role="group"
            :aria-label="label"
            :class="{
              disabled: !active_profile.bound_budgets.enabled[label],
            }"
          >
            <MaterialCell
              :input_column="owned_column"
              :tick_column="active_profile.bound_budgets"
              :label="label"
              :show_label="true"
              :aria_name="OWNED_ARIA[active_profile.chance_band]"
              :input_color="selected_chance_color"
              :setter="
                (val) => {
                  owned_column.values[label] = val;
                }
              "
              :hide_tick="row >= NUM_BASE_MATS"
              :callback="() => start_all_workers()"
              :hide_label="is924Narrow && row < NUM_BASE_MATS"
              :band_label="OWNED_LABELS[active_profile.chance_band]"
              :plus="
                active_profile.bound_budgets.enabled[label]
                  ? [
                      {
                        amount: gain(label, active_profile.chance_band),
                        text: '(Chests)',
                      },
                      ...t4_line(t4_gain(label, active_profile.chance_band)),
                      ...lower_lines(label, active_profile.chance_band),
                    ]
                  : []
              "
            />
            <!-- <div
            v-if="marginal[label] !== undefined"
            class="flex flex-col items-end justify-center text-(--gold)"
            :class="{ 'opacity-50': marginal_stale }"
          >
            <span>{{ marginal_text(label) }}</span>
            <span
              v-if="marginal_bundle[label] > 1"
              class="annotation leading-none"
              >(x{{ marginal_bundle[label].toLocaleString("en-US") }})</span
            >
          </div>
          <div v-else></div> -->
            <MaterialCell
              :input_column="histogram_chances"
              :label="label"
              :input_color="selected_chance_color"
              :is_percentage="true"
              :tip="chance_tip(label)"
            />
            <MaterialCell
              :input_column="average_breakdown"
              :label="label"
              :input_color="'--average'"
            />
            <MaterialCell
              :input_column="gold_breakdown"
              :label="label"
              :input_color="'--gold'"
            />
            <MaterialGraph
              :data="snapped[label].data"
              :material-label="label"
              :graph-color="color"
              :cumulative="roster_config.cumulative_graph"
              :annotations="annotation_values[label]"
              :annotationColors="
                ANNOTATION_COLORS.filter((_, i) => enabled_annotations[i])
              "
              :annotation-positions="
                ANNOTATION_POSITIONS.filter((_, i) => enabled_annotations[i])
              "
              :annotationLabels="
                ANNOTATION_LABELS.filter((_, i) => enabled_annotations[i])
              "
              :tooltip-text-fn="hover_annotation"
            />
          </div>
        </template>

        <div v-if="special_source" class="mats-row">
          <MaterialCell
            :input_column="active_profile.special_budget"
            :label="special_source"
            :show_label="true"
            :setter="
              (val) => {
                active_profile.special_budget.values[special_source] = val;
              }
            "
            :hide_tick="true"
            aria_name="Lower tier special leaps owned"
            :callback="() => start_all_workers()"
            :plus="[]"
          />
          <div class="col-span-4"></div>
        </div>
        <div v-if="tier !== PART2" class="mats-row">
          <MaterialCell
            :input_column="active_profile.special_budget"
            :label="SPECIAL_LEAP_LABELS[active_profile.tier]"
            :show_label="true"
            :setter="set_special_budget"
            :hide_tick="true"
            aria_name="Special leaps owned"
            :callback="() => start_all_workers()"
            :plus="[
              {
                amount: (
                  gains[SPECIAL_LEAP_LABELS[active_profile.tier]] ?? []
                ).reduce((a, b) => a + b, 0),
                text: '(Chests)',
              },
              ...t4_line(t4_gain(SPECIAL_LEAP_LABELS[active_profile.tier], 0)),
            ]"
          ></MaterialCell>
          <button
            class="h-max text-left text-xs leading-3 text-(--free-tap) underline hover:text-(--free-tap-bright)"
            @click="() => (show_special_guide = true)"
          >
            Should I use in T4 or convert?
          </button>
          <MaterialGraph
            :data="special_data"
            :material-label="'Special'"
            :graph-color="'--free-tap'"
            :cumulative="roster_config.cumulative_graph"
            :tooltip-text-fn="special_hover_annotation"
            :max-yoverride="1"
            style="grid-column: span 3"
            :empty_message="'No normal honing available'"
            :upside_down="true"
            :histogram="true"
          />
        </div>
      </div>
      <GoldDist :metric="total_gold" />
      <!-- top aligned, so expanding the band settings does not move the first line -->
      <div class="mats-row h-auto! min-h-10.5 items-start! border-b-0! py-1.5">
        <!-- col-span-4 with the Est. gold value column -->
        <span class="col-span-3 pr-2 text-right text-lg text-(--text-muted)">
          Avg value of leftover mats:
        </span>
        <span class="metric-result text-right text-lg text-(--text-muted)">
          {{ any_credited ? metric_to_text(leftover_credit) : "0" }}
        </span>
        <LeftoverBands />
      </div>
    </div>

    <Popup
      :show_popup="show_special_guide"
      @close_popup="show_special_guide = false"
    >
      <span style="font-size: 30px; color: var(--text-bright)">
        Save Special Leaps and convert to Serca, unless you are tapping +25
      </span>
      <span style="font-size: 20px; color: var(--text-main)">
        If you're not +20 yet, use it in T4.
      </span>
      <img src="/Special convert chart.png" alt="Special convert chart" />
    </Popup>
  </div>
  <!-- <span>
    The above results assumes that you follow the optimal
    <RouterLink
      class="metric-label"
      style="text-decoration: underline"
      :to="{
        name: 'instructions',
        params: { characterName: active_profile.char_name },
      }"
    >
      Taps Instructions
    </RouterLink>
  </span> -->
</template>
