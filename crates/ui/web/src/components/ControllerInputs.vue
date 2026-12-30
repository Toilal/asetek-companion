<script setup lang="ts">
import { mdiArrowUp, mdiCircleSmall } from "@mdi/js";
import { computed } from "vue";
import { t } from "../i18n.ts";
import { hasMoved, steeringAxis, type Tried } from "../inputs.ts";
import type { Controller } from "../types.ts";

const props = defineProps<{ controller: Controller; tried: Tried | undefined }>();

// A wheelbase declares inputs for everything that can be plugged into it.
const base = computed(() => props.controller.kind === "wheelbase");
const axes = computed(() => {
  const steering = base.value ? steeringAxis(props.controller) : -1;
  return props.controller.axes
    .map(([name, value], i) => ({ name, value, i }))
    .filter(({ i }) => i !== steering && (!base.value || hasMoved(props.tried, i)));
});
const buttons = computed(() =>
  props.controller.buttons
    .map((pressed, i) => ({ number: i + 1, pressed, tried: props.tried?.buttons[i] ?? false }))
    .filter((button) => !base.value || button.tried),
);
const count = computed(() => buttons.value.filter((button) => button.tried).length);

const NAMES = { Accelerator: "accelerator", Brake: "brake", Clutch: "clutch" } as const;
const axisName = (name: string) =>
  name in NAMES ? t(NAMES[name as keyof typeof NAMES]) : t("axis", { name });
const percent = (value: number) => `${Math.round(value * 100)} %`;
</script>

<template>
  <p v-if="!controller.received">{{ t("noInput") }}</p>
  <template v-else>
    <div v-for="axis in axes" :key="axis.i" class="axis">
      <span>{{ axisName(axis.name) }}</span>
      <div class="bar"><div :style="{ transform: `scaleX(${axis.value})` }" /></div>
      <output>{{ percent(axis.value) }}</output>
    </div>
    <div v-if="controller.hats.length" class="buttons">
      <span v-for="(hat, i) in controller.hats" :key="i" class="button" :class="{ pressed: hat !== null }">
        <v-icon
          :icon="hat === null ? mdiCircleSmall : mdiArrowUp"
          :style="{ transform: `rotate(${hat ?? 0}deg)` }"
        />
      </span>
    </div>
    <template v-if="buttons.length">
      <div class="buttons">
        <span
          v-for="button in buttons"
          :key="button.number"
          class="button"
          :class="{ pressed: button.pressed, tried: button.tried }"
        >
          {{ button.number }}
        </span>
      </div>
      <small v-if="!base" class="text-medium-emphasis">
        {{ t("tried", { count, total: buttons.length }) }}
      </small>
    </template>
    <small v-if="base && !buttons.length && !axes.length" class="text-medium-emphasis">
      {{ t("baseInputs") }}
    </small>
  </template>
</template>

<style scoped>
.axis {
  display: grid;
  grid-template-columns: 130px 1fr 56px;
  align-items: center;
  gap: 16px;
  padding: 6px 0;
}
.axis output {
  text-align: end;
  font-variant-numeric: tabular-nums;
}
.bar {
  height: 14px;
  border-radius: 7px;
  overflow: hidden;
  background: rgba(var(--v-theme-on-surface), 0.12);
}
.bar div {
  height: 100%;
  transform-origin: left;
  background: rgb(var(--v-theme-primary));
}
.buttons {
  display: flex;
  flex-wrap: wrap;
  gap: 8px;
  margin: 10px 0;
}
.button {
  display: grid;
  place-items: center;
  width: 38px;
  height: 38px;
  border-radius: 50%;
  border: 2px solid rgba(var(--v-theme-on-surface), 0.25);
  font-variant-numeric: tabular-nums;
}
.button.tried {
  border-color: rgb(var(--v-theme-success));
}
.button.pressed {
  border-color: rgb(var(--v-theme-primary));
  background: rgb(var(--v-theme-primary));
  color: rgb(var(--v-theme-on-primary));
  font-weight: 600;
}
</style>
