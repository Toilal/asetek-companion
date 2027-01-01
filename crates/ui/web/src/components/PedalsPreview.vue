<script setup lang="ts">
import { computed } from "vue";
import { t } from "../i18n.ts";
import { hasMoved, type Tried } from "../inputs.ts";
import type { Controller } from "../types.ts";

const props = defineProps<{ controller: Controller; tried: Tried | undefined }>();

const PEDALS = [
  ["Clutch", "clutch"],
  ["Brake", "brake"],
  ["Accelerator", "accelerator"],
] as const;

const pedals = computed(() =>
  PEDALS.flatMap(([axis, key]) => {
    const index = props.controller.axes.findIndex(([name]) => name === axis);
    // Declared even on a set that has no clutch.
    if (index < 0 || (axis === "Clutch" && !hasMoved(props.tried, index))) return [];
    return [{ key, value: props.controller.axes[index]![1] }];
  }),
);
</script>

<template>
  <div v-if="pedals.length" class="pedals">
    <figure v-for="{ key, value } in pedals" :key="key">
      <svg viewBox="0 0 80 150" width="80" height="150" aria-hidden="true">
        <path class="base" d="M12 138H68V146H12Z" />
        <g :style="{ transform: `scaleY(${1 - value * 0.25})` }" class="pedal">
          <path class="arm" d="M34 60H46V140H34Z" />
          <rect
            class="plate"
            x="14"
            :y="key === 'accelerator' ? 8 : 28"
            width="52"
            :height="key === 'accelerator' ? 92 : 56"
            rx="7"
          />
          <rect
            class="force"
            x="14"
            :y="key === 'accelerator' ? 8 : 28"
            width="52"
            :height="key === 'accelerator' ? 92 : 56"
            rx="7"
            :style="{ opacity: value }"
          />
        </g>
      </svg>
      <figcaption>{{ t(key) }}</figcaption>
    </figure>
  </div>
</template>

<style scoped>
.pedals {
  display: flex;
  justify-content: center;
  gap: 32px;
  margin-bottom: 12px;
}
figure {
  margin: 0;
  text-align: center;
}
.pedal {
  transform-origin: 40px 140px;
}
.base,
.arm {
  fill: rgba(var(--v-theme-on-surface), 0.35);
}
.plate {
  fill: color-mix(in srgb, rgb(var(--v-theme-on-surface)) 14%, rgb(var(--v-theme-surface)));
  stroke: rgba(var(--v-theme-on-surface), 0.6);
  stroke-width: 2;
}
.force {
  fill: rgb(var(--v-theme-primary));
}
</style>
