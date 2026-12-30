<script setup lang="ts">
import { computed } from "vue";
import { steeringAngle } from "../inputs.ts";
import { language, t } from "../i18n.ts";

const props = defineProps<{ value: number; range: number | undefined }>();

const angle = computed(() => (props.range === undefined ? null : steeringAngle(props.value, props.range)));
const label = computed(() =>
  angle.value === null
    ? `${Math.round(props.value * 100)} %`
    : `${angle.value.toLocaleString(language.value, {
        minimumFractionDigits: 1,
        maximumFractionDigits: 1,
        signDisplay: "exceptZero",
      })}°`,
);
// Without the range of the profile, only the position between both ends is known.
const rotation = computed(() => angle.value ?? steeringAngle(props.value, 360));
</script>

<template>
  <div class="steering">
    <svg viewBox="-60 -60 120 120" width="190" height="190" role="img" :aria-label="t('max_angle')">
      <path class="mark" d="M0-59v5" />
      <g :transform="`rotate(${rotation})`">
        <path
          class="rim"
          d="M-26-38H26C42-38 47-26 47-10V12C47 30 38 40 28 40 20 40 20 30 10 30H-10C-20 30-20 40-28 40-38 40-47 30-47 12V-10C-47-26-42-38-26-38Z"
        />
        <path class="hub" d="M-30-22H30L34 12 16 20H-16L-34 12Z" />
        <path class="top" d="M-7-38H7" />
        <circle class="centre" r="7" />
      </g>
    </svg>
    <div>
      <div class="angle">{{ label }}</div>
      <small v-if="range !== undefined" class="text-medium-emphasis">{{ t("angleText", { range }) }}</small>
    </div>
  </div>
</template>

<style scoped>
.steering {
  display: flex;
  align-items: center;
  gap: 28px;
}
.angle {
  font-size: 40px;
  font-weight: 600;
  line-height: 1.2;
  font-variant-numeric: tabular-nums;
}
svg {
  flex: none;
}
.mark {
  stroke: rgb(var(--v-theme-primary));
  stroke-width: 2;
}
.rim {
  fill: none;
  stroke: rgb(var(--v-theme-on-surface));
  stroke-width: 9;
  stroke-linejoin: round;
}
.hub {
  fill: rgba(var(--v-theme-on-surface), 0.18);
}
.top {
  stroke: rgb(var(--v-theme-primary));
  stroke-width: 9;
}
.centre {
  fill: rgb(var(--v-theme-on-surface));
}
</style>
