<script setup lang="ts">
import { computed } from "vue";
import HoverTip from "@/Components/Common/HoverTip.vue";
import { vTip } from "@/Utils/Tip";

// `text`, or the default slot for content with links or buttons (a sticky card)
export interface Props {
  text?: string;
  position?: "left" | "right" | "top" | "bottom" | "none";
}

const props = withDefaults(defineProps<Props>(), {
  text: "",
  position: "none",
});
const side = computed(() =>
  props.position === "none" ? "right" : props.position,
);
</script>

<template>
  <HoverTip
    v-if="$slots.default"
    sticky
    class="question-mark"
    :placement="side"
  >
    <template #tip><slot /></template>
  </HoverTip>
  <span v-else v-tip:[side]="text" class="question-mark" />
</template>
