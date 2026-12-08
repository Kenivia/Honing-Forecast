<script setup lang="ts">
import {
  cssVar,
  get_icon_bg,
  get_icon_path,
  locale_to_fixed,
} from "@/Utils/Helpers";
import { get_modified_cell, InputColumn } from "@/Utils/InputColumn";
import { linked_labels } from "@/Utils/Constants";
import HoverTip from "@/Components/Common/HoverTip.vue";
import { vTip } from "@/Utils/Tip";

import { computed, ref, watch } from "vue";

// `label` is the key into the column, so it is always required; `show_label` decides
// whether the name and icon are drawn next to the input.
const props = defineProps<{
  input_column: InputColumn | Record<string, number>;
  label: string;
  show_label?: boolean;
  setter?: (val: string) => void;
  suffix?: string;
  input_color?: string;
  is_percentage?: boolean;
  hide_tick?: boolean;
  treat_as_two?: boolean;
  callback?: () => void;
  input_width?: number;
  label_width?: number;
  icon_size?: number;
  height?: number;
  hide_label?: boolean;
  justify_left?: boolean;
  disabled?: boolean;
  // shown as "(text)" under the label
  band_label?: string;
  // the column the tickbox reads and sets, when not this one
  tick_column?: InputColumn;
  aria_name?: string;
  // "+N <text>" lines on the right, taking plus_width whether shown or not
  plus?: { amount: number; text: string; color?: string }[];
  plus_width?: number;
  // hover card (HTML) on a result, which is then underlined
  tip?: string | null;
  placeholder?: string;
  // called instead of the setter when the input is emptied
  on_clear?: () => void;
}>();

const PLUS_TIP = "These are not included in the input box on the left.";
const any_plus = computed(() =>
  props.plus?.some((line) => Math.floor(line.amount) > 0),
);

const actual_input_width = computed(() => `${props.input_width ?? 100}px`);
const actual_label_width = computed(() => `${props.label_width ?? 150}px`);
const actual_icon_size = computed(() => `${props.icon_size ?? 34}px`);
const actual_plus_width = computed(() => `${props.plus_width ?? 70}px`);
const actual_height = computed(() => `${props.height ?? 42}px`);
const resolved_color = computed(() =>
  cssVar(props.input_color, props.input_color),
);

const is_column = () => "values" in props.input_column;
const as_column = () => props.input_column as InputColumn;
const as_result = () => props.input_column as Record<string, number>;

const source_value = () =>
  String(
    is_column() ? as_column().values[props.label] : as_result()[props.label],
  );

const this_data = ref(source_value());

const tick_column = () => props.tick_column ?? as_column();

function toggle_enabled(enabled: boolean) {
  for (const label of linked_labels(props.label))
    if (label in tick_column().enabled) tick_column().enabled[label] = enabled;
  props.callback?.();
}

function on_change(event: Event) {
  if (
    props.on_clear &&
    (event.target as HTMLInputElement).value.trim() === "" &&
    as_column().enabled[props.label]
  ) {
    props.on_clear();
    this_data.value = source_value();
    props.callback?.();
    return;
  }
  this_data.value = get_modified_cell(as_column(), props.label, event);
  props.setter(this_data.value);
  props.callback?.();
}

watch(source_value, (val) => {
  this_data.value = val;
});
</script>

<template>
  <div
    class="material-cell"
    :style="{
      gridColumn: treat_as_two ? 'span 2' : 'span 1',
      height: actual_height,
      justifyContent: justify_left ? 'left' : 'right',
    }"
  >
    <input
      v-if="!hide_tick && show_label && 'values' in input_column"
      type="checkbox"
      :checked="tick_column().enabled[label]"
      :aria-label="`${aria_name} enabled`"
      @change="toggle_enabled(($event.target as HTMLInputElement).checked)"
    />
    <label
      v-if="show_label"
      class="row-label"
      :style="{
        width: actual_label_width,
      }"
    >
      <span v-if="!hide_label" class="flex flex-row flex-wrap justify-end"
        >{{ label }}

        <span v-if="band_label" class="annotation basis-full"
          >({{ band_label }})</span
        >
      </span>
      <img
        :src="get_icon_path(label)"
        class="piece-icon generic-icon"
        :style="{
          ...get_icon_bg(label),
          width: actual_icon_size,
          height: actual_icon_size,
        }"
        :alt="label"
      />
    </label>

    <input
      v-if="'values' in input_column"
      type="text"
      class="generic-input"
      :aria-label="aria_name"
      :style="{
        color: resolved_color,
        width: actual_input_width,
        minWidth: actual_input_width,
      }"
      v-model="this_data"
      :placeholder="placeholder"
      @change="on_change"
      :disabled="!(input_column as InputColumn).enabled[label]"
    />
    <HoverTip v-else class="flex">
      <label
        class="material-cell-result"
        :class="{
          'underline decoration-dotted decoration-1 underline-offset-2': tip,
        }"
        :aria-label="aria_name"
        :style="{
          color: resolved_color,
          minWidth: input_width ? actual_input_width : undefined,
        }"
        type="text"
        >{{
          is_percentage
            ? locale_to_fixed(as_result()[label] * 100, 2) + "%"
            : as_result()[label].toLocaleString("en-US", {
                minimumFractionDigits: 0, // show decimals for small K/M/B
                maximumFractionDigits: as_result()[label] < 1 ? 2 : 0,
              })
        }}</label
      >
      <template v-if="tip" #tip><span v-html="tip" /></template>
    </HoverTip>
    <label class="material-cell-suffix annotation" v-if="suffix">{{
      suffix
    }}</label>
    <span
      v-if="plus"
      v-tip="any_plus ? PLUS_TIP : null"
      class="flex shrink-0 flex-col gap-1 text-left"
      :style="{ width: actual_plus_width }"
    >
      <span
        v-for="line in plus"
        :key="line.text"
        class="annotation whitespace-nowrap"
        :class="{ invisible: Math.floor(line.amount) <= 0 }"
        :style="{ color: line.color }"
      >
        +{{ Math.floor(line.amount).toLocaleString("en-US") }} {{ line.text }}
      </span>
    </span>
  </div>
  <!-- <input v-if="customLeftovers" type="text" :value="matsLeftover[label]" @input="setRecordValue(matsLeftover, label, $event)" /> -->
</template>
<style scoped>
.material-cell {
  display: flex;
  align-items: center;
  gap: 6px;
  font-size: 16px;
  min-width: 0;
  text-align: right;
  height: 36px; /* 100% seems to be a tiny bit off for some reason */
}

.material-cell-result {
  display: flex;
  align-items: center;
  justify-content: flex-end;
  font-size: 16px;
  min-width: 0;
}

.material-cell-suffix {
  text-align: left;
  /* justify-self: right; */

  /* margin-left: auto;
  position: absolute;
  transform: translateX(100%);
  right: 50px; */
}
.row-label {
  display: inline-flex;
  align-items: center;
  justify-content: flex-end;
  gap: 6px;
  color: var(--text-muted);
  font-size: 13px;
  min-width: 0;
  text-align: right;
  padding-right: 8px;
  line-height: 10px;
}
</style>
