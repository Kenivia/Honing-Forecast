<script setup lang="ts">
import { vTip } from "@/Utils/Tip";

// A ▸ text button that shows its slot while open; v-model:open is optional.
defineProps<{ label: string; disabled?: boolean; tip?: string }>();
const open = defineModel<boolean>("open", { default: false });
</script>

<template>
  <div class="flex flex-col gap-1">
    <button
      class="flex w-fit items-center gap-1 text-(--text-bright)"
      :aria-expanded="open"
      :disabled="disabled"
      v-tip="tip"
      @click="open = !open"
    >
      <span class="font-semibold">{{ open ? "▾" : "▸" }}</span>
      {{ label }}
    </button>
    <slot v-if="open" />
  </div>
</template>
